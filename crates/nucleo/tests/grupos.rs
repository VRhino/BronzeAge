//! Los grupos (Grupos_Y_Chat §3): invitar y pedir entrar, el tope de 5, el jefe, la caducidad a los 60 s, el mando al más antiguo, deshacerse con uno, salir del mundo, la entidad `Grupo`
//! en el `HEROE` de los miembros y la foto. Sobre el artefacto de mundo real; se omiten si no está.

mod comun;

use base::Instante;
use combate::ciclo::{Asignacion, Instancia, Token};
use combate::resolucion::Lado;
use combate::resultado::{Razon, Resultado as ResultadoDeBatalla, ResultadoHeroe};
use comun::real::{campamento, en_tierra, fundable_cerca, fundar, M};
use contrato::v1 as pb;
use militar::columna::Politica;
use militar::heroe::Controlador;
use nucleo::proyeccion::ambito::Ambito;
use nucleo::proyeccion::propios::{proyectar, Espectador};
use nucleo::proyeccion::vista::{Mirada, Perspectiva};
use nucleo::proyeccion::{audiencia, ids};
use nucleo::{rechazos, Ajustes, Arranque, Clase, Comando, Estado, Nucleo, Peticion, Reglas, Resultado, Respuesta};
use pb::entidad::Cuerpo;

macro_rules! con_mundo {
    () => {
        match comun::real::mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

struct E {
    n: Nucleo,
    k: u64,
}

impl E {
    fn nuevo(m: &M) -> Self {
        Self::con_unity(m, false)
    }
    /// Con `unity`, atacar a un humano abre una batalla de Unity en vez de resolverse con números.
    fn con_unity(m: &M, unity: bool) -> Self {
        Self::con_muestreo(m, unity, Ajustes::default().muestreo_ms)
    }
    fn con_muestreo(m: &M, unity: bool, muestreo_ms: i64) -> Self {
        let mut reglas = Reglas { batallas_en_unity: unity, ..Reglas::default() };
        let b = &mut std::sync::Arc::make_mut(&mut reglas.economia.combate).bandidos;
        (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
        let mut n = Nucleo::nuevo(Arranque { reglas, ajustes: Ajustes { muestreo_ms, ..Ajustes::default() }, semilla: 9, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) });
        if muestreo_ms > 0 { n.agregar_generador(Box::new(nucleo::espacial::GeneradorVision::nuevo())); }
        n.seguir_pertenencias();
        E { n, k: 0 }
    }
    fn ord(&mut self, actor: &str, c: Comando) -> Respuesta {
        self.k += 1;
        let t = self.n.ahora();
        let p = Peticion::nueva(actor, &format!("o{}", self.k), c);
        self.n.aplicar_en(t, if actor == "admin" { p.de_admin() } else { p })
    }
    fn ok(&mut self, actor: &str, c: Comando) -> Respuesta {
        let r = self.ord(actor, c);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    fn no(&mut self, actor: &str, c: Comando) -> &'static str {
        match self.ord(actor, c).resultado {
            Resultado::Rechazada { codigo, .. } => codigo,
            otro => panic!("se esperaba un rechazo: {otro:?}"),
        }
    }
    /// El héroe de la cuenta, con su nombre (la cuenta y el nombre son el mismo texto).
    fn heroe(&mut self, nombre: &str) -> u64 {
        self.ok(nombre, Comando::CrearHeroe { cuenta: nombre.into(), campamento: 0, controlador: Controlador::Humano, nombre: Some(nombre.into()), clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0]
    }
    fn avanzar(&mut self, ms: Instante) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }
    fn invitar(&mut self, de: &str, hde: u64, a: &str) -> Respuesta {
        self.ok(de, Comando::InvitarAGrupo { heroe: hde, nombre: a.into() })
    }
    /// `jefe` invita a cada uno de los otros y todos aceptan: un grupo con `jefe` y ellos.
    fn grupo(&mut self, jefe: (&str, u64), otros: &[(&str, u64)]) -> u64 {
        for &(c, h) in otros {
            self.invitar(jefe.0, jefe.1, c);
            let g = self.n.estado().grupos.invitaciones.iter().find(|i| i.para == h).expect("invitación").grupo;
            self.ok(c, Comando::ResponderInvitacionGrupo { heroe: h, grupo: g, si: true });
        }
        self.n.estado().grupos.de_heroe(jefe.1).expect("grupo").id
    }
    fn hechos(&self, codigo: &str) -> usize {
        self.n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).count()
    }
    fn grupo_de(&self, h: u64) -> Option<(u64, Vec<u64>)> {
        self.n.estado().grupos.de_heroe(h).map(|g| (g.jefe, g.miembros.clone()))
    }
    fn proyeccion(&self, quien: u64, id: u64) -> Option<pb::Grupo> {
        match proyectar(&self.n, Espectador::Heroe(Some(quien)), Clase::Grupo, id).existen.into_iter().next().map(|x| x.2) {
            Some(Cuerpo::Grupo(g)) => Some(g),
            _ => None,
        }
    }
}

fn heroe_proyectado(n: &Nucleo, h: u64) -> pb::Heroe {
    match proyectar(n, Espectador::Heroe(Some(h)), Clase::Heroe, h).existen.into_iter().next().map(|x| x.2) {
        Some(Cuerpo::Heroe(x)) => x,
        otro => panic!("{otro:?}"),
    }
}

#[test]
fn invitar_y_aceptar_crea_el_grupo_y_rechazar_o_aceptar_dos_veces_no() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (a, b) = (e.heroe("Ana"), e.heroe("Beto"));
    e.invitar("Ana", a, "beto");
    assert_eq!(e.grupo_de(a), None, "el grupo nace cuando el invitado acepta");
    let g = e.n.estado().grupos.invitaciones[0].grupo;
    let inv = &heroe_proyectado(&e.n, b).invitaciones_grupo;
    assert_eq!((inv.len(), inv[0].grupo_id.as_str(), inv[0].de_nombre.as_str(), inv[0].vence_en_ms), (1, ids::grupo(g).as_str(), "Ana", 60_000));
    assert_eq!(e.no("Beto", Comando::ResponderInvitacionGrupo { heroe: b, grupo: g + 1, si: true }), rechazos::GRUPO_INVITACION_CADUCADA);
    e.ok("Beto", Comando::ResponderInvitacionGrupo { heroe: b, grupo: g, si: true });
    assert_eq!(e.grupo_de(a), Some((a, vec![a, b])));
    assert_eq!((e.hechos("grupo.invitado"), e.hechos("grupo.creado"), e.hechos("grupo.entra")), (1, 1, 1));
    assert_eq!(e.no("Beto", Comando::ResponderInvitacionGrupo { heroe: b, grupo: g, si: true }), rechazos::GRUPO_INVITACION_CADUCADA, "la invitación ya se usó");
    // Invitar a quien ya está en un grupo, a uno mismo, a un bot o a quien no existe.
    assert_eq!(e.no("Ana", Comando::InvitarAGrupo { heroe: a, nombre: "Beto".into() }), rechazos::GRUPO_YA_EN_GRUPO);
    assert_eq!(e.no("Ana", Comando::InvitarAGrupo { heroe: a, nombre: "Nadie".into() }), rechazos::GRUPO_NO_CONECTADO);
    // Un bot no es invitable ni invita.
    let bot = e.ok("Robot", Comando::CrearHeroe { cuenta: "Robot".into(), campamento: 0, controlador: Controlador::Bot, nombre: Some("Robot".into()), clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    assert_eq!(e.no("Ana", Comando::InvitarAGrupo { heroe: a, nombre: "Robot".into() }), rechazos::GRUPO_ES_BOT);
    assert_eq!(e.no("Robot", Comando::InvitarAGrupo { heroe: bot, nombre: "Ana".into() }), rechazos::GRUPO_ES_BOT);
    // Fuera del mundo no se invita.
    let f = e.heroe("Fuera");
    e.ok("Fuera", Comando::CerrarSesion { heroe: f });
    assert_eq!(e.no("Ana", Comando::InvitarAGrupo { heroe: a, nombre: "fuera".into() }), rechazos::GRUPO_NO_CONECTADO);
    // Rechazar la invitación la quita sin crear nada.
    let c = e.heroe("Cris");
    e.invitar("Ana", a, "Cris");
    let g2 = e.n.estado().grupos.invitaciones[0].grupo;
    e.ok("Cris", Comando::ResponderInvitacionGrupo { heroe: c, grupo: g2, si: false });
    assert!(e.n.estado().grupos.invitaciones.is_empty() && e.grupo_de(c).is_none());
}

#[test]
fn el_sexto_se_rechaza_solo_el_jefe_invita_y_un_heroe_esta_en_un_solo_grupo() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let hs: Vec<(String, u64)> = ["Ana", "Beto", "Cris", "Dora", "Eva", "Fede"].iter().map(|n| (n.to_string(), e.heroe(n))).collect();
    let r = |i: usize| (hs[i].0.as_str(), hs[i].1);
    let g = e.grupo(r(0), &[r(1), r(2), r(3), r(4)]);
    assert_eq!(e.grupo_de(r(0).1).unwrap().1.len(), 5);
    assert_eq!(e.no("Ana", Comando::InvitarAGrupo { heroe: r(0).1, nombre: "Fede".into() }), rechazos::GRUPO_LLENO);
    assert_eq!(e.no("Fede", Comando::PedirEntrarEnGrupo { heroe: r(5).1, nombre: "Beto".into() }), rechazos::GRUPO_LLENO);
    assert_eq!(e.no("Beto", Comando::InvitarAGrupo { heroe: r(1).1, nombre: "Fede".into() }), rechazos::GRUPO_NO_ERES_JEFE);
    assert_eq!(e.no("Beto", Comando::ExpulsarDelGrupo { heroe: r(1).1, miembro: r(2).1 }), rechazos::GRUPO_NO_ERES_JEFE);
    assert_eq!(e.no("Beto", Comando::PasarMandoDelGrupo { heroe: r(1).1, miembro: r(2).1 }), rechazos::GRUPO_NO_ERES_JEFE);
    assert_eq!(e.no("Fede", Comando::ExpulsarDelGrupo { heroe: r(5).1, miembro: r(1).1 }), rechazos::GRUPO_NO_EN_GRUPO);
    assert_eq!(e.no("Fede", Comando::SalirDelGrupo { heroe: r(5).1 }), rechazos::GRUPO_NO_EN_GRUPO);
    // Fede, fuera, invita a Ana (que está en un grupo) y a otro grupo: «ya en grupo».
    assert_eq!(e.no("Fede", Comando::InvitarAGrupo { heroe: r(5).1, nombre: "Ana".into() }), rechazos::GRUPO_YA_EN_GRUPO);
    // Invitado a un grupo con sitio, que se llena antes de contestar: lleno al aceptar.
    e.ok("Ana", Comando::ExpulsarDelGrupo { heroe: r(0).1, miembro: r(4).1 });
    e.invitar("Ana", r(0).1, "Fede");
    e.invitar("Ana", r(0).1, "Eva");
    e.ok("Eva", Comando::ResponderInvitacionGrupo { heroe: r(4).1, grupo: g, si: true });
    assert_eq!(e.no("Fede", Comando::ResponderInvitacionGrupo { heroe: r(5).1, grupo: g, si: true }), rechazos::GRUPO_LLENO);
    assert_eq!(e.hechos("grupo.sale"), 1, "el expulsado");
}

#[test]
fn la_solicitud_la_acepta_el_jefe_y_solo_el_jefe_la_ve() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (a, b, c) = (e.heroe("Ana"), e.heroe("Beto"), e.heroe("Cris"));
    let g = e.grupo(("Ana", a), &[("Beto", b)]);
    // Pide entrar por el nombre de un miembro que no es el jefe.
    e.ok("Cris", Comando::PedirEntrarEnGrupo { heroe: c, nombre: "Beto".into() });
    assert_eq!(e.proyeccion(a, g).unwrap().solicitudes.iter().map(|s| s.heroe_id.clone()).collect::<Vec<_>>(), vec![ids::heroe(c)]);
    assert!(e.proyeccion(b, g).unwrap().solicitudes.is_empty(), "solo el jefe las ve");
    assert_eq!(e.no("Beto", Comando::ResponderSolicitudGrupo { heroe: b, solicitante: c, si: true }), rechazos::GRUPO_NO_ERES_JEFE);
    e.ok("Ana", Comando::ResponderSolicitudGrupo { heroe: a, solicitante: c, si: true });
    assert_eq!(e.grupo_de(a), Some((a, vec![a, b, c])));
    assert!(e.n.estado().grupos.solicitudes.is_empty());
    assert_eq!(e.no("Ana", Comando::ResponderSolicitudGrupo { heroe: a, solicitante: c, si: true }), rechazos::GRUPO_INVITACION_CADUCADA);
    // Rechazada, no entra; y quien ya está en un grupo no pide entrar.
    let d = e.heroe("Dora");
    e.ok("Dora", Comando::PedirEntrarEnGrupo { heroe: d, nombre: "Ana".into() });
    e.ok("Ana", Comando::ResponderSolicitudGrupo { heroe: a, solicitante: d, si: false });
    assert_eq!(e.grupo_de(d), None);
    assert_eq!(e.no("Cris", Comando::PedirEntrarEnGrupo { heroe: c, nombre: "Ana".into() }), rechazos::GRUPO_YA_EN_GRUPO);
    assert_eq!(e.no("Dora", Comando::PedirEntrarEnGrupo { heroe: d, nombre: "Nadie".into() }), rechazos::GRUPO_NO_CONECTADO);
    e.heroe("Eva");
    assert_eq!(e.no("Dora", Comando::PedirEntrarEnGrupo { heroe: d, nombre: "Eva".into() }), rechazos::GRUPO_NO_EN_GRUPO);
    assert_eq!(e.hechos("grupo.solicitado"), 2);
}

#[test]
fn la_invitacion_y_la_solicitud_caducan_a_los_60_segundos() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (a, b, c) = (e.heroe("Ana"), e.heroe("Beto"), e.heroe("Cris"));
    let g = e.grupo(("Ana", a), &[("Beto", b)]);
    let t = e.n.ahora();
    e.invitar("Ana", a, "Cris");
    e.ok("Cris", Comando::PedirEntrarEnGrupo { heroe: c, nombre: "Ana".into() });
    e.n.avanzar_hasta(t + 59_999);
    assert!(heroe_proyectado(&e.n, c).invitaciones_grupo.len() == 1, "aún vale");
    e.n.avanzar_hasta(t + 60_000);
    assert_eq!(e.no("Cris", Comando::ResponderInvitacionGrupo { heroe: c, grupo: g, si: true }), rechazos::GRUPO_INVITACION_CADUCADA);
    assert_eq!(e.no("Ana", Comando::ResponderSolicitudGrupo { heroe: a, solicitante: c, si: true }), rechazos::GRUPO_INVITACION_CADUCADA);
    // La siguiente orden de grupo aceptada las poda y avisa a quien las veía.
    assert!(!e.n.estado().grupos.invitaciones.is_empty());
    e.ok("Ana", Comando::PasarMandoDelGrupo { heroe: a, miembro: b });
    assert!(e.n.estado().grupos.invitaciones.is_empty() && e.n.estado().grupos.solicitudes.is_empty());
    assert!(heroe_proyectado(&e.n, c).invitaciones_grupo.is_empty());
}

#[test]
fn el_mando_pasa_al_mas_antiguo_y_con_uno_solo_el_grupo_se_deshace() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (a, b, c) = (e.heroe("Ana"), e.heroe("Beto"), e.heroe("Cris"));
    let g = e.grupo(("Ana", a), &[("Beto", b), ("Cris", c)]);
    e.ok("Ana", Comando::PasarMandoDelGrupo { heroe: a, miembro: c });
    assert_eq!(e.grupo_de(a).unwrap().0, c);
    assert_eq!(e.hechos("grupo.mando"), 1);
    // Se va el jefe (Cris): el mando es del que más lleva, que es Ana (entró primero), no Beto.
    e.ok("Cris", Comando::SalirDelGrupo { heroe: c });
    assert_eq!(e.grupo_de(a), Some((a, vec![a, b])));
    assert_eq!(e.hechos("grupo.mando"), 2);
    assert!(e.proyeccion(c, g).unwrap().miembros.len() == 2, "la proyección es del grupo, quien la pide no importa");
    // Con uno solo, se deshace.
    e.ok("Beto", Comando::SalirDelGrupo { heroe: b });
    assert!(e.n.estado().grupos.grupos.is_empty());
    assert_eq!((e.grupo_de(a), e.hechos("grupo.deshecho"), e.hechos("grupo.sale")), (None, 1, 2));
    assert!(e.proyeccion(a, g).is_none());
}

#[test]
fn salir_del_mundo_saca_del_grupo_a_los_dos_y_medio_y_al_cerrar_sesion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (a, b, c, d) = (e.heroe("Ana"), e.heroe("Beto"), e.heroe("Cris"), e.heroe("Dora"));
    e.grupo(("Ana", a), &[("Beto", b), ("Cris", c)]);
    // Una invitación pendiente de Ana a Dora y una solicitud de Dora a... Dora se va con la suya.
    e.invitar("Ana", a, "Dora");
    e.ok("Beto", Comando::Desconectarse { heroe: b });
    e.avanzar(150_000 - 1);
    assert!(e.grupo_de(b).is_some(), "un corte breve no saca a nadie");
    e.avanzar(1);
    assert_eq!(e.grupo_de(b), None);
    assert_eq!(e.grupo_de(a), Some((a, vec![a, c])));
    e.ok("Ana", Comando::CerrarSesion { heroe: a });
    assert!(e.n.estado().grupos.grupos.is_empty(), "Ana se va y Cris se queda sola");
    assert!(e.n.estado().grupos.invitaciones.is_empty(), "su invitación a Dora se fue con ella");
    assert!(heroe_proyectado(&e.n, d).invitaciones_grupo.is_empty());
    let motivos: Vec<_> = e.n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|x| x.codigo == "grupo.sale").map(|x| x.valores[0].1.clone()).collect();
    assert_eq!(motivos.len(), 2);
    assert!(motivos.iter().all(|v| *v == nucleo::Dato::Texto("fuera_del_mundo".into())), "{motivos:?}");
}

#[test]
fn la_entidad_grupo_llega_al_heroe_de_los_miembros_y_se_quita_al_salir() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (a, b, c) = (e.heroe("Ana"), e.heroe("Beto"), e.heroe("Cris"));
    let g = e.grupo(("Ana", a), &[("Beto", b), ("Cris", c)]);
    assert_eq!(audiencia::de(e.n.estado(), Clase::Grupo, g), vec![Ambito::Heroe(a), Ambito::Heroe(b), Ambito::Heroe(c)]);
    let x = e.proyeccion(b, g).unwrap();
    assert_eq!((x.id.as_str(), x.jefe_id.as_str(), x.miembros.len()), (ids::grupo(g).as_str(), ids::heroe(a).as_str(), 3));
    assert_eq!((x.miembros[1].nombre.as_str(), x.miembros[1].nivel, x.miembros[1].plaza_id.clone(), x.miembros[1].batalla_id.clone()), ("Beto", 1, None, None));
    assert_eq!(heroe_proyectado(&e.n, b).grupo_id, Some(ids::grupo(g)));
    // Al salir Cris, el grupo se le quita (`QUITA` por la pertenencia) y el `HEROE` suyo ya no lo nombra.
    e.ok("Cris", Comando::SalirDelGrupo { heroe: c });
    let ultimo = e.n.cambios_desde(0).unwrap().last().unwrap().pertenencias.clone();
    let p = ultimo.iter().find(|p| p.clase == Clase::Grupo && p.id == g).expect("el grupo cambió");
    assert_eq!((p.ahora.clone(), p.quitan.clone()), (vec![Ambito::Heroe(a), Ambito::Heroe(b)], vec![Ambito::Heroe(c)]));
    assert_eq!(heroe_proyectado(&e.n, c).grupo_id, None);
    // Deshecho: se quita a los dos que quedaban.
    e.ok("Beto", Comando::SalirDelGrupo { heroe: b });
    let ultimo = e.n.cambios_desde(0).unwrap().last().unwrap().pertenencias.clone();
    let p = ultimo.iter().find(|p| p.clase == Clase::Grupo && p.id == g).expect("el grupo cambió");
    assert_eq!((p.ahora.is_empty(), p.quitan.clone()), (true, vec![Ambito::Heroe(a), Ambito::Heroe(b)]));
}

#[test]
fn la_foto_guarda_y_recupera_los_grupos_con_sus_invitaciones() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (a, b, c) = (e.heroe("Ana"), e.heroe("Beto"), e.heroe("Cris"));
    e.grupo(("Ana", a), &[("Beto", b)]);
    e.invitar("Ana", a, "Cris");
    e.ok("Cris", Comando::PedirEntrarEnGrupo { heroe: c, nombre: "Ana".into() });
    let guardado = e.n.estado().grupos.clone();
    assert_eq!((guardado.grupos.len(), guardado.invitaciones.len(), guardado.solicitudes.len()), (1, 1, 1));
    let bytes = e.n.estado().serializar();
    let leido = Estado::deserializar(&bytes, &e.n.estado().reglas, &e.n.estado().mundo_hash).unwrap();
    assert_eq!(leido.grupos, guardado);
}

impl E {
    /// Un héroe humano de la Facción `faccion` con su columna personal fuera del campamento 0 (todos en el mismo punto).
    fn en_columna(&mut self, nombre: &str, faccion: u32) -> u64 {
        let h = self.heroe(nombre);
        self.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(faccion) });
        self.ok(nombre, Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: vec![], carga: vec![], politica: militar::columna::Politica::Rechazar, caravana_fundacion: None });
        h
    }
    /// Las columnas de esos héroes marchan juntas a un punto a 40 u del campamento 0, lejos de toda protección de campamento.
    fn lejos(&mut self, m: &M, heroes: &[(&str, u64)]) {
        let destino = comun::real::pisable(&m.0, comun::real::campamento(&m.0, 0), 40_000, 0);
        for &(c, h) in heroes {
            let ejercito = self.columna_de(h);
            self.ok(c, Comando::MarcharA { ejercito, destino });
        }
        self.avanzar(2 * 60 * 60_000);
        for &(_, h) in heroes {
            let col = self.n.ejercito(self.columna_de(h)).unwrap();
            assert!(col.posicion_en(self.n.ahora()).dist(destino) < 2_000, "la columna llegó");
        }
    }
    fn columna_de(&self, h: u64) -> u64 {
        self.n.estado().ejercito_de_heroe(h).expect("va en una columna")
    }
}

/// La explicación de un rechazo.
fn mensaje(r: Respuesta) -> String {
    match r.resultado {
        Resultado::Rechazada { mensaje, .. } => mensaje,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

/// Una escena de guerra en campo abierto: Ana y Cris de la Facción 1, Beto y Dora de la 2 (y quien se añada), con sus columnas juntas y lejos de todo campamento.
fn escena(m: &M, nombres: &[(&str, u32)]) -> (E, Vec<u64>) {
    let mut e = E::con_unity(m, true);
    let heroes: Vec<u64> = nombres.iter().map(|&(c, f)| e.en_columna(c, f)).collect();
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Guerra) });
    let juntos: Vec<(&str, u64)> = nombres.iter().map(|n| n.0).zip(heroes.iter().copied()).collect();
    e.lejos(m, &juntos);
    (e, heroes)
}

#[test]
fn no_se_abre_un_ataque_contra_la_columna_de_un_companero_y_sin_grupo_si() {
    let m = con_mundo!();
    let (mut e, h) = escena(m, &[("Ana", 1), ("Beto", 2), ("Cris", 1), ("Dora", 2)]);
    let (a, b, c, d) = (h[0], h[1], h[2], h[3]);
    e.grupo(("Ana", a), &[("Beto", b)]);
    let ataque = |e: &E, h: u64, contra: u64| Comando::Atacar { heroe: h, objetivo: nucleo::ObjetivoAtaque::Ejercito(e.columna_de(contra)), declara_guerra: false };
    let (ab, ba) = (ataque(&e, a, b), ataque(&e, b, a));
    assert_eq!(e.no("Ana", ab), rechazos::GRUPO_COMPANERO);
    assert_eq!(e.no("Beto", ba), rechazos::GRUPO_COMPANERO);
    assert_eq!(e.n.batallas().count(), 0, "no se abrió nada");
    // Sin grupo, la guerra de siempre.
    let cd = ataque(&e, c, d);
    e.ok("Cris", cd);
    assert_eq!(e.n.batallas().count(), 1);
}

#[test]
fn unirse_a_una_batalla_en_el_bando_contrario_a_un_companero_se_rechaza_y_en_el_mismo_no() {
    let m = con_mundo!();
    let (mut e, h) = escena(m, &[("Cris", 1), ("Dora", 2), ("Eva", 1), ("Fran", 2), ("Gus", 1)]);
    let (c, d, ev, f, g) = (h[0], h[1], h[2], h[3], h[4]);
    // Eva (de la Facción atacante) y Fran (de la defensora) son del grupo de Dora, que será atacada por Cris.
    e.grupo(("Dora", d), &[("Eva", ev), ("Fran", f)]);
    let cd = e.columna_de(d);
    e.ok("Cris", Comando::Atacar { heroe: c, objetivo: nucleo::ObjetivoAtaque::Ejercito(cd), declara_guerra: false });
    let batalla = e.n.batallas().next().expect("se abrió").id;
    let unirse = |heroe: u64, lado: Lado| Comando::UnirseABatalla { heroe, batalla, lado: Some(lado), escuadras: vec![] };
    assert_eq!(e.no("Eva", unirse(ev, Lado::Atacante)), rechazos::GRUPO_COMPANERO_ENFRENTE, "Dora defiende y Eva iría con quien la ataca");
    e.ok("Fran", unirse(f, Lado::Defensor));
    // Quien no es del grupo se une por sus reglas de siempre.
    e.ok("Gus", unirse(g, Lado::Atacante));
}

#[test]
fn aceptar_una_invitacion_o_una_solicitud_con_companeros_enfrentados_se_rechaza() {
    let m = con_mundo!();
    let (mut e, h) = escena(m, &[("Cris", 1), ("Dora", 2), ("Hugo", 1)]);
    let (c, d, hu) = (h[0], h[1], h[2]);
    e.grupo(("Cris", c), &[("Hugo", hu)]);
    e.invitar("Cris", c, "Dora");
    let g = e.n.estado().grupos.invitaciones[0].grupo;
    e.ok("Dora", Comando::PedirEntrarEnGrupo { heroe: d, nombre: "Cris".into() });
    // Hugo ataca a Dora: en bandos contrarios de una batalla viva, y Cris, el jefe que contesta, no combate.
    let cd = e.columna_de(d);
    e.ok("Hugo", Comando::Atacar { heroe: hu, objetivo: nucleo::ObjetivoAtaque::Ejercito(cd), declara_guerra: false });
    assert_eq!(e.no("Cris", Comando::ResponderSolicitudGrupo { heroe: c, solicitante: d, si: true }), rechazos::GRUPO_COMPANERO_ENFRENTE);
    // Quien combate no contesta invitaciones (la batalla lo impide antes); como administración sí se llega a la regla del grupo.
    assert_eq!(e.no("Dora", Comando::ResponderInvitacionGrupo { heroe: d, grupo: g, si: true }), rechazos::BATALLA_BLOQUEADO);
    assert_eq!(e.no("admin", Comando::ResponderInvitacionGrupo { heroe: d, grupo: g, si: true }), rechazos::GRUPO_COMPANERO_ENFRENTE);
    assert_eq!(e.grupo_de(d), None);
}

#[test]
fn invitar_a_quien_te_bloquea_y_pedir_entrar_donde_te_bloquea_el_jefe_dicen_lo_mismo_que_no_conectado() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (a, b, c) = (e.heroe("Ana"), e.heroe("Beto"), e.heroe("Cris"));
    e.grupo(("Ana", a), &[("Beto", b)]);
    e.ok("Cris", Comando::Bloquear { heroe: c, nombre: "Ana".into() });
    e.ok("Ana", Comando::Bloquear { heroe: a, nombre: "Cris".into() });
    let ausente = mensaje(e.ord("Ana", Comando::InvitarAGrupo { heroe: a, nombre: "Nadie".into() }));
    // Ana invita a Cris, que la tiene bloqueada.
    let r = e.ord("Ana", Comando::InvitarAGrupo { heroe: a, nombre: "Cris".into() });
    assert!(matches!(&r.resultado, Resultado::Rechazada { codigo, .. } if *codigo == rechazos::GRUPO_NO_CONECTADO), "{r:?}");
    assert_eq!(mensaje(r), ausente);
    // Cris pide entrar en el grupo de Ana, tanto por el nombre del jefe como por el de otro miembro.
    for nombre in ["Ana", "Beto"] {
        let r = e.ord("Cris", Comando::PedirEntrarEnGrupo { heroe: c, nombre: nombre.into() });
        assert!(matches!(&r.resultado, Resultado::Rechazada { codigo, .. } if *codigo == rechazos::GRUPO_NO_CONECTADO), "{nombre}: {r:?}");
        assert_eq!(mensaje(r), ausente);
    }
    assert!(e.n.estado().grupos.invitaciones.is_empty() && e.n.estado().grupos.solicitudes.is_empty());
}

#[test]
fn estar_en_un_grupo_suma_un_10_por_ciento_fijo_de_experiencia_al_cerrar_una_batalla_de_unity() {
    let m = con_mundo!();
    let (mut e, h) = escena(m, &[("Cris", 1), ("Dora", 2), ("Hugo", 1), ("Gus", 1)]);
    let (c, d, hu, g) = (h[0], h[1], h[2], h[3]);
    e.grupo(("Cris", c), &[("Hugo", hu), ("Gus", g)]);
    let cd = e.columna_de(d);
    e.ok("Cris", Comando::Atacar { heroe: c, objetivo: nucleo::ObjetivoAtaque::Ejercito(cd), declara_guerra: false });
    let id = e.n.batallas().next().expect("se abrió").id;
    for (cuenta, heroe) in [("Hugo", hu), ("Gus", g)] {
        e.ok(cuenta, Comando::UnirseABatalla { heroe, batalla: id, lado: Some(Lado::Atacante), escuadras: vec![] });
    }
    // El servidor de batalla la juega y gana el ataque.
    let revision = e.n.batalla(id).unwrap().ticket.revision;
    let asignacion = Asignacion {
        intento: "a1".into(),
        servidor: "ignorado".into(),
        revision,
        instancia: Instancia { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() },
        tokens: h.iter().map(|&heroe| Token { heroe, token: format!("t{heroe}"), expira_en: 9_999_999 }).collect(),
    };
    let t = e.n.ahora();
    let msg = |e: &mut E, i: &str, comando| e.n.aplicar_en(t, Peticion::de_servidor_de_batalla("srv", i, comando));
    assert!(msg(&mut e, "as", Comando::RegistrarAsignacion { batalla: id, asignacion }).aceptada());
    assert!(msg(&mut e, "in", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }).aceptada());
    let b = e.n.batalla(id).unwrap();
    let resultado = ResultadoDeBatalla {
        resultado_id: "res".into(),
        revision,
        intento: "a1".into(),
        inicio: t,
        fin: t + 60_000,
        ganador: Lado::Atacante,
        razon: Razon::ObjetivosCapturados,
        objetivos: comun::objetivos_de_batalla(&b, Lado::Atacante),
        por_escuadra: vec![],
        por_heroe: b.heroes_que_combaten().map(|heroe| ResultadoHeroe { heroe, participo: true, sobrevivio_al_cierre: true, derrotado: None }).collect(),
        version_servidor: "v1".into(),
        carros_perdidos: vec![],
        empate: false,
    };
    assert!(msg(&mut e, "res", Comando::AplicarResultado { batalla: id, resultado }).aceptada());
    let xp = |h: u64| e.n.heroe(h).unwrap().heroe.experiencia;
    // Ganar da 4 puntos: Cris, Hugo y Gus, un grupo de tres, 4,4 cada uno (el +10 % no crece con el grupo); Dora perdió y no tiene grupo.
    assert_eq!((xp(c), xp(hu), xp(g), xp(d)), (4_400, 4_400, 4_400, 2_000));
}

/// Ana (F1) y Beto (F2) en un grupo, cada uno en su columna: la de Beto, lejos de la de Ana, junto a una plaza de F3 y una columna de F3; una plaza de F2 lejos de todo. Devuelve el núcleo, los
/// héroes, esa plaza de F3, su columna y la plaza de F2.
fn con_columnas_lejos(m: &M) -> (E, u64, u64, u64, u64, u64) {
    con_columnas_lejos_y_muestreo(m, Ajustes::default().muestreo_ms)
}

fn con_columnas_lejos_y_muestreo(m: &M, muestreo_ms: i64) -> (E, u64, u64, u64, u64, u64) {
    let mut e = E::con_muestreo(m, false, muestreo_ms);
    let (a, b) = (e.heroe("Ana"), e.heroe("Beto"));
    let t = e.n.ahora();
    for (h, f) in [(a, 1), (b, 2)] {
        e.n.aplicar_en(t, Peticion::nueva("admin", &format!("f{h}"), Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(f) }).de_admin());
    }
    let c0 = campamento(&m.0, 0);
    let p3 = fundable_cerca(&e.n, c0, 120_000, 0, 3);
    let plaza3 = fundar(&mut e.n, "f3", 3, p3);
    let p2 = fundable_cerca(&e.n, c0, 260_000, 0, 2);
    let plaza2 = fundar(&mut e.n, "f2", 2, p2);
    let salida = |h| Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None };
    e.ok("Ana", salida(a));
    let col_b = e.ok("Beto", salida(b)).creadas[0];
    e.grupo(("Ana", a), &[("Beto", b)]);
    let destino = en_tierra(&m.0, p3, 12_000, 0);
    e.ok("Beto", Comando::MarcharA { ejercito: col_b, destino });
    let fin = e.n.ejercito(col_b).unwrap().plan.fin().expect("marcha");
    e.n.avanzar_hasta(fin);
    let col_f3 = e.n.crear_ejercito(e.n.ahora(), "nora", 3, en_tierra(&m.0, destino, 0, 4_000), 500, 100_000).unwrap();
    (e, a, b, plaza3, col_f3, plaza2)
}

fn lo_que_ve(n: &Nucleo, h: u64, p: Perspectiva) -> std::collections::BTreeSet<(i32, u64)> {
    let rect = vision::Rect { min: base::Punto::new(0, 0), max: base::Punto::new(2_667_000, 2_000_000) };
    Mirada::de(n, p).contenido(Some(h), rect, &Default::default()).into_iter().map(|x| x.clave).collect()
}

#[test]
fn el_grupo_ve_por_la_columna_del_companero_y_al_salir_deja_de_verla() {
    let m = con_mundo!();
    let (mut e, a, b, plaza3, col_f3, plaza2) = con_columnas_lejos(m);
    let plaza = |id: u64| (pb::TipoEntidad::Asentamiento as i32, id);
    let columna = |id: u64| (pb::TipoEntidad::Ejercito as i32, id);
    let con_grupo = Perspectiva::Grupo { faccion: Some(1), heroe: a };
    let vista = lo_que_ve(&e.n, a, con_grupo);
    assert!(vista.contains(&plaza(plaza3)) && vista.contains(&columna(col_f3)), "ve lo que rodea a la columna de Beto: {vista:?}");
    assert!(!vista.contains(&plaza(plaza2)), "no ve las plazas de la Facción de Beto");
    let sin = lo_que_ve(&e.n, a, Perspectiva::Faccion(1));
    assert!(!sin.contains(&plaza(plaza3)) && !sin.contains(&columna(col_f3)), "sin grupo, lo de siempre: {sin:?}");
    // Beto, por su Facción, sigue viendo su plaza.
    assert!(lo_que_ve(&e.n, b, Perspectiva::Grupo { faccion: Some(2), heroe: b }).contains(&plaza(plaza2)));
    // Lo visto por Beto no queda en la memoria de la Facción de Ana: ni la ficha de la plaza de F3 ni su celda explorada.
    let mem = &e.n.estado().memoria;
    let p3 = e.n.estado().asentamientos[&plaza3].posicion;
    assert!(mem.fichas.get(&1).is_none_or(|f| !f.contains_key(&nucleo::memoria::Sitio::Plaza(plaza3))), "sin ficha");
    assert!(!mem.exploracion.get(&1).is_some_and(|x| x.explorado_en(p3)), "sin exploración");
    assert!(mem.fichas[&2].contains_key(&nucleo::memoria::Sitio::Plaza(plaza3)), "Beto sí la recuerda: la prueba ve algo que recordar");
    // Al salir Beto del grupo, Ana deja de verlo.
    e.ok("Beto", Comando::SalirDelGrupo { heroe: b });
    let fuera = lo_que_ve(&e.n, a, con_grupo);
    assert!(!fuera.contains(&plaza(plaza3)) && !fuera.contains(&columna(col_f3)), "{fuera:?}");
}

#[test]
fn retirar_una_invitacion_o_una_solicitud_la_quita_de_lo_que_ve_quien_la_tenia() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (a, b, c, d, f) = (e.heroe("Ana"), e.heroe("Beto"), e.heroe("Cris"), e.heroe("Dora"), e.heroe("Eli"));
    let g = e.grupo(("Ana", a), &[("Beto", b)]);
    let tocados = |e: &E, clase: Clase| -> Vec<u64> { e.n.cambios_desde(0).unwrap().last().unwrap().pertenencias.iter().filter(|p| p.clase == clase).map(|p| p.id).collect() };
    // Ana invita a Cris y se va del grupo: la invitación deja de valer y el `HEROE` de Cris se pone al día.
    e.invitar("Ana", a, "Cris");
    e.ok("Ana", Comando::SalirDelGrupo { heroe: a });
    assert!(heroe_proyectado(&e.n, c).invitaciones_grupo.is_empty());
    assert!(tocados(&e, Clase::Heroe).contains(&c), "el héroe de Cris se toca");
    // Dora pide entrar en el grupo de Beto y entra en el de Eli: su solicitud se quita del grupo de Beto, que lo ve su jefe.
    let g2 = e.grupo(("Beto", b), &[("Ana", a)]);
    e.ok("Dora", Comando::PedirEntrarEnGrupo { heroe: d, nombre: "Beto".into() });
    assert_eq!(e.proyeccion(b, g2).unwrap().solicitudes.len(), 1);
    e.invitar("Eli", f, "Dora");
    let gi = e.n.estado().grupos.invitaciones.iter().find(|i| i.para == d).unwrap().grupo;
    e.ok("Dora", Comando::ResponderInvitacionGrupo { heroe: d, grupo: gi, si: true });
    assert!(e.proyeccion(b, g2).unwrap().solicitudes.is_empty());
    assert!(tocados(&e, Clase::Grupo).contains(&g2), "el grupo de Beto se toca");
    let _ = g;
}

#[test]
#[ignore = "requiere el mundo acordado"]
fn vis_01_el_grupo_no_registra_contacto_para_la_faccion() {
    let m = comun::real::mundo().expect("mundo acordado");
    let (mut e, a, _, _, id, _) = con_columnas_lejos_y_muestreo(m, 250);
    e.avanzar(500);
    let clave = (pb::TipoEntidad::Ejercito as i32, id);
    assert!(lo_que_ve(&e.n, a, Perspectiva::Grupo { faccion: Some(1), heroe: a }).contains(&clave));
    assert!(!lo_que_ve(&e.n, a, Perspectiva::Faccion(1)).contains(&clave));
    assert!(e.n.estado().contactos_vision.contains(&(2, 3)));
    assert!(!e.n.estado().contactos_vision.contains(&(1, 3)));
}
