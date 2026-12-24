use super::*;
use crate::estado::{Dato, PRIO_CONTRATO};
use crate::estado_ausencia::{entidad_abandono, entidad_relevo, Abandono};
use politica::Cargo;
use politica::faccion::Rango;
use politica::tipos::CARGOS;
use std::cmp::Reverse;

impl Nucleo {
    pub(super) fn ausencia_al_cambiar_de_presencia(&mut self, t: Instante, heroe: u64, dentro: bool) {
        let Some(f) = self.heroe(heroe).and_then(|h| h.faccion) else { return };
        if dentro {
            self.estado.generaciones.subir(entidad_relevo(heroe));
        } else {
            self.armar_relevo(t, heroe);
        }
        self.tocar_relevos_de(heroe, f);
        self.revisar_abandono(t, f);
        if let Some(rey) = self.estado.politica.facciones.get(f).and_then(|x| x.rey).filter(|_| dentro) {
            self.armar_relevo(t, rey);
        }
    }

    pub(super) fn ausencia_al_cambiar_de_faccion(&mut self, t: Instante, heroe: u64, antes: Option<u32>) {
        let ahora = self.estado.politica.facciones.faccion_de(heroe);
        self.armar_relevo(t, heroe);
        for f in antes.into_iter().chain(ahora) {
            self.revisar_abandono(t, f);
            if let Some(rey) = self.estado.politica.facciones.get(f).and_then(|x| x.rey) {
                self.armar_relevo(t, rey);
            }
        }
    }

    fn tocar_relevos_de(&mut self, heroe: u64, f: u32) {
        if self.estado.politica.facciones.get(f).is_some_and(|x| x.rey == Some(heroe)) {
            self.tr.tocar(Clase::Faccion, u64::from(f));
        }
        let suyas: Vec<u64> = self.plazas_de(f).filter(|a| CARGOS.iter().any(|&c| a.cargos.es_titular(c, heroe))).map(|a| a.id).collect();
        self.tr.tocar_todos(Clase::Asentamiento, suyas);
    }

    pub(super) fn armar_relevo(&mut self, t: Instante, heroe: u64) {
        let Some(u) = self.heroe(heroe).filter(|h| h.faccion.is_some()).and_then(|h| h.heroe.presencia.fuera_desde) else { return };
        let en = t.max(u + self.estado.reglas.economia.politica.relevo_cargos);
        self.programar_relevo(heroe, en);
    }

    fn programar_relevo(&mut self, heroe: u64, en: Instante) {
        self.estado.generaciones.subir(entidad_relevo(heroe));
        let clave = self.estado.generaciones.clave(entidad_relevo(heroe));
        self.estado.cola.programar(en, PRIO_CONTRATO, clave, Carga::Relevo);
    }

    pub(super) fn cita_de_relevo(&mut self, heroe: u64, t: Instante) {
        let r = &self.estado.reglas.economia.politica;
        let (cargos, rey) = (r.relevo_cargos, r.relevo_rey);
        let Some((f, u)) = self.heroe(heroe).and_then(|h| Some((h.faccion?, h.heroe.presencia.fuera_desde?))) else { return };
        if t < u + cargos {
            return;
        }
        let suyas: Vec<(u64, Cargo)> = self.plazas_de(f).flat_map(|a| CARGOS.into_iter().filter(|&c| a.cargos.es_titular(c, heroe)).map(move |c| (a.id, c))).collect();
        for (plaza, cargo) in suyas {
            let heredero = self.heredero(f, Some(plaza), heroe);
            self.estado.asentamientos.get_mut(&plaza).expect("es suya").cargos.fijar(cargo, heredero);
            self.tr.tocar(Clase::Asentamiento, plaza);
            self.tr.tocar(Clase::Faccion, u64::from(f));
            self.anunciar_relevo(t, f, Some(plaza), cargo.clave(), heroe, heredero);
            if let Some(h) = heredero {
                self.armar_relevo(t, h);
            }
        }
        if !self.estado.politica.facciones.get(f).is_some_and(|x| x.rey == Some(heroe)) {
            return;
        }
        if t < u + rey {
            return self.programar_relevo(heroe, u + rey);
        }
        let embajador = self.estado.politica.facciones.get(f).and_then(|x| x.embajador).filter(|&e| e != heroe && self.puede_heredar(f, e));
        let Some(nuevo) = embajador.or_else(|| self.heredero(f, None, heroe)) else { return };
        self.estado.politica.facciones.asignar_rey(f, nuevo).expect("es un Miembro de la Facción");
        self.tr.tocar(Clase::Faccion, u64::from(f));
        self.anunciar_relevo(t, f, None, "rey", heroe, Some(nuevo));
        self.armar_relevo(t, nuevo);
    }

    fn puede_heredar(&self, f: u32, heroe: u64) -> bool {
        let rango = self.estado.politica.facciones.get(f).and_then(|x| x.rango(heroe));
        rango.is_some_and(|r| r != Rango::Recluta) && self.conectado_en(heroe, self.estado.reglas.economia.politica.relevo_cargos - 1)
    }

    fn heredero(&self, f: u32, plaza: Option<u64>, saliente: u64) -> Option<u64> {
        let participacion = |h: u64| -> u64 {
            let puntos = |p: u64| self.participacion_en(p).and_then(|x| x.get(&h)).copied().unwrap_or(0);
            plaza.map_or_else(|| self.plazas_de(f).map(|a| puntos(a.id)).sum(), puntos)
        };
        let ciudadanos = &self.estado.politica.facciones.get(f)?.ciudadanos;
        ciudadanos
            .iter()
            .copied()
            .filter(|&h| h != saliente && self.puede_heredar(f, h) && plaza.is_none_or(|p| u32::try_from(p).is_ok_and(|p| self.reside_como_miembro(h, p))))
            .min_by_key(|&h| Reverse(participacion(h)))
    }

    fn anunciar_relevo(&mut self, t: Instante, f: u32, plaza: Option<u64>, cargo: &str, relevado: u64, heredero: Option<u64>) {
        let mut datos = vec![("faccion", i64::from(f)), ("relevado", relevado as i64)];
        datos.extend(heredero.map(|h| ("heroe", h as i64)));
        datos.extend(plaza.map(|p| ("asentamiento", p as i64)));
        let valores = vec![("cargo", Dato::Texto(cargo.to_owned()))];
        self.tr.emitir(&self.estado, EventoNucleo { valores, asentamientos: plaza.into_iter().collect(), ..EventoNucleo::nuevo("cargo.relevo", t, datos) });
    }

    fn revisar_abandono(&mut self, t: Instante, f: u32) {
        let presente = self.estado.politica.facciones.get(f).is_some_and(|x| x.sin_marca().any(|h| self.heroe(h).is_some_and(|x| !x.heroe.presencia.fuera())));
        if presente {
            let Some(a) = self.estado.ausencia.abandonos.remove(&f) else { return };
            self.estado.generaciones.subir(entidad_abandono(f));
            self.tr.tocar(Clase::Faccion, u64::from(f));
            if a.caida {
                let suyas: Vec<u64> = self.plazas_de(f).map(|a| a.id).collect();
                self.tr.tocar_todos(Clase::Asentamiento, suyas);
            }
        } else if !self.estado.ausencia.abandonos.contains_key(&f) && self.plazas_de(f).next().is_some() {
            self.estado.ausencia.abandonos.insert(f, Abandono { desde: t, caida: false });
            self.tr.tocar(Clase::Faccion, u64::from(f));
            let r = &self.estado.reglas.economia.politica;
            self.programar_abandono(f, t + r.abandono - r.abandono_aviso);
        }
    }

    fn programar_abandono(&mut self, f: u32, en: Instante) {
        let clave = self.estado.generaciones.clave(entidad_abandono(f));
        self.estado.cola.programar(en, PRIO_CONTRATO, clave, Carga::Abandono);
    }

    pub(super) fn cita_de_abandono(&mut self, f: u32, t: Instante) {
        let r = &self.estado.reglas.economia.politica;
        let (plazo, paso) = (r.abandono, r.abandono_paso);
        let Some(&a) = self.estado.ausencia.abandonos.get(&f) else { return };
        let suyas: Vec<(u64, u32)> = self.plazas_de(f).map(|p| (p.id, p.nivel())).collect();
        if suyas.is_empty() {
            self.estado.ausencia.abandonos.remove(&f);
            return;
        }
        if t < a.desde + plazo {
            self.emitir_propio(t, "faccion.abandono_aviso", vec![], vec![("faccion", i64::from(f)), ("caeEn", a.desde + plazo)]);
            return self.programar_abandono(f, a.desde + plazo);
        }
        self.estado.ausencia.abandonos.insert(f, Abandono { caida: true, ..a });
        self.tr.tocar(Clase::Faccion, u64::from(f));
        for (plaza, nivel) in suyas {
            if nivel <= 1 {
                self.arruinar(t, plaza, MotivoRuina::Abandonada, None);
            } else {
                self.bajar_nivel_de_plaza(t, plaza, nivel - 1);
            }
        }
        self.programar_abandono(f, t + paso);
    }

    pub fn abandonada_desde(&self, f: u32) -> Option<Instante> {
        let a = self.estado.ausencia.abandonos.get(&f).filter(|a| a.caida)?;
        Some(a.desde + self.estado.reglas.economia.politica.abandono)
    }

    pub fn abandono_cae_en(&self, f: u32) -> Option<Instante> {
        let a = self.estado.ausencia.abandonos.get(&f)?;
        let r = &self.estado.reglas.economia.politica;
        let primero = a.desde + r.abandono;
        Some(if a.caida { primero + ((self.estado.ahora - primero) / r.abandono_paso + 1) * r.abandono_paso } else { primero })
    }

    pub(super) fn cita_de_ruina_de_tomada(&mut self, plaza: u64, t: Instante) {
        let plazo = self.estado.reglas.economia.datos.orden.tomada.ruina;
        if self.estado.asentamientos.get(&plaza).and_then(|a| a.economia.tomada).is_some_and(|x| t >= x.desde + plazo) {
            self.arruinar(t, plaza, MotivoRuina::Tomada, None);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::tomada::pruebas::dos_plazas;
    use super::*;
    use militar::heroe::{Controlador, Residencia};
    use militar::presencia::Ubicacion;

    const DIA: Instante = 24 * 60 * base::MS_POR_MINUTO;

    fn ord(n: &mut Nucleo, actor: &str, c: Comando) {
        static ORDEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = format!("a{}", ORDEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let p = Peticion::nueva(actor, &id, c);
        let p = if actor == "admin" { p.de_admin() } else { p };
        let r = n.aplicar_en(n.ahora(), p);
        assert!(r.aceptada(), "{r:?}");
    }

    fn miembro(n: &mut Nucleo, cuenta: &str, plaza: u64) -> u64 {
        let c = Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() };
        let r = n.aplicar_en(n.ahora(), Peticion::nueva(cuenta, "alta", c));
        let h = r.creadas[0];
        ord(n, "admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(1) });
        ord(n, "admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
        ord(n, "admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
        h
    }

    fn salir(n: &mut Nucleo, heroe: u64) {
        ord(n, "admin", Comando::CerrarSesion { heroe });
    }

    fn volver(n: &mut Nucleo, heroe: u64) {
        ord(n, "admin", Comando::Conectarse { heroe });
    }

    fn pasan(n: &mut Nucleo, plazo: Instante) {
        n.avanzar_hasta(n.ahora() + plazo);
    }

    fn sin_revueltas(n: &mut Nucleo) {
        std::sync::Arc::make_mut(&mut n.estado.reglas.economia.datos).orden.levantamiento.aviso = 1_000 * DIA;
    }

    fn lejos_de(n: &Nucleo, plaza: u64) -> Punto {
        let c = n.estado.asentamientos[&plaza].posicion;
        (16..40).flat_map(|u| [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(x, y)| Punto::new(c.x + x * u * 1_000, c.y + y * u * 1_000))).find(|&p| n.en_zona(plaza, p)).expect("la plaza empuja más allá de su núcleo de 15")
    }

    fn hechos(n: &Nucleo, codigo: &str) -> Vec<EventoNucleo> {
        n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).cloned().collect()
    }

    fn nombrar(n: &mut Nucleo, cuenta: &str, plaza: u64) -> u64 {
        let h = miembro(n, cuenta, plaza);
        ord(n, "admin", Comando::AsignarCargoLocal { heroe: h, asentamiento: plaza, cargo: Cargo::Gobernador, designado: h });
        h
    }

    fn gobernador(n: &Nucleo, plaza: u64) -> Option<u64> {
        n.estado.asentamientos[&plaza].cargos.titular(Cargo::Gobernador)
    }

    fn nivel(n: &Nucleo, plaza: u64) -> Option<u32> {
        n.estado.asentamientos.get(&plaza).map(|a| a.economia.nivel)
    }

    fn todos(n: &Nucleo) -> Vec<u64> {
        n.estado.militar.heroes.keys().copied().collect()
    }

    fn a_los_ojos_de_un_rival(n: &Nucleo, plaza: u64) -> (Option<Instante>, Option<Instante>, usize) {
        let p = crate::proyeccion::vista::plaza_avistada(n, plaza);
        (p.abandonada_desde_ms, p.pierde_nivel_en_ms, p.relevos.len())
    }

    #[test]
    fn sin_nadie_conectado_diez_dias_cada_ciudad_pierde_un_nivel_al_dia_hasta_las_ruinas() {
        let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        ord(&mut n, "admin", Comando::FijarNivelAsentamiento { asentamiento: b, nivel: 3 });
        sin_revueltas(&mut n);
        miembro(&mut n, "uno", a);
        miembro(&mut n, "dos", b);
        let lejos = lejos_de(&n, b);
        for h in todos(&n) {
            salir(&mut n, h);
        }
        let t0 = n.ahora();
        assert_eq!(n.abandono_cae_en(1), Some(t0 + 10 * DIA));
        assert_eq!(crate::proyeccion::propios::faccion(&n, 1).abandono_en_ms, Some(t0 + 10 * DIA));
        assert_eq!(crate::proyeccion::propios::faccion_publica(&n, 1).abandono_en_ms, None);
        assert_eq!(a_los_ojos_de_un_rival(&n, b), (None, None, 0), "los plazos previos son solo de su Facción");
        n.avanzar_hasta(t0 + 8 * DIA - 1);
        assert!(hechos(&n, "faccion.abandono_aviso").is_empty());
        n.avanzar_hasta(t0 + 8 * DIA);
        assert_eq!(hechos(&n, "faccion.abandono_aviso")[0].dato("caeEn"), Some(t0 + 10 * DIA));
        assert!(hechos(&n, "faccion.abandono_aviso")[0].facciones.contains(&1));
        n.avanzar_hasta(t0 + 10 * DIA - 1);
        assert_eq!((nivel(&n, a), nivel(&n, b)), (Some(1), Some(3)));
        assert!(!n.estado.ausencia.abandonada(1));
        n.avanzar_hasta(t0 + 10 * DIA);
        assert_eq!((nivel(&n, a), nivel(&n, b)), (None, Some(2)), "la de nivel 1 cae ese día");
        let ruina = &hechos(&n, "asentamiento.ruinas")[0];
        assert_eq!(ruina.valores, vec![("motivo", Dato::Texto("abandonada".into()))]);
        assert!(!n.en_zona(b, lejos), "abandonada, se queda en su núcleo");
        assert!(n.ojos_de(&n.estado.asentamientos[&b]).next().is_none(), "y no ve");
        assert_eq!(a_los_ojos_de_un_rival(&n, b), (Some(t0 + 10 * DIA), Some(t0 + 11 * DIA), 0));
        assert_eq!(n.abandono_cae_en(1), Some(t0 + 11 * DIA));
        n.avanzar_hasta(t0 + 11 * DIA);
        assert_eq!(nivel(&n, b), Some(1));
        assert_eq!(a_los_ojos_de_un_rival(&n, b).1, Some(t0 + 12 * DIA), "de nivel 1: cuándo cae en ruinas");
        n.avanzar_hasta(t0 + 12 * DIA);
        assert_eq!(nivel(&n, b), None);
    }

    #[test]
    fn una_conexion_para_la_cuenta_del_abandono_y_la_ciudad_se_queda_como_este() {
        let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        ord(&mut n, "admin", Comando::FijarNivelAsentamiento { asentamiento: b, nivel: 5 });
        let lejos = lejos_de(&n, b);
        sin_revueltas(&mut n);
        miembro(&mut n, "uno", a);
        let dos = miembro(&mut n, "dos", b);
        for h in todos(&n) {
            salir(&mut n, h);
        }
        pasan(&mut n, 11 * DIA);
        assert_eq!((nivel(&n, a), nivel(&n, b)), (None, Some(3)));
        volver(&mut n, dos);
        assert_eq!(n.abandono_cae_en(1), None);
        assert!(!n.estado.ausencia.abandonada(1) && n.en_zona(b, lejos), "vuelve a funcionar");
        assert_eq!(a_los_ojos_de_un_rival(&n, b), (None, None, 0));
        pasan(&mut n, 5 * DIA);
        assert_eq!(nivel(&n, b), Some(3), "los niveles perdidos no vuelven ni se pierden más");
    }

    #[test]
    fn una_ciudad_tomada_cae_en_ruinas_a_los_siete_dias_y_retomada_antes_no() {
        let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        n.quedar_tomada(n.ahora(), a);
        n.quedar_tomada(n.ahora(), b);
        let t0 = n.ahora();
        assert_eq!(crate::proyeccion::interior::asentamiento(&n, a).unwrap().ruina_en_ms, Some(t0 + 7 * DIA));
        n.avanzar_hasta(t0 + 6 * DIA);
        n.retomar_plaza(n.ahora(), b);
        n.avanzar_hasta(t0 + 7 * DIA - 1);
        assert!(nivel(&n, a).is_some());
        n.avanzar_hasta(t0 + 7 * DIA);
        assert_eq!((nivel(&n, a).is_some(), nivel(&n, b).is_some()), (false, true));
        assert_eq!(hechos(&n, "asentamiento.ruinas")[0].valores, vec![("motivo", Dato::Texto("tomada".into()))]);
    }

    #[test]
    fn a_los_cinco_dias_releva_el_miembro_con_mas_participacion_nunca_un_recluta_y_si_no_hay_queda_vacante() {
        let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let saliente = nombrar(&mut n, "saliente", a);
        let (poco, mucho, recluta) = (miembro(&mut n, "poco", a), miembro(&mut n, "mucho", a), miembro(&mut n, "recluta", a));
        let mut reclutas = n.estado.politica.facciones.get(1).unwrap().clone();
        reclutas.reclutas.insert(recluta);
        n.estado.politica.facciones.insertar(reclutas);
        n.estado.participacion.insert(a, [(poco, 5), (mucho, 9), (recluta, 99)].into());
        ord(&mut n, "admin", Comando::AsignarCargoLocal { heroe: saliente, asentamiento: a, cargo: Cargo::Tesorero, designado: saliente });
        salir(&mut n, saliente);
        let t0 = n.ahora();
        let relevos = crate::proyeccion::interior::asentamiento(&n, a).unwrap().relevos;
        assert_eq!(relevos.iter().map(|r| (r.cargo.as_str(), r.en_ms)).collect::<Vec<_>>(), [("gobernador", t0 + 5 * DIA), ("tesorero", t0 + 5 * DIA)]);
        n.avanzar_hasta(t0 + 5 * DIA - 1);
        assert_eq!(gobernador(&n, a), Some(saliente));
        n.avanzar_hasta(t0 + 5 * DIA);
        assert_eq!((gobernador(&n, a), n.estado.asentamientos[&a].cargos.titular(Cargo::Tesorero)), (Some(mucho), Some(mucho)));
        let h = &hechos(&n, "cargo.relevo")[0];
        assert_eq!((h.dato("relevado"), h.dato("heroe")), (Some(saliente as i64), Some(mucho as i64)));
        let tipado = crate::proyeccion::eventos::evento_dominio(&n, h, 1).tipado;
        assert!(matches!(tipado, Some(contrato::v1::evento_dominio::Tipado::CargoAsignado(c)) if c.relevado_id.is_some() && c.asentamiento_id.is_some()));
        for h in todos(&n).into_iter().filter(|&h| h != recluta && h != saliente) {
            salir(&mut n, h);
        }
        pasan(&mut n, 5 * DIA);
        assert_eq!(gobernador(&n, a), None, "solo queda un Recluta: vacante");
    }

    #[test]
    fn el_cargo_que_vuelve_antes_de_cinco_dias_no_se_releva() {
        let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let saliente = nombrar(&mut n, "saliente", a);
        miembro(&mut n, "otro", a);
        salir(&mut n, saliente);
        pasan(&mut n, 4 * DIA);
        volver(&mut n, saliente);
        pasan(&mut n, 3 * DIA);
        assert_eq!(gobernador(&n, a), Some(saliente));
        assert!(hechos(&n, "cargo.relevo").is_empty());
    }

    #[test]
    fn el_rey_ausente_diez_dias_deja_el_trono_al_embajador_o_al_de_mas_participacion() {
        for con_embajador in [true, false] {
            let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
            let (rey, embajador, mucho) = (miembro(&mut n, "r", a), miembro(&mut n, "e", a), miembro(&mut n, "m", b));
            n.estado.politica.facciones.asignar_rey(1, rey).unwrap();
            if con_embajador {
                ord(&mut n, "admin", Comando::AsignarEmbajador { heroe: rey, faccion: 1, designado: embajador });
            }
            n.estado.participacion.insert(a, [(embajador, 1), (mucho, 3)].into());
            n.estado.participacion.insert(b, [(embajador, 1), (mucho, 3)].into());
            salir(&mut n, rey);
            let t0 = n.ahora();
            assert_eq!(crate::proyeccion::propios::faccion(&n, 1).relevo_rey_en_ms, Some(t0 + 10 * DIA));
            n.avanzar_hasta(t0 + 10 * DIA - 1);
            assert_eq!(n.faccion(1).unwrap().rey, Some(rey));
            n.avanzar_hasta(t0 + 10 * DIA);
            assert_eq!(n.faccion(1).unwrap().rey, Some(if con_embajador { embajador } else { mucho }));
        }
    }

    #[test]
    fn sin_heredero_el_rey_sigue_hasta_que_vuelve_alguien_que_cumpla() {
        let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let (rey, otro) = (miembro(&mut n, "r", a), miembro(&mut n, "o", a));
        n.estado.politica.facciones.asignar_rey(1, rey).unwrap();
        for h in todos(&n) {
            salir(&mut n, h);
        }
        pasan(&mut n, 10 * DIA);
        assert_eq!(n.faccion(1).unwrap().rey, Some(rey));
        volver(&mut n, otro);
        pasan(&mut n, DIA);
        assert_eq!(n.faccion(1).unwrap().rey, Some(otro));
    }
}
