//! Serialización canónica del estado militar (`EstadoMilitar`) para el hash y las fotos (formato BAN13, igual que en BAN12 y BAN11). Cada estructura se desestructura
//! **entera** (sin `..`): si el crate `militar` añade un campo, esto deja de compilar y obliga a decidir cómo se guarda.
//!
//! Formato (little endian, el de `codec`): `héroes{n u64 · n × héroe} · convocatorias{n u64 · n × convocatoria} · reclutas{n u64 · n ×
//! (campamento u32, población i64, en i64)} · eligieron{n u64 · n × (campamento u32, cuántos u32)} · nombres{n u64 · n × (héroe u64, texto)} · aspectos{n u64 · n × (héroe u64, aspecto)}` (eligieron desde BAN41; los nombres, desde BAN43; los aspectos, desde BAN64: femenino bool y cabeza, pelo, barba y cejas como texto). Las relaciones viven en `Estado::politica` desde BAN32 (5D, `codec_politica`) y las tecnologías de las Facciones, en `Estado::tecnologia` desde BAN36
//! (6B, `codec_tecnologia`).
//!
//! Un héroe: `id u64 · cuenta texto · facción opt_u64 · controlador u8 (0 humano, 1 bot) · liderazgo_base i64 · presencia{ubicación ·
//! desconecta_en opt_i64 · fuera bool} · residencia{u8: 0 ninguna, 1 plaza, 2 campamento · u32} · nivel u32 · experiencia i64 (acumulada,
//! en milésimas) · puntos de atributo i64 · puntos repartidos{atributos} · equipo · mochila{inventario} · almacén de objetos{inventario} (BAN63: los puntos repartidos en lugar de los
//! atributos, y el equipo, la mochila y el almacén de objetos, D16 y D22) · consigna{n u64 · n × pieza} (2026-12-03) · loadouts{n u64 · n × (id u64, nombre texto,
//! escuadras{n u64 · n × u64}, activo bool)} (BAN63: sin los puntos de perk, los perks ni los perks del loadout, D15) · monedas i64 ·
//! herido_hasta opt_i64 · víveres i64 · ración_en opt_i64 · almacén personal{carga} · cupo{día i64 · carga} · columna opt_u64 · carro{carga} · sintético bool ·
//! informes{n u64 · n × informe} · plazas recordadas{n u64 · n × (plaza u32 · visto_en i64 · almacén{carga} · cola{n u64 · n × (id u32 · tipo u8 · nivel u8 · completa_en opt_i64)} ·
//! guarnición{n u64 · n × u64})} (BAN25) · residencia_cambiada_en opt_i64 (BAN28) · alijos abiertos{n u64 · n × u32, en orden} (BAN36) · volver_a_base_en opt_i64 ·
//! escuadras{n u64 · n × escuadra}`.
//! Una convocatoria: `id u64 · facción u32 · lugar{u8: 0 plaza, 1 campamento · u32} · líder u64 · política u8 · integrantes{n u64 · n × (héroe u64,
//! unido_en i64, selección)} · peticiones{n u64 · n × (héroe u64, pedido_en i64, expira_en i64, selección)} · creada_en i64`, con una selección
//! `escuadras{n u64 · n × u64} · carga{carga}` (el orden de las escuadras es el de salida y de combate).
//! Una ubicación: `u8 · payload`: 0 plaza (u32), 1 columna (u64), 2 campamento (u32), 3 desconectado (punto).
//! Una escuadra: `id u64 · héroe u64 · tropa u8 (índice del catálogo) · origen u8 (0 pesants, 1 artesanos, 2 nobleza) · plaza_origen opt_u64 ·
//! cantidad i64 · nivel u8 · experiencia i64 · moral{valor i64, t0 i64, por_minuto i64, máximo opt_i64, mínimo opt_i64} · contenedor{u8 · u64:
//! 0 campamento, 1 columna, 2 escolta de una caravana, 3 fuera, 4 avanzada, 5 pueblo, 6 guarnición de una plaza de su Facción donde no reside (2026-11-04)} · en_guarnicion bool · reserva_batalla opt_u64 · formación u8` (BAN62: la familia de formación elegida, posición en `FORMACIONES`).
//! Un informe de inspección: `objetivo{u8: 0 columna, 1 caravana, 2 plaza · u64} · visto_en i64 · expira_en i64 · donde punto · contenido{u8 · payload}`: 0
//! columna `facción opt_u64 · héroes{n u64 · n × (héroe u64, nivel u32, herido_hasta opt_i64, mercenario bool · si hay: contratado bool · texto · ficha bool · rango u8 · renombre u32 · grados bytes)} · escuadras{n u64 · n × avistada}` (BAN88; lo de mercenario, BAN93), 1 caravana `escoltada bool · recursos{n u64 · n × u8}`, 2 plaza
//! `facción u32 · héroes · guarnición{n u64 · n × avistada} · recintos{n u64 · n × (nivel u8, celdas{n u64 · n × (col i32, fila i32, clase u8)}, avance u32)}` (BAN21), con una avistada `tropa u8 · cantidad i64 · nivel u8 · héroe u64` (el nivel, desde BAN88).
//! Una carga: `n u64 · n × (recurso u8, cantidad i64)`.
//! Unos atributos: `fuerza, destreza, armadura, vitalidad: 4 × i64`; unas cifras por daño: `perforante, cortante, contundente: 3 × i64`. Un equipo: `arma{pieza} ·
//! casco, torso, guantes, pantalones, botas y montura: 6 × (bool · pieza si lo hay)`. Un inventario: `capacidad u32 · casillas{n u64 · n × (casilla u32 · pieza ·
//! cantidad u32)}`. Una pieza: `objeto texto · forjada bool` y, si lo es, `id u64 · cifras{u8: 0 arma (atributos · daño · penetración), 1 armadura (atributos ·
//! defensa · salud i64)}` (D13).

use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::codec_columna::{politica_a_u8, politica_de_u8, ritmo_escribir, ritmo_leer};
use crate::codec_comercio::{carga_escribir, carga_leer};
use crate::codec_economia::{escribir_celdas, leer_celdas, recurso_a_u8, recurso_de_u8, tipo_a_u8, tipo_de_u8};
use crate::estado_militar::{Aspecto, EdificioRecordado, EstadoMilitar, HeroeNucleo, PlazaRecordada, Relacion};
use comercio::mercenarios::CupoDiario;
use militar::catalogo::{Origen, Tropa, TROPAS};
use militar::convocatoria::{Convocatoria, Integrante, Lugar, Peticion, Seleccion};
use militar::escuadra::{Contenedor, Escuadra};
use militar::heroe::{Controlador, Heroe, Loadout, Residencia};
use militar::inspeccion::{Avistada, Contenido, HeroeVisto, Informe, MercenarioVisto, Objetivo, RecintoAvistado};
use militar::mercenarios::Reclutas;
use militar::presencia::{Presencia, Ubicacion};
use objetos::datos::{Atributos, Cifras, Hueco, PorDano};
use objetos::inventario::{Casilla, Forjada};
use objetos::{Equipo, Inventario, Pieza};

pub(crate) fn hueco_a_u8(h: Hueco) -> u8 {
    match h {
        Hueco::Arma => 0,
        Hueco::Casco => 1,
        Hueco::Torso => 2,
        Hueco::Guantes => 3,
        Hueco::Pantalones => 4,
        Hueco::Botas => 5,
        Hueco::Montura => 6,
    }
}

pub(crate) fn hueco_de_u8(i: u8) -> Result<Hueco, ErrorFormato> {
    Ok(match i {
        0 => Hueco::Arma,
        1 => Hueco::Casco,
        2 => Hueco::Torso,
        3 => Hueco::Guantes,
        4 => Hueco::Pantalones,
        5 => Hueco::Botas,
        6 => Hueco::Montura,
        _ => return Err(ErrorFormato("hueco del equipo desconocido")),
    })
}

fn atributos_escribir(w: &mut Escritor, a: &Atributos) {
    let Atributos { fuerza, destreza, armadura, vitalidad } = a;
    [fuerza, destreza, armadura, vitalidad].into_iter().for_each(|&x| w.i64(x));
}

fn atributos_leer(r: &mut Lector) -> Result<Atributos, ErrorFormato> {
    Ok(Atributos { fuerza: r.i64()?, destreza: r.i64()?, armadura: r.i64()?, vitalidad: r.i64()? })
}

fn por_dano_escribir(w: &mut Escritor, d: &PorDano) {
    let PorDano { perforante, cortante, contundente } = d;
    [perforante, cortante, contundente].into_iter().for_each(|&x| w.i64(x));
}

fn por_dano_leer(r: &mut Lector) -> Result<PorDano, ErrorFormato> {
    Ok(PorDano { perforante: r.i64()?, cortante: r.i64()?, contundente: r.i64()? })
}

pub(crate) fn pieza_escribir(w: &mut Escritor, p: &Pieza) {
    let Pieza { objeto, forjada } = p;
    w.texto(objeto);
    w.bool(forjada.is_some());
    if let Some(Forjada { id, cifras }) = forjada {
        w.u64(*id);
        match cifras {
            Cifras::Arma { atributos, dano, penetracion } => {
                w.u8(0);
                atributos_escribir(w, atributos);
                por_dano_escribir(w, dano);
                por_dano_escribir(w, penetracion);
            }
            Cifras::Armadura { atributos, defensa, salud } => {
                w.u8(1);
                atributos_escribir(w, atributos);
                por_dano_escribir(w, defensa);
                w.i64(*salud);
            }
        }
    }
}

pub(crate) fn pieza_leer(r: &mut Lector) -> Result<Pieza, ErrorFormato> {
    let objeto = r.texto()?;
    let forjada = if r.bool()? {
        let id = r.u64()?;
        let cifras = match r.u8()? {
            0 => Cifras::Arma { atributos: atributos_leer(r)?, dano: por_dano_leer(r)?, penetracion: por_dano_leer(r)? },
            1 => Cifras::Armadura { atributos: atributos_leer(r)?, defensa: por_dano_leer(r)?, salud: r.i64()? },
            _ => return Err(ErrorFormato("cifras de pieza desconocidas")),
        };
        Some(Forjada { id, cifras })
    } else {
        None
    };
    Ok(Pieza { objeto, forjada })
}

fn equipo_escribir(w: &mut Escritor, e: &Equipo) {
    let Equipo { arma, casco, torso, guantes, pantalones, botas, montura } = e;
    pieza_escribir(w, arma);
    for hueco in [casco, torso, guantes, pantalones, botas, montura] {
        w.bool(hueco.is_some());
        if let Some(p) = hueco {
            pieza_escribir(w, p);
        }
    }
}

fn equipo_leer(r: &mut Lector) -> Result<Equipo, ErrorFormato> {
    let arma = pieza_leer(r)?;
    let mut hueco = || -> Result<Option<Pieza>, ErrorFormato> { if r.bool()? { pieza_leer(r).map(Some) } else { Ok(None) } };
    Ok(Equipo { arma, casco: hueco()?, torso: hueco()?, guantes: hueco()?, pantalones: hueco()?, botas: hueco()?, montura: hueco()? })
}

fn inventario_escribir(w: &mut Escritor, i: &Inventario) {
    let Inventario { capacidad, casillas } = i;
    w.u32(*capacidad);
    w.u64(casillas.len() as u64);
    for (n, Casilla { pieza, cantidad }) in casillas {
        w.u32(*n);
        pieza_escribir(w, pieza);
        w.u32(*cantidad);
    }
}

fn inventario_leer(r: &mut Lector) -> Result<Inventario, ErrorFormato> {
    let capacidad = r.u32()?;
    let mut casillas = std::collections::BTreeMap::new();
    for _ in 0..r.cuenta()? {
        let n = r.u32()?;
        casillas.insert(n, Casilla { pieza: pieza_leer(r)?, cantidad: r.u32()? });
    }
    Ok(Inventario { capacidad, casillas })
}

pub(crate) fn tropa_a_u8(t: Tropa) -> u8 {
    t as u8
}

pub(crate) fn tropa_de_u8(i: u8) -> Result<Tropa, ErrorFormato> {
    TROPAS.get(i as usize).copied().ok_or(ErrorFormato("tropa desconocida"))
}

pub(crate) fn controlador_a_u8(c: Controlador) -> u8 {
    match c {
        Controlador::Humano => 0,
        Controlador::Bot => 1,
    }
}

pub(crate) fn controlador_de_u8(i: u8) -> Result<Controlador, ErrorFormato> {
    match i {
        0 => Ok(Controlador::Humano),
        1 => Ok(Controlador::Bot),
        _ => Err(ErrorFormato("controlador desconocido")),
    }
}

pub(crate) fn ubicacion_escribir(w: &mut Escritor, u: &Ubicacion) {
    match u {
        Ubicacion::Asentamiento(a) => {
            w.u8(0);
            w.u32(*a);
        }
        Ubicacion::Columna(c) => {
            w.u8(1);
            w.u64(*c);
        }
        Ubicacion::Mercenarios(c) => {
            w.u8(2);
            w.u32(*c);
        }
        Ubicacion::Desconectado(p) => {
            w.u8(3);
            w.punto(*p);
        }
        Ubicacion::Pueblo(x) => {
            w.u8(4);
            w.u64(*x);
        }
        Ubicacion::Avanzada(x) => {
            w.u8(5);
            w.u64(*x);
        }
        Ubicacion::Caravana(x) => {
            w.u8(6);
            w.u64(*x);
        }
    }
}

pub(crate) fn ubicacion_leer(r: &mut Lector) -> Result<Ubicacion, ErrorFormato> {
    Ok(match r.u8()? {
        0 => Ubicacion::Asentamiento(r.u32()?),
        1 => Ubicacion::Columna(r.u64()?),
        2 => Ubicacion::Mercenarios(r.u32()?),
        3 => Ubicacion::Desconectado(r.punto()?),
        4 => Ubicacion::Pueblo(r.u64()?),
        5 => Ubicacion::Avanzada(r.u64()?),
        6 => Ubicacion::Caravana(r.u64()?),
        _ => return Err(ErrorFormato("ubicación desconocida")),
    })
}

pub(crate) fn residencia_escribir(w: &mut Escritor, residencia: &Option<Residencia>) {
    match residencia {
        None => {
            w.u8(0);
            w.u32(0);
        }
        Some(Residencia::Asentamiento(a)) => {
            w.u8(1);
            w.u32(*a);
        }
        Some(Residencia::Campamento(c)) => {
            w.u8(2);
            w.u32(*c);
        }
    }
}

pub(crate) fn residencia_leer(r: &mut Lector) -> Result<Option<Residencia>, ErrorFormato> {
    let (tag, id) = (r.u8()?, r.u32()?);
    Ok(match tag {
        0 => None,
        1 => Some(Residencia::Asentamiento(id)),
        2 => Some(Residencia::Campamento(id)),
        _ => return Err(ErrorFormato("residencia desconocida")),
    })
}

fn origen_a_u8(o: Origen) -> u8 {
    match o {
        Origen::Pesants => 0,
        Origen::Artesanos => 1,
        Origen::Nobleza => 2,
    }
}

fn origen_de_u8(i: u8) -> Result<Origen, ErrorFormato> {
    match i {
        0 => Ok(Origen::Pesants),
        1 => Ok(Origen::Artesanos),
        2 => Ok(Origen::Nobleza),
        _ => Err(ErrorFormato("origen de tropa desconocido")),
    }
}

fn contenedor_escribir(w: &mut Escritor, c: &Contenedor) {
    let (tag, id) = match c {
        Contenedor::Campamento => (0, 0),
        Contenedor::Ejercito(e) => (1, *e),
        Contenedor::Escolta(k) => (2, *k),
        Contenedor::Fuera => (3, 0),
        Contenedor::Avanzada(a) => (4, *a),
        Contenedor::Pueblo(x) => (5, *x),
        Contenedor::Plaza(x) => (6, *x),
    };
    w.u8(tag);
    w.u64(id);
}

fn contenedor_leer(r: &mut Lector) -> Result<Contenedor, ErrorFormato> {
    let (tag, id) = (r.u8()?, r.u64()?);
    Ok(match tag {
        0 => Contenedor::Campamento,
        1 => Contenedor::Ejercito(id),
        2 => Contenedor::Escolta(id),
        3 => Contenedor::Fuera,
        4 => Contenedor::Avanzada(id),
        5 => Contenedor::Pueblo(id),
        6 => Contenedor::Plaza(id),
        _ => return Err(ErrorFormato("contenedor de escuadra desconocido")),
    })
}

pub(crate) fn escuadra_escribir(w: &mut Escritor, e: &Escuadra) {
    let Escuadra { id, heroe, tropa, origen, plaza_origen, cantidad, nivel, experiencia, moral, contenedor, en_guarnicion, reserva_batalla, formacion } = e;
    w.u64(*id);
    w.u64(*heroe);
    w.u8(tropa_a_u8(*tropa));
    w.u8(origen_a_u8(*origen));
    w.opt_u64(plaza_origen.map(u64::from));
    w.i64(*cantidad);
    w.u8(*nivel);
    w.i64(*experiencia);
    ritmo_escribir(w, moral);
    contenedor_escribir(w, contenedor);
    w.bool(*en_guarnicion);
    w.opt_u64(*reserva_batalla);
    w.u8(*formacion);
}

fn opt_u32(v: Option<u64>) -> Result<Option<u32>, ErrorFormato> {
    v.map(u32::try_from).transpose().map_err(|_| ErrorFormato("id fuera de rango"))
}

pub(crate) fn escuadra_leer(r: &mut Lector) -> Result<Escuadra, ErrorFormato> {
    let (id, heroe, tropa, origen, plaza_origen, cantidad, nivel, experiencia) = (r.u64()?, r.u64()?, tropa_de_u8(r.u8()?)?, origen_de_u8(r.u8()?)?, opt_u32(r.opt_u64()?)?, r.i64()?, r.u8()?, r.i64()?);
    let moral = ritmo_leer(r)?;
    Ok(Escuadra { id, heroe, tropa, origen, plaza_origen, cantidad, nivel, experiencia, moral, contenedor: contenedor_leer(r)?, en_guarnicion: r.bool()?, reserva_batalla: r.opt_u64()?, formacion: r.u8()? })
}

fn lista_u32_leer(r: &mut Lector) -> Result<Vec<u32>, ErrorFormato> {
    (0..r.cuenta()?).map(|_| r.u32()).collect()
}

fn heroe_escribir(w: &mut Escritor, h: &HeroeNucleo) {
    let HeroeNucleo { heroe, cuenta, faccion, almacen_personal, cupo, columna, carro, sintetico, informes, plazas_recordadas, residencia_cambiada_en, alijos_abiertos, volver_a_base_en } = h;
    let Heroe { id, controlador, liderazgo_base, presencia, residencia, nivel, experiencia, puntos_de_atributo, puntos_repartidos, equipo, mochila, almacen_objetos, consigna, loadouts, monedas, herido_hasta, viveres, racion_en, escuadras } = heroe;
    w.u64(*id);
    w.texto(cuenta);
    w.opt_u64(faccion.map(u64::from));
    w.u8(controlador_a_u8(*controlador));
    w.i64(*liderazgo_base);
    let Presencia { ubicacion, desconecta_en, fuera } = presencia;
    ubicacion_escribir(w, ubicacion);
    w.opt_i64(*desconecta_en);
    w.bool(*fuera);
    residencia_escribir(w, residencia);
    w.u32(*nivel);
    w.i64(*experiencia);
    w.i64(*puntos_de_atributo);
    atributos_escribir(w, puntos_repartidos);
    equipo_escribir(w, equipo);
    inventario_escribir(w, mochila);
    inventario_escribir(w, almacen_objetos);
    w.u64(consigna.len() as u64);
    consigna.iter().for_each(|p| pieza_escribir(w, p));
    w.u64(loadouts.len() as u64);
    for Loadout { id, nombre, escuadras, activo } in loadouts {
        w.u64(*id);
        w.texto(nombre);
        w.lista_u64(escuadras);
        w.bool(*activo);
    }
    w.i64(*monedas);
    w.opt_i64(*herido_hasta);
    w.i64(*viveres);
    w.opt_i64(*racion_en);
    carga_escribir(w, almacen_personal);
    let CupoDiario { dia, comprado } = cupo;
    w.i64(*dia);
    carga_escribir(w, comprado);
    w.opt_u64(*columna);
    carga_escribir(w, carro);
    w.bool(*sintetico);
    w.u64(informes.len() as u64);
    informes.iter().for_each(|i| informe_escribir(w, i));
    w.u64(plazas_recordadas.len() as u64);
    for (plaza, PlazaRecordada { visto_en, almacen, cola, guarnicion }) in plazas_recordadas {
        w.u32(*plaza);
        w.i64(*visto_en);
        carga_escribir(w, almacen);
        w.u64(cola.len() as u64);
        for EdificioRecordado { id, tipo, nivel, completa_en } in cola {
            w.u32(*id);
            w.u8(tipo_a_u8(*tipo));
            w.u8(*nivel);
            w.opt_i64(*completa_en);
        }
        w.lista_u64(guarnicion);
    }
    w.opt_i64(*residencia_cambiada_en);
    w.u64(alijos_abiertos.len() as u64);
    alijos_abiertos.iter().for_each(|&a| w.u32(a));
    w.opt_i64(*volver_a_base_en);
    w.u64(escuadras.len() as u64);
    escuadras.iter().for_each(|e| escuadra_escribir(w, e));
}

fn heroe_leer(r: &mut Lector) -> Result<HeroeNucleo, ErrorFormato> {
    let (id, cuenta, faccion, controlador, liderazgo_base) = (r.u64()?, r.texto()?, opt_u32(r.opt_u64()?)?, controlador_de_u8(r.u8()?)?, r.i64()?);
    let presencia = Presencia { ubicacion: ubicacion_leer(r)?, desconecta_en: r.opt_i64()?, fuera: r.bool()? };
    let residencia = residencia_leer(r)?;
    let (nivel, experiencia, puntos_de_atributo) = (r.u32()?, r.i64()?, r.i64()?);
    let (puntos_repartidos, equipo, mochila, almacen_objetos) = (atributos_leer(r)?, equipo_leer(r)?, inventario_leer(r)?, inventario_leer(r)?);
    let consigna = (0..r.cuenta()?).map(|_| pieza_leer(r)).collect::<Result<_, _>>()?;
    let mut loadouts = Vec::new();
    for _ in 0..r.cuenta()? {
        loadouts.push(Loadout { id: r.u64()?, nombre: r.texto()?, escuadras: r.lista_u64()?, activo: r.bool()? });
    }
    let monedas = r.i64()?;
    let (herido_hasta, viveres, racion_en, almacen_personal) = (r.opt_i64()?, r.i64()?, r.opt_i64()?, carga_leer(r)?);
    let cupo = CupoDiario { dia: r.i64()?, comprado: carga_leer(r)? };
    let (columna, carro, sintetico) = (r.opt_u64()?, carga_leer(r)?, r.bool()?);
    let informes = (0..r.cuenta()?).map(|_| informe_leer(r)).collect::<Result<_, _>>()?;
    let mut plazas_recordadas = std::collections::BTreeMap::new();
    for _ in 0..r.cuenta()? {
        let (plaza, visto_en, almacen) = (r.u32()?, r.i64()?, carga_leer(r)?);
        let cola = (0..r.cuenta()?).map(|_| Ok(EdificioRecordado { id: r.u32()?, tipo: tipo_de_u8(r.u8()?)?, nivel: r.u8()?, completa_en: r.opt_i64()? })).collect::<Result<_, ErrorFormato>>()?;
        plazas_recordadas.insert(plaza, PlazaRecordada { visto_en, almacen, cola, guarnicion: r.lista_u64()? });
    }
    let residencia_cambiada_en = r.opt_i64()?;
    let alijos_abiertos = lista_u32_leer(r)?.into_iter().collect();
    let volver_a_base_en = r.opt_i64()?;
    let mut escuadras = Vec::new();
    for _ in 0..r.cuenta()? {
        escuadras.push(escuadra_leer(r)?);
    }
    let heroe = Heroe { id, controlador, liderazgo_base, presencia, residencia, nivel, experiencia, puntos_de_atributo, puntos_repartidos, equipo, mochila, almacen_objetos, consigna, loadouts, monedas, herido_hasta, viveres, racion_en, escuadras };
    Ok(HeroeNucleo { heroe, cuenta, faccion, almacen_personal, cupo, columna, carro, sintetico, informes, plazas_recordadas, residencia_cambiada_en, alijos_abiertos, volver_a_base_en })
}

pub(crate) fn relacion_a_u8(r: Relacion) -> u8 {
    match r {
        Relacion::Alianza => 0,
        Relacion::Vasallaje => 1,
        Relacion::Guerra => 2,
    }
}

pub(crate) fn relacion_de_u8(i: u8) -> Result<Relacion, ErrorFormato> {
    Ok(match i {
        0 => Relacion::Alianza,
        1 => Relacion::Vasallaje,
        2 => Relacion::Guerra,
        _ => return Err(ErrorFormato("relación desconocida")),
    })
}

/// Un objetivo de inspección o persecución: `u8` (0 columna, 1 caravana, 2 plaza) y la id.
pub(crate) fn objetivo_escribir(w: &mut Escritor, o: &Objetivo) {
    let (tag, id) = match o {
        Objetivo::Ejercito(id) => (0, id),
        Objetivo::Caravana(id) => (1, id),
        Objetivo::Asentamiento(id) => (2, id),
    };
    w.u8(tag);
    w.u64(*id);
}

pub(crate) fn objetivo_leer(r: &mut Lector) -> Result<Objetivo, ErrorFormato> {
    let (tag, id) = (r.u8()?, r.u64()?);
    Ok(match tag {
        0 => Objetivo::Ejercito(id),
        1 => Objetivo::Caravana(id),
        2 => Objetivo::Asentamiento(id),
        _ => return Err(ErrorFormato("objetivo desconocido")),
    })
}

fn avistadas_escribir(w: &mut Escritor, v: &[Avistada]) {
    w.u64(v.len() as u64);
    for Avistada { tropa, cantidad, nivel, heroe } in v {
        w.u8(tropa_a_u8(*tropa));
        w.i64(*cantidad);
        w.u8(*nivel);
        w.u64(*heroe);
    }
}

fn avistadas_leer(r: &mut Lector) -> Result<Vec<Avistada>, ErrorFormato> {
    (0..r.cuenta()?).map(|_| Ok(Avistada { tropa: tropa_de_u8(r.u8()?)?, cantidad: r.i64()?, nivel: r.u8()?, heroe: r.u64()? })).collect()
}

fn informe_escribir(w: &mut Escritor, i: &Informe) {
    let Informe { objetivo, visto_en, expira_en, donde, contenido } = i;
    objetivo_escribir(w, objetivo);
    w.i64(*visto_en);
    w.i64(*expira_en);
    w.punto(*donde);
    contenido_escribir(w, contenido);
}

/// Lo que se vio de cerca (el informe de inspección; la defensa de un Informe de plaza de la taberna, en `memoria`).
pub(crate) fn contenido_escribir(w: &mut Escritor, contenido: &Contenido) {
    match contenido {
        Contenido::Columna { faccion, heroes, escuadras } => {
            w.u8(0);
            w.opt_u64(faccion.map(u64::from));
            w.u64(heroes.len() as u64);
            for HeroeVisto { heroe, nivel, herido_hasta, mercenario } in heroes {
                w.u64(*heroe);
                w.u32(*nivel);
                w.opt_i64(*herido_hasta);
                w.bool(mercenario.is_some());
                if let Some(MercenarioVisto { contratado, ficha }) = mercenario {
                    w.bool(contratado.is_some());
                    w.texto(contratado.as_deref().unwrap_or(""));
                    w.bool(ficha.is_some());
                    let (rango, renombre, grados) = ficha.as_ref().map_or((0, 0, &[][..]), |(r, n, g)| (*r, *n, g.as_slice()));
                    w.u8(rango);
                    w.u32(renombre);
                    w.bytes(grados);
                }
            }
            avistadas_escribir(w, escuadras);
        }
        Contenido::Caravana { escoltada, recursos } => {
            w.u8(1);
            w.bool(*escoltada);
            w.u64(recursos.len() as u64);
            recursos.iter().for_each(|&r| w.u8(recurso_a_u8(r)));
        }
        Contenido::Plaza { faccion, heroes, guarnicion, recintos } => {
            w.u8(2);
            w.u32(*faccion);
            w.lista_u64(heroes);
            avistadas_escribir(w, guarnicion);
            w.u64(recintos.len() as u64);
            for RecintoAvistado { nivel, celdas, avance } in recintos {
                w.u8(*nivel);
                escribir_celdas(w, celdas);
                w.u32(*avance);
            }
        }
    }
}

fn informe_leer(r: &mut Lector) -> Result<Informe, ErrorFormato> {
    let objetivo = objetivo_leer(r)?;
    let (visto_en, expira_en, donde) = (r.i64()?, r.i64()?, r.punto()?);
    Ok(Informe { objetivo, visto_en, expira_en, donde, contenido: contenido_leer(r)? })
}

fn heroe_visto_leer(r: &mut Lector) -> Result<HeroeVisto, ErrorFormato> {
    let (heroe, nivel, herido_hasta) = (r.u64()?, r.u32()?, r.opt_i64()?);
    let mercenario = if !r.ban92 && r.bool()? {
        let (hay_contrato, texto, hay_ficha) = (r.bool()?, r.texto()?, r.bool()?);
        let (rango, renombre, grados) = (r.u8()?, r.u32()?, r.bytes()?.to_vec());
        Some(MercenarioVisto { contratado: hay_contrato.then_some(texto), ficha: hay_ficha.then_some((rango, renombre, grados)) })
    } else {
        None
    };
    Ok(HeroeVisto { heroe, nivel, herido_hasta, mercenario })
}

pub(crate) fn contenido_leer(r: &mut Lector) -> Result<Contenido, ErrorFormato> {
    Ok(match r.u8()? {
        0 => {
            let faccion = opt_u32(r.opt_u64()?)?;
            let heroes = (0..r.cuenta()?).map(|_| heroe_visto_leer(r)).collect::<Result<_, ErrorFormato>>()?;
            Contenido::Columna { faccion, heroes, escuadras: avistadas_leer(r)? }
        }
        1 => Contenido::Caravana { escoltada: r.bool()?, recursos: (0..r.cuenta()?).map(|_| recurso_de_u8(r.u8()?)).collect::<Result<_, _>>()? },
        2 => {
            let (faccion, heroes, guarnicion) = (r.u32()?, r.lista_u64()?, avistadas_leer(r)?);
            let recintos = (0..r.cuenta()?).map(|_| Ok(RecintoAvistado { nivel: r.u8()?, celdas: leer_celdas(r)?, avance: r.u32()? })).collect::<Result<_, ErrorFormato>>()?;
            Contenido::Plaza { faccion, heroes, guarnicion, recintos }
        }
        _ => return Err(ErrorFormato("contenido de informe desconocido")),
    })
}

fn seleccion_escribir(w: &mut Escritor, s: &Seleccion) {
    let Seleccion { escuadras, carga } = s;
    w.lista_u64(escuadras);
    carga_escribir(w, carga);
}

fn seleccion_leer(r: &mut Lector) -> Result<Seleccion, ErrorFormato> {
    Ok(Seleccion { escuadras: r.lista_u64()?, carga: carga_leer(r)? })
}

fn convocatoria_escribir(w: &mut Escritor, c: &Convocatoria) {
    let Convocatoria { id, faccion, lugar, lider, politica, integrantes, peticiones, creada_en } = c;
    w.u64(*id);
    w.u32(*faccion);
    let (tag, lugar) = match lugar {
        Lugar::Asentamiento(a) => (0, *a),
        Lugar::Campamento(k) => (1, *k),
    };
    w.u8(tag);
    w.u32(lugar);
    w.u64(*lider);
    w.u8(politica_a_u8(*politica));
    w.u64(integrantes.len() as u64);
    for Integrante { heroe, unido_en, seleccion } in integrantes {
        w.u64(*heroe);
        w.i64(*unido_en);
        seleccion_escribir(w, seleccion);
    }
    w.u64(peticiones.len() as u64);
    for Peticion { heroe, pedido_en, expira_en, seleccion } in peticiones {
        w.u64(*heroe);
        w.i64(*pedido_en);
        w.i64(*expira_en);
        seleccion_escribir(w, seleccion);
    }
    w.i64(*creada_en);
}

fn convocatoria_leer(r: &mut Lector) -> Result<Convocatoria, ErrorFormato> {
    let (id, faccion) = (r.u64()?, r.u32()?);
    let (tag, lugar) = (r.u8()?, r.u32()?);
    let lugar = match tag {
        0 => Lugar::Asentamiento(lugar),
        1 => Lugar::Campamento(lugar),
        _ => return Err(ErrorFormato("lugar de convocatoria desconocido")),
    };
    let (lider, politica) = (r.u64()?, politica_de_u8(r.u8()?)?);
    let mut integrantes = Vec::new();
    for _ in 0..r.cuenta()? {
        integrantes.push(Integrante { heroe: r.u64()?, unido_en: r.i64()?, seleccion: seleccion_leer(r)? });
    }
    let mut peticiones = Vec::new();
    for _ in 0..r.cuenta()? {
        peticiones.push(Peticion { heroe: r.u64()?, pedido_en: r.i64()?, expira_en: r.i64()?, seleccion: seleccion_leer(r)? });
    }
    Ok(Convocatoria { id, faccion, lugar, lider, politica, integrantes, peticiones, creada_en: r.i64()? })
}

pub(crate) fn escribir(w: &mut Escritor, m: &EstadoMilitar) {
    let EstadoMilitar { heroes, convocatorias, reclutas, eligieron, nombres, aspectos, residentes: _, por_cuenta: _ } = m;
    w.u64(heroes.len() as u64);
    heroes.values().for_each(|h| heroe_escribir(w, h));
    w.u64(convocatorias.len() as u64);
    convocatorias.values().for_each(|c| convocatoria_escribir(w, c));
    w.u64(reclutas.len() as u64);
    for (&campamento, Reclutas { poblacion, en }) in reclutas {
        w.u32(campamento);
        w.i64(*poblacion);
        w.i64(*en);
    }
    w.u64(eligieron.len() as u64);
    for (&campamento, &n) in eligieron {
        w.u32(campamento);
        w.u32(n);
    }
    w.u64(nombres.len() as u64);
    for (&heroe, nombre) in nombres {
        w.u64(heroe);
        w.texto(nombre);
    }
    w.u64(aspectos.len() as u64);
    for (&heroe, a) in aspectos {
        w.u64(heroe);
        aspecto_escribir(w, a);
    }
}

pub(crate) fn aspecto_escribir(w: &mut Escritor, a: &Aspecto) {
    w.bool(a.femenino);
    a.piezas().iter().for_each(|(_, p)| w.texto(p));
}

pub(crate) fn aspecto_leer(r: &mut Lector) -> Result<Aspecto, ErrorFormato> {
    Ok(Aspecto { femenino: r.bool()?, cabeza: r.texto()?, pelo: r.texto()?, barba: r.texto()?, cejas: r.texto()? })
}

pub(crate) fn leer(r: &mut Lector) -> Result<EstadoMilitar, ErrorFormato> {
    let mut m = EstadoMilitar::default();
    for _ in 0..r.cuenta()? {
        m.insertar(heroe_leer(r)?);
    }
    for _ in 0..r.cuenta()? {
        let c = convocatoria_leer(r)?;
        m.convocatorias.insert(c.id, c);
    }
    for _ in 0..r.cuenta()? {
        let campamento = r.u32()?;
        m.reclutas.insert(campamento, Reclutas { poblacion: r.i64()?, en: r.i64()? });
    }
    for _ in 0..r.cuenta()? {
        let campamento = r.u32()?;
        m.eligieron.insert(campamento, r.u32()?);
    }
    for _ in 0..r.cuenta()? {
        let heroe = r.u64()?;
        m.nombres.insert(heroe, r.texto()?);
    }
    for _ in 0..r.cuenta()? {
        let heroe = r.u64()?;
        m.aspectos.insert(heroe, aspecto_leer(r)?);
    }
    Ok(m)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_informe_de_ban92_se_lee_sin_lo_del_mercenario() {
        let informe = |mercenario| Contenido::Columna { faccion: Some(2), heroes: vec![HeroeVisto { heroe: 7, nivel: 3, herido_hasta: None, mercenario }], escuadras: vec![] };
        let mut w = Escritor::default();
        contenido_escribir(&mut w, &informe(None));
        let sin_escuadras = 8;
        w.0.remove(w.0.len() - sin_escuadras - 1);
        let mut r = Lector::nuevo(&w.0);
        r.ban92 = true;
        assert_eq!(contenido_leer(&mut r).unwrap(), informe(None));

        let mut w = Escritor::default();
        let visto = informe(Some(MercenarioVisto { contratado: Some("sequito".into()), ficha: Some((2, 40, vec![1, 0, 3])) }));
        contenido_escribir(&mut w, &visto);
        assert_eq!(contenido_leer(&mut Lector::nuevo(&w.0)).unwrap(), visto);
    }
}
