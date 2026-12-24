use crate::contador::{Contador, Delta};
use crate::datos::Reglas;
use crate::{Conjunto, FaccionId, TecId};
use base::Instante;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Primero {
    pub faccion: FaccionId,
    pub en: Instante,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TecnologiasFaccion {
    pub aparecidas: Conjunto,
    pub adoptadas: Conjunto,
    pub reveladas: Conjunto,
}

impl TecnologiasFaccion {
    pub fn de_arranque(r: &Reglas) -> Self {
        TecnologiasFaccion { aparecidas: r.de_arranque, adoptadas: r.de_arranque, reveladas: Conjunto::VACIO }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CambioEra {
    pub era: u8,
    pub por_plazo: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstadoTecnologia {
    pub era: u8,
    pub era_desde: Instante,
    pub contadores: [u64; Contador::N],
    pub restos: [u64; Contador::N],
    pub logros: Vec<Option<Instante>>,
    pub plazas_al_cumplir: Vec<u32>,
    pub ciudades: Vec<Option<u32>>,
    pub primeros: Vec<Option<Primero>>,
    pub cantadas: Conjunto,
    pub por_faccion: BTreeMap<FaccionId, TecnologiasFaccion>,
}

impl EstadoTecnologia {
    pub fn nuevo(r: &Reglas, desde: Instante) -> Self {
        let n = r.catalogo.len();
        EstadoTecnologia { era: 0, era_desde: desde, contadores: [0; Contador::N], restos: [0; Contador::N], logros: vec![None; n], plazas_al_cumplir: vec![0; n], ciudades: vec![None; r.eras.len()], primeros: vec![None; n], cantadas: Conjunto::VACIO, por_faccion: BTreeMap::new() }
    }

    pub fn de(&self, r: &Reglas, f: FaccionId) -> TecnologiasFaccion {
        self.por_faccion.get(&f).copied().unwrap_or_else(|| TecnologiasFaccion::de_arranque(r))
    }

    pub fn de_mut(&mut self, r: &Reglas, f: FaccionId) -> &mut TecnologiasFaccion {
        self.por_faccion.entry(f).or_insert_with(|| TecnologiasFaccion::de_arranque(r))
    }

    pub fn tiene(&self, r: &Reglas, f: FaccionId, t: TecId) -> bool {
        self.de(r, f).adoptadas.contiene(t)
    }

    pub fn contador(&self, c: Contador) -> u64 {
        self.contadores[c.indice()]
    }

    pub fn logro_cumplido(&self, t: TecId) -> bool {
        self.logros[t as usize].is_some()
    }

    pub fn era_abierta(&self, r: &Reglas, t: TecId) -> bool {
        r.orden_era(t) <= r.eras[self.era as usize].orden
    }

    pub fn umbral_pendiente(&self, r: &Reglas, c: Contador) -> Option<u64> {
        r.por_contador[c.indice()]
            .iter()
            .filter(|&&t| !self.logro_cumplido(t))
            .filter_map(|&t| Some((r.def(t).logro?, self.cifra(r, t)?)))
            .flat_map(|(l, n)| l.partes().map(move |p| (p, n)))
            .filter(|(p, _)| p.contador == c)
            .map(|(p, n)| p.umbral_con(n))
            .min()
    }

    pub fn umbrales_pendientes<'a>(&'a self, r: &'a Reglas) -> impl Iterator<Item = (Contador, u64)> + 'a {
        (0..r.catalogo.len() as TecId)
            .filter(|&t| !self.logro_cumplido(t))
            .filter_map(move |t| Some((r.def(t).logro?, self.cifra(r, t)?)))
            .flat_map(|(l, n)| l.partes().map(move |p| (p.contador, p.umbral_con(n))))
    }

    pub fn partes_del_logro<'a>(&'a self, r: &'a Reglas, t: TecId) -> impl Iterator<Item = (Contador, u64)> + 'a {
        let ciudades = if self.logro_cumplido(t) { self.plazas_al_cumplir[t as usize] } else { self.cifra(r, t).unwrap_or(1) };
        r.def(t).logro.into_iter().flat_map(|l| l.partes()).map(move |p| (p.contador, p.umbral_con(ciudades)))
    }

    fn cifra(&self, r: &Reglas, t: TecId) -> Option<u32> {
        if r.por_plazas.contiene(t) {
            self.ciudades[usize::from(r.def(t).era)]
        } else {
            Some(1)
        }
    }

    fn cumple(&self, r: &Reglas, t: TecId) -> bool {
        let Some((l, n)) = r.def(t).logro.zip(self.cifra(r, t)) else { return false };
        l.partes().all(|p| self.contadores[p.contador.indice()] >= p.umbral_con(n))
    }

    pub fn revisar_ciudades(&mut self, r: &Reglas, activas: u32, ahora: Instante) -> Vec<TecId> {
        let activas = activas.max(1);
        let era = usize::from(self.era);
        let fija_la_actual = self.ciudades[era].is_none() && (era > 0 || ahora >= self.era_desde + r.fija_la_primera);
        let mut cambia = fija_la_actual;
        if fija_la_actual {
            self.ciudades[era] = Some(activas);
        }
        for n in self.ciudades.iter_mut().flatten().filter(|n| activas < **n) {
            *n = activas;
            cambia = true;
        }
        if !cambia {
            return Vec::new();
        }
        let candidatas: Vec<TecId> = r.por_plazas.iter().collect();
        self.fijar(r, &candidatas, ahora)
    }

    pub fn sumar(&mut self, r: &Reglas, c: Contador, n: u64, ahora: Instante) -> Vec<TecId> {
        debug_assert!(!c.es_record(), "{} es un récord", c.nombre());
        if n == 0 {
            return Vec::new();
        }
        self.contadores[c.indice()] += n;
        self.fijar_logros(r, c, ahora)
    }

    pub fn sumar_milesimas(&mut self, r: &Reglas, c: Contador, mil: u64, ahora: Instante) -> Vec<TecId> {
        let i = c.indice();
        let total = self.restos[i] + mil;
        self.restos[i] = total % 1000;
        self.sumar(r, c, total / 1000, ahora)
    }

    pub fn aplicar(&mut self, r: &Reglas, d: &Delta, ahora: Instante) -> Vec<TecId> {
        d.iter().flat_map(|(c, n)| self.sumar(r, c, n, ahora)).collect()
    }

    pub fn subir_record(&mut self, r: &Reglas, c: Contador, valor: u64, ahora: Instante) -> Vec<TecId> {
        debug_assert!(c.es_record());
        if valor <= self.contadores[c.indice()] {
            return Vec::new();
        }
        self.contadores[c.indice()] = valor;
        self.fijar_logros(r, c, ahora)
    }

    fn fijar_logros(&mut self, r: &Reglas, c: Contador, ahora: Instante) -> Vec<TecId> {
        self.fijar(r, &r.por_contador[c.indice()], ahora)
    }

    fn fijar(&mut self, r: &Reglas, candidatas: &[TecId], ahora: Instante) -> Vec<TecId> {
        let mut fijados = Vec::new();
        for &t in candidatas {
            if self.logros[t as usize].is_none() && self.cumple(r, t) {
                self.logros[t as usize] = Some(ahora);
                self.plazas_al_cumplir[t as usize] = self.cifra(r, t).unwrap_or(1);
                fijados.push(t);
            }
        }
        fijados
    }

    pub fn todos_los_logros_de_la_era(&self, r: &Reglas) -> bool {
        r.catalogo.iter().enumerate().filter(|(_, d)| d.era == self.era && d.logro.is_some()).all(|(t, _)| self.logros[t].is_some())
    }

    pub fn fin_del_plazo(&self, r: &Reglas) -> Option<Instante> {
        (self.era as usize + 1 < r.eras.len()).then(|| self.era_desde + r.eras[self.era as usize].plazo)
    }

    pub fn proxima_era_en(&self, r: &Reglas) -> Option<Instante> {
        let fin = self.fin_del_plazo(r)?;
        Some(if self.todos_los_logros_de_la_era(r) { self.era_desde + r.eras[self.era as usize].minimo } else { fin })
    }

    pub fn avanzar_era(&mut self, r: &Reglas, ahora: Instante) -> Option<CambioEra> {
        if ahora < self.proxima_era_en(r)? {
            return None;
        }
        let todos = self.todos_los_logros_de_la_era(r);
        self.era += 1;
        self.era_desde = ahora;
        Some(CambioEra { era: self.era, por_plazo: !todos })
    }

    pub fn candidatas<'a>(&'a self, r: &'a Reglas, f: FaccionId) -> impl Iterator<Item = TecId> + 'a {
        let propias = self.de(r, f);
        (0..r.catalogo.len() as TecId).filter(move |&t| self.es_candidata(r, &propias, t))
    }

    pub fn es_candidata(&self, r: &Reglas, propias: &TecnologiasFaccion, t: TecId) -> bool {
        !r.def(t).de_arranque && !propias.aparecidas.contiene(t) && self.logro_cumplido(t) && self.era_abierta(r, t)
    }

    pub fn hacer_aparecer(&mut self, r: &Reglas, f: FaccionId, t: TecId, ahora: Instante) -> Option<bool> {
        let propias = self.de_mut(r, f);
        if propias.aparecidas.contiene(t) {
            return None;
        }
        propias.aparecidas.poner(t);
        propias.reveladas.quitar(t);
        let primera = self.primeros[t as usize].is_none();
        if primera {
            self.primeros[t as usize] = Some(Primero { faccion: f, en: ahora });
        }
        Some(primera)
    }

    pub fn conocida_desde(&self, r: &Reglas, t: TecId) -> Option<Instante> {
        let p = self.primeros[t as usize]?;
        self.logro_cumplido(t).then_some(p.en + r.aedas.retraso_conocimiento)
    }

    pub fn conocida_por_aedas(&self, r: &Reglas, t: TecId, ahora: Instante) -> bool {
        self.conocida_desde(r, t).is_some_and(|d| d <= ahora) && self.era_abierta(r, t)
    }

    pub fn cantar(&mut self, r: &Reglas, ahora: Instante) -> Vec<(TecId, FaccionId)> {
        let nuevas: Vec<(TecId, FaccionId)> = (0..r.catalogo.len() as TecId)
            .filter(|&t| !self.cantadas.contiene(t) && self.conocida_por_aedas(r, t, ahora))
            .map(|t| (t, self.primeros[t as usize].expect("conocida").faccion))
            .collect();
        nuevas.iter().for_each(|&(t, _)| self.cantadas.poner(t));
        nuevas
    }
}

#[cfg(test)]
pub(crate) mod pruebas {
    use super::*;
    use crate::contador::Delta;
    use crate::datos::{DIA, SEMANA};

    pub fn r() -> Reglas {
        Reglas::default()
    }

    pub fn con(r: &Reglas, ciudades: u32) -> EstadoTecnologia {
        EstadoTecnologia { ciudades: vec![Some(ciudades); r.eras.len()], ..EstadoTecnologia::nuevo(r, 0) }
    }

    pub fn t(r: &Reglas, id: &str) -> TecId {
        r.buscar(id).unwrap_or_else(|| panic!("{id}"))
    }

    #[test]
    fn el_servidor_arranca_en_la_era_i_y_una_faccion_sin_entrada_solo_tiene_las_de_arranque() {
        let r = r();
        let e = EstadoTecnologia::nuevo(&r, 0);
        assert_eq!(r.eras[e.era as usize].id, "reinos_palaciales");
        assert_eq!(e.de(&r, 1).adoptadas, r.de_arranque);
        assert!(e.tiene(&r, 1, t(&r, "leva_comunal")));
        assert!(!e.tiene(&r, 1, t(&r, "metalurgia_cobre")));
    }

    #[test]
    fn el_logro_se_fija_al_cruzar_el_umbral_una_vez_y_para_siempre() {
        let r = r();
        let (cobre, bronce) = (t(&r, "metalurgia_cobre"), t(&r, "aleacion_bronce"));
        let mut e = con(&r, 1);
        assert_eq!(e.umbral_pendiente(&r, Contador::ExtraidoCobre), Some(1_000));
        assert!(e.sumar(&r, Contador::ExtraidoCobre, 999, 5).is_empty());
        assert_eq!(e.sumar(&r, Contador::ExtraidoCobre, 1, 7), vec![cobre]);
        assert_eq!(e.logros[cobre as usize], Some(7));
        assert_eq!(e.umbral_pendiente(&r, Contador::ExtraidoCobre), Some(2_000), "queda el cobre de la aleación");
        assert!(e.sumar(&r, Contador::ExtraidoCobre, 1_000_000, 9).is_empty(), "fijo: no se vuelve a fijar; la aleación espera al estaño");
        assert_eq!(e.logros[cobre as usize], Some(7));
        assert_eq!(e.contador(Contador::ExtraidoCobre), 1_001_000, "ningún contador baja ni se recorta");
        assert_eq!(e.sumar(&r, Contador::ExtraidoEstano, 1_000, 11), vec![bronce], "las dos partes a la vez");
        assert_eq!(e.umbral_pendiente(&r, Contador::ExtraidoCobre), None);
    }

    #[test]
    fn la_cifra_se_fija_al_tercer_dia_y_al_empezar_cada_era_y_solo_baja() {
        let r = r();
        let (escudos, cobre, bronce) = (t(&r, "escudos_ligeros"), t(&r, "metalurgia_cobre"), t(&r, "aleacion_bronce"));
        let mut e = EstadoTecnologia::nuevo(&r, 0);
        assert!(e.sumar(&r, Contador::BandidosCampamentosDestruidos, 150, 1).is_empty(), "sin cifra fijada no se cumple");
        assert!(e.revisar_ciudades(&r, 10, 3 * DIA - 1).is_empty());
        assert_eq!(e.ciudades[0], None);
        assert!(e.revisar_ciudades(&r, 10, 3 * DIA).is_empty());
        assert_eq!((e.ciudades[0], e.ciudades[1]), (Some(10), None), "solo la de la Era vigente");
        assert_eq!(e.umbral_pendiente(&r, Contador::BandidosCampamentosDestruidos), Some(200), "20 × 10");
        assert!(e.revisar_ciudades(&r, 40, 4 * DIA).is_empty());
        assert_eq!(e.ciudades[0], Some(10), "nunca sube");
        assert_eq!(e.revisar_ciudades(&r, 7, 5 * DIA), vec![escudos], "al bajar, lo que ya se cumple se fija");
        assert_eq!((e.logros[escudos as usize], e.plazas_al_cumplir[escudos as usize]), (Some(5 * DIA), 7));
        assert!(e.revisar_ciudades(&r, 2, 6 * DIA).is_empty());
        assert_eq!(e.partes_del_logro(&r, escudos).collect::<Vec<_>>(), [(Contador::BandidosCampamentosDestruidos, 140)], "con el umbral con que se cumplió");
        assert!(e.sumar(&r, Contador::ExtraidoEstano, 2_000, 7 * DIA).is_empty());
        assert_eq!(e.sumar(&r, Contador::ExtraidoCobre, 4_000, 8 * DIA), vec![cobre, bronce], "en el orden del catálogo");
        e.era = 1;
        assert!(e.revisar_ciudades(&r, 9, 9 * DIA).is_empty());
        assert_eq!((e.ciudades[0], e.ciudades[1]), (Some(2), Some(9)), "la Era anterior conserva la suya");
        assert_eq!(e.revisar_ciudades(&r, 0, 10 * DIA).len(), 0);
        assert_eq!((e.ciudades[0], e.ciudades[1]), (Some(1), Some(1)), "sin ciudades activas cuenta una");
    }

    #[test]
    fn con_doce_ciudades_activas_cada_tecnologia_pide_la_columna_del_diseno() {
        let tabla: [(&str, &[u64]); 37] = [
            ("Metalurgia del cobre", &[12_000]), ("Aleación del bronce", &[24_000, 12_000]), ("Escudos ligeros", &[240]), ("Armamento palacial", &[3]),
            ("Arquería palacial", &[480]), ("Cría caballar", &[60]), ("Carros de guerra", &[36]), ("Cantería", &[1_800_000]),
            ("Bronce de calidad militar", &[1_200]), ("Forja del hierro temprana", &[24]), ("Panoplia de bronce", &[240]), ("Disciplina de formación", &[12]),
            ("Arco compuesto", &[240]), ("Equitación militar", &[480]), ("Carpintería militar", &[1]),
            ("Instituciones cívicas", &[3]), ("Ciudadanía militar", &[18]), ("Falange hoplita", &[36]), ("Pantalla de escaramuzadores", &[240]),
            ("Arquería especializada", &[120]), ("Forja del hierro estandarizada", &[240_000]), ("Bronce laminado", &[240]), ("Caballería organizada", &[480]),
            ("Trabajos de asedio", &[6]),
            ("Ejército permanente", &[24]), ("Cuerpo de oficiales", &[12]), ("Logística de campaña", &[1]), ("Infantería profesional", &[12]),
            ("Hostigadores profesionales", &[24]), ("Carga de caballería", &[12]), ("Camino Real", &[480_000]),
            ("Reforma macedónica", &[12]), ("Falange de sarisas", &[3]), ("Cuerpo de hipaspistas", &[10]), ("Formación en cuña", &[24]),
            ("Compañeros reales", &[12]), ("Acero templado", &[240]),
        ];
        let r = r();
        assert_eq!(r.catalogo.iter().filter(|d| d.logro.is_some()).count(), tabla.len());
        for (nombre, pide) in tabla {
            let d = r.catalogo.iter().find(|d| d.nombre == nombre).unwrap_or_else(|| panic!("{nombre}"));
            assert_eq!(d.logro.unwrap().partes().map(|p| p.umbral_con(12)).collect::<Vec<_>>(), pide, "{nombre}");
        }
        let armamento = r.def(t(&r, "armamento_palacial")).logro.unwrap().parte;
        assert_eq!([4, 8, 12, 24, 48, 60].map(|n| armamento.umbral_con(n)), [2, 2, 3, 6, 12, 12]);
        let medio = r.def(t(&r, "trabajos_asedio")).logro.map(|l| l.parte.umbral_con(13));
        assert_eq!(medio, Some(7), "media por ciudad, hacia arriba");
    }

    #[test]
    fn con_doce_y_con_sesenta_ciudades_la_era_i_sale_el_mismo_dia() {
        let r = r();
        let ritmos = [("extraido.cobre", 90), ("extraido.estano", 45), ("bandidos.campamentosDestruidos", 1), ("batallas.libradas", 3), ("batallas.campoAbierto", 1), ("animales.comprados", 1), ("extraido.piedra", 12_000)];
        let dias = |ciudades: u32| {
            let mut e = con(&r, ciudades);
            for dia in 1..=60 {
                for (contador, por_ciudad) in ritmos {
                    let cada = if contador == "batallas.campoAbierto" { dia % 7 == 0 } else { true };
                    let suma = if cada { por_ciudad * u64::from(ciudades) } else { 0 };
                    e.sumar(&r, Contador::desde_nombre(contador).unwrap(), suma, dia);
                }
            }
            r.catalogo.iter().enumerate().filter(|(_, d)| d.era == 0 && d.logro.is_some_and(|l| l.parte.contador != Contador::PlazasEnNivel2)).map(|(x, _)| e.logros[x].unwrap_or_else(|| panic!("{x} sin cumplir"))).collect::<Vec<_>>()
        };
        assert_eq!(dias(12), dias(60));
    }

    #[test]
    fn un_flujo_en_milesimas_cuenta_las_unidades_que_completa_a_trozos_o_de_una_vez() {
        let r = r();
        let (mut a, mut b) = (EstadoTecnologia::nuevo(&r, 0), EstadoTecnologia::nuevo(&r, 0));
        for _ in 0..7 {
            a.sumar_milesimas(&r, Contador::ExtraidoCobre, 1_500, 0);
        }
        b.sumar_milesimas(&r, Contador::ExtraidoCobre, 10_500, 0);
        assert_eq!((a.contador(Contador::ExtraidoCobre), a.restos), (10, b.restos));
        assert_eq!((b.contador(Contador::ExtraidoCobre), b.restos[Contador::ExtraidoCobre.indice()]), (10, 500));
    }

    #[test]
    fn plazas_en_nivel_es_un_record() {
        let r = r();
        let mut e = con(&r, 48);
        assert!(e.subir_record(&r, Contador::PlazasEnNivel2, 11, 1).is_empty());
        assert!(e.subir_record(&r, Contador::PlazasEnNivel2, 3, 2).is_empty());
        assert_eq!(e.contador(Contador::PlazasEnNivel2), 11, "bajar no resta");
        assert_eq!(e.subir_record(&r, Contador::PlazasEnNivel2, 12, 3), vec![t(&r, "armamento_palacial")]);
    }

    #[test]
    fn la_era_avanza_al_agotar_el_plazo_o_al_cumplir_todos_sus_logros_lo_que_llegue_antes() {
        let r = r();
        let inicial = con(&r, 1);
        assert_eq!(inicial.fin_del_plazo(&r), Some(5 * SEMANA));
        let mut e = inicial.clone();
        assert_eq!(e.avanzar_era(&r, 5 * SEMANA - 1), None);
        assert_eq!(e.avanzar_era(&r, 5 * SEMANA), Some(CambioEra { era: 1, por_plazo: true }));
        assert_eq!(e.era_desde, 5 * SEMANA);

        let mut todos = Delta::default();
        let mut e = inicial.clone();
        for d in r.catalogo.iter().filter(|d| d.era == 0) {
            for p in d.logro.iter().flat_map(|l| l.partes()) {
                if p.contador.es_record() {
                    e.subir_record(&r, p.contador, p.umbral_con(1), 10);
                } else {
                    todos = todos.con(p.contador, p.umbral_con(1));
                }
            }
        }
        e.aplicar(&r, &todos, 10);
        assert!(e.todos_los_logros_de_la_era(&r));
        assert_eq!(e.proxima_era_en(&r), Some(SEMANA));
        assert_eq!(e.avanzar_era(&r, SEMANA - 1), None, "antes del mínimo no pasa");
        assert_eq!(e.avanzar_era(&r, SEMANA), Some(CambioEra { era: 1, por_plazo: false }));
        assert_eq!(e.avanzar_era(&r, SEMANA), None, "una sola Era por evaluación");
    }

    #[test]
    fn la_ultima_era_no_tiene_plazo() {
        let r = r();
        let mut e = EstadoTecnologia::nuevo(&r, 0);
        e.era = 4;
        assert_eq!(e.fin_del_plazo(&r), None);
        assert_eq!(e.avanzar_era(&r, 100 * SEMANA), None);
    }

    #[test]
    fn un_logro_de_una_era_posterior_queda_fijado_pero_no_es_candidata_hasta_que_empieza() {
        let r = r();
        let civicas = t(&r, "instituciones_civicas");
        let mut e = con(&r, 48);
        assert_eq!(e.subir_record(&r, Contador::PlazasEnNivel3, 99, 1), vec![civicas]);
        assert!(!e.candidatas(&r, 1).any(|x| x == civicas));
        e.era = 2;
        assert!(e.candidatas(&r, 1).any(|x| x == civicas));
    }

    #[test]
    fn hacer_aparecer_registra_la_descubridora_una_vez_y_saca_de_las_reveladas() {
        let r = r();
        let cobre = t(&r, "metalurgia_cobre");
        let mut e = EstadoTecnologia::nuevo(&r, 0);
        e.de_mut(&r, 2).reveladas.poner(cobre);
        assert_eq!(e.hacer_aparecer(&r, 2, cobre, 5), Some(true));
        assert_eq!(e.hacer_aparecer(&r, 2, cobre, 6), None);
        assert_eq!(e.hacer_aparecer(&r, 3, cobre, 7), Some(false));
        assert_eq!(e.primeros[cobre as usize], Some(Primero { faccion: 2, en: 5 }));
        let f2 = e.de(&r, 2);
        assert!(f2.aparecidas.contiene(cobre) && !f2.adoptadas.contiene(cobre) && !f2.reveladas.contiene(cobre));
    }

    #[test]
    fn los_aedas_cantan_cada_descubrimiento_una_vez_tras_el_retraso() {
        let r = r();
        let cobre = t(&r, "metalurgia_cobre");
        let mut e = con(&r, 1);
        e.sumar(&r, Contador::ExtraidoCobre, 41_000, 0);
        e.hacer_aparecer(&r, 1, cobre, 0);
        let retraso = r.aedas.retraso_conocimiento;
        assert_eq!(e.conocida_desde(&r, cobre), Some(retraso));
        assert!(e.cantar(&r, retraso - 1).is_empty());
        assert_eq!(e.cantar(&r, retraso), vec![(cobre, 1)]);
        assert!(e.cantar(&r, retraso + 1).is_empty());
    }
}
