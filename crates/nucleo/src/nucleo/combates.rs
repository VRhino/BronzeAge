use crate::estado_comercio::CausaPerdida;
use comercio::reputacion::Suceso;
use asentamiento::orden::Agravio;
use super::bandidos::datos_del_botin;
use super::contratos::puerta::{duenos_en_pie, Desenlace};
use super::persecuciones::Fin;
use super::*;
use super::progresion::Rival;
use crate::comando::{Detalle, ObjetivoAtaque};
use crate::estado::{SucesoCombate, PRIO_UMBRAL};
use crate::estado_combate::entidad_guarnicion;
use crate::estado_militar::Relacion;
use ::mercenarios::Objetivo;
use asentamiento::recintos;
use combate::asedio::{self, Asedio};
use combate::botin::{cargar_botin, tras_derrota, CarroDeColumna};
use combate::caravana::{self as asalto, Defensa, Zona};
use combate::conquista::esta_protegida;
use combate::pueblo as reglas_pueblo;
use combate::resolucion::{resolver_combate, Baja, Bando, Informe, Lado, SIN_DUENO};
use combate::seleccion::{seleccionar, Candidato};
use militar::escuadra::{Contenedor, Escuadra};
use militar::presencia::Ubicacion;
use militar::{sumar, total, Carga as Mercancia};

pub(super) struct Tropa {
    pub escuadras: Vec<Escuadra>,
    pub heroes: Vec<u64>,
}

pub(super) struct DefensoresDeDentro {
    pub tropa: Tropa,
    pub lucharon: Vec<(u64, Vec<u64>)>,
}

impl DefensoresDeDentro {
    pub(super) fn nadie() -> Self {
        Self { tropa: Tropa { escuadras: vec![], heroes: vec![] }, lucharon: vec![] }
    }
}

type Columnas = Vec<(u64, Mil)>;

pub(super) fn loadout_en_el_campamento(h: &HeroeNucleo) -> Vec<&Escuadra> {
    let activas = h.heroe.escuadras_del_loadout_activo();
    h.heroe.escuadras.iter().filter(|s| activas.contains(&s.id) && s.contenedor == Contenedor::Campamento && !s.en_guarnicion && s.con_soldados()).collect()
}

pub(super) fn de_su_columna(h: &HeroeNucleo) -> Vec<&Escuadra> {
    h.heroe.escuadras.iter().filter(|s| matches!(s.contenedor, Contenedor::Ejercito(_)) && s.con_soldados()).collect()
}

pub(super) fn caidos(bajas: &[Baja]) -> i64 {
    bajas.iter().map(|b| b.antes - b.despues).sum()
}

impl Nucleo {
    pub fn en_proteccion_de_campamento(&self, p: Punto) -> bool {
        let radio = self.estado.reglas.economia.militar.mercenarios.radio_proteccion;
        self.geografia.as_ref().is_some_and(|g| g.mapa.campamentos.iter().any(|c| c.dist(p) <= radio))
    }

    pub fn plaza_protegida(&self, plaza: u64) -> bool {
        self.estado.asentamientos.get(&plaza).is_some_and(|a| esta_protegida(a.protegida_hasta, self.estado.ahora))
    }

    pub fn zona_de_caravana(&self, caravana: u64, t: Instante) -> Option<Zona> {
        let c = self.estado.comercio.caravana(caravana)?;
        let dueno = self.estado.asentamientos.get(&(c.origen as u64)).map(|a| a.faccion);
        Some(self.zona_en(self.posicion_de_caravana(caravana, t).unwrap_or(c.posicion), dueno))
    }

    pub(super) fn zona_en(&self, p: Punto, dueno: Option<u32>) -> Zona {
        let mut zona = Zona::Ninguna;
        if let Some(faccion) = self.tierra.faccion_de(p) {
            let amiga = dueno.is_some_and(|d| d == faccion || matches!(self.estado.relacion(d, faccion), Some(Relacion::Alianza | Relacion::Vasallaje)));
            if amiga {
                return Zona::DelDuenoOAliado;
            }
            zona = Zona::Ajena;
        }
        zona
    }

    pub(super) fn tropa_de_columna(&self, id: u64, t: Instante, tope: usize) -> Tropa {
        self.tropa_de_columnas(&[id], t, tope)
    }

    pub(super) fn tropa_de_columnas(&self, columnas: &[u64], t: Instante, tope: usize) -> Tropa {
        let cr = &self.estado.reglas.economia.combate;
        let candidatos: Vec<Candidato> = columnas
            .iter()
            .flat_map(|&id| self.estado.ejercitos[&id].columna.participantes.iter().map(move |p| (id, p.heroe)))
            .filter_map(|(id, h)| self.heroe(h).map(|h| (id, h)))
            .filter(|(_, h)| !h.heroe.esta_herido(t))
            .map(|(id, h)| {
                let suyas: Vec<&Escuadra> = h.heroe.escuadras.iter().filter(|s| s.contenedor == Contenedor::Ejercito(id)).collect();
                Candidato::de(cr, &h.heroe, &suyas, self.puesto_en_sequito(h.heroe.id))
            })
            .collect();
        let entran = seleccionar(&candidatos, tope).entran;
        let escuadras = columnas.iter().flat_map(|id| &self.estado.ejercitos[id].columna.escuadras).filter_map(|&s| self.escuadra(s).map(|(_, esc)| esc)).filter(|s| entran.contains(&s.heroe)).cloned().collect();
        Tropa { escuadras, heroes: entran }
    }

    pub(super) fn columnas_de(&self, escuadras: &[Escuadra]) -> Columnas {
        let mut v: Columnas = escuadras.iter().filter_map(|s| if let Contenedor::Ejercito(c) = s.contenedor { Some(c) } else { None }).collect::<std::collections::BTreeSet<_>>().into_iter().map(|c| (c, 0)).collect();
        for (c, vel) in v.iter_mut() {
            *vel = self.velocidad_de_ejercito(*c).unwrap_or(0);
        }
        v
    }

    pub(super) fn volcar_escuadras(&mut self, escuadras: &[Escuadra]) {
        for s in escuadras.iter().filter(|s| s.heroe != SIN_DUENO) {
            if let Some(slot) = self.estado.militar.heroes.get_mut(&s.heroe).and_then(|h| h.heroe.escuadra_mut(s.id)) {
                *slot = s.clone();
                self.tr.tocar(Clase::Heroe, s.heroe);
            }
        }
    }

    pub(super) fn recomponer_tras_bajas(&mut self, columnas: &Columnas, t: Instante) {
        for &(c, antes) in columnas {
            if self.estado.ejercitos.contains_key(&c) {
                self.recomponer_columna(c, t, antes);
            }
        }
    }

    pub(super) fn herir_heroes(&mut self, heroes: &[u64], t: Instante) -> usize {
        let mr = self.estado.reglas.economia.militar.clone();
        let mut heridos = 0;
        let mut columnas = std::collections::BTreeSet::new();
        for &h in heroes {
            let Some(hn) = self.estado.militar.heroes.get_mut(&h) else { continue };
            self.tr.tocar(Clase::Heroe, h);
            heridos += hn.heroe.herir(&mr, t) as usize;
            columnas.extend(hn.columna);
        }
        for c in columnas {
            let Some(e) = self.estado.ejercitos.get(&c) else { continue };
            if !self.tiene_heroe_sano(e, t) {
                self.fijar_persecucion(c, None);
                self.soltar_perseguidores(c, Fin::ACubierto);
            }
        }
        heridos
    }

    pub(super) fn cargar_botin_en(&mut self, columna: u64, botin: &Mercancia) -> Mercancia {
        let capacidad = self.capacidad_de_carga(columna).unwrap_or(0);
        let Some(e) = self.estado.ejercitos.get_mut(&columna) else { return Mercancia::new() };
        let cogido = cargar_botin(&mut e.columna.carga, botin, capacidad);
        self.tr.tocar(Clase::Ejercito, columna);
        cogido
    }

    pub(super) fn perder_la_mitad_del_carro(&mut self, columna: u64) -> Mercancia {
        let cr = self.estado.reglas.economia.combate.clone();
        let Some(e) = self.estado.ejercitos.get_mut(&columna) else { return Mercancia::new() };
        let robado = tras_derrota(&cr, &mut e.columna.carga);
        let personal = e.columna.tipo == militar::columna::TipoColumna::Personal;
        self.tr.tocar(Clase::Ejercito, columna);
        if personal {
            self.fijar_persecucion(columna, None);
        }
        robado
    }

    pub(super) fn pierden_la_mitad_del_carro(&mut self, defensores: &[u64]) -> Mercancia {
        let cr = self.estado.reglas.economia.combate.clone();
        let (mut robado, mut columnas) = (Mercancia::new(), std::collections::BTreeSet::new());
        for &h in defensores {
            let Some(hn) = self.estado.militar.heroes.get_mut(&h) else { continue };
            self.tr.tocar(Clase::Heroe, h);
            for (r, n) in tras_derrota(&cr, &mut hn.carro) {
                sumar(&mut robado, r, n);
            }
            columnas.extend(hn.columna);
        }
        for c in columnas {
            let Some(e) = self.estado.ejercitos.get_mut(&c) else { continue };
            for (r, n) in tras_derrota(&cr, &mut e.columna.carga) {
                sumar(&mut robado, r, n);
            }
            self.tr.tocar(Clase::Ejercito, c);
        }
        robado
    }

    pub(super) fn entregar_lo_robado(&mut self, columna: u64, robado: &Mercancia) {
        if !robado.is_empty() {
            self.cargar_botin_en(columna, robado);
        }
    }

    pub(super) fn hecho_de_combate(&mut self, codigo: &'static str, t: Instante, columnas: Vec<u64>, plazas: Vec<u64>, punto: Punto, datos: Vec<(&'static str, i64)>) {
        let heroes = std::mem::take(&mut self.tr.duenos_de_cedidas);
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, ejercitos: columnas, asentamientos: plazas, punto: Some(punto), datos, heroes, ..Default::default() });
    }

    pub(super) fn suceso_de_combate(&mut self, entidad: u64, suceso: SucesoCombate, t: Instante) {
        let id = crate::estado_comercio::id_de_entidad(entidad);
        match suceso {
            SucesoCombate::BandidosDeLaPlaza => self.bandidos_de_la_plaza(entidad, t),
            SucesoCombate::BandidosDelAnillo => self.bandidos_del_anillo(id as u32, t),
            SucesoCombate::FinProteccion => self.fin_de_proteccion(id, t),
            SucesoCombate::FinOcupacion => self.fin_de_ocupacion(id, t),
            SucesoCombate::ReponeGuarnicion => self.repone_guarnicion(entidad, t),
            SucesoCombate::FinInvulnerabilidad => self.fin_de_invulnerabilidad(entidad, t),
            SucesoCombate::ReponeAvanzada => self.repone_avanzada(entidad, t),
            SucesoCombate::FinObraAvanzada => self.fin_de_obra_de_avanzada(entidad, t),
            SucesoCombate::DescontentoAparece => self.descontento_aparece(id, t),
            SucesoCombate::DescontentoDispersa => self.descontento_dispersa(id, t),
            SucesoCombate::ResistenciaToca => self.resistencia_toca(id, t),
            SucesoCombate::OcupacionToca => self.ocupacion_toca(id, t),
            SucesoCombate::FinDeSaqueo => self.fin_de_saqueo(id, t),
            SucesoCombate::LiberacionToca => self.liberacion_toca(id, t),
        }
    }

    pub(super) fn atacar(&mut self, t: Instante, p: &Peticion, heroe: u64, objetivo: ObjetivoAtaque, declara_guerra: bool) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        if matches!(objetivo, ObjetivoAtaque::Asentamiento(_)) {
            return Err(rechazo(rechazos::CERCO_HACE_FALTA, "una ciudad solo se toma con un cerco"));
        }
        let (id, e) = self.columna_a_bordo(heroe)?;
        if e.en_batalla {
            return Err(rechazo(rechazos::COLUMNA_EN_BATALLA, "la columna está apartada por una batalla"));
        }
        if e.columna.es_formacion() {
            return Err(rechazo(rechazos::COLUMNA_EN_FORMACION, "una formación no se mueve ni combate: espera a ser un ejército"));
        }
        if self.heroe(heroe).is_some_and(|h| h.heroe.esta_herido(t)) {
            return Err(rechazo(rechazos::HEROE_HERIDO, "estás herido: no puedes entrar en batalla"));
        }
        match objetivo {
            ObjetivoAtaque::Ejercito(x) => self.atacar_columna(t, heroe, id, x, declara_guerra)?,
            ObjetivoAtaque::Caravana(x) => self.atacar_caravana(t, heroe, id, x, declara_guerra)?,
            ObjetivoAtaque::Campamento(x) => self.atacar_campamento(t, heroe, id, x)?,
            ObjetivoAtaque::Asentamiento(_) => unreachable!("rechazado arriba"),
            ObjetivoAtaque::Pueblo(x) => self.atacar_pueblo(t, heroe, id, x, declara_guerra)?,
            ObjetivoAtaque::Avanzada(x) => self.atacar_avanzada(t, heroe, id, x, declara_guerra)?,
            ObjetivoAtaque::Cerco(x) => return self.atacar_cerco(t, p, x),
        }
        Ok(vec![])
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn comprobar_agresion(&self, e: &Ejercito, t: Instante, donde: Punto, huella: Mil, contra: Option<u32>, declara_guerra: bool) -> Result<Option<(u32, u32)>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let aqui = e.posicion_en(t);
        let radio = self.estado.reglas.economia.militar.logistica.radio_encuentro;
        if Self::desde_el_borde(donde, huella, aqui) > radio {
            return Err(rechazo(rechazos::COMBATE_LEJOS, format!("hay que estar a {radio} o menos para atacar")));
        }
        if self.en_proteccion_de_campamento(aqui) || self.en_proteccion_de_campamento(donde) {
            return Err(rechazo(rechazos::COMBATE_PROTECCION_DE_CAMPAMENTO, "junto a un campamento de mercenarios nadie inicia un combate".into()));
        }
        let (Some(yo), Some(otra)) = (e.columna.faccion, contra) else { return Ok(None) };
        if yo == otra {
            return Err(rechazo(rechazos::COMBATE_PROPIA, "no se ataca a los tuyos".into()));
        }
        match self.estado.relacion(yo, otra) {
            Some(Relacion::Guerra) => Ok(None),
            Some(Relacion::Vasallaje) => Err(rechazo(rechazos::COMBATE_VASALLAJE, "no se ataca a la propia señora ni a la propia vasalla: la vasalla se rebela y la señora la libera".into())),
            _ if !self.es_miembro(e.columna.lider) => Err(rechazo(rechazos::COMBATE_RECLUTA, "un Recluta no puede dar la orden que empieza una guerra".into())),
            _ if declara_guerra => Ok(Some((yo, otra))),
            rel => {
                let traicion = if rel == Some(Relacion::Alianza) { " Es una aliada: atacarla es una traición que rompe la alianza y cuesta reputación." } else { "" };
                Err(Respuesta::rechazo_con(
                    rechazos::GUERRA_CONFIRMAR,
                    format!("la Facción {yo} no está en guerra con la {otra}: atacar con `declara_guerra` la declara, con el arrastre por vasallaje.{traicion}"),
                    v,
                    Some(Detalle::Guerra { objetivo: otra, arrastre: self.arrastre_de(yo, otra) }),
                ))
            }
        }
    }

    fn atacar_columna(&mut self, t: Instante, heroe: u64, id: u64, x: u64, declara_guerra: bool) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let e = &self.estado.ejercitos[&id];
        let o = self.estado.ejercitos.get(&x).ok_or_else(|| Respuesta::rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(x), v))?;
        if x == id {
            return Err(rechazo(rechazos::COMBATE_PROPIA, "esa columna es la tuya"));
        }
        if !self.columna_en_el_mapa(o) {
            return Err(rechazo(rechazos::COMBATE_A_CUBIERTO, "esa columna no está en el mapa"));
        }
        if e.columna.tipo != o.columna.tipo {
            return Err(rechazo(rechazos::COMBATE_CLASE_DISTINTA, "un ejército y una columna personal no combaten entre sí"));
        }
        if !self.tiene_heroe_sano(o, t) {
            let m = if self.sabe_como_va(id, x) { "esa columna solo lleva héroes heridos: no se la puede tocar" } else { "esa columna no se puede tocar ahora" };
            return Err(rechazo(rechazos::COMBATE_SIN_HEROE_SANO, m));
        }
        self.exigir_sin_companeros(&Self::participantes_de(e), &Self::participantes_de(o))?;
        let sin_caravanas = o.caravanas_adjuntas.is_empty() && self.estado.fundacion.de_columna(x).is_none();
        let sin_guerra = e.columna.faccion.zip(o.columna.faccion).filter(|&(a, b)| sin_caravanas && a != b && self.relacion(a, b).is_none());
        let guerra = self.comprobar_agresion(e, t, o.posicion_en(t), 0, o.columna.faccion.filter(|_| sin_guerra.is_none()), declara_guerra)?;
        if let Some((a, _)) = sin_guerra {
            self.aplicar_reputacion(t, a, Suceso::AtaqueSinGuerra);
        }
        if self.estado.reglas.batallas_en_unity {
            let ap = self.apertura_de_columna(t, heroe, id, x);
            self.abrir_batalla_de_ataque(t, ap, guerra);
            return Ok(());
        }

        let cr = self.estado.reglas.economia.combate.clone();
        let (mut atac, mut def) = (self.tropa_de_columna(id, t, cr.batalla.capacidad_resto), self.tropa_de_columna(x, t, cr.batalla.capacidad_resto));
        let (columnas, punto) = ([self.columnas_de(&atac.escuadras), self.columnas_de(&def.escuadras)].concat(), self.estado.ejercitos[&id].posicion_en(t));
        let hoplitas = super::logros::con_hoplitas(atac.escuadras.iter().chain(&def.escuadras).map(|s| s.tropa));
        let (participantes_a, participantes_d) = (Self::participantes_de(&self.estado.ejercitos[&id]), Self::participantes_de(&self.estado.ejercitos[&x]));
        let combatieron = [participantes_a.clone(), participantes_d.clone()].concat();
        let atacados = self.atacados_en_campo(&[x]);
        let presas = self.presas_de_cerco(t, &atacados);
        let al_empezar = |x: &[Escuadra]| x.iter().map(|s| s.cantidad).collect::<Vec<i64>>();
        let (antes_a, antes_d) = (al_empezar(&atac.escuadras), al_empezar(&def.escuadras));
        if let Some((a, b)) = guerra {
            self.declarar_guerra(t, a, b);
        }
        let informe = resolver_combate(&cr, Bando { escuadras: &mut atac.escuadras, heroes: &atac.heroes }, Bando { escuadras: &mut def.escuadras, heroes: &def.heroes }, asedio::SIN_RECINTO, &mut self.estado.rng)
            .expect("los dos bandos llevan al menos un héroe sano");
        self.experiencia_de_informe(t, &informe, &mut atac.escuadras, &mut def.escuadras);
        self.experiencia_de_combate(t, &informe);
        self.monedas_de_informe(t, &informe);
        self.prestigio_de_informe(t, &informe);
        let defendida = self.estado.ejercitos[&x].columna.faccion;
        self.defensa_de_vasallo(t, defendida, &def.heroes, informe.ganador == Lado::Defensor);
        self.volcar_escuadras(&atac.escuadras);
        self.volcar_escuadras(&def.escuadras);

        let (ganador, perdedor, vencidos) = match informe.ganador {
            Lado::Atacante => (id, x, participantes_d.clone()),
            Lado::Defensor => (x, id, participantes_a.clone()),
        };
        if self.estado.ejercitos[&id].persiguiendo == Some(x) {
            self.fijar_persecucion(id, None);
        }
        let robado = self.perder_la_mitad_del_carro(perdedor);
        let mut botin = robado.clone();
        informe.chatarra.iter().for_each(|(&r, &n)| sumar(&mut botin, r, n));
        self.adjuntas_de_la_derrotada(t, perdedor).iter().for_each(|(&r, &n)| sumar(&mut botin, r, n));
        self.destruir_fundacion_de_la_derrotada(t, perdedor);
        let cogido = self.cargar_botin_en(ganador, &botin);
        let heridos = self.herir_heroes(&vencidos, t);
        self.recomponer_tras_bajas(&columnas, t);
        self.hecho_de_combate(
            "combate.resuelto",
            t,
            vec![id, x],
            vec![],
            punto,
            vec![
                ("ganaElAtacante", (informe.ganador == Lado::Atacante) as i64),
                ("poderAtacante", informe.atacante.poder),
                ("poderDefensor", informe.defensor.poder),
                ("bajasAtacante", caidos(&informe.atacante.bajas)),
                ("bajasDefensor", caidos(&informe.defensor.bajas)),
                ("heridos", heridos as i64),
                ("robado", total(&robado)),
                ("chatarra", total(&informe.chatarra)),
                ("botin", total(&cogido)),
            ],
        );
        let banderas = (self.estado.ejercitos[&id].bandera() as i64, self.estado.ejercitos[&x].bandera() as i64);
        let datos = vec![("ejercitoA", id as i64), ("ejercitoB", x as i64), ("faccionA", banderas.0), ("faccionB", banderas.1), ("ganador", ganador as i64)];
        self.hecho_de_combate("combate.encuentro", t, vec![id, x], vec![], punto, datos);
        self.hecho_epico(tecnologia::epicas::Hecho::batalla((id, banderas.0 as u32), (x, banderas.1 as u32), ganador == id, t));
        let tras = |antes: &[i64], x: &[Escuadra]| antes.iter().zip(x).map(|(&n, s)| (s.tropa, n, s.cantidad)).collect::<Vec<_>>();
        let resumen = tecnologia::contador::ResumenBatalla {
            atacante: self.bando_de_batalla(&atac.heroes, tras(&antes_a, &atac.escuadras)),
            defensor: self.bando_de_batalla(&def.heroes, tras(&antes_d, &def.escuadras)),
            con_rey: self.con_rey(atac.heroes.iter().chain(&def.heroes).copied()),
            gana_el_atacante: Some(informe.ganador == Lado::Atacante),
            campo_abierto: true,
        };
        let mut logros = tecnologia::contador::combate_resuelto(hoplitas).con(tecnologia::Contador::BatallasCampoAbierto, 1);
        logros.sumar(&tecnologia::contador::de_batalla(&resumen));
        logros.sumar(&tecnologia::contador::persecucion(&resumen.atacante));
        self.contar(t, logros);
        self.avance_de_heroes(t, &combatieron, "batallas", 1);
        let ganadores = if informe.ganador == Lado::Atacante { &participantes_a } else { &participantes_d };
        self.participacion_de_batalla(&[], &[], ganadores);
        if informe.ganador == Lado::Atacante {
            self.cortar_convoyes(t, &presas, &participantes_a);
        }
        self.tras_batalla(t, &Desenlace { atacados: &atacados, atacantes: &participantes_a, defensores: &participantes_d, tropa_defensora: &[], gana_atacante: informe.ganador == Lado::Atacante, empate: false, jugada: false, nivel_bandidos: None });
        Ok(())
    }

    pub(super) fn adjuntas_de_la_derrotada(&mut self, t: Instante, columna: u64) -> Mercancia {
        let adjuntas = self.estado.ejercitos[&columna].caravanas_adjuntas.clone();
        let mut perdida = Mercancia::new();
        if adjuntas.is_empty() {
            return perdida;
        }
        let mut carros = 0;
        for &k in &adjuntas {
            let p = self.caer_caravana(t, k, asalto::Modalidad::Disputa, None, true);
            carros += p.carros_perdidos as i64;
            p.carga_perdida.iter().for_each(|(&r, &n)| sumar(&mut perdida, r, n));
        }
        let datos = vec![("caravanas", adjuntas.len() as i64), ("carros", carros), ("carga", total(&perdida))];
        self.evento_de_columna("ejercito.caravanas_perdidas", t, columna, vec![], datos);
        perdida
    }

    fn destruir_fundacion_de_la_derrotada(&mut self, t: Instante, columna: u64) {
        let Some(x) = self.estado.fundacion.de_columna(columna) else { return };
        let antes = self.velocidad_antes(columna);
        self.caer_fundacion(t, x, asalto::Modalidad::Disputa);
        self.recomponer_por_fundacion(columna, t, antes);
    }

    fn atacar_caravana(&mut self, t: Instante, heroe: u64, id: u64, x: u64, declara_guerra: bool) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        if !Self::es_ejercito(&self.estado.ejercitos[&id]) {
            return Err(rechazo(rechazos::COMBATE_SOLO_UN_EJERCITO, "solo un ejército ataca una caravana: una columna personal no"));
        }
        if self.estado.fundacion.caravanas.contains_key(&x) {
            return self.atacar_fundacion(t, heroe, id, x, declara_guerra);
        }
        let e = &self.estado.ejercitos[&id];
        let k = self.estado.comercio.caravana(x).ok_or_else(|| Respuesta::rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(x), v))?;
        match k.estado {
            EstadoCaravana::Adjunta => return Err(rechazo(rechazos::COMBATE_CARAVANA_ADJUNTA, "esa caravana va adjunta a un ejército: se ataca al ejército")),
            EstadoCaravana::EnTransito | EstadoCaravana::Retornando => {}
            _ => return Err(rechazo(rechazos::COMBATE_A_CUBIERTO, "esa caravana no está en el mapa")),
        }
        let (origen, dueno) = (k.origen as u64, self.estado.asentamientos.get(&(k.origen as u64)).map(|a| a.faccion));
        let donde = self.posicion_de_caravana(x, t).unwrap_or(k.posicion);
        self.exigir_sin_companeros(&Self::participantes_de(e), &self.defensores_de_la_caravana(x, &self.escolta_en_combate(x)))?;
        let guerra = self.comprobar_agresion(e, t, donde, 0, dueno, declara_guerra)?;

        let modalidad = asalto::modalidad_de(self.zona_en(donde, dueno));
        if self.estado.reglas.batallas_en_unity {
            let ap = self.apertura_de_caravana(t, heroe, id, x, donde, modalidad);
            self.abrir_batalla_de_ataque(t, ap, guerra);
            return Ok(());
        }
        let cr = self.estado.reglas.economia.combate.clone();
        let mut atac = self.tropa_de_columna(id, t, cr.batalla.capacidad_resto);
        let columnas = self.columnas_de(&atac.escuadras);
        let participantes = Self::participantes_de(&self.estado.ejercitos[&id]);
        let punto = self.estado.ejercitos[&id].posicion_en(t);
        let mut escolta = self.escolta_en_combate(x);
        let con_escolta = escolta.iter().any(|s| s.con_soldados());
        if let Some((a, b)) = guerra {
            self.declarar_guerra(t, a, b);
        }
        let presas = self.presas_de_cerco(t, &[Objetivo::Caravana(x)]);
        let defensores = self.defensores_de_la_caravana(x, &escolta);
        let defensa = if con_escolta { Defensa::Escolta(&mut escolta) } else { Defensa::Base };
        let persecucion = tecnologia::contador::persecucion(&self.bando_de_batalla(&atac.heroes, atac.escuadras.iter().map(|s| (s.tropa, s.cantidad, s.cantidad))));
        let r = asalto::resolver_asalto(&cr, Bando { escuadras: &mut atac.escuadras, heroes: &atac.heroes }, defensa, modalidad, &mut self.estado.rng).expect("la columna lleva al menos un héroe sano");
        self.experiencia_de_bando(t, &mut atac.escuadras, &r.bajas_atacante, &atac.heroes, Rival::Jugadores, r.gana_atacante);
        self.experiencia_de_bando(t, &mut escolta, &r.bajas_escolta, &[], Rival::Jugadores, !r.gana_atacante);
        self.experiencia_de_asalto(t, &atac.heroes, r.poder_atacante, r.defensa);
        self.defensa_de_vasallo(t, dueno, &[], !r.gana_atacante);
        self.volcar_escuadras(&atac.escuadras);
        self.volcar_escuadras(&escolta);
        let columnas_escolta = self.columnas_de(&escolta);
        self.recomponer_tras_bajas(&columnas_escolta, t);

        let perdida = r.gana_atacante.then(|| self.caer_caravana(t, x, modalidad, None, true));
        let (carros, cogido, destruida) = match &perdida {
            Some(p) => (p.carros_perdidos as i64, self.cargar_botin_en(id, &p.carga_perdida), p.destruida),
            None => (0, Mercancia::new(), false),
        };
        let heridos = if r.gana_atacante { 0 } else { self.herir_heroes(&participantes, t) };
        self.recomponer_tras_bajas(&columnas, t);
        self.hecho_de_combate(
            if r.gana_atacante { "combate.caravana_interceptada" } else { "combate.caravana_resiste" },
            t,
            vec![id],
            vec![origen].into_iter().filter(|o| self.estado.asentamientos.contains_key(o)).collect(),
            punto,
            vec![
                ("caravana", x as i64),
                ("aguante", (modalidad == asalto::Modalidad::Aguante) as i64),
                ("poderAtacante", r.poder_atacante),
                ("defensa", r.defensa),
                ("bajasAtacante", caidos(&r.bajas_atacante)),
                ("bajasEscolta", caidos(&r.bajas_escolta)),
                ("carros", carros),
                ("botin", total(&cogido)),
                ("destruida", destruida as i64),
                ("heridos", heridos as i64),
            ],
        );
        if r.gana_atacante {
            self.contar(t, tecnologia::contador::Delta::uno(tecnologia::Contador::CaravanasDestruidasOCapturadas));
        }
        self.contar(t, persecucion);
        self.participacion_de_batalla(&[], &[], if r.gana_atacante { &participantes } else { &[] });
        self.participacion_sin_heroe(t, origen, &defensores, &[]);
        if r.gana_atacante {
            self.cortar_convoyes(t, &presas, &participantes);
        }
        self.tras_batalla(t, &Desenlace { atacados: &[Objetivo::Caravana(x)], atacantes: &participantes, defensores: &defensores, tropa_defensora: &[], gana_atacante: r.gana_atacante, empate: false, jugada: false, nivel_bandidos: None });
        Ok(())
    }

    pub(super) fn caer_caravana(&mut self, t: Instante, x: u64, modalidad: asalto::Modalidad, carros: Option<&[usize]>, soltar_escolta: bool) -> asalto::Perdida {
        let cr = self.estado.reglas.economia.combate.clone();
        let flota = self.estado.reglas.economia.comercio.flota.clone();
        let i = self.estado.comercio.posicion_caravana(x).expect("existe");
        let antes = self.velocidad_de_viaje(&self.estado.comercio.flota[i]);
        let c = &mut self.estado.comercio.flota[i];
        let origen = c.origen as u64;
        let mut p = asalto::aplicar_al_dueno(&cr, &flota, c, modalidad, carros).expect("los carros que se pierden existen");
        c.apuntar_robo(t, &p.carga_perdida);
        if soltar_escolta || p.destruida {
            let cedidas = c.liberar_escolta();
            self.devolver_escolta(&cedidas);
        }
        let de_la_columna = if p.destruida {
            self.perder_caravana_con(t, x, Some(CausaPerdida::Batalla), Some((p.carros_perdidos as u32, p.carga_perdida.clone())))
        } else {
            self.reajustar_plan_en_pausa(x, antes);
            self.tr.tocar(Clase::Caravana, x);
            self.tr.tocar(Clase::Asentamiento, origen);
            let columna = self.estado.ejercitos.iter().find(|(_, e)| e.caravanas_adjuntas.contains(&x)).map(|(&id, _)| id);
            columna.map(|c| self.sacar_lo_que_no_cabe(c)).unwrap_or_default()
        };
        for (r, n) in de_la_columna {
            sumar(&mut p.carga_perdida, r, n);
        }
        p
    }

    fn atacar_campamento(&mut self, t: Instante, heroe: u64, id: u64, x: u64) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let b = self.estado.combate.bandidos.get(&x).ok_or_else(|| Respuesta::rechazo(rechazos::CAMPAMENTO_DE_BANDIDOS_DESCONOCIDO, format!("bandidos-{x}"), v))?;
        let (nivel, donde, origen) = (b.nivel, b.posicion, b.origen);
        self.comprobar_agresion(&self.estado.ejercitos[&id], t, donde, self.estado.reglas.economia.datos.tamanos.campamento_bandidos, None, false)?;
        if self.estado.reglas.batallas_en_unity {
            let ap = self.apertura_de_campamento(t, heroe, id, x);
            let tope = self.estado.reglas.economia.combate.batalla.capacidad_resto;
            if ap.atacante.participantes.len() > tope {
                return Err(Respuesta::rechazo(rechazos::BATALLA_LADO_LLENO, format!("contra un campamento de bandidos atacan {tope} héroes como mucho"), v));
            }
            self.abrir_batalla_de_ataque(t, ap, None);
            return Ok(());
        }

        let cr = self.estado.reglas.economia.combate.clone();
        let mut atac = self.tropa_de_columna(id, t, cr.batalla.capacidad_resto);
        let columnas = self.columnas_de(&atac.escuadras);
        let participantes = Self::participantes_de(&self.estado.ejercitos[&id]);
        let punto = self.estado.ejercitos[&id].posicion_en(t);
        let r = combate::bandidos::resolver_campamento(&cr, Bando { escuadras: &mut atac.escuadras, heroes: &atac.heroes }, nivel, &mut self.estado.rng).expect("la columna lleva al menos un héroe sano");
        self.experiencia_de_bando(t, &mut atac.escuadras, &r.bajas, &atac.heroes, Rival::Bandidos(nivel), r.destruido);
        self.volcar_escuadras(&atac.escuadras);

        let (mut botin, mut monedas, mut heridos, mut perdido) = (Mercancia::new(), 0, 0, Mercancia::new());
        if r.destruido {
            let (recursos, ganadas) = self.botin_de_los_heroes(atac.heroes.iter().copied(), origen, nivel, t);
            botin = self.cargar_botin_en(id, &recursos);
            monedas = ganadas;
            self.destruir_bandidos(x, t);
            let faccion = self.estado.ejercitos[&id].columna.faccion;
            self.experiencia_de_bandidos(t, faccion);
        } else {
            heridos = self.herir_heroes(&participantes, t);
            perdido = self.perder_la_mitad_del_carro(id);
        }
        self.recomponer_tras_bajas(&columnas, t);
        self.hecho_de_combate(
            if r.destruido { "combate.campamento_destruido" } else { "combate.ataque_campamento_fallido" },
            t,
            vec![id],
            vec![],
            punto,
            vec![("campamento", x as i64), ("nivel", nivel as i64), ("poderAtacante", r.poder_atacante), ("poderCampamento", r.poder_campamento), ("bajasAtacante", caidos(&r.bajas)), ("heridos", heridos as i64), ("carroPerdido", total(&perdido))].into_iter().chain(datos_del_botin(&botin, monedas)).collect(),
        );
        if r.destruido {
            self.contar(t, tecnologia::contador::Delta::uno(tecnologia::Contador::BandidosCampamentosDestruidos));
        }
        self.avance_de_heroes(t, &participantes, "batallas", 1);
        if r.destruido {
            self.participacion_de_batalla(&[], &[], &participantes);
            self.avance_de_bandidos(t, x, &participantes);
            if let Some(f) = self.estado.ejercitos.get(&id).and_then(|e| e.columna.faccion) {
                self.avance(t, Dueno::Faccion(f), "bandidos", 1);
            }
        }
        self.tras_batalla(t, &Desenlace { atacados: &[Objetivo::Bandidos(x)], atacantes: &participantes, defensores: &[], tropa_defensora: &[], gana_atacante: r.destruido, empate: false, jugada: false, nivel_bandidos: Some(nivel) });
        Ok(())
    }

    pub(super) fn defensa_de_plaza(&self, plaza: u64, t: Instante) -> DefensoresDeDentro {
        let cr = &self.estado.reglas.economia.combate;
        let a = &self.estado.asentamientos[&plaza];
        let tope = cr.batalla.capacidad_asedio;
        let en_pie = |s: &&Escuadra| s.con_soldados();
        let (dentro, sana_y_conectada) = (Ubicacion::Asentamiento(plaza as u32), |h: &HeroeNucleo| !h.heroe.esta_herido(t) && !h.heroe.presencia.fuera());

        let residentes: Vec<&HeroeNucleo> = self.estado.militar.residentes_de(plaza).collect();
        let mut escuadras: Vec<Escuadra> = self.escuadras_de_guarnicion(plaza).into_iter().filter(en_pie).cloned().collect();
        let candidatos: Vec<Candidato> = residentes.iter().filter(|h| h.heroe.presencia.ubicacion == dentro && sana_y_conectada(h)).map(|h| Candidato::de(cr, &h.heroe, &loadout_en_el_campamento(h), self.puesto_en_sequito(h.heroe.id))).collect();
        let residentes_que_entran = seleccionar(&candidatos, tope).entran;
        let mut lucharon: Vec<(u64, Vec<u64>)> = vec![];
        for &h in &residentes_que_entran {
            let suyas = loadout_en_el_campamento(self.heroe(h).expect("existe"));
            lucharon.push((h, suyas.iter().map(|s| s.id).collect()));
            escuadras.extend(suyas.into_iter().cloned());
        }

        let cupo = tope.saturating_sub(residentes_que_entran.len());
        let visitantes = self.defensores_de_dentro(dentro, a.faccion, Some(plaza as u32), cupo, t);
        escuadras.extend(visitantes.tropa.escuadras);
        lucharon.extend(visitantes.lucharon);
        DefensoresDeDentro { tropa: Tropa { escuadras, heroes: [residentes_que_entran, visitantes.tropa.heroes].concat() }, lucharon }
    }

    pub(super) fn defensores_de_dentro(&self, dentro: Ubicacion, faccion: u32, residentes_de: Option<u32>, cupo: usize, t: Instante) -> DefensoresDeDentro {
        let cr = &self.estado.reglas.economia.combate;
        let candidatos: Vec<Candidato> = if cupo == 0 {
            vec![]
        } else {
            let propio = |h: &HeroeNucleo| residentes_de.is_some_and(|p| h.heroe.residencia == Some(militar::heroe::Residencia::Asentamiento(p)));
            let sano_y_conectado = |h: &HeroeNucleo| !h.heroe.esta_herido(t) && !h.heroe.presencia.fuera();
            self.heroes().filter(|h| !propio(h) && h.heroe.presencia.ubicacion == dentro && sano_y_conectado(h) && self.estado.defiende_a(faccion, h.faccion)).map(|h| Candidato::de(cr, &h.heroe, &de_su_columna(h), self.puesto_en_sequito(h.heroe.id))).collect()
        };
        let (mut escuadras, mut lucharon) = (vec![], vec![]);
        let heroes = seleccionar(&candidatos, cupo).entran;
        for &h in &heroes {
            let suyas = de_su_columna(self.heroe(h).expect("existe"));
            lucharon.push((h, suyas.iter().map(|s| s.id).collect()));
            escuadras.extend(suyas.into_iter().cloned());
        }
        DefensoresDeDentro { tropa: Tropa { escuadras, heroes }, lucharon }
    }

    pub(super) fn resolver_asalto_con_numeros(&mut self, t: Instante, cerco: u64) -> bool {
        let Some(c) = self.cerco(cerco).cloned() else { return false };
        let (x, yo, desde) = (c.plaza, c.atacante, c.plantado_en);
        let Some(faccion_vieja) = self.estado.asentamientos.get(&x).map(|a| a.faccion) else { return false };
        let cr = self.estado.reglas.economia.combate.clone();
        let en_batalla = self.bloqueos().heroes;
        let mut atacantes: Vec<u64> = self.dentro_de(Ubicacion::Cerco(cerco)).into_iter().filter(|&h| !en_batalla.contains(&h) && !self.salio_despues(h, desde)).filter_map(|h| self.estado.ejercito_de_heroe(h)).collect();
        atacantes.sort_unstable();
        atacantes.dedup();
        let mut atac = self.tropa_de_columnas(&atacantes, t, cr.batalla.capacidad_asedio);
        if !atac.escuadras.iter().any(Escuadra::con_soldados) {
            self.fin_de_asalto(t, cerco, false, false, false, Default::default());
            return false;
        }
        let propios = self.sin_mercenarios(&atac.heroes);
        let (presentado, jugado) = (propios > 0, propios >= cr.cerco.descanso_heroes);
        let mut defensa = self.defensa_de_plaza(x, t);
        defensa.tropa.escuadras.retain(|s| !self.salio_despues(s.heroe, desde));
        defensa.tropa.heroes.retain(|&h| !self.salio_despues(h, desde));
        defensa.lucharon.retain(|(h, _)| !self.salio_despues(*h, desde));
        let columnas = [self.columnas_de(&atac.escuadras), self.columnas_de(&defensa.tropa.escuadras)].concat();
        let participantes: Vec<u64> = atacantes.iter().flat_map(|c| Self::participantes_de(&self.estado.ejercitos[c])).collect();
        let punto = c.posicion;
        let multiplicador = self.multiplicador_de_plaza(x);
        let muralla_completa = recintos::muralla_completa(&self.estado.asentamientos[&x].economia.recintos);
        let tropa_defensora = duenos_en_pie(&defensa.tropa.escuadras);
        let defensores_en_persona = defensa.tropa.escuadras.iter().any(|s| !s.en_guarnicion);
        let resultado = asedio::resolver_asedio(&cr, false, Bando { escuadras: &mut atac.escuadras, heroes: &atac.heroes }, Bando { escuadras: &mut defensa.tropa.escuadras, heroes: &defensa.tropa.heroes }, multiplicador, &mut self.estado.rng);
        if let Asedio::Combate(i) = &resultado {
            self.experiencia_de_informe(t, i, &mut atac.escuadras, &mut defensa.tropa.escuadras);
        }
        self.volcar_escuadras(&atac.escuadras);
        self.volcar_escuadras(&defensa.tropa.escuadras);
        let conquistada = resultado.conquistada();
        self.defensa_de_vasallo(t, Some(faccion_vieja), &defensa.tropa.heroes, !conquistada);
        let heridos = self.herir_heroes(&asedio::heridos_del_asedio(&resultado, &participantes), t);

        let mut datos = vec![("faccionAtacante", yo as i64), ("faccionDefensora", faccion_vieja as i64), ("multiplicadorMuralla", multiplicador), ("murallaCompleta", muralla_completa as i64)];
        let mut chatarra = Mercancia::new();
        if let Asedio::Combate(i) = &resultado {
            self.experiencia_de_combate(t, i);
            self.monedas_de_informe(t, i);
            self.prestigio_de_informe(t, i);
            chatarra = i.chatarra.clone();
            datos.extend([("poderAtacante", i.atacante.poder), ("poderDefensor", i.defensor.poder), ("bajasAtacante", caidos(&i.atacante.bajas)), ("bajasDefensor", caidos(&i.defensor.bajas))]);
        }
        let llevada = if conquistada {
            self.repartir_en_columnas(&atacantes, &chatarra)
        } else {
            let a = &mut self.estado.asentamientos.get_mut(&x).expect("existe").economia.almacen;
            chatarra.iter().for_each(|(&r, &n)| {
                a.agregar(r, n);
            });
            self.tr.tocar(Clase::Asentamiento, x);
            Mercancia::new()
        };
        self.recomponer_tras_bajas(&columnas, t);
        datos.extend([("heridos", heridos as i64), ("chatarra", total(&chatarra)), ("botin", total(&llevada))]);
        datos.push(("columnas", atacantes.len() as i64));
        self.hecho_de_combate(if conquistada { "combate.asedio_conquista" } else { "combate.asedio_resistido" }, t, atacantes.clone(), if conquistada { vec![] } else { vec![x] }, punto, datos);
        let en_combate = matches!(resultado, Asedio::Combate(_));
        self.contar(t, tecnologia::contador::asedio(conquistada, en_combate, en_combate && defensores_en_persona, muralla_completa));
        if en_combate {
            self.avance_de_heroes(t, &[participantes.clone(), defensa.tropa.heroes.to_vec()].concat(), "batallas", 1);
            let ganadores = if conquistada { participantes.clone() } else { defensa.tropa.heroes.to_vec() };
            self.participacion_de_batalla(&[x], &defensa.tropa.heroes, &ganadores);
            self.participacion_sin_heroe(t, x, &tropa_defensora, &[participantes.clone(), defensa.tropa.heroes.clone()].concat());
        }
        self.tras_batalla(t, &Desenlace { atacados: &[Objetivo::Plaza(x)], atacantes: &participantes, defensores: &defensa.tropa.heroes, tropa_defensora: &tropa_defensora, gana_atacante: conquistada, empate: false, jugada: false, nivel_bandidos: None });
        if !conquistada && en_combate {
            self.avance(t, Dueno::Asentamiento(x), "asedios", 1);
        }
        if !(conquistada && c.cita.is_some_and(|c| c.fases == 2 && c.fase == 0)) {
            self.hecho_epico(if conquistada { tecnologia::epicas::Hecho::conquista(en_combate, x as u32, yo, t) } else { tecnologia::epicas::Hecho::defensa(en_combate, x as u32, faccion_vieja, t) });
        }
        self.fin_de_asalto(t, cerco, conquistada, presentado, jugado, (atacantes, defensa.lucharon));
        conquistada
    }

    fn atacar_pueblo(&mut self, t: Instante, heroe: u64, id: u64, x: u64, declara_guerra: bool) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let (madre, pueblo) = self.pueblo(x).ok_or_else(|| Respuesta::rechazo(rechazos::PUEBLO_DESCONOCIDO, ids::pueblo(x), v))?;
        let e = &self.estado.ejercitos[&id];
        if !Self::es_ejercito(e) {
            return Err(rechazo(rechazos::COMBATE_SOLO_UN_EJERCITO, "solo un ejército saquea un pueblo"));
        }
        if !pueblo.activo() {
            return Err(rechazo(rechazos::COMBATE_PUEBLO_INACTIVO, "el pueblo aún es una obra: no tiene almacén ni guarnición"));
        }
        if self.bloqueos().pueblos.contains(&x) {
            return Err(rechazo(rechazos::BATALLA_BLOQUEADO, "ese pueblo ya está en una batalla"));
        }
        let donde = self.posicion_de_pueblo(x).ok_or_else(|| rechazo(rechazos::SIN_MUNDO, "el núcleo no tiene mundo cargado"))?;
        let faccion_madre = self.estado.asentamientos[&madre].faccion;
        let guerra = self.comprobar_agresion(e, t, donde, self.radio_de_pueblo(pueblo), Some(faccion_madre), declara_guerra)?;
        let cr = self.estado.reglas.economia.combate.clone();
        let mut atac = self.tropa_de_columna(id, t, cr.batalla.capacidad_resto);
        if !atac.escuadras.iter().any(Escuadra::con_soldados) {
            return Err(rechazo(rechazos::COMBATE_SIN_ATACANTES, "sin soldados no hay con quién combatir: un héroe solo no saquea un pueblo"));
        }
        if pueblo.ocupado() {
            self.atacar_ocupada(t, heroe, id, super::rebeldes::Estructura::Pueblo(x), guerra);
            return Ok(());
        }

        self.asegurar_guarnicion_de_pueblo(x, t);
        if self.estado.reglas.batallas_en_unity {
            let ap = self.apertura_de_pueblo(t, heroe, id, x, madre, donde);
            self.abrir_batalla_de_ataque(t, ap, guerra);
            return Ok(());
        }
        let dentro = self.defensores_de_dentro(Ubicacion::Pueblo(x), faccion_madre, None, cr.batalla.capacidad_resto, t);
        let mut defensa = vec![self.estado.combate.guarniciones[&x].escuadra.clone()];
        defensa.extend(self.guarnicion_de_jugadores_de_pueblo(x).into_iter().filter(|s| s.con_soldados()).cloned());
        defensa.extend(dentro.tropa.escuadras.iter().cloned());
        let columnas = [self.columnas_de(&atac.escuadras), self.columnas_de(&dentro.tropa.escuadras)].concat();
        let tropa_defensora = duenos_en_pie(&defensa);
        let participantes = Self::participantes_de(&self.estado.ejercitos[&id]);
        let punto = self.estado.ejercitos[&id].posicion_en(t);
        if let Some((a, b)) = guerra {
            self.declarar_guerra(t, a, b);
        }
        let (gana, informe): (bool, Option<Informe>) = if defensa.iter().any(Escuadra::con_soldados) {
            let i = reglas_pueblo::resolver_saqueo(&cr, Bando { escuadras: &mut atac.escuadras, heroes: &atac.heroes }, Bando { escuadras: &mut defensa, heroes: &dentro.tropa.heroes }, &mut self.estado.rng)
                .expect("los dos bandos tienen quién combata");
            self.experiencia_de_informe(t, &i, &mut atac.escuadras, &mut defensa);
            self.experiencia_de_combate(t, &i);
            self.monedas_de_informe(t, &i);
            self.prestigio_de_informe(t, &i);
            (i.ganador == Lado::Atacante, Some(i))
        } else {
            (true, None)
        };
        self.defensa_de_vasallo(t, Some(faccion_madre), &dentro.tropa.heroes, !gana);
        self.volcar_escuadras(&atac.escuadras);
        self.volcar_escuadras(&defensa);
        self.guardar_guarnicion(x, defensa.remove(0), t);

        let (mut llevado, mut chatarra) = (Mercancia::new(), Mercancia::new());
        if let Some(i) = &informe {
            chatarra = i.chatarra.clone();
        }
        if gana {
            let capacidad = self.capacidad_de_carga(id).unwrap_or(0);
            let carga = self.estado.ejercitos[&id].columna.carga.clone();
            let mut carros = [CarroDeColumna { carga, capacidad }];
            let almacen = &mut self.estado.asentamientos.get_mut(&madre).expect("existe").economia.pueblos.iter_mut().find(|p| p.id == x).expect("existe").almacen;
            llevado = reglas_pueblo::saquear(&cr, almacen, &mut carros);
            for (r, n) in self.saquear_rebano(madre, x, &mut carros) {
                *llevado.entry(r).or_insert(0) += n;
            }
            let [CarroDeColumna { carga, .. }] = carros;
            self.dejar_sin_sujetar(madre, x, t);
            self.estado.ejercitos.get_mut(&id).expect("existe").columna.carga = carga;
            self.tr.tocar(Clase::Ejercito, id);
            let chatarra_cogida = self.cargar_botin_en(id, &chatarra);
            chatarra = chatarra_cogida;
        } else {
            let a = &mut self.estado.asentamientos.get_mut(&madre).expect("existe").economia.almacen;
            chatarra.iter().for_each(|(&r, &n)| {
                a.agregar(r, n);
            });
        }
        self.tr.tocar(Clase::Asentamiento, madre);
        let (heridos, carro_perdido) = match (gana, &informe) {
            (false, _) => (self.herir_heroes(&participantes, t), Mercancia::new()),
            (true, Some(_)) => (self.herir_heroes(&dentro.tropa.heroes, t), self.pierden_la_mitad_del_carro(&dentro.tropa.heroes)),
            (true, None) => (0, Mercancia::new()),
        };
        self.entregar_lo_robado(id, &carro_perdido);
        self.recomponer_tras_bajas(&columnas, t);
        let mut datos = vec![("pueblo", x as i64), ("saqueado", total(&llevado)), ("chatarra", total(&chatarra)), ("heridos", heridos as i64), ("carroPerdido", total(&carro_perdido))];
        if let Some(i) = &informe {
            datos.extend([("poderAtacante", i.atacante.poder), ("poderDefensor", i.defensor.poder), ("bajasAtacante", caidos(&i.atacante.bajas)), ("bajasDefensor", caidos(&i.defensor.bajas))]);
        }
        if gana {
            self.agraviar(madre, Agravio::Saqueo, t);
        }
        self.hecho_de_combate(if gana { "combate.pueblo_saqueado" } else { "combate.pueblo_resiste" }, t, vec![id], vec![madre], punto, datos);
        if informe.is_some() {
            let ganadores = if gana { participantes.clone() } else { dentro.tropa.heroes.to_vec() };
            self.participacion_de_batalla(&[madre], &dentro.tropa.heroes, &ganadores);
            self.participacion_sin_heroe(t, madre, &tropa_defensora, &dentro.tropa.heroes);
        }
        self.tras_batalla(t, &Desenlace { atacados: &[Objetivo::Pueblo(x)], atacantes: &participantes, defensores: &dentro.tropa.heroes, tropa_defensora: &tropa_defensora, gana_atacante: gana, empate: false, jugada: false, nivel_bandidos: None });
        Ok(())
    }

    pub(super) fn asegurar_guarnicion_de_pueblo(&mut self, x: u64, t: Instante) {
        if !self.estado.combate.guarniciones.contains_key(&x) {
            let cr = self.estado.reglas.economia.combate.clone();
            let sid = self.nuevo_id();
            let aldea = self.pueblo(x).is_some_and(|(_, p)| p.es_aldea());
            let escuadra = reglas_pueblo::guarnicion_de_serie(&cr, sid, aldea, t);
            self.estado.combate.guarniciones.insert(x, crate::estado_combate::GuarnicionDePueblo { escuadra, repone_en: None });
            self.tr.tocar(Clase::Pueblo, x);
        }
    }

    pub(super) fn dejar_sin_sujetar(&mut self, madre: u64, pueblo: u64, t: Instante) {
        let hasta = t + self.estado.reglas.economia.combate.numericas.saqueo_sin_sujetar;
        self.estado.asentamientos.get_mut(&madre).and_then(|a| a.economia.pueblos.iter_mut().find(|p| p.id == pueblo)).expect("existe").saqueado_hasta = Some(hasta);
        self.tr.tocar(Clase::Pueblo, pueblo);
        let clave = self.estado.generaciones.clave(pueblo);
        self.estado.cola.programar(hasta, PRIO_UMBRAL, clave, Carga::Combate(SucesoCombate::FinDeSaqueo));
    }

    fn fin_de_saqueo(&mut self, pueblo: u64, t: Instante) {
        let Some((madre, _)) = self.pueblo(pueblo).filter(|(_, p)| p.saqueado_hasta.is_some_and(|h| h <= t)) else { return };
        self.estado.asentamientos.get_mut(&madre).and_then(|a| a.economia.pueblos.iter_mut().find(|p| p.id == pueblo)).expect("existe").saqueado_hasta = None;
        self.tr.tocar(Clase::Pueblo, pueblo);
    }

    pub(super) fn guardar_guarnicion(&mut self, pueblo: u64, escuadra: Escuadra, t: Instante) {
        let cr = self.estado.reglas.economia.combate.clone();
        let incompleta = escuadra.cantidad < reglas_pueblo::completa(&cr, &escuadra);
        let g = self.estado.combate.guarniciones.get_mut(&pueblo).expect("existe");
        self.tr.tocar(Clase::Pueblo, pueblo);
        g.escuadra = escuadra;
        if incompleta && g.repone_en.is_none() {
            self.programar_minero(pueblo, reglas_pueblo::reposicion_en(&cr, t));
        }
    }

    fn programar_minero(&mut self, pueblo: u64, en: Instante) {
        self.estado.combate.guarniciones.get_mut(&pueblo).expect("existe").repone_en = Some(en);
        let clave = self.estado.generaciones.clave(entidad_guarnicion(pueblo));
        self.estado.cola.programar(en, PRIO_UMBRAL, clave, Carga::Combate(SucesoCombate::ReponeGuarnicion));
    }

    pub(super) fn repone_guarnicion(&mut self, entidad: u64, t: Instante) {
        let pueblo = crate::estado_comercio::id_de_entidad(entidad);
        let cr = self.estado.reglas.economia.combate.clone();
        let Some(g) = self.estado.combate.guarniciones.get_mut(&pueblo) else { return };
        self.tr.tocar(Clase::Pueblo, pueblo);
        g.repone_en = None;
        if !reglas_pueblo::reponer(&cr, &mut g.escuadra) {
            return self.programar_minero(pueblo, reglas_pueblo::reposicion_en(&cr, t));
        }
        if let Some((madre, _)) = self.pueblo(pueblo) {
            self.tr.tocar(Clase::Asentamiento, madre);
            self.emitir_propio(t, "pueblo.guarnicion_repuesta", vec![madre], vec![("pueblo", pueblo as i64)]);
        }
    }

    pub(super) fn dar_escuadra(&mut self, t: Instante, heroe: u64, tropa: militar::catalogo::Tropa, cantidad: i64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let hn = self.heroe(heroe).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_DESCONOCIDO, ids::heroe(heroe), v))?;
        let mr = self.estado.reglas.economia.militar.clone();
        if cantidad < 1 || cantidad > mr.tropas.tropa(tropa).unidades {
            return Err(Respuesta::rechazo(rechazos::ESCUADRA_CANTIDAD_INVALIDA, format!("una escuadra de esa tropa lleva de 1 a {} soldados", mr.tropas.tropa(tropa).unidades), v));
        }
        let a_bordo = match hn.heroe.presencia.ubicacion {
            Ubicacion::Columna(c) if self.estado.ejercitos.contains_key(&c) => Some(c),
            _ => None,
        };
        let antes = a_bordo.and_then(|c| self.velocidad_de_ejercito(c)).unwrap_or(0);
        let id = self.nuevo_id();
        let mut escuadra = Escuadra::nueva(&mr, id, heroe, tropa, cantidad, None, t);
        if let Some(c) = a_bordo {
            escuadra.contenedor = Contenedor::Ejercito(c);
            self.estado.ejercitos.get_mut(&c).expect("existe").columna.escuadras.push(id);
        }
        self.heroe_mut(heroe).heroe.escuadras.push(escuadra);
        if let Some(c) = a_bordo {
            self.recomponer_columna(c, t, antes);
        }
        Ok(vec![id])
    }
}
