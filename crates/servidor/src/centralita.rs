// shortcut: cada mensaje y cada cambio de ficha recorren todas las sesiones y la cola de entrada no tiene tope, indexar por canal y acotar la cola si pasan de ~10.000 sesiones.

use std::collections::{BTreeSet, HashMap, HashSet};

use contrato::v1::{AmigosConectados, CanalChat, ChatRechazado, Dicho, FichaDeHeroe, Hablar, TipoCliente};
use tokio::sync::mpsc;

use crate::nucleo::{Difusion, SesionId};
use crate::sesion::Cubo;
use crate::trafico::ahora_ms;

pub mod codigos {
    pub const DEMASIADO_RAPIDO: &str = "chat.demasiado_rapido";
    pub const DEMASIADO_LARGO: &str = "chat.demasiado_largo";
    pub const SIN_CANAL: &str = "chat.sin_canal";
    pub const NO_CONECTADO: &str = "chat.no_conectado";
    pub const TEXTO_INVALIDO: &str = "chat.texto_invalido";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lugar {
    Region(u8),
    Dentro(Sitio),
    Batalla { batalla: u64, lado: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sitio {
    Plaza(u64),
    Campamento(u64),
    Pueblo(u64),
    Avanzada(u64),
    Cerco(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FichaDeChat {
    pub heroe: u64,
    pub nombre: String,
    pub nivel: u32,
    pub clase: String,
    pub faccion: Option<(u64, String)>,
    pub lugar: Lugar,
    pub grupo: Option<u64>,
    pub amigos: Vec<u64>,
    pub bloqueados: Vec<u64>,
}

#[derive(Clone, Debug)]
pub struct LimitesChat {
    pub largo_maximo: usize,
    pub por_s: f64,
    pub rafaga: f64,
    pub region_por_s: f64,
    pub region_rafaga: f64,
}

impl Default for LimitesChat {
    fn default() -> Self {
        Self { largo_maximo: usize::MAX, por_s: 0.0, rafaga: f64::INFINITY, region_por_s: 0.0, region_rafaga: f64::INFINITY }
    }
}

enum Msg {
    Alta { sesion: SesionId, rol: TipoCliente, difusion: mpsc::WeakSender<Difusion> },
    Baja { sesion: SesionId },
    Ficha { sesion: SesionId, ficha: Option<FichaDeChat> },
    Hablar { sesion: SesionId, hablar: Hablar },
    PedirFicha { sesion: SesionId, heroe_id: String },
}

#[derive(Clone, Debug)]
pub struct Centralita {
    tx: mpsc::UnboundedSender<Msg>,
}

impl Centralita {
    pub fn arrancar(limites: LimitesChat) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(Estado { limites, pendientes: HashSet::new(), sesiones: HashMap::new(), cubos: HashMap::new() }.correr(rx));
        Self { tx }
    }

    pub fn alta(&self, sesion: SesionId, rol: TipoCliente, difusion: mpsc::WeakSender<Difusion>) {
        self.tx.send(Msg::Alta { sesion, rol, difusion }).ok();
    }

    pub fn baja(&self, sesion: SesionId) {
        self.tx.send(Msg::Baja { sesion }).ok();
    }

    pub fn ficha(&self, sesion: SesionId, ficha: Option<FichaDeChat>) {
        self.tx.send(Msg::Ficha { sesion, ficha }).ok();
    }

    pub fn hablar(&self, sesion: SesionId, hablar: Hablar) {
        self.tx.send(Msg::Hablar { sesion, hablar }).ok();
    }

    pub fn pedir_ficha(&self, sesion: SesionId, heroe_id: String) {
        self.tx.send(Msg::PedirFicha { sesion, heroe_id }).ok();
    }
}

struct Sesion {
    rol: TipoCliente,
    difusion: mpsc::WeakSender<Difusion>,
    ficha: Option<FichaDeChat>,
    anunciados: Option<BTreeSet<u64>>,
}

impl Sesion {
    fn anunciar(&mut self, en_linea: &HashSet<u64>) -> bool {
        let Some(f) = &self.ficha else { return true };
        let nuevos: BTreeSet<_> = f.amigos.iter().copied().filter(|h| en_linea.contains(h)).collect();
        if self.anunciados.as_ref() == Some(&nuevos) { return true; }
        let Some(tx) = self.difusion.upgrade() else { return true };
        let vacio = BTreeSet::new();
        let antes = self.anunciados.as_ref().unwrap_or(&vacio);
        let aviso = AmigosConectados {
            conectados: nuevos.difference(antes).copied().map(heroe_id).collect(),
            desconectados: antes.difference(&nuevos).copied().map(heroe_id).collect(),
        };
        match tx.try_send(Difusion::Amigos(aviso)) {
            Ok(()) => self.anunciados = Some(nuevos),
            Err(mpsc::error::TrySendError::Full(_)) => return false,
            Err(mpsc::error::TrySendError::Closed(_)) => {}
        }
        true
    }

    fn entregar(&self, d: Difusion) {
        if let Some(tx) = self.difusion.upgrade() {
            tx.try_send(d).ok();
        }
    }
}

struct Estado {
    pendientes: HashSet<SesionId>,
    limites: LimitesChat,
    sesiones: HashMap<SesionId, Sesion>,
    // shortcut: no se podan nunca, podar los llenos al dar de baja si pesa.
    cubos: HashMap<u64, (Cubo, Cubo)>,
}

pub(crate) fn id_de_heroe(id: &str) -> Option<u64> {
    id.strip_prefix("heroe-")?.parse().ok()
}

fn rechazo(codigo: &str, mensaje: &str) -> Difusion {
    Difusion::ChatRechazado(ChatRechazado { codigo: codigo.into(), mensaje: mensaje.into() })
}

fn no_conectado() -> Difusion {
    rechazo(codigos::NO_CONECTADO, "ese héroe no está conectado")
}

fn sin_canal() -> Difusion {
    rechazo(codigos::SIN_CANAL, "no estás en ese canal ahora")
}

fn mismo_canal(canal: CanalChat, a: &FichaDeChat, b: &FichaDeChat) -> bool {
    use Lugar::*;
    match (canal, &a.lugar, &b.lugar) {
        (CanalChat::CanalRegion, Region(x), Region(y)) => x == y,
        (CanalChat::CanalPlaza, Dentro(x), Dentro(y)) => x == y,
        (CanalChat::CanalFaccion, _, _) => a.faccion.as_ref().zip(b.faccion.as_ref()).is_some_and(|(x, y)| x.0 == y.0),
        (CanalChat::CanalGrupo, _, _) => a.grupo.is_some() && a.grupo == b.grupo,
        (CanalChat::CanalBatalla, Batalla { batalla: x, .. }, Batalla { batalla: y, .. }) => x == y,
        (CanalChat::CanalBando, Batalla { batalla: x, lado: l }, Batalla { batalla: y, lado: m }) => x == y && l == m,
        _ => false,
    }
}

fn bloqueados(a: &FichaDeChat, b: &FichaDeChat) -> bool {
    a.bloqueados.contains(&b.heroe) || b.bloqueados.contains(&a.heroe)
}

fn heroe_id(n: u64) -> String {
    format!("heroe-{n}")
}

impl Estado {
    async fn correr(mut self, mut rx: mpsc::UnboundedReceiver<Msg>) {
        let mut reintento = tokio::time::interval(std::time::Duration::from_millis(250));
        reintento.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            let m = tokio::select! {
                m = rx.recv() => match m { Some(m) => m, None => break },
                _ = reintento.tick(), if !self.pendientes.is_empty() => {
                    let en_linea = self.en_linea();
                    for id in std::mem::take(&mut self.pendientes) {
                        if let Some(s) = self.sesiones.get_mut(&id) {
                            if !s.anunciar(&en_linea) { self.pendientes.insert(id); }
                        }
                    }
                    continue;
                }
            };
            match m {
                Msg::Alta { sesion, rol, difusion } => {
                    self.sesiones.insert(sesion, Sesion { rol, difusion, ficha: None, anunciados: None });
                }
                Msg::Baja { sesion } => {
                    self.poner_ficha(sesion, None);
                    self.sesiones.remove(&sesion);
                    self.pendientes.remove(&sesion);
                }
                Msg::Ficha { sesion, ficha } => self.poner_ficha(sesion, ficha),
                Msg::Hablar { sesion, hablar } => self.hablar(sesion, hablar),
                Msg::PedirFicha { sesion, heroe_id } => self.pedir_ficha(sesion, &heroe_id),
            }
        }
    }

    fn en_linea(&self) -> HashSet<u64> {
        self.sesiones.values().filter_map(|s| s.ficha.as_ref().map(|f| f.heroe)).collect()
    }

    fn poner_ficha(&mut self, sesion: SesionId, nueva: Option<FichaDeChat>) {
        let Some(s) = self.sesiones.get(&sesion).filter(|s| s.rol == TipoCliente::ClienteUnity) else { return };
        let anterior = s.ficha.as_ref().map(|f| f.heroe);
        let actual = nueva.as_ref().map(|f| f.heroe);
        self.sesiones.get_mut(&sesion).unwrap().ficha = nueva;
        let en_linea = self.en_linea();
        for (&id, s) in &mut self.sesiones {
            let Some(f) = &s.ficha else { s.anunciados = None; continue };
            if id != sesion && (anterior == actual || ![anterior, actual].into_iter().flatten().any(|h| f.amigos.contains(&h))) {
                continue;
            }
            if s.anunciar(&en_linea) {
                self.pendientes.remove(&id);
            } else {
                self.pendientes.insert(id);
            }
        }
    }

    fn hablar(&mut self, sesion: SesionId, h: Hablar) {
        let Self { limites, sesiones, cubos, .. } = self;
        let Some(autor) = sesiones.get(&sesion) else { return };
        let Some(fa) = autor.ficha.as_ref().filter(|_| autor.rol == TipoCliente::ClienteUnity) else { return autor.entregar(sin_canal()) };
        let canal = h.canal();
        let privado = canal == CanalChat::CanalPrivado;
        if !privado && !mismo_canal(canal, fa, fa) {
            return autor.entregar(sin_canal());
        }
        let texto = h.texto.trim();
        if texto.is_empty() || texto.contains(['\n', '\r']) {
            return autor.entregar(rechazo(codigos::TEXTO_INVALIDO, "el mensaje debe ser una sola línea y no estar vacío"));
        }
        if texto.chars().count() > limites.largo_maximo {
            return autor.entregar(rechazo(codigos::DEMASIADO_LARGO, "el mensaje es demasiado largo"));
        }
        let destino = if privado {
            let Some(d) = id_de_heroe(&h.destino_heroe_id).filter(|d| sesiones.values().any(|s| s.rol == TipoCliente::ClienteUnity && s.ficha.as_ref().is_some_and(|f| f.heroe == *d && !bloqueados(fa, f)))) else {
                return autor.entregar(no_conectado());
            };
            Some(d)
        } else {
            None
        };
        let (general, region) = cubos.entry(fa.heroe).or_insert_with(|| (Cubo::con(limites.rafaga, limites.por_s), Cubo::con(limites.region_rafaga, limites.region_por_s)));
        if !(if canal == CanalChat::CanalRegion { region } else { general }).gastar() {
            return autor.entregar(rechazo(codigos::DEMASIADO_RAPIDO, "hablas demasiado rápido"));
        }
        let dicho = Dicho {
            canal: canal as i32,
            autor_heroe_id: heroe_id(fa.heroe),
            autor_nombre: fa.nombre.clone(),
            texto: texto.to_owned(),
            hora_ms: ahora_ms(),
            destino_heroe_id: destino.map(heroe_id).unwrap_or_default(),
        };
        for s in sesiones.values().filter(|s| s.rol == TipoCliente::ClienteUnity) {
            let Some(f) = &s.ficha else { continue };
            let oye = match destino {
                Some(d) => f.heroe == d || f.heroe == fa.heroe,
                None => mismo_canal(canal, fa, f) && !bloqueados(fa, f),
            };
            if oye {
                s.entregar(Difusion::Dicho(dicho.clone()));
            }
        }
    }

    fn pedir_ficha(&self, sesion: SesionId, heroe: &str) {
        let Some(autor) = self.sesiones.get(&sesion) else { return };
        let Some(fa) = autor.ficha.as_ref().filter(|_| autor.rol == TipoCliente::ClienteUnity) else { return autor.entregar(sin_canal()) };
        let pedida = id_de_heroe(heroe).and_then(|id| self.sesiones.values().filter(|s| s.rol == TipoCliente::ClienteUnity).filter_map(|s| s.ficha.as_ref()).find(|f| f.heroe == id && !bloqueados(fa, f)));
        autor.entregar(match pedida {
            Some(f) => Difusion::Ficha(FichaDeHeroe {
                heroe_id: heroe_id(f.heroe),
                nombre: f.nombre.clone(),
                nivel: f.nivel,
                faccion_nombre: f.faccion.as_ref().map(|(_, n)| n.clone()).unwrap_or_default(),
                clase: if fa.amigos.contains(&f.heroe) { f.clase.clone() } else { String::new() },
            }),
            None => no_conectado(),
        });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::Instant;

    fn ficha(h: u64, region: u8) -> FichaDeChat {
        FichaDeChat {
            heroe: h,
            nombre: format!("Héroe {h}"),
            nivel: 10,
            clase: "espada_escudo_mediano".into(),
            faccion: Some((h % 20, "Facción de prueba".into())),
            lugar: Lugar::Region(region),
            grupo: None,
            amigos: (1..=20).map(|i| (h + i * 7) % 2_000).collect(),
            bloqueados: vec![],
        }
    }

    #[test]
    #[ignore = "mide: barrido de sesiones, cola y cubos del chat con 2.000 sesiones"]
    fn mide_la_centralita_con_2000_sesiones() {
        const N: u64 = 2_000;
        let mut e = Estado { limites: LimitesChat::default(), pendientes: HashSet::new(), sesiones: HashMap::new(), cubos: HashMap::new() };
        let mut canales = Vec::new();
        for i in 0..N {
            let (tx, rx) = mpsc::channel(4_096);
            e.sesiones.insert(i, Sesion { rol: TipoCliente::ClienteUnity, difusion: tx.downgrade(), ficha: None, anunciados: None });
            canales.push((tx, rx));
        }
        let t = Instant::now();
        for i in 0..N {
            e.poner_ficha(i, Some(ficha(i, (i % 40) as u8)));
        }
        println!("alta de ficha: {:?} de media", t.elapsed() / N as u32);
        let mut medir = |nombre: &str, f: &mut dyn FnMut(&mut Estado, u64)| {
            for (_, rx) in &mut canales {
                while rx.try_recv().is_ok() {}
            }
            let t = Instant::now();
            for i in 0..200 {
                f(&mut e, i);
            }
            println!("{nombre}: {:?} de media", t.elapsed() / 200);
        };
        medir("cambio de región", &mut |e, i| e.poner_ficha(i, Some(ficha(i, ((i + 1) % 40) as u8))));
        for (nombre, canal) in [("hablar en región", CanalChat::CanalRegion), ("hablar en facción", CanalChat::CanalFaccion), ("hablar en privado", CanalChat::CanalPrivado)] {
            medir(nombre, &mut |e, i| e.hablar(i, Hablar { canal: canal as i32, texto: "hola a todos".into(), destino_heroe_id: heroe_id(1_999) }));
        }
        medir("pedir ficha", &mut |e, i| e.pedir_ficha(i, "heroe-1999"));
        for i in 0..N {
            e.hablar(i, Hablar { canal: CanalChat::CanalFaccion as i32, texto: "adiós".into(), destino_heroe_id: String::new() });
        }
        let (lleno, _receptor) = mpsc::channel(1);
        lleno.try_send(sin_canal()).expect("cabe el primero");
        for i in 0..200 {
            let s = e.sesiones.get_mut(&i).expect("sigue dentro");
            (s.difusion, s.anunciados) = (lleno.downgrade(), None);
        }
        let t = Instant::now();
        for _ in 0..200 {
            let en_linea = e.en_linea();
            for i in 0..200 {
                assert!(!e.sesiones.get_mut(&i).expect("sigue dentro").anunciar(&en_linea));
            }
        }
        println!("reintento de 250 ms con 200 receptores parados: {:?}", t.elapsed() / 200);
        let t = Instant::now();
        for i in 0..N {
            e.poner_ficha(i, None);
            e.sesiones.remove(&i);
        }
        println!("baja: {:?} de media", t.elapsed() / N as u32);
        println!("cubos tras {N} bajas: {} de {} bytes cada uno (clave y valor, sin la tabla)", e.cubos.len(), std::mem::size_of::<(u64, (Cubo, Cubo))>());
        let f = ficha(1, 1);
        let montones = f.nombre.len() + f.faccion.as_ref().map_or(0, |x| x.1.len()) + f.amigos.len() * 8;
        println!("mensaje en cola: {} bytes fijos; una ficha suma {montones} en el montón", std::mem::size_of::<Msg>());
    }
}
