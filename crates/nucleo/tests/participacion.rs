mod comun;
use base::{Punto, MS_POR_MINUTO};
use comun::real::{self, campamento, pisable, sitio_rico, M};
use militar::catalogo::Tropa;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::proyeccion::{ids, interior, propios};
use nucleo::{Ajustes, Arranque, Comando, Estado, Nucleo, ObjetivoAtaque, Peticion, Reglas, Respuesta};
use std::collections::BTreeMap;
use std::sync::Arc;

const HORA: i64 = 60 * MS_POR_MINUTO;

macro_rules! con_mundo {
    () => {
        match real::mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

fn reglas() -> Reglas {
    let mut r = Reglas::default();
    let b = &mut Arc::make_mut(&mut r.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    Arc::make_mut(&mut r.economia.datos).capacidad_inicial = 100_000_000;
    comun::con_liderazgo_de_tope(r)
}

struct X {
    n: Nucleo,
    cuenta: u64,
}

impl X {
    fn nuevo(m: &M) -> X {
        let n = Nucleo::nuevo(Arranque { reglas: reglas(), ajustes: Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) });
        X { n, cuenta: 0 }
    }
    fn ord(&mut self, actor: &str, c: Comando) -> Respuesta {
        self.cuenta += 1;
        let p = Peticion::nueva(actor, &format!("o{}", self.cuenta), c);
        let p = if actor == "admin" { p.de_admin() } else { p };
        let t = self.n.ahora();
        self.n.aplicar_en(t, p)
    }
    fn ok(&mut self, actor: &str, c: Comando) -> Respuesta {
        let r = self.ord(actor, c);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    fn avanzar(&mut self, ms: i64) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }
    fn columna(&mut self, cuenta: &str, faccion: u32, p: Punto, tropas: &[Tropa]) -> (u64, u64) {
        let t = self.n.ahora();
        let col = self.n.crear_ejercito(t, cuenta, faccion, p, 500, 350_000).unwrap();
        let h = self.n.ejercito(col).unwrap().columna.lider;
        for &tropa in tropas {
            self.ok("admin", Comando::DarEscuadra { heroe: h, tropa, cantidad: unidades(tropa) });
        }
        (col, h)
    }
    fn residir(&mut self, h: u64, plaza: u64) {
        let f = self.n.estado().asentamientos[&plaza].faccion;
        let _ = self.ord("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(f) });
        self.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    }
    fn posicion(&self, plaza: u64) -> Punto {
        self.n.estado().asentamientos[&plaza].posicion
    }
    fn de(&self, plaza: u64) -> BTreeMap<u64, u64> {
        self.n.participacion_en(plaza).cloned().unwrap_or_default()
    }
}

fn unidades(t: Tropa) -> i64 {
    militar::Reglas::cargar().tropas.tropa(t).unidades
}

fn dos_plazas(x: &mut X, m: &M) -> (u64, u64) {
    let pa = sitio_rico(&x.n, &m.0, 0, 1);
    let a = real::fundar(&mut x.n, "ana", 1, pa);
    let pb = sitio_rico(&x.n, &m.0, 3, 2);
    let b = real::fundar(&mut x.n, "beto", 2, pb);
    for p in [a, b] {
        comun::fundador_sale(&mut x.n, p);
        x.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: p, pausada: true });
        for r in asentamiento::recurso::TODOS {
            let _ = x.ord("admin", Comando::DarRecursos { asentamiento: p, recurso: r, cantidad: 20_000_000 });
        }
    }
    x.avanzar(25 * HORA);
    (a, b)
}

fn defensor(x: &mut X, b: u64, defensa: &[Tropa]) -> u64 {
    let h = x.ok("beto", Comando::CrearHeroe { cuenta: "beto".into(), campamento: 3, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    x.residir(h, b);
    x.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(b as u32) });
    let escuadras: Vec<u64> = defensa.iter().map(|&t| x.ok("admin", Comando::DarEscuadra { heroe: h, tropa: t, cantidad: unidades(t) }).creadas[0]).collect();
    let loadout = x.n.heroe(h).unwrap().heroe.loadouts[0].id;
    x.ok("admin", Comando::GuardarLoadout { heroe: h, loadout: Some(loadout), nombre: "Default".into(), escuadras, activo: Some(true) });
    h
}

fn asediar(x: &mut X, b: u64, ataque: &[Tropa], reside_en: Option<u64>) -> u64 {
    let pb = x.posicion(b);
    let (_, ana) = x.columna("ana", 1, Punto::new(pb.x + 1_000, pb.y), ataque);
    if let Some(a) = reside_en {
        x.residir(ana, a);
    }
    comun::cerco::coronar(&mut x.n, ana);
    comun::cerco::conquistar(&mut x.n, "ana", ana, b);
    ana
}

#[test]
fn quien_defiende_una_plaza_que_resiste_suma_la_defensa_y_la_batalla_ganada_y_se_ve_en_la_plaza_en_su_faccion_y_en_la_foto() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let (a, b) = dos_plazas(&mut x, m);
    let beto = defensor(&mut x, b, &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    let ana = asediar(&mut x, b, &[Tropa::MiliciaLanceros], Some(a));
    assert_eq!(x.n.estado().asentamientos[&b].faccion, 2, "la plaza resiste");
    assert_eq!(x.de(b), BTreeMap::from([(beto, 30)]), "defensa (5), batalla ganada (5) y acudir al asalto (20), en B, donde reside");
    assert_eq!(x.de(a), BTreeMap::from([(ana, 20)]), "quien ataca suma solo por acudir");
    let p = interior::asentamiento(&x.n, b).unwrap();
    assert_eq!(p.participacion, BTreeMap::from([(ids::heroe(beto), 30)]));
    let f = propios::faccion(&x.n, 2);
    let mb = f.miembros.iter().find(|q| q.heroe_id == ids::heroe(beto)).expect("beto es miembro");
    assert_eq!((mb.residencia_id.as_deref(), mb.cargos.is_empty(), mb.participacion), (Some(ids::asentamiento(b).as_str()), true, 30));
    let rey = f.miembros.iter().find(|q| q.heroe_id != ids::heroe(beto)).expect("el fundador");
    assert_eq!((rey.cargos.first().map(String::as_str), rey.participacion), (Some("rey"), 0), "{rey:?}");
    assert!(propios::faccion_publica(&x.n, 2).miembros.is_empty(), "la forma pública no lleva miembros");

    let bytes = x.n.estado().serializar();
    let e = Estado::deserializar(&bytes, &x.n.estado().reglas, &x.n.estado().mundo_hash).unwrap();
    assert_eq!(e.participacion, x.n.estado().participacion);
}

#[test]
fn la_conquista_con_combate_da_la_defensa_a_quien_cae_y_la_batalla_ganada_al_atacante_en_su_plaza_y_la_participacion_se_queda_con_la_plaza() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let (a, b) = dos_plazas(&mut x, m);
    let beto = defensor(&mut x, b, &[Tropa::MiliciaLanceros]);
    let ana = asediar(&mut x, b, &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce], Some(a));
    assert_eq!(x.n.estado().asentamientos[&b].faccion, 1, "la plaza cae");
    assert_eq!(x.de(b), BTreeMap::from([(beto, 25)]), "la defensa se queda con la plaza, que ahora es de F1");
    assert_eq!(x.de(a), BTreeMap::from([(ana, 25)]), "la batalla ganada y acudir al asalto, en la plaza donde reside");
    let suma = |f: u32, h: u64| x.n.miembros_de(f).into_iter().find(|q| q.heroe == h).map(|q| q.participacion);
    assert_eq!((suma(1, ana), suma(2, beto)), (Some(25), Some(0)), "B ya no es de F2: no le suma");
}

#[test]
fn una_plaza_que_cae_sin_combate_solo_da_el_acudir_al_asalto() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let (a, b) = dos_plazas(&mut x, m);
    let ana = asediar(&mut x, b, &[Tropa::EspadachinesBronce], Some(a));
    assert_eq!(x.n.estado().asentamientos[&b].faccion, 1, "la plaza cae");
    assert_eq!(x.n.estado().participacion, BTreeMap::from([(a, BTreeMap::from([(ana, 20)]))]));
}

#[test]
fn destruir_un_campamento_de_bandidos_suma_la_batalla_ganada_solo_a_quien_reside_en_una_plaza() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let (a, _) = dos_plazas(&mut x, m);
    let destruir = |x: &mut X, k: i64, reside: bool| {
        let (b, donde) = (0..12)
            .find_map(|j| {
                let cerca = pisable(&m.0, campamento(&m.0, 0), 41_000 + k * 8_000 + j * 12_000, 30_000);
                let r = x.ord("admin", Comando::ColocarBandidos { posicion: cerca, nivel: 1 });
                r.aceptada().then(|| (r.creadas[0], pisable(&m.0, cerca, -1_000, 0)))
            })
            .expect("hay sitio para los bandidos");
        let (_, h) = x.columna("ana", 1, donde, &[Tropa::ArquerosCompuesto]);
        if reside {
            x.residir(h, a);
        }
        x.ok("ana", Comando::Atacar { heroe: h, objetivo: ObjetivoAtaque::Campamento(b), declara_guerra: false });
        assert!(x.n.campamento_de_bandidos(b).is_none(), "el campamento cae");
        h
    };
    let sin_plaza = destruir(&mut x, 0, false);
    assert!(x.n.estado().participacion.is_empty(), "sin residencia en una plaza no suma");
    let h = destruir(&mut x, 1, true);
    assert_eq!(x.de(a), BTreeMap::from([(h, 5)]));
    assert_ne!(h, sin_plaza);
}

#[test]
fn la_columna_que_gana_un_combate_suma_la_batalla_ganada_y_la_que_pierde_nada() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let (a, b) = dos_plazas(&mut x, m);
    let donde = pisable(&m.0, campamento(&m.0, 0), 40_000, 30_000);
    let (_, ana) = x.columna("ana", 1, donde, &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    let (beto_col, beto) = x.columna("beto", 2, Punto::new(donde.x + 1_000, donde.y), &[Tropa::MiliciaLanceros]);
    x.residir(ana, a);
    x.residir(beto, b);
    x.ok("ana", Comando::Atacar { heroe: ana, objetivo: ObjetivoAtaque::Ejercito(beto_col), declara_guerra: true });
    assert_eq!(x.de(a), BTreeMap::from([(ana, 5)]));
    assert!(x.de(b).is_empty(), "una columna no defiende ninguna plaza");
}

#[test]
fn quien_dejó_tropas_en_la_guarnición_suma_cuando_pelean_sin_su_héroe() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let (a, b) = dos_plazas(&mut x, m);
    x.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: b, nivel: 2 });
    x.ok("admin", Comando::AnadirEdificio { asentamiento: b, tipo: asentamiento::catalogo::Tipo::Barracon });
    for _ in 0..80 {
        if x.n.cupo_de_guarnicion(b) > Some(0) {
            break;
        }
        x.avanzar(HORA);
    }
    let beto = defensor(&mut x, b, &[]);
    let guardia = x.ok("admin", Comando::DarEscuadra { heroe: beto, tropa: Tropa::Lenadores, cantidad: unidades(Tropa::Lenadores) }).creadas[0];
    x.ok("beto", Comando::AsignarGuarnicion { heroe: beto, escuadra: guardia });
    x.ok("admin", Comando::ColocarHeroe { heroe: beto, ubicacion: Ubicacion::Mercenarios(3) });
    let antes = x.de(b).get(&beto).copied().unwrap_or(0);
    asediar(&mut x, b, &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto], Some(a));
    assert_eq!(x.de(b).get(&beto).copied().unwrap_or(0) - antes, 5, "sus leñadores pelearon sin él: {:?}", x.de(b));
}
