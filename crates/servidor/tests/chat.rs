//! La centralita del chat: con sesiones falsas (el canal de difusión de cada una) y, al final, con el servidor real.

use std::time::Duration;

use contrato::v1::{mensaje_de_servidor as ms, CanalChat, Dicho, Hablar, PedirFicha, TipoCliente};
use servidor::{
    prueba::{hola, AutenticadorDePrueba, ClientePrueba, NucleoFalso},
    servir, Centralita, Config, Difusion, FichaDeChat, LimitesChat, Lugar, RelojCompartido, Sitio,
};
use tokio::sync::mpsc;

/// Una sesión falsa: el canal por el que la centralita le entrega (el `tx` se guarda para que siga abierto).
struct S {
    id: u64,
    _tx: mpsc::Sender<Difusion>,
    rx: mpsc::Receiver<Difusion>,
}

struct Banco {
    c: Centralita,
    sesiones: u64,
    barrera: S,
}

fn alta(c: &Centralita, id: u64, rol: TipoCliente) -> S {
    let (tx, rx) = mpsc::channel(64);
    c.alta(id, rol, tx.downgrade());
    S { id, _tx: tx, rx }
}

fn ficha(heroe: u64, nombre: &str, lugar: Lugar) -> FichaDeChat {
    FichaDeChat { heroe, nombre: nombre.into(), nivel: heroe as u32, faccion: None, lugar, grupo: None, amigos: vec![], bloqueados: vec![] }
}

fn con_faccion(mut f: FichaDeChat, id: u64) -> FichaDeChat {
    f.faccion = Some((id, format!("Faccion{id}")));
    f
}

impl Banco {
    fn nuevo(limites: LimitesChat) -> Banco {
        let c = Centralita::arrancar(limites);
        let barrera = alta(&c, 1_000_000, TipoCliente::ClienteUnity);
        c.ficha(barrera.id, Some(ficha(999_999, "barrera", Lugar::Region(15))));
        Banco { c, sesiones: 0, barrera }
    }

    /// Una sesión Unity con su ficha.
    fn entra(&mut self, f: FichaDeChat) -> S {
        self.sesiones += 1;
        let s = alta(&self.c, self.sesiones, TipoCliente::ClienteUnity);
        self.c.ficha(s.id, Some(f));
        s
    }

    /// Espera a que la centralita haya atendido todo lo anterior (la barrera pregunta por alguien que no existe) y vacía la barrera.
    async fn sincronizar(&mut self) {
        self.c.pedir_ficha(self.barrera.id, "heroe-0".into());
        while let Some(d) = tokio::time::timeout(Duration::from_secs(5), self.barrera.rx.recv()).await.expect("la centralita no contesta") {
            if matches!(d, Difusion::ChatRechazado(_)) {
                return;
            }
        }
    }

    /// Todo lo que le han entregado a `s` hasta ahora.
    async fn recibido(&mut self, s: &mut S) -> Vec<Difusion> {
        self.sincronizar().await;
        let mut v = Vec::new();
        while let Ok(d) = s.rx.try_recv() {
            v.push(d);
        }
        v
    }

    /// Lo mismo, sin los avisos de amigos de la entrada.
    async fn chat(&mut self, s: &mut S) -> Vec<Difusion> {
        let mut v = self.recibido(s).await;
        v.retain(|d| !matches!(d, Difusion::Amigos(_)));
        v
    }
}

fn hablar(canal: CanalChat, texto: &str) -> Hablar {
    Hablar { canal: canal as i32, destino_heroe_id: String::new(), texto: texto.into() }
}

fn privado(destino: u64, texto: &str) -> Hablar {
    Hablar { destino_heroe_id: format!("heroe-{destino}"), ..hablar(CanalChat::CanalPrivado, texto) }
}

fn dicho(v: &[Difusion]) -> Vec<&Dicho> {
    v.iter().filter_map(|d| if let Difusion::Dicho(x) = d { Some(x) } else { None }).collect()
}

/// El código del único rechazo que hay en `v`.
fn rechazo(v: &[Difusion]) -> &str {
    match v {
        [Difusion::ChatRechazado(r)] => &r.codigo,
        _ => panic!("se esperaba un solo ChatRechazado, hay {v:?}"),
    }
}

fn texto(v: &[Difusion]) -> Vec<&str> {
    dicho(v).iter().map(|d| d.texto.as_str()).collect()
}

/// Un mundo pequeño: región 3 (ana, beto, cris), región 4 (dani), plaza 7 (eva, fito), plaza 8 (gus), batalla 1 (h8 y h9 en el lado 0, h10 en el 1) y batalla 2 (h11).
struct Mundo {
    ana: S,
    beto: S,
    cris: S,
    dani: S,
    eva: S,
    fito: S,
    gus: S,
    b8: S,
    b9: S,
    b10: S,
    b11: S,
}

fn mundo(b: &mut Banco) -> Mundo {
    let mut ana = con_faccion(ficha(1, "Ana", Lugar::Region(3)), 10);
    ana.grupo = Some(100);
    let mut beto = con_faccion(ficha(2, "Beto", Lugar::Region(3)), 10);
    beto.grupo = Some(100);
    let batalla = |batalla, lado| Lugar::Batalla { batalla, lado };
    Mundo {
        ana: b.entra(ana),
        beto: b.entra(beto),
        cris: b.entra(con_faccion(ficha(3, "Cris", Lugar::Region(3)), 11)),
        dani: b.entra(ficha(4, "Dani", Lugar::Region(4))),
        eva: b.entra(con_faccion(ficha(5, "Eva", Lugar::Dentro(Sitio::Plaza(7))), 10)),
        fito: b.entra(ficha(6, "Fito", Lugar::Dentro(Sitio::Plaza(7)))),
        gus: b.entra(ficha(7, "Gus", Lugar::Dentro(Sitio::Plaza(8)))),
        b8: b.entra(con_faccion(ficha(8, "H8", batalla(1, 0)), 10)),
        b9: b.entra(ficha(9, "H9", batalla(1, 0))),
        b10: b.entra(ficha(10, "H10", batalla(1, 1))),
        b11: b.entra(ficha(11, "H11", batalla(2, 0))),
    }
}

impl Mundo {
    /// Quién ha recibido algo, por nombre, y qué.
    async fn oyentes(&mut self, b: &mut Banco) -> Vec<(&'static str, Vec<String>)> {
        let mut r = Vec::new();
        for (n, s) in [
            ("ana", &mut self.ana),
            ("beto", &mut self.beto),
            ("cris", &mut self.cris),
            ("dani", &mut self.dani),
            ("eva", &mut self.eva),
            ("fito", &mut self.fito),
            ("gus", &mut self.gus),
            ("b8", &mut self.b8),
            ("b9", &mut self.b9),
            ("b10", &mut self.b10),
            ("b11", &mut self.b11),
        ] {
            let v = b.chat(s).await;
            if !v.is_empty() {
                r.push((n, dicho(&v).iter().map(|d| d.texto.clone()).collect()));
            }
        }
        r
    }
}

fn quienes(o: &[(&'static str, Vec<String>)]) -> Vec<&'static str> {
    o.iter().map(|(n, _)| *n).collect()
}

#[tokio::test]
async fn region_llega_a_la_region() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut m = mundo(&mut b);
    b.c.hablar(m.ana.id, hablar(CanalChat::CanalRegion, "hola"));
    let o = m.oyentes(&mut b).await;
    assert_eq!(quienes(&o), ["ana", "beto", "cris"], "ni otra región, ni plazas, ni batallas");
    let v = b.recibido(&mut m.ana).await;
    assert!(v.is_empty(), "ya se vació");
    b.c.hablar(m.ana.id, hablar(CanalChat::CanalRegion, "otra"));
    let v = b.chat(&mut m.beto).await;
    let d = dicho(&v)[0];
    assert_eq!((d.canal, d.autor_heroe_id.as_str(), d.autor_nombre.as_str(), d.texto.as_str(), d.destino_heroe_id.as_str()), (CanalChat::CanalRegion as i32, "heroe-1", "Ana", "otra", ""));
    assert!(d.hora_ms > 0);
}

#[tokio::test]
async fn plaza_solo_dentro_de_la_plaza() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut m = mundo(&mut b);
    b.c.hablar(m.eva.id, hablar(CanalChat::CanalPlaza, "en la plaza"));
    assert_eq!(quienes(&m.oyentes(&mut b).await), ["eva", "fito"]);
}

#[tokio::test]
async fn el_canal_de_dentro_es_de_cada_sitio_tambien_campamento_pueblo_y_avanzada() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut m = mundo(&mut b);
    // el campamento 7 no es la plaza 7 (de Eva y Fito)
    let mut ia = b.entra(ficha(20, "Ia", Lugar::Dentro(Sitio::Campamento(7))));
    let mut jon = b.entra(ficha(21, "Jon", Lugar::Dentro(Sitio::Campamento(7))));
    let mut kai = b.entra(ficha(22, "Kai", Lugar::Dentro(Sitio::Pueblo(7))));
    let mut leo = b.entra(ficha(23, "Leo", Lugar::Dentro(Sitio::Avanzada(7))));
    b.c.hablar(ia.id, hablar(CanalChat::CanalPlaza, "en el campamento"));
    assert!(m.oyentes(&mut b).await.is_empty());
    let oyen = [(&mut ia, "ia"), (&mut jon, "jon"), (&mut kai, "kai"), (&mut leo, "leo")];
    let mut r = vec![];
    for (s, n) in oyen {
        if !b.chat(s).await.is_empty() {
            r.push(n);
        }
    }
    assert_eq!(r, ["ia", "jon"]);
    // y dentro no se habla en la región
    b.c.hablar(kai.id, hablar(CanalChat::CanalRegion, "fuera"));
    assert!(m.oyentes(&mut b).await.is_empty());
}

#[tokio::test]
async fn region_y_plaza_se_excluyen_y_batalla_quita_region_y_plaza() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut m = mundo(&mut b);
    for (quien, canal) in [(m.ana.id, CanalChat::CanalPlaza), (m.eva.id, CanalChat::CanalRegion), (m.b8.id, CanalChat::CanalRegion), (m.b8.id, CanalChat::CanalPlaza), (m.ana.id, CanalChat::CanalBatalla), (m.ana.id, CanalChat::CanalBando)] {
        b.c.hablar(quien, hablar(canal, "no vale"));
    }
    b.sincronizar().await;
    let mut sin_canal = 0;
    for s in [&mut m.ana, &mut m.eva, &mut m.b8] {
        let v = b.chat(s).await;
        assert!(v.iter().all(|d| matches!(d, Difusion::ChatRechazado(r) if r.codigo == "chat.sin_canal")), "{v:?}");
        sin_canal += v.len();
    }
    assert_eq!(sin_canal, 6);
    assert!(m.oyentes(&mut b).await.is_empty());
}

#[tokio::test]
async fn faccion_y_grupo() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut m = mundo(&mut b);
    b.c.hablar(m.ana.id, hablar(CanalChat::CanalFaccion, "romanos"));
    assert_eq!(quienes(&m.oyentes(&mut b).await), ["ana", "beto", "eva", "b8"], "la Facción 10, esté donde esté");
    b.c.hablar(m.ana.id, hablar(CanalChat::CanalGrupo, "grupo"));
    assert_eq!(quienes(&m.oyentes(&mut b).await), ["ana", "beto"]);
    // Sin Facción o sin grupo no hay canal.
    b.c.hablar(m.dani.id, hablar(CanalChat::CanalFaccion, "x"));
    b.c.hablar(m.cris.id, hablar(CanalChat::CanalGrupo, "x"));
    let v = b.chat(&mut m.dani).await;
    assert_eq!(rechazo(&v), "chat.sin_canal");
    let v = b.chat(&mut m.cris).await;
    assert_eq!(rechazo(&v), "chat.sin_canal");
}

#[tokio::test]
async fn batalla_y_bando() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut m = mundo(&mut b);
    b.c.hablar(m.b8.id, hablar(CanalChat::CanalBatalla, "a todos"));
    assert_eq!(quienes(&m.oyentes(&mut b).await), ["b8", "b9", "b10"], "los dos bandos de la batalla 1");
    b.c.hablar(m.b8.id, hablar(CanalChat::CanalBando, "al bando"));
    assert_eq!(quienes(&m.oyentes(&mut b).await), ["b8", "b9"], "solo su bando");
}

#[tokio::test]
async fn privado_a_quien_toca_y_eco_al_que_habla() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut m = mundo(&mut b);
    b.c.hablar(m.ana.id, privado(4, "psst"));
    let o = m.oyentes(&mut b).await;
    assert_eq!(o, [("ana", vec!["psst".to_owned()]), ("dani", vec!["psst".to_owned()])], "el destino, esté donde esté, y el que habla");
    b.c.hablar(m.ana.id, privado(4, "otra"));
    let v = b.chat(&mut m.dani).await;
    let d = dicho(&v)[0];
    assert_eq!((d.canal, d.autor_heroe_id.as_str(), d.destino_heroe_id.as_str()), (CanalChat::CanalPrivado as i32, "heroe-1", "heroe-4"));
}

#[tokio::test]
async fn bloqueados_en_los_dos_sentidos_y_privado_con_el_mismo_rechazo() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut cris = ficha(3, "Cris", Lugar::Region(3));
    cris.bloqueados = vec![1];
    let mut ana = b.entra(ficha(1, "Ana", Lugar::Region(3)));
    let mut cris = b.entra(cris);
    let mut beto = b.entra(ficha(2, "Beto", Lugar::Region(3)));
    // Cris bloqueó a Ana: ni lo que dice Ana le llega a Cris ni lo que dice Cris a Ana.
    b.c.hablar(ana.id, hablar(CanalChat::CanalRegion, "de ana"));
    b.c.hablar(cris.id, hablar(CanalChat::CanalRegion, "de cris"));
    assert_eq!(texto(&b.chat(&mut ana).await), ["de ana"]);
    assert_eq!(texto(&b.chat(&mut cris).await), ["de cris"]);
    assert_eq!(texto(&b.chat(&mut beto).await), ["de ana", "de cris"]);
    // Privados: a quien te bloqueó, a quien bloqueaste y a quien no está contestan igual.
    b.c.hablar(ana.id, privado(3, "x"));
    b.c.hablar(cris.id, privado(1, "x"));
    b.c.hablar(ana.id, privado(99, "x"));
    let v = b.chat(&mut ana).await;
    let r: Vec<_> = v.iter().map(|d| match d { Difusion::ChatRechazado(r) => (r.codigo.as_str(), r.mensaje.as_str()), _ => panic!("{d:?}") }).collect();
    assert_eq!(r.len(), 2);
    assert_eq!(r[0], r[1], "mismo código y mismo texto");
    assert_eq!(r[0].0, "chat.no_conectado");
    let v = b.chat(&mut cris).await;
    assert_eq!(rechazo(&v), "chat.no_conectado");
    assert!(b.chat(&mut beto).await.is_empty());
}

#[tokio::test]
async fn largo_y_una_sola_linea() {
    let mut b = Banco::nuevo(LimitesChat { largo_maximo: 200, ..LimitesChat::default() });
    let mut ana = b.entra(ficha(1, "Ana", Lugar::Region(3)));
    for t in ["ñ".repeat(200), "  con espacios  ".into(), "a".repeat(201), "uno\ndos".into(), "uno\rdos".into(), "   ".into(), String::new()] {
        b.c.hablar(ana.id, hablar(CanalChat::CanalRegion, &t));
    }
    let v = b.chat(&mut ana).await;
    let ok: Vec<_> = dicho(&v).iter().map(|d| d.texto.chars().count()).collect();
    assert_eq!(ok, [200, "con espacios".len()], "200 caracteres (400 bytes) valen; los espacios de los extremos se recortan");
    let codigos: Vec<_> = v.iter().filter_map(|d| if let Difusion::ChatRechazado(r) = d { Some(r.codigo.as_str()) } else { None }).collect();
    assert_eq!(codigos, ["chat.demasiado_largo", "chat.texto_invalido", "chat.texto_invalido", "chat.texto_invalido", "chat.texto_invalido"]);
}

#[tokio::test]
async fn ritmo_con_la_region_aparte() {
    let mut b = Banco::nuevo(LimitesChat { largo_maximo: 200, por_s: 0.0, rafaga: 2.0, region_por_s: 0.0, region_rafaga: 1.0 });
    let mut ana = b.entra(con_faccion(ficha(1, "Ana", Lugar::Region(3)), 10));
    for i in 0..3 {
        b.c.hablar(ana.id, hablar(CanalChat::CanalFaccion, &format!("f{i}")));
    }
    let v = b.chat(&mut ana).await;
    assert_eq!(texto(&v), ["f0", "f1"]);
    assert!(matches!(&v[2], Difusion::ChatRechazado(r) if r.codigo == "chat.demasiado_rapido"));
    // La ráfaga general gastada no quita el cubo de la región, que es de uno.
    b.c.hablar(ana.id, hablar(CanalChat::CanalRegion, "r0"));
    b.c.hablar(ana.id, hablar(CanalChat::CanalRegion, "r1"));
    let v = b.chat(&mut ana).await;
    assert_eq!(texto(&v), ["r0"]);
    assert!(matches!(&v[1], Difusion::ChatRechazado(r) if r.codigo == "chat.demasiado_rapido"));
    // Lo rechazado por otra causa no gasta ficha: dos rechazos por largo y el cubo sigue intacto.
    let mut c = b.entra(ficha(2, "Beto", Lugar::Region(9)));
    for _ in 0..3 {
        b.c.hablar(c.id, hablar(CanalChat::CanalPlaza, "sin canal"));
    }
    b.c.hablar(c.id, hablar(CanalChat::CanalRegion, "ok"));
    let v = b.chat(&mut c).await;
    assert_eq!(texto(&v), ["ok"]);
}

#[tokio::test]
async fn bots_y_administracion_no_hablan_ni_oyen() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut ana = b.entra(ficha(1, "Ana", Lugar::Region(3)));
    for rol in [TipoCliente::ClienteBot, TipoCliente::ClienteAdminWeb] {
        let mut bot = alta(&b.c, 500 + rol as u64, rol);
        b.c.ficha(bot.id, Some(ficha(50, "Robot", Lugar::Region(3))));
        b.c.hablar(bot.id, hablar(CanalChat::CanalRegion, "soy un bot"));
        b.c.hablar(ana.id, hablar(CanalChat::CanalRegion, "hola bot"));
        b.c.hablar(ana.id, privado(50, "privado al bot"));
        assert_eq!(rechazo(&b.chat(&mut bot).await), "chat.sin_canal", "no habla");
        let v = b.chat(&mut ana).await;
        assert_eq!(texto(&v), ["hola bot"], "no se oye al bot");
        assert!(matches!(&v[1], Difusion::ChatRechazado(r) if r.codigo == "chat.no_conectado"), "no se le puede escribir: {v:?}");
    }
}

fn amigos(v: &[Difusion]) -> Vec<(Vec<&str>, Vec<&str>)> {
    v.iter().filter_map(|d| if let Difusion::Amigos(a) = d { Some((a.conectados.iter().map(String::as_str).collect(), a.desconectados.iter().map(String::as_str).collect())) } else { None }).collect()
}

#[tokio::test]
async fn amigos_conectados_al_entrar_y_al_salir() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let con_amigos = |h, n: &str, a: &[u64]| FichaDeChat { amigos: a.to_vec(), ..ficha(h, n, Lugar::Region(1)) };
    let mut ana = b.entra(con_amigos(1, "Ana", &[2, 3]));
    assert_eq!(amigos(&b.recibido(&mut ana).await), [(vec![], vec![])], "al entrar llega la lista, aunque esté vacía");
    // Beto entra: él recibe a Ana y Ana recibe a Beto.
    let mut beto = b.entra(con_amigos(2, "Beto", &[1]));
    assert_eq!(amigos(&b.recibido(&mut beto).await), [(vec!["heroe-1"], vec![])]);
    assert_eq!(amigos(&b.recibido(&mut ana).await), [(vec!["heroe-2"], vec![])]);
    // Una segunda sesión de Beto cuenta como una: Ana no se entera, y la nueva recibe la lista.
    let mut beto2 = b.entra(con_amigos(2, "Beto", &[1]));
    assert_eq!(amigos(&b.recibido(&mut beto2).await), [(vec!["heroe-1"], vec![])]);
    assert!(amigos(&b.recibido(&mut ana).await).is_empty());
    b.c.baja(beto.id);
    assert!(amigos(&b.recibido(&mut ana).await).is_empty(), "le queda una sesión");
    // La última sesión de Beto se va: Ana lo ve desconectado. Dani, que no es su amigo, no sabe nada.
    let mut dani = b.entra(ficha(4, "Dani", Lugar::Region(1)));
    b.recibido(&mut dani).await;
    b.c.ficha(beto2.id, None);
    assert_eq!(amigos(&b.recibido(&mut ana).await), [(vec![], vec!["heroe-2"])]);
    assert!(amigos(&b.recibido(&mut dani).await).is_empty());
    // Cris entra: Ana la ve.
    let _cris = b.entra(con_amigos(3, "Cris", &[1]));
    assert_eq!(amigos(&b.recibido(&mut ana).await), [(vec!["heroe-3"], vec![])]);
    // Ana cambia su lista (quita a Cris): recibe el cambio.
    b.c.ficha(ana.id, Some(con_amigos(1, "Ana", &[2])));
    assert_eq!(amigos(&b.recibido(&mut ana).await), [(vec![], vec!["heroe-3"])]);
}

#[tokio::test]
async fn ficha_de_un_heroe_conectado() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut ana = b.entra(ficha(1, "Ana", Lugar::Region(3)));
    let _cris = b.entra(con_faccion(ficha(3, "Cris", Lugar::Region(3)), 11));
    let _dani = b.entra(ficha(4, "Dani", Lugar::Region(3)));
    let mut bloqueador = ficha(5, "Eva", Lugar::Region(3));
    bloqueador.bloqueados = vec![1];
    let _eva = b.entra(bloqueador);
    for h in ["heroe-3", "heroe-4", "heroe-99", "heroe-5", "basura"] {
        b.c.pedir_ficha(ana.id, h.into());
    }
    let v = b.chat(&mut ana).await;
    let f: Vec<_> = v.iter().map(|d| match d { Difusion::Ficha(f) => (f.heroe_id.as_str(), f.nombre.as_str(), f.nivel, f.faccion_nombre.as_str()), Difusion::ChatRechazado(r) => (r.codigo.as_str(), "", 0, ""), _ => panic!() }).collect();
    assert_eq!(f, [("heroe-3", "Cris", 3, "Faccion11"), ("heroe-4", "Dani", 4, ""), ("chat.no_conectado", "", 0, ""), ("chat.no_conectado", "", 0, ""), ("chat.no_conectado", "", 0, "")]);
}

#[tokio::test]
async fn sin_ficha_o_de_baja_no_se_esta() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut ana = b.entra(ficha(1, "Ana", Lugar::Region(3)));
    let mut cris = b.entra(ficha(3, "Cris", Lugar::Region(3)));
    b.c.ficha(cris.id, None);
    b.c.hablar(ana.id, privado(3, "x"));
    b.c.hablar(ana.id, hablar(CanalChat::CanalRegion, "x"));
    assert_eq!(rechazo(&b.chat(&mut ana).await[..1]), "chat.no_conectado", "sin ficha no está en el mundo");
    assert!(b.chat(&mut cris).await.is_empty());
    b.c.hablar(cris.id, hablar(CanalChat::CanalRegion, "x"));
    assert_eq!(rechazo(&b.chat(&mut cris).await), "chat.sin_canal");
    // Con la baja de la sesión tampoco.
    let dani = b.entra(ficha(4, "Dani", Lugar::Region(3)));
    b.c.baja(dani.id);
    b.c.hablar(ana.id, privado(4, "x"));
    let v = b.chat(&mut ana).await;
    assert_eq!(v.iter().filter(|d| matches!(d, Difusion::ChatRechazado(r) if r.codigo == "chat.no_conectado")).count(), 1);
}

/// Un canal lleno pierde el mensaje sin molestar a nadie más.
#[tokio::test]
async fn canal_lleno_pierde_el_mensaje() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let (tx, mut rx) = mpsc::channel(1);
    b.c.alta(77, TipoCliente::ClienteUnity, tx.downgrade());
    b.c.ficha(77, Some(ficha(7, "Lento", Lugar::Region(3))));
    let mut ana = b.entra(ficha(1, "Ana", Lugar::Region(3)));
    for i in 0..3 {
        b.c.hablar(ana.id, hablar(CanalChat::CanalRegion, &format!("m{i}")));
    }
    assert_eq!(texto(&b.chat(&mut ana).await), ["m0", "m1", "m2"]);
    assert!(matches!(rx.try_recv(), Ok(Difusion::Amigos(_))), "lo primero que cupo");
    assert!(rx.try_recv().is_err(), "el resto se perdió");
}

/// Con el servidor real: `Hablar` y `PedirFicha` llegan a la centralita sin tocar el núcleo ni el tope de órdenes, y el bot no habla.
#[tokio::test]
async fn el_chat_por_el_servidor() {
    let reloj = RelojCompartido::nuevo(1_000_000);
    let nucleo = NucleoFalso::arrancar(reloj.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let centralita = Centralita::arrancar(LimitesChat::default());
    let config = Config { ordenes_por_s: 0.0, rafaga_ordenes: 1.0, centralita: Some(centralita.clone()), ..Config::default() };
    let srv = servir(listener, nucleo.comandos.clone(), AutenticadorDePrueba, reloj, config).await;
    let id = |b: &contrato::v1::Bienvenida| b.sesion_id.trim_start_matches('s').parse::<u64>().unwrap();
    let (mut ana, ba) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    let (mut beto, bb) = ClientePrueba::entrar(srv.direccion, hola("ok:beto", TipoCliente::ClienteUnity)).await;
    let (mut robot, br) = ClientePrueba::entrar(srv.direccion, hola("bot:robot", TipoCliente::ClienteBot)).await;
    centralita.ficha(id(&ba), Some(ficha(1, "Ana", Lugar::Region(3))));
    centralita.ficha(id(&bb), Some(ficha(2, "Beto", Lugar::Region(3))));
    centralita.ficha(id(&br), Some(ficha(3, "Robot", Lugar::Region(3))));
    for _ in 0..3 {
        ana.enviar(contrato::v1::mensaje_de_cliente::Cuerpo::Hablar(hablar(CanalChat::CanalRegion, "hola"))).await;
    }
    ana.enviar(contrato::v1::mensaje_de_cliente::Cuerpo::PedirFicha(PedirFicha { heroe_id: "heroe-2".into() })).await;
    robot.enviar(contrato::v1::mensaje_de_cliente::Cuerpo::Hablar(hablar(CanalChat::CanalRegion, "soy un bot"))).await;
    // Lo que reciben, sin la Foto ni los amigos: Beto, tres Dicho; Ana, tres Dicho y la ficha; el bot, el rechazo.
    let (mut dichos_beto, mut ficha_ana, mut dichos_ana) = (0, false, 0);
    while dichos_beto < 3 {
        match beto.esperar().await.cuerpo {
            Some(ms::Cuerpo::Dicho(d)) => {
                assert_eq!((d.autor_nombre.as_str(), d.texto.as_str()), ("Ana", "hola"));
                dichos_beto += 1;
            }
            Some(ms::Cuerpo::Foto(_) | ms::Cuerpo::AmigosConectados(_)) => {}
            otro => panic!("{otro:?}"),
        }
    }
    while dichos_ana < 3 || !ficha_ana {
        match ana.esperar().await.cuerpo {
            Some(ms::Cuerpo::Dicho(_)) => dichos_ana += 1,
            Some(ms::Cuerpo::Ficha(f)) => {
                assert_eq!((f.heroe_id.as_str(), f.nombre.as_str()), ("heroe-2", "Beto"));
                ficha_ana = true;
            }
            Some(ms::Cuerpo::Foto(_) | ms::Cuerpo::AmigosConectados(_)) => {}
            otro => panic!("{otro:?}"),
        }
    }
    loop {
        match robot.esperar().await.cuerpo {
            Some(ms::Cuerpo::ChatRechazado(r)) => {
                assert_eq!(r.codigo, "chat.sin_canal");
                break;
            }
            Some(ms::Cuerpo::Foto(_)) => {}
            otro => panic!("{otro:?}"),
        }
    }
    assert_eq!(nucleo.ordenes_recibidas(), 0, "el chat no llega al núcleo");
    ana.orden("o1").await;
    ana.orden("o2").await;
    let mut resultados = 0;
    let mut rechazadas = 0;
    while resultados < 1 || rechazadas < 1 {
        match ana.esperar().await.cuerpo {
            Some(ms::Cuerpo::Resultado(_)) => resultados += 1,
            Some(ms::Cuerpo::Error(e)) => {
                assert_eq!(e.codigo, "demasiadas_ordenes");
                rechazadas += 1;
            }
            Some(ms::Cuerpo::Delta(_)) => {}
            otro => panic!("{otro:?}"),
        }
    }
    assert_eq!(nucleo.ordenes_recibidas(), 1, "el chat no gastó la ráfaga de órdenes (era de una)");
}

/// Una ráfaga de `Hablar` por encima del tope de la sesión (20 de golpe): lo que pasa de él se tira antes de la centralita, aunque la centralita no tenga límites.
#[tokio::test]
async fn la_sesion_tira_el_chat_que_pasa_de_su_tope_antes_de_la_centralita() {
    let reloj = RelojCompartido::nuevo(1_000_000);
    let nucleo = NucleoFalso::arrancar(reloj.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let centralita = Centralita::arrancar(LimitesChat::default());
    let config = Config { centralita: Some(centralita.clone()), ..Config::default() };
    let srv = servir(listener, nucleo.comandos.clone(), AutenticadorDePrueba, reloj, config).await;
    let id = |b: &contrato::v1::Bienvenida| b.sesion_id.trim_start_matches('s').parse::<u64>().unwrap();
    let (mut ana, ba) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    let (mut beto, bb) = ClientePrueba::entrar(srv.direccion, hola("ok:beto", TipoCliente::ClienteUnity)).await;
    centralita.ficha(id(&ba), Some(ficha(1, "Ana", Lugar::Region(3))));
    centralita.ficha(id(&bb), Some(ficha(2, "Beto", Lugar::Region(3))));
    for _ in 0..40 {
        ana.enviar(contrato::v1::mensaje_de_cliente::Cuerpo::Hablar(hablar(CanalChat::CanalRegion, "hola"))).await;
    }
    let mut dichos = 0;
    while let Ok(m) = tokio::time::timeout(std::time::Duration::from_millis(300), beto.esperar()).await {
        if let Some(ms::Cuerpo::Dicho(_)) = m.cuerpo {
            dichos += 1;
        }
    }
    // 20 de la ráfaga y, como mucho, alguno que rellenó el cubo mientras llegaban.
    assert!((20..=22).contains(&dichos), "{dichos}");
}

#[tokio::test]
async fn srv_09_la_presencia_perdida_se_recupera_al_actualizar_la_ficha() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut ana = ficha(1, "Ana", Lugar::Region(1));
    ana.amigos.push(2);
    let mut a = b.entra(ana.clone());
    let inicial = b.recibido(&mut a).await;
    assert!(matches!(&inicial[..], [Difusion::Amigos(x)] if x.conectados.is_empty()));
    let reserva = a._tx.reserve_many(a._tx.max_capacity()).await.unwrap();
    let mut beto = ficha(2, "Beto", Lugar::Region(1));
    beto.amigos.push(1);
    let _beto = b.entra(beto);
    b.sincronizar().await;
    drop(reserva);
    b.c.ficha(a.id, Some(ana));
    b.c.pedir_ficha(a.id, "heroe-2".into());
    let mensajes = b.recibido(&mut a).await;
    assert!(mensajes.iter().any(|d| matches!(d, Difusion::Ficha(x) if x.heroe_id == "heroe-2")));
    assert!(mensajes.iter().any(|d| matches!(d, Difusion::Amigos(x) if x.conectados.iter().any(|h| h == "heroe-2"))));
}

#[tokio::test]
async fn srv_09_la_presencia_se_reintenta_sin_otra_ficha() {
    let mut b = Banco::nuevo(LimitesChat::default());
    let mut ana = b.entra(FichaDeChat { amigos: vec![2], ..ficha(1, "Ana", Lugar::Region(1)) });
    b.recibido(&mut ana).await;
    let reserva = ana._tx.reserve_many(ana._tx.max_capacity()).await.unwrap();
    let _beto = b.entra(FichaDeChat { amigos: vec![1], ..ficha(2, "Beto", Lugar::Region(1)) });
    b.sincronizar().await;
    drop(reserva);
    let aviso = tokio::time::timeout(Duration::from_secs(3), ana.rx.recv()).await.unwrap().unwrap();
    assert_eq!(amigos(&[aviso]), [(vec!["heroe-2"], vec![])]);
}
