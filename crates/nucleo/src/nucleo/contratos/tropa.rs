use super::*;
use crate::codec_militar::tropa_a_u8;
use crate::estado::Dato;
use ::mercenarios::{Ficha, Medalla};
use militar::escuadra::{Contenedor, Escuadra};
use militar::heroe::Residencia;
use militar::reclutamiento::edificio_basta;

impl Nucleo {
    pub(super) fn ficha_mut(&mut self, heroe: u64) -> &mut Ficha {
        self.tr.tocar(Clase::Heroe, heroe);
        self.tocar_tablon_de(heroe);
        self.estado.contratos.fichas.get_mut(&heroe).expect("la ficha nace con el primer ofrecimiento")
    }

    pub(super) fn apuntar_renombre(&mut self, t: Instante, heroe: u64, n: u32) {
        let d = self.estado.reglas.economia.contratos.clone();
        for rango in self.ficha_mut(heroe).sumar_renombre(&d, n) {
            self.emitir_nombrando(t, "mercenarios.rango_subido", vec![], vec![heroe], vec![("heroe", heroe as i64), ("rango", i64::from(rango))]);
            self.tocar_contrato_de(heroe);
        }
    }

    pub(super) fn apuntar_medalla(&mut self, t: Instante, heroe: u64, m: Medalla, n: u32) {
        let d = self.estado.reglas.economia.contratos.clone();
        let Some(grado) = self.ficha_mut(heroe).contar(&d, m, n) else { return };
        let valores = vec![("medalla", Dato::Texto(m.id().to_owned()))];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![heroe], valores, ..EventoNucleo::nuevo("mercenarios.medalla", t, vec![("heroe", heroe as i64), ("grado", i64::from(grado))]) });
        self.tocar_contrato_de(heroe);
        self.apuntar_renombre(t, heroe, d.renombre.grado_medalla[usize::from(grado) - 1]);
    }

    pub(super) fn escuadra_libre_de_batalla(&self, heroe: u64, tropa: Tropa) -> Result<(), Respuesta> {
        match self.heroe(heroe).and_then(|h| h.heroe.escuadra_de(tropa)).is_some_and(|e| e.reserva_batalla.is_some()) {
            true => Err(Respuesta::rechazo(rechazos::ESCUADRA_EN_BATALLA, "esa escuadra está en una batalla: no se le suman soldados hasta que acabe", self.estado.version)),
            false => Ok(()),
        }
    }

    pub(super) fn sumar_a_la_escuadra(&mut self, t: Instante, heroe: u64, tropa: Tropa, soldados: i64) -> (u64, bool, i64) {
        let mr = self.estado.reglas.economia.militar.clone();
        let completa = mr.tropas.tropa(tropa).unidades;
        let Some((id, contenedor, cantidad)) = self.heroe(heroe).expect("el héroe existe").heroe.escuadra_de(tropa).map(|e| (e.id, e.contenedor, e.cantidad)) else {
            let id = self.nuevo_id();
            let sumados = soldados.min(completa);
            self.heroe_mut(heroe).heroe.escuadras.push(Escuadra::nueva(&mr, id, heroe, tropa, sumados, None, t));
            return (id, true, sumados);
        };
        let columna = if let Contenedor::Ejercito(c) = contenedor { Some(c) } else { None };
        let velocidad_antes = columna.and_then(|c| self.velocidad_de_ejercito(c)).unwrap_or(0);
        let sumados = soldados.min(completa - cantidad);
        self.heroe_mut(heroe).heroe.escuadra_mut(id).expect("la acabamos de leer").cantidad += sumados;
        if let Some(c) = columna {
            self.recomponer_columna(c, t, velocidad_antes);
        }
        (id, false, sumados)
    }

    pub(super) fn dar_leva_propia(&mut self, t: Instante, heroe: u64) -> Vec<u64> {
        let d = self.estado.reglas.economia.contratos.clone();
        let ficha = self.estado.contratos.fichas.get_mut(&heroe).expect("la ficha nace con el primer ofrecimiento");
        if std::mem::replace(&mut ficha.leva_recibida, true) {
            return Vec::new();
        }
        let mr = self.estado.reglas.economia.militar.clone();
        let nuevas: Vec<u64> = d.leva_propia.iter().map(|&tropa| self.sumar_soldados(t, heroe, tropa, mr.tropas.tropa(tropa).unidades)).filter_map(|(id, nueva, _)| nueva.then_some(id)).collect();
        self.emitir_nombrando(t, "mercenarios.leva_recibida", vec![], vec![heroe], vec![("heroe", heroe as i64), ("escuadras", nuevas.len() as i64)]);
        nuevas
    }

    pub(super) fn reponer_tropa(&mut self, t: Instante, mercenario: u64) {
        let completas = self.estado.reglas.economia.militar.clone();
        let faltan: Vec<(Tropa, i64)> = self.heroe(mercenario).expect("el mercenario existe").heroe.escuadras.iter().filter(|e| e.reserva_batalla.is_none()).map(|e| (e.tropa, completas.tropas.tropa(e.tropa).unidades - e.cantidad)).filter(|&(_, n)| n > 0).collect();
        for (tropa, n) in faltan {
            self.sumar_soldados(t, mercenario, tropa, n);
        }
        self.tr.tocar(Clase::Heroe, mercenario);
    }

    fn quien_manda(c: &Contrato) -> u64 {
        c.comandante().unwrap_or(c.firmado_por)
    }

    fn tropas_entrenables(&self, plaza: u64, escalon: u8) -> Vec<Tropa> {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return Vec::new() };
        let mr = &self.estado.reglas.economia.militar;
        mr.tropas.iter().filter(|d| d.escalon <= escalon && edificio_basta(d, &a.economia.edificios) && self.tiene_tecnologia(a.faccion, &d.tecnologia)).map(|d| d.tropa).collect()
    }

    fn plaza_de_premio(&self, c: &Contrato) -> Option<u64> {
        match (c.comandante(), c.ambito) {
            (Some(comandante), _) => match self.heroe(comandante)?.heroe.residencia {
                Some(Residencia::Asentamiento(a)) => Some(u64::from(a)),
                Some(Residencia::Campamento(_)) | None => None,
            },
            (None, Ambito::Plaza(plaza)) => Some(plaza),
            (None, Ambito::Personal) => None,
        }
    }

    fn escalon_de_licencia(&self, heroe: u64) -> u8 {
        self.estado.contratos.fichas.get(&heroe).map_or(0, |f| f.licencia(&self.estado.reglas.economia.contratos))
    }

    pub(super) fn tropas_de_premio_de(&self, mercenario: u64) -> Vec<Tropa> {
        let Some(c) = self.estado.contratos.contratos.get(&mercenario) else { return Vec::new() };
        match self.plaza_de_premio(c) {
            Some(plaza) if self.estado.contratos.fichas.get(&mercenario).is_some_and(|f| f.premios > 0) => {
                let h = &self.heroe(mercenario).expect("tiene contrato").heroe;
                self.tropas_entrenables(plaza, self.escalon_de_licencia(mercenario)).into_iter().filter(|&tropa| h.escuadra_de(tropa).is_none()).collect()
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn elegir_premio_de_tropa(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, tropa: Tropa) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let c = self.estado.contratos.contratos.get(&mercenario).ok_or_else(|| rechazo(MERCENARIO_SIN_CONTRATO, "sin contrato los premios no se gastan: se acumulan"))?;
        if Self::quien_manda(c) != heroe {
            return Err(rechazo(MERCENARIO_SIN_ALCANCE, "el premio lo gasta quien lo manda: su comandante o quien firmó su contrato"));
        }
        if self.estado.contratos.fichas.get(&mercenario).is_none_or(|f| f.premios == 0) {
            return Err(rechazo(MERCENARIO_SIN_PREMIO, "no tiene ningún premio de tropa por gastar"));
        }
        let plaza = self.plaza_de_premio(c).ok_or_else(|| rechazo(MERCENARIOS_SIN_PLAZA, "el premio se entrena en la plaza de quien manda: hace falta una donde resida o de la que cuelgue el contrato"))?;
        if !self.tropas_entrenables(plaza, self.escalon_de_licencia(mercenario)).contains(&tropa) {
            return Err(rechazo(MERCENARIO_FUERA_DE_LICENCIA, "esa tropa no se puede entrenar hoy en la plaza de quien manda, o pasa del escalón de su rango"));
        }
        self.escuadra_de_tropa_libre(mercenario, tropa)?;
        let completa = self.estado.reglas.economia.militar.tropas.tropa(tropa).unidades;
        if self.heroe(mercenario).expect("tiene contrato").heroe.escuadra_de(tropa).is_some_and(|e| e.cantidad >= completa) {
            return Err(rechazo(MERCENARIOS_AL_TOPE, "esa escuadra ya está completa: el premio no le añadiría nada"));
        }

        let (escuadra, nueva, _) = self.sumar_soldados(t, mercenario, tropa, completa);
        self.ficha_mut(mercenario).premios -= 1;
        self.tocar_contrato_de(mercenario);
        let datos = vec![("heroe", mercenario as i64), ("manda", heroe as i64), ("plaza", plaza as i64), ("tropa", i64::from(tropa_a_u8(tropa))), ("escuadra", escuadra as i64), ("nueva", i64::from(nueva))];
        self.emitir_nombrando(t, "mercenarios.premio_reclamado", vec![], vec![mercenario, heroe], datos);
        Ok(if nueva { vec![escuadra] } else { vec![] })
    }

    pub(super) fn tocar_contrato_de(&mut self, mercenario: u64) {
        if let Some(&Contrato { ambito, contratante, cedido_a, .. }) = self.estado.contratos.contratos.get(&mercenario) {
            self.tocar_contratante(ambito, contratante, cedido_a);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::estado_militar::HeroeNucleo;
    use crate::{Ajustes, Arranque, Reglas};
    use contrato::v1::GrafoNavegacion;
    use militar::heroe::{Controlador, Heroe};
    use rutas::Rutas;
    use std::sync::Arc;

    const BOT: u64 = 7;

    fn nucleo_con_bot() -> Nucleo {
        let reglas = Reglas::default();
        let rutas = Arc::new(Rutas::desde_grafo(&GrafoNavegacion::default()));
        let mut n = Nucleo::nuevo(Arranque { reglas: reglas.clone(), ajustes: Ajustes::default(), semilla: 1, inicio: 0, rutas, mundo_hash: "h".into(), mundo: None });
        n.estado.militar.insertar(HeroeNucleo::nuevo(Heroe::nuevo(&reglas.economia.militar, BOT, Controlador::Bot, 0, 1, "dagas").expect("una clase del catálogo"), "bot", None));
        n.estado.contratos.fichas.insert(BOT, Ficha::nueva());
        n
    }

    #[test]
    fn mer_07_la_tarifa_permanente_sigue_el_nivel_real_despues_de_255() {
        let mut n = nucleo_con_bot();
        let precio = |n: &mut Nucleo, nivel| {
            n.heroe_mut(BOT).heroe.nivel = nivel;
            n.tarifa_de(BOT, None)
        };
        let paso = precio(&mut n, 255) - precio(&mut n, 254);
        assert!(paso > 0);
        let base = precio(&mut n, 255);
        assert_eq!([precio(&mut n, 256), precio(&mut n, 500)], [base + paso, base + 245 * paso]);
    }

    fn hechos<'a>(n: &'a Nucleo, codigo: &str) -> Vec<&'a EventoNucleo> {
        n.tr.eventos.iter().filter(|e| e.codigo == codigo).collect()
    }

    #[test]
    fn no_se_suman_soldados_a_una_escuadra_en_batalla() {
        let mut n = nucleo_con_bot();
        let mr = n.estado.reglas.economia.militar.clone();
        let mut s = Escuadra::nueva(&mr, 99, BOT, Tropa::MiliciaLanceros, 5, None, 0);
        s.reserva_batalla = Some(1);
        n.heroe_mut(BOT).heroe.escuadras.push(s);
        let r = n.escuadra_libre_de_batalla(BOT, Tropa::MiliciaLanceros).expect_err("en batalla");
        assert!(matches!(r.resultado, crate::Resultado::Rechazada { codigo, .. } if codigo == rechazos::ESCUADRA_EN_BATALLA), "{r:?}");
        assert!(n.escuadra_libre_de_batalla(BOT, Tropa::Granjeros).is_ok());
    }

    #[test]
    fn un_mercenario_no_recibe_botin_de_objetos() {
        let mut n = nucleo_con_bot();
        n.botin_de_objetos(0, BOT, crate::nucleo::botin_de_objetos::Fuente::Alijo);
        let h = &n.heroe(BOT).unwrap().heroe;
        assert!(hechos(&n, "heroe.botin").is_empty() && h.mochila.casillas.is_empty() && h.almacen_objetos.casillas.is_empty());
    }

    #[test]
    fn el_renombre_que_cruza_un_rango_da_su_premio_y_su_hecho_y_si_salta_dos_da_los_dos_en_orden() {
        let mut n = nucleo_con_bot();
        let d = n.estado.reglas.economia.contratos.clone();
        let lanza = d.rangos[1].renombre;

        n.apuntar_renombre(0, BOT, lanza - 1);
        let ficha = &n.estado.contratos.fichas[&BOT];
        assert_eq!((ficha.renombre, ficha.rango, ficha.premios), (lanza - 1, 1, 0));
        assert!(hechos(&n, "mercenarios.rango_subido").is_empty());

        n.apuntar_renombre(0, BOT, 1);
        let ficha = &n.estado.contratos.fichas[&BOT];
        assert_eq!((ficha.renombre, ficha.rango, ficha.premios), (lanza, 2, 1));
        let subidos = hechos(&n, "mercenarios.rango_subido");
        assert_eq!((subidos.len(), subidos[0].dato("heroe"), subidos[0].dato("rango")), (1, Some(BOT as i64), Some(2)));
        assert_eq!((&subidos[0].heroes, &subidos[0].facciones), (&vec![BOT], &Vec::<u32>::new()), "lo oye el mercenario");

        let veterano = d.rangos[3].renombre;
        n.apuntar_renombre(0, BOT, veterano - lanza);
        let ficha = &n.estado.contratos.fichas[&BOT];
        assert_eq!((ficha.rango, ficha.premios), (4, 3));
        let rangos: Vec<_> = hechos(&n, "mercenarios.rango_subido").iter().map(|h| h.dato("rango")).collect();
        assert_eq!(rangos, [Some(2), Some(3), Some(4)]);
    }

    #[test]
    fn el_grado_nuevo_de_una_medalla_da_su_hecho_y_el_renombre_de_ese_grado_y_solo_ese() {
        let mut n = nucleo_con_bot();
        let d = n.estado.reglas.economia.contratos.clone();
        let [bronce, plata, _] = d.umbrales(Medalla::Muralla);

        n.apuntar_medalla(0, BOT, Medalla::Muralla, bronce - 1);
        let ficha = &n.estado.contratos.fichas[&BOT];
        assert_eq!((ficha.contadores[&Medalla::Muralla], ficha.renombre), (bronce - 1, 0), "sin cruzar el umbral no hay grado ni renombre");
        assert!(hechos(&n, "mercenarios.medalla").is_empty());

        n.apuntar_medalla(0, BOT, Medalla::Muralla, 1);
        let ficha = &n.estado.contratos.fichas[&BOT];
        assert_eq!((ficha.grados[&Medalla::Muralla], ficha.renombre), (1, d.renombre.grado_medalla[0]));
        let medallas = hechos(&n, "mercenarios.medalla");
        assert_eq!((medallas.len(), medallas[0].dato("heroe"), medallas[0].dato("grado")), (1, Some(BOT as i64), Some(1)));
        assert_eq!(medallas[0].valores, vec![("medalla", Dato::Texto("muralla".into()))]);
        assert_eq!((&medallas[0].heroes, &medallas[0].facciones), (&vec![BOT], &Vec::<u32>::new()), "lo oye el mercenario");

        n.apuntar_medalla(0, BOT, Medalla::Muralla, 1);
        assert_eq!(hechos(&n, "mercenarios.medalla").len(), 1);
        n.apuntar_medalla(0, BOT, Medalla::Muralla, plata);
        let ficha = &n.estado.contratos.fichas[&BOT];
        assert_eq!((ficha.grados[&Medalla::Muralla], ficha.renombre), (2, d.renombre.grado_medalla[0] + d.renombre.grado_medalla[1]));
        assert_eq!(hechos(&n, "mercenarios.medalla").len(), 2);
    }

    #[test]
    fn el_renombre_de_una_medalla_puede_subir_de_rango() {
        let mut n = nucleo_con_bot();
        let d = n.estado.reglas.economia.contratos.clone();
        n.apuntar_renombre(0, BOT, d.rangos[1].renombre - 1);
        assert_eq!(n.estado.contratos.fichas[&BOT].rango, 1);

        n.apuntar_medalla(0, BOT, Medalla::PalabraCumplida, 1);
        let ficha = &n.estado.contratos.fichas[&BOT];
        assert_eq!((ficha.rango, ficha.premios), (2, 2), "el renombre del bronce lo lleva al rango 2: un premio por el rango y otro por el grado");
        assert_eq!(hechos(&n, "mercenarios.rango_subido").len(), 1);
    }

    #[test]
    fn cambiar_la_ficha_marca_al_heroe_y_el_tablon_donde_esta_ofrecido() {
        let mut n = nucleo_con_bot();
        n.apuntar_renombre(0, BOT, 1);
        assert!(n.tr.tocados.contiene(Clase::Heroe, BOT) && n.tr.tocados.de(Clase::Campamento).is_empty());

        n.estado.contratos.ofertas.insert(BOT, ::mercenarios::Oferta { campamento: 3, desde: 0 });
        n.apuntar_medalla(0, BOT, Medalla::Leal, 1);
        assert!(n.tr.tocados.contiene(Clase::Campamento, 3));
    }

    #[test]
    fn la_pieza_propia_que_gana_un_ofrecido_marca_su_tablon() {
        let mut n = nucleo_con_bot();
        n.estado.contratos.ofertas.insert(BOT, ::mercenarios::Oferta { campamento: 3, desde: 0 });
        n.poner_si_es_mejor(0, BOT, objetos::datos::Hueco::Casco, objetos::Pieza::del_catalogo("casco_ligera_cobre"));
        assert!(n.estado.militar.heroes[&BOT].heroe.equipo.casco.is_some(), "se la pone");
        assert!(n.tr.tocados.contiene(Clase::Campamento, 3));
    }
}
