//! Serialización canónica de la economía de una plaza (`asentamiento::Asentamiento`) para el hash y las fotos. Cada estructura se
//! desestructura **entera** (sin `..`): si el crate añade un campo, esto deja de compilar y obliga a decidir cómo se guarda.
//!
//! Formato (BAN27: los almacenes guardan unidades enteras —cantidad múltiplo de 1000— y el resto oculto de sus flujos, en `(−1000, 1000)`; BAN20: BAN15 más los recintos de muralla de cada plaza, que ya no se guardan con su ciudad; BAN15 era BAN14, con la población entera, sus restos y la marca de recuperación del hambre, más las avanzadas de cada plaza; little endian, el de `codec`): `fundado_en i64 · nivel u32 · medidor{valor i64, racha u32, nivel_actual u32} ·
//! población{pesants, artesanos, nobleza: i64 (habitantes enteros) · restos 3 × i64 (milésimas de habitante, uno por clase) · nutrición i64 · recuperando bool · historial{n u64 · n × (consumido i64, necesidad i64)} · cesta{n u64 · n × (recurso u8, comido i64, cobertura i64)}} · almacén{N × (cantidad i64, capacidad i64, resto i64)} · políticas{n u64 ·
//! n × (id texto, cargo u8, expira_en i64)} · edificios{n u64 · n × edificio} · pueblos{n u64 · n × pueblo} · avanzadas{n u64 · n × avanzada} · recintos{n u64 · n × recinto} · ingresos_acarreo{n u64 · n × (recurso u8, hora i64, cantidad i64)} · siguiente_edificio u32 · ascenso{opt: nivel_objetivo u32,
//! iniciado_en i64, completa_en i64} · recetas_pausadas{n u64 · n × recurso u8} · consumo_pausado{n u64 · n × recurso u8} (BAN61) · política_alimentaria u8 (índice de `PoliticaAlimentaria`) · política_alimentaria_cambiada_en opt_i64 · auto_pausada bool · reserva_manual N × i64 · ocupado
//! bool · tomada{opt: desde i64, suelo_poblacion i64, nivel_reservado u32} · retomada_hasta opt_i64 (BAN87) · ultima_fiesta{opt: fiesta u8, desde i64} · tesoro_sin_saqueo_hasta opt_i64 · completados_pendientes u32 · destruido bool · ultimo_minuto i64 · tendencia{almacén N × i64 · población 3 × i64 · producido N × i64 · consumido N × i64 · comida_poblacion N × i64 · comida_guarnicion N × i64 · necesidad_poblacion i64 · necesidad_guarnicion i64 · saciedad i64} · orden{efectivo i64, minutos_bien u32, objetivo i64, estructural i64, sin_incidentes i64, factores{n u64 · n × (id texto, puntos i64)}, guarnicion i64, requerida i64}` (BAN22: la tendencia «+N/min» del último paso de minuto; lo producido y lo consumido, desde BAN48; lo comido, las necesidades y la saciedad, desde BAN72).
//! Un edificio: `id u32 · tipo u8 · estado u8 · completa_en opt_i64 · prioridad i64 · nivel_interno u8 · mejora{bool, nivel u8,
//! completa_en i64} · danado bool · fuente{u8: 0 ninguna, 1 nodo, 2 parcela; u32} · pausado_por_almacen bool · buey bool · receta{bool, recurso u8}` (BAN60: la receta activa de la bodega y la prensa).
//! Un pueblo: `id u64 · tipo u8 · sitio{u8: 0 nodo → u32; 1 punto → punto, fertilidad i64, cultivo u8} · nivel u32 · estado{u8: 0 pendiente → requerido y entregado, cada uno
//! n u64 · n × (recurso u8, i64); 1 en obra → completa_en i64; 2 activo} · mejora{opt: estado} · rebaño{opt: especie texto, cabezas i64} · almacén{N × (cantidad i64, capacidad i64, resto i64)} · carro opt_u64 ·
//! lleno bool · nombre texto · incidente` (BAN86, el incidente de orden público; BAN47, la aldea agrícola; antes `id · tipo · nodo u32 · estado · almacén · carro · lleno`, siempre sobre un nodo y de nivel 1).
//! Una avanzada: `id u64 · posición punto · etapa u8 (0 atalaya, 1 fuerte, 2 ciudadela) · estado{u8: 0 en construcción, 1 operativa, 2 en ruinas → invulnerable_hasta opt_i64} ·
//! obra{opt: tipo u8 (0 construir, 1 mejorar, 2 reparar) · requerido y entregado, cada uno n u64 · n × (recurso u8, i64) · completa_en opt_i64} · almacén{N × (cantidad i64, capacidad i64, resto i64)} · incidente` (BAN86).
//! Un recinto: `id u32 · nivel u8 · celdas{n u64 · n × (col i32, row i32, clase u8: 0 muro, 1 puerta, 2 torre)} · red_de_puertas{n u64 · n × (col i32, fila i32, camino bool)} ·
//! tras_pieza u32 (los dos desde BAN26) · avance i32 · mejora{opt: nivel u8, avance i32} ·
//! siguiente_celda_en opt_i64 · comprometido_en i64 · completado_en opt_i64`. La ciudad de la plaza (`codec_ciudad`) no guarda recintos: se derivan de estos al leer.
//! Los tipos y recursos van por su índice en el enum (`Tipo as u8`, `Recurso::indice`).

use crate::codec::{ErrorFormato, Escritor, Lector};
use asentamiento::asentamiento::{Ascenso, Asentamiento, Tendencia, Tomada};
use asentamiento::avanzadas::{Avanzada, Estado as EstadoAvanzada, Etapa, Obra, TipoObra};
use asentamiento::catalogo::{Tipo, TIPOS};
use asentamiento::edificio::{Edificio, Estado, Fuente, Mejora};
use asentamiento::mantenimiento::Medidor;
use asentamiento::orden::{Calculo, Fiesta, Incidente, Orden};
use asentamiento::poblacion::PoliticaAlimentaria;
use asentamiento::politicas::Activa;
use asentamiento::pueblos::{Cultivo, EstadoPueblo, IngresoAcarreo, Pueblo, Rebano, Sitio};
use asentamiento::recintos::{Mejora as MejoraDeRecinto, Recinto};
use asentamiento::recurso::{N, TODOS};
use asentamiento::{Almacen, Cargo, Costo, Politicas, Poblacion, Recurso};
use trazado::{Celda, CeldaDeRed, CeldaMuro, ClaseCelda};

pub(crate) fn tipo_a_u8(t: Tipo) -> u8 {
    t as u8
}

pub(crate) fn tipo_de_u8(i: u8) -> Result<Tipo, ErrorFormato> {
    TIPOS.get(i as usize).copied().ok_or(ErrorFormato("tipo de edificio desconocido"))
}

pub(crate) fn recurso_a_u8(r: Recurso) -> u8 {
    r.indice() as u8
}

pub(crate) fn recurso_de_u8(i: u8) -> Result<Recurso, ErrorFormato> {
    TODOS.get(i as usize).copied().ok_or(ErrorFormato("recurso desconocido"))
}

pub(crate) fn cargo_a_u8(c: Cargo) -> u8 {
    match c {
        Cargo::Gobernador => 0,
        Cargo::Tesorero => 1,
        Cargo::General => 2,
        Cargo::MaestroObras => 3,
        Cargo::MaestroCaravanas => 5,
    }
}

pub(crate) fn cargo_de_u8(i: u8) -> Result<Cargo, ErrorFormato> {
    Ok(match i {
        0 => Cargo::Gobernador,
        1 => Cargo::Tesorero,
        2 => Cargo::General,
        3 => Cargo::MaestroObras,
        5 => Cargo::MaestroCaravanas,
        _ => return Err(ErrorFormato("cargo desconocido")),
    })
}

fn estado_a_u8(e: Estado) -> u8 {
    match e {
        Estado::EnCola => 0,
        Estado::EnConstruccion => 1,
        Estado::Activo => 2,
    }
}

fn escribir_almacen(w: &mut Escritor, a: &Almacen) {
    let (cantidad, capacidad, resto) = a.partes();
    for i in 0..N {
        w.i64(cantidad[i]);
        w.i64(capacidad[i]);
        w.i64(resto[i]);
    }
}

fn leer_almacen(r: &mut Lector) -> Result<Almacen, ErrorFormato> {
    let (mut cantidad, mut capacidad, mut resto) = ([0; N], [0; N], [0; N]);
    for i in 0..N {
        cantidad[i] = r.i64()?;
        capacidad[i] = r.i64()?;
        resto[i] = r.i64()?;
    }
    Ok(Almacen::desde_partes(cantidad, capacidad, resto))
}

pub(crate) fn escribir_avanzada(w: &mut Escritor, a: &Avanzada) {
    let Avanzada { id, posicion, etapa, estado, obra, almacen, incidente } = a;
    w.u64(*id);
    w.punto(*posicion);
    w.u8(etapa.indice() as u8);
    match estado {
        EstadoAvanzada::EnConstruccion => w.u8(0),
        EstadoAvanzada::Operativa => w.u8(1),
        EstadoAvanzada::EnRuinas { invulnerable_hasta } => {
            w.u8(2);
            w.opt_i64(*invulnerable_hasta);
        }
        EstadoAvanzada::Destruida => unreachable!("una avanzada destruida sale del estado: no se guarda"),
    }
    match obra {
        Some(Obra { tipo, requerido, entregado, completa_en }) => {
            w.bool(true);
            w.u8(*tipo as u8);
            escribir_costo(w, requerido);
            escribir_costo(w, entregado);
            w.opt_i64(*completa_en);
        }
        None => w.bool(false),
    }
    escribir_almacen(w, almacen);
    escribir_incidente(w, incidente);
}

/// `incidente{u8: 0 ninguno; 1 resistencia → desde i64; 2 ocupación → desde i64, gravedad u8, nivel_plaza u32}` (BAN86).
fn escribir_incidente(w: &mut Escritor, i: &Option<Incidente>) {
    match i {
        None => w.u8(0),
        Some(Incidente::Resistencia { desde }) => {
            w.u8(1);
            w.i64(*desde);
        }
        Some(Incidente::Ocupacion { desde, gravedad, nivel_plaza }) => {
            w.u8(2);
            w.i64(*desde);
            w.u8(*gravedad);
            w.u32(*nivel_plaza);
        }
    }
}

fn leer_incidente(r: &mut Lector) -> Result<Option<Incidente>, ErrorFormato> {
    Ok(match r.u8()? {
        0 => None,
        1 => Some(Incidente::Resistencia { desde: r.i64()? }),
        2 => Some(Incidente::Ocupacion { desde: r.i64()?, gravedad: r.u8()?, nivel_plaza: r.u32()? }),
        _ => return Err(ErrorFormato("incidente desconocido")),
    })
}

pub(crate) fn leer_avanzada(r: &mut Lector) -> Result<Avanzada, ErrorFormato> {
    let (id, posicion) = (r.u64()?, r.punto()?);
    let etapa = Etapa::TODAS.get(r.u8()? as usize).copied().ok_or(ErrorFormato("etapa de avanzada desconocida"))?;
    let estado = match r.u8()? {
        0 => EstadoAvanzada::EnConstruccion,
        1 => EstadoAvanzada::Operativa,
        2 => EstadoAvanzada::EnRuinas { invulnerable_hasta: r.opt_i64()? },
        _ => return Err(ErrorFormato("estado de avanzada desconocido")),
    };
    let obra = if r.bool()? {
        let tipo = match r.u8()? {
            0 => TipoObra::Construir,
            1 => TipoObra::Mejorar,
            2 => TipoObra::Reparar,
            _ => return Err(ErrorFormato("tipo de obra de avanzada desconocido")),
        };
        Some(Obra { tipo, requerido: leer_costo(r)?, entregado: leer_costo(r)?, completa_en: r.opt_i64()? })
    } else {
        None
    };
    Ok(Avanzada { id, posicion, etapa, estado, obra, almacen: leer_almacen(r)?, incidente: leer_incidente(r)? })
}

fn escribir_estado_pueblo(w: &mut Escritor, e: &EstadoPueblo) {
    match e {
        EstadoPueblo::Pendiente { requerido, entregado } => {
            w.u8(0);
            escribir_costo(w, requerido);
            escribir_costo(w, entregado);
        }
        EstadoPueblo::EnObra { completa_en } => {
            w.u8(1);
            w.i64(*completa_en);
        }
        EstadoPueblo::Activo => w.u8(2),
    }
}

fn leer_estado_pueblo(r: &mut Lector) -> Result<EstadoPueblo, ErrorFormato> {
    Ok(match r.u8()? {
        0 => EstadoPueblo::Pendiente { requerido: leer_costo(r)?, entregado: leer_costo(r)? },
        1 => EstadoPueblo::EnObra { completa_en: r.i64()? },
        2 => EstadoPueblo::Activo,
        _ => return Err(ErrorFormato("estado de pueblo desconocido")),
    })
}

fn escribir_costo(w: &mut Escritor, c: &Costo) {
    w.u64(c.len() as u64);
    for &(rec, n) in c {
        w.u8(recurso_a_u8(rec));
        w.i64(n);
    }
}

fn leer_costo(r: &mut Lector) -> Result<Costo, ErrorFormato> {
    let mut c = Costo::new();
    for _ in 0..r.cuenta()? {
        c.push((recurso_de_u8(r.u8()?)?, r.i64()?));
    }
    Ok(c)
}

fn clase_a_u8(c: ClaseCelda) -> u8 {
    match c {
        ClaseCelda::Muro => 0,
        ClaseCelda::Puerta => 1,
        ClaseCelda::Torre => 2,
    }
}

fn clase_de_u8(i: u8) -> Result<ClaseCelda, ErrorFormato> {
    Ok(match i {
        0 => ClaseCelda::Muro,
        1 => ClaseCelda::Puerta,
        2 => ClaseCelda::Torre,
        _ => return Err(ErrorFormato("clase de celda de muralla desconocida")),
    })
}

/// Las celdas de un anillo: `n u64 · n × (col i32, fila i32, clase u8)`.
pub(crate) fn escribir_celdas(w: &mut Escritor, celdas: &[CeldaMuro]) {
    w.u64(celdas.len() as u64);
    for CeldaMuro { celda: Celda { col, row }, clase } in celdas {
        w.i32(*col);
        w.i32(*row);
        w.u8(clase_a_u8(*clase));
    }
}

pub(crate) fn leer_celdas(r: &mut Lector) -> Result<Vec<CeldaMuro>, ErrorFormato> {
    (0..r.cuenta()?).map(|_| Ok(CeldaMuro { celda: Celda::new(r.i32()?, r.i32()?), clase: clase_de_u8(r.u8()?)? })).collect()
}

fn escribir_recinto(w: &mut Escritor, r: &Recinto) {
    let Recinto { id, nivel, celdas, red_de_puertas, tras_pieza, avance, mejora, siguiente_celda_en, comprometido_en, completado_en } = r;
    w.u32(*id);
    w.u8(*nivel);
    escribir_celdas(w, celdas);
    w.u64(red_de_puertas.len() as u64);
    for CeldaDeRed { celda: Celda { col, row }, camino } in red_de_puertas {
        w.i32(*col);
        w.i32(*row);
        w.bool(*camino);
    }
    w.u32(*tras_pieza);
    w.i32(*avance);
    match mejora {
        Some(MejoraDeRecinto { nivel, avance }) => {
            w.bool(true);
            w.u8(*nivel);
            w.i32(*avance);
        }
        None => w.bool(false),
    }
    w.opt_i64(*siguiente_celda_en);
    w.i64(*comprometido_en);
    w.opt_i64(*completado_en);
}

fn leer_recinto(r: &mut Lector) -> Result<Recinto, ErrorFormato> {
    let (id, nivel) = (r.u32()?, r.u8()?);
    if !(1..=3).contains(&nivel) {
        return Err(ErrorFormato("nivel de recinto desconocido"));
    }
    let celdas = leer_celdas(r)?;
    if celdas.is_empty() {
        return Err(ErrorFormato("recinto sin celdas"));
    }
    let red_de_puertas = (0..r.cuenta()?).map(|_| Ok(CeldaDeRed { celda: Celda::new(r.i32()?, r.i32()?), camino: r.bool()? })).collect::<Result<Vec<_>, ErrorFormato>>()?;
    let tras_pieza = r.u32()?;
    let ultima = celdas.len() as i32 - 1;
    let avance = r.i32()?;
    let mejora = if r.bool()? { Some(MejoraDeRecinto { nivel: r.u8()?, avance: r.i32()? }) } else { None };
    if !(-1..=ultima).contains(&avance) || mejora.is_some_and(|m| m.nivel != nivel + 1 || m.nivel > 3 || !(-1..ultima).contains(&m.avance)) {
        return Err(ErrorFormato("avance de recinto fuera del anillo"));
    }
    Ok(Recinto { id, nivel, celdas, red_de_puertas, tras_pieza, avance, mejora, siguiente_celda_en: r.opt_i64()?, comprometido_en: r.i64()?, completado_en: r.opt_i64()? })
}

pub(crate) fn escribir(w: &mut Escritor, a: &Asentamiento) {
    let Asentamiento {
        fundado_en,
        nivel,
        medidor,
        poblacion,
        almacen,
        politicas,
        edificios,
        pueblos,
        avanzadas,
        recintos,
        ingresos_acarreo,
        siguiente_edificio,
        ascenso,
        recetas_pausadas,
        consumo_pausado,
        politica_alimentaria,
        politica_alimentaria_cambiada_en,
        auto_pausada,
        reserva_manual,
        ocupado,
        tomada,
        retomada_hasta,
        ultima_fiesta,
        tesoro_sin_saqueo_hasta,
        completados_pendientes,
        destruido,
        ultimo_minuto,
        tendencia,
        aviso_solvencia: _,
        orden,
    } = a;
    w.i64(*fundado_en);
    w.u32(*nivel);
    let Medidor { valor, racha, nivel_actual } = medidor;
    w.i64(*valor);
    w.u32(*racha);
    w.u32(*nivel_actual);
    let Poblacion { pesants, artesanos, nobleza, restos, nutricion, recuperando, historial, cesta } = poblacion;
    [pesants, artesanos, nobleza].iter().for_each(|&&x| w.i64(x));
    restos.iter().for_each(|&x| w.i64(x));
    w.i64(*nutricion);
    w.bool(*recuperando);
    w.u64(historial.len() as u64);
    historial.iter().for_each(|&(consumido, necesidad)| {
        w.i64(consumido);
        w.i64(necesidad);
    });
    w.u64(cesta.len() as u64);
    cesta.iter().for_each(|&(bien, comido, cobertura)| {
        w.u8(recurso_a_u8(bien));
        w.i64(comido);
        w.i64(cobertura);
    });
    escribir_almacen(w, almacen);
    w.u64(politicas.activas().len() as u64);
    for Activa { id, cargo, expira_en } in politicas.activas() {
        w.texto(id);
        w.u8(cargo_a_u8(*cargo));
        w.i64(*expira_en);
    }
    w.u64(edificios.len() as u64);
    for e in edificios {
        let Edificio { id, tipo, estado, completa_en, prioridad, nivel_interno, mejora, mejora_en_cola, danado, fuente, pausado_por_almacen, buey, receta } = e;
        w.u32(*id);
        w.u8(tipo_a_u8(*tipo));
        w.u8(estado_a_u8(*estado));
        w.opt_i64(*completa_en);
        w.i64(*prioridad);
        w.u8(*nivel_interno);
        match mejora {
            Some(Mejora { nivel_objetivo, completa_en }) => {
                w.bool(true);
                w.u8(*nivel_objetivo);
                w.i64(*completa_en);
            }
            None => w.bool(false),
        }
        w.bool(*mejora_en_cola);
        w.bool(*danado);
        match fuente {
            None => w.u8(0),
            // La etiqueta 1 fue la del nodo de un edificio (ya no existe): queda sin usar y se rechaza al leer.
            Some(Fuente::Parcela(p)) => {
                w.u8(2);
                w.u32(*p);
            }
        }
        w.bool(*pausado_por_almacen);
        w.bool(*buey);
        w.bool(receta.is_some());
        if let Some(insumo) = receta {
            w.u8(recurso_a_u8(*insumo));
        }
    }
    w.u64(pueblos.len() as u64);
    for Pueblo { id, tipo, sitio, nivel, estado, mejora, rebano, almacen, carro, lleno, nombre, incidente } in pueblos {
        w.u64(*id);
        w.u8(tipo_a_u8(*tipo));
        match sitio {
            Sitio::Nodo(n) => {
                w.u8(0);
                w.u32(*n);
            }
            Sitio::Punto { pos, fertilidad, cultivo } => {
                w.u8(1);
                w.punto(*pos);
                w.i64(*fertilidad);
                w.u8(*cultivo as u8);
            }
        }
        w.u32(*nivel);
        escribir_estado_pueblo(w, estado);
        w.bool(mejora.is_some());
        if let Some(m) = mejora {
            escribir_estado_pueblo(w, m);
        }
        w.bool(rebano.is_some());
        if let Some(Rebano { especie, cabezas }) = rebano {
            w.texto(especie);
            w.i64(*cabezas);
        }
        escribir_almacen(w, almacen);
        w.opt_u64(*carro);
        w.bool(*lleno);
        w.texto(nombre);
        escribir_incidente(w, incidente);
    }
    w.u64(avanzadas.len() as u64);
    avanzadas.iter().for_each(|av| escribir_avanzada(w, av));
    w.u64(recintos.len() as u64);
    recintos.iter().for_each(|rec| escribir_recinto(w, rec));
    w.u64(ingresos_acarreo.len() as u64);
    for IngresoAcarreo { recurso, hora, cantidad } in ingresos_acarreo {
        w.u8(recurso_a_u8(*recurso));
        w.i64(*hora);
        w.i64(*cantidad);
    }
    w.u32(*siguiente_edificio);
    match ascenso {
        Some(Ascenso { nivel_objetivo, iniciado_en, completa_en }) => {
            w.bool(true);
            w.u32(*nivel_objetivo);
            w.i64(*iniciado_en);
            w.i64(*completa_en);
        }
        None => w.bool(false),
    }
    w.u64(recetas_pausadas.len() as u64);
    recetas_pausadas.iter().for_each(|&r| w.u8(recurso_a_u8(r)));
    w.u64(consumo_pausado.len() as u64);
    consumo_pausado.iter().for_each(|&r| w.u8(recurso_a_u8(r)));
    w.u8(*politica_alimentaria as u8);
    w.opt_i64(*politica_alimentaria_cambiada_en);
    w.bool(*auto_pausada);
    reserva_manual.iter().for_each(|&x| w.i64(x));
    w.bool(*ocupado);
    w.bool(tomada.is_some());
    if let Some(Tomada { desde, suelo_poblacion, nivel_reservado }) = tomada {
        w.i64(*desde);
        w.i64(*suelo_poblacion);
        w.u32(*nivel_reservado);
    }
    w.opt_i64(*retomada_hasta);
    w.bool(ultima_fiesta.is_some());
    if let Some((fiesta, desde)) = ultima_fiesta {
        w.u8(*fiesta as u8);
        w.i64(*desde);
    }
    w.opt_i64(*tesoro_sin_saqueo_hasta);
    w.u32(*completados_pendientes);
    w.bool(*destruido);
    w.i64(*ultimo_minuto);
    tendencia.almacen.iter().for_each(|&x| w.i64(x));
    tendencia.poblacion.iter().for_each(|&x| w.i64(x));
    tendencia.producido.iter().chain(&tendencia.consumido).for_each(|&x| w.i64(x));
    tendencia.comida_poblacion.iter().chain(&tendencia.comida_guarnicion).for_each(|&x| w.i64(x));
    [tendencia.necesidad_poblacion, tendencia.necesidad_guarnicion, tendencia.saciedad].iter().for_each(|&x| w.i64(x));
    let Orden { efectivo, minutos_bien, calculo: Calculo { objetivo, estructural, sin_incidentes, factores, guarnicion, requerida } } = orden;
    w.i64(*efectivo);
    w.u32(*minutos_bien);
    [objetivo, estructural, sin_incidentes].iter().for_each(|&&x| w.i64(x));
    w.u64(factores.len() as u64);
    for (id, puntos) in factores {
        w.texto(id);
        w.i64(*puntos);
    }
    [guarnicion, requerida].iter().for_each(|&&x| w.i64(x));
}

pub(crate) fn leer(r: &mut Lector) -> Result<Asentamiento, ErrorFormato> {
    let (fundado_en, nivel) = (r.i64()?, r.u32()?);
    let medidor = Medidor { valor: r.i64()?, racha: r.u32()?, nivel_actual: r.u32()? };
    let (pesants, artesanos, nobleza) = (r.i64()?, r.i64()?, r.i64()?);
    let restos = [r.i64()?, r.i64()?, r.i64()?];
    let (nutricion, recuperando) = (r.i64()?, r.bool()?);
    let historial = (0..r.cuenta()?).map(|_| Ok((r.i64()?, r.i64()?))).collect::<Result<Vec<_>, ErrorFormato>>()?;
    let cesta = (0..r.cuenta()?).map(|_| Ok((recurso_de_u8(r.u8()?)?, r.i64()?, r.i64()?))).collect::<Result<Vec<_>, ErrorFormato>>()?;
    let poblacion = Poblacion { pesants, artesanos, nobleza, restos, nutricion, recuperando, historial, cesta };
    let almacen = leer_almacen(r)?;
    let mut activas = Vec::new();
    for _ in 0..r.cuenta()? {
        activas.push(Activa { id: r.texto()?, cargo: cargo_de_u8(r.u8()?)?, expira_en: r.i64()? });
    }
    let mut edificios = Vec::new();
    for _ in 0..r.cuenta()? {
        let (id, tipo) = (r.u32()?, tipo_de_u8(r.u8()?)?);
        let estado = match r.u8()? {
            0 => Estado::EnCola,
            1 => Estado::EnConstruccion,
            2 => Estado::Activo,
            _ => return Err(ErrorFormato("estado de edificio desconocido")),
        };
        let (completa_en, prioridad, nivel_interno) = (r.opt_i64()?, r.i64()?, r.u8()?);
        let mejora = if r.bool()? { Some(Mejora { nivel_objetivo: r.u8()?, completa_en: r.i64()? }) } else { None };
        let mejora_en_cola = r.bool()?;
        let danado = r.bool()?;
        let fuente = match r.u8()? {
            0 => None,
            2 => Some(Fuente::Parcela(r.u32()?)),
            _ => return Err(ErrorFormato("fuente de edificio desconocida")),
        };
        let (pausado_por_almacen, buey) = (r.bool()?, r.bool()?);
        let receta = if r.bool()? { Some(recurso_de_u8(r.u8()?)?) } else { None };
        edificios.push(Edificio { id, tipo, estado, completa_en, prioridad, nivel_interno, mejora, mejora_en_cola, danado, fuente, pausado_por_almacen, buey, receta });
    }
    let mut pueblos = Vec::new();
    for _ in 0..r.cuenta()? {
        let (id, tipo) = (r.u64()?, tipo_de_u8(r.u8()?)?);
        let sitio = match r.u8()? {
            0 => Sitio::Nodo(r.u32()?),
            1 => Sitio::Punto { pos: r.punto()?, fertilidad: r.i64()?, cultivo: *Cultivo::TODOS.get(usize::from(r.u8()?)).ok_or(ErrorFormato("cultivo de aldea desconocido"))? },
            _ => return Err(ErrorFormato("sitio de pueblo desconocido")),
        };
        let (nivel, estado) = (r.u32()?, leer_estado_pueblo(r)?);
        let mejora = if r.bool()? { Some(leer_estado_pueblo(r)?) } else { None };
        let rebano = if r.bool()? { Some(Rebano { especie: r.texto()?, cabezas: r.i64()? }) } else { None };
        pueblos.push(Pueblo { id, tipo, sitio, nivel, estado, mejora, rebano, almacen: leer_almacen(r)?, carro: r.opt_u64()?, lleno: r.bool()?, nombre: r.texto()?, incidente: leer_incidente(r)? });
    }
    let mut avanzadas = Vec::new();
    for _ in 0..r.cuenta()? {
        avanzadas.push(leer_avanzada(r)?);
    }
    let mut recintos = Vec::new();
    for _ in 0..r.cuenta()? {
        recintos.push(leer_recinto(r)?);
    }
    let mut ingresos_acarreo = Vec::new();
    for _ in 0..r.cuenta()? {
        ingresos_acarreo.push(IngresoAcarreo { recurso: recurso_de_u8(r.u8()?)?, hora: r.i64()?, cantidad: r.i64()? });
    }
    let siguiente_edificio = r.u32()?;
    let ascenso = if r.bool()? { Some(Ascenso { nivel_objetivo: r.u32()?, iniciado_en: r.i64()?, completa_en: r.i64()? }) } else { None };
    let mut recetas_pausadas = Vec::new();
    for _ in 0..r.cuenta()? {
        recetas_pausadas.push(recurso_de_u8(r.u8()?)?);
    }
    let consumo_pausado = (0..r.cuenta()?).map(|_| recurso_de_u8(r.u8()?)).collect::<Result<Vec<_>, _>>()?;
    let politica_alimentaria = *PoliticaAlimentaria::TODAS.get(r.u8()? as usize).ok_or(ErrorFormato("política alimentaria desconocida"))?;
    let politica_alimentaria_cambiada_en = r.opt_i64()?;
    let auto_pausada = r.bool()?;
    let mut reserva_manual = [0; N];
    for x in reserva_manual.iter_mut() {
        *x = r.i64()?;
    }
    let ocupado = r.bool()?;
    let tomada = if r.bool()? { Some(Tomada { desde: r.i64()?, suelo_poblacion: r.i64()?, nivel_reservado: r.u32()? }) } else { None };
    let retomada_hasta = r.opt_i64()?;
    let ultima_fiesta = if r.bool()? { Some((*Fiesta::TODAS.get(r.u8()? as usize).ok_or(ErrorFormato("fiesta desconocida"))?, r.i64()?)) } else { None };
    let tesoro_sin_saqueo_hasta = r.opt_i64()?;
    Ok(Asentamiento {
        fundado_en,
        nivel,
        medidor,
        poblacion,
        almacen,
        politicas: Politicas::desde_activas(activas),
        edificios,
        pueblos,
        avanzadas,
        recintos,
        ingresos_acarreo,
        siguiente_edificio,
        ascenso,
        recetas_pausadas,
        consumo_pausado,
        politica_alimentaria,
        politica_alimentaria_cambiada_en,
        auto_pausada,
        reserva_manual,
        ocupado,
        tomada,
        retomada_hasta,
        ultima_fiesta,
        tesoro_sin_saqueo_hasta,
        completados_pendientes: r.u32()?,
        destruido: r.bool()?,
        ultimo_minuto: r.i64()?,
        tendencia: {
            let mut t = Tendencia::default();
            for x in &mut t.almacen {
                *x = r.i64()?;
            }
            for x in &mut t.poblacion {
                *x = r.i64()?;
            }
            for x in t.producido.iter_mut().chain(&mut t.consumido) {
                *x = r.i64()?;
            }
            for x in t.comida_poblacion.iter_mut().chain(&mut t.comida_guarnicion) {
                *x = r.i64()?;
            }
            (t.necesidad_poblacion, t.necesidad_guarnicion, t.saciedad) = (r.i64()?, r.i64()?, r.i64()?);
            t
        },
        aviso_solvencia: Default::default(),
        orden: leer_orden(r)?,
    })
}

fn leer_orden(r: &mut Lector) -> Result<Orden, ErrorFormato> {
    let (efectivo, minutos_bien, objetivo, estructural, sin_incidentes) = (r.i64()?, r.u32()?, r.i64()?, r.i64()?, r.i64()?);
    let mut factores = Vec::new();
    for _ in 0..r.cuenta()? {
        factores.push((r.texto()?, r.i64()?));
    }
    Ok(Orden { efectivo, minutos_bien, calculo: Calculo { objetivo, estructural, sin_incidentes, factores, guarnicion: r.i64()?, requerida: r.i64()? } })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn bytes_de(a: &Asentamiento) -> Vec<u8> {
        let mut w = Escritor::default();
        escribir(&mut w, a);
        w.0
    }

    #[test]
    fn un_asentamiento_da_ida_y_vuelta_con_los_mismos_bytes() {
        let r = asentamiento::Reglas::cargar();
        let bytes = bytes_de(&Asentamiento::fundar(&r, 0, &[], 3));
        let mut lector = Lector::nuevo(&bytes);
        let leida = leer(&mut lector).unwrap();
        lector.fin().unwrap();
        assert_eq!(bytes_de(&leida), bytes);
    }

    #[test]
    fn el_aceite_de_sesamo_el_recurso_42_entra_en_la_foto_al_escribir_y_al_leer() {
        // Economia_Construccion §2: el último recurso del almacén y de la lista de consumo pausado.
        let r = asentamiento::Reglas::cargar();
        let mut a = Asentamiento::fundar(&r, 0, &[(Recurso::AceiteSesamo, 300_000)], 3);
        a.consumo_pausado = vec![Recurso::AceiteSesamo];
        let bytes = bytes_de(&a);
        let leida = leer(&mut Lector::nuevo(&bytes)).unwrap();
        assert_eq!((leida.almacen.cantidad(Recurso::AceiteSesamo), &leida.consumo_pausado[..]), (300_000, &[Recurso::AceiteSesamo][..]));
    }

    #[test]
    fn la_politica_alimentaria_su_plazo_el_historial_de_cobertura_y_la_cesta_entran_en_la_foto() {
        let r = asentamiento::Reglas::cargar();
        let mut a = Asentamiento::fundar(&r, 0, &[], 3);
        a.elegir_politica_alimentaria(&r, 90_000, PoliticaAlimentaria::Racionamiento).unwrap();
        a.poblacion.historial = vec![(1_500, 2_000), (0, 2_000)];
        a.poblacion.recuperando = true;
        a.poblacion.cesta = vec![(Recurso::Carne, 1_500, 600_000), (Recurso::Vino, 2_000, 1_000_000)];
        let bytes = bytes_de(&a);
        let leida = leer(&mut Lector::nuevo(&bytes)).unwrap();
        assert_eq!((leida.politica_alimentaria, leida.politica_alimentaria_cambiada_en), (PoliticaAlimentaria::Racionamiento, Some(90_000)));
        assert_eq!((&leida.poblacion.historial[..], leida.poblacion.recuperando), (&[(1_500, 2_000), (0, 2_000)][..], true));
        assert_eq!(leida.poblacion.cesta, a.poblacion.cesta);
        assert_eq!(bytes_de(&leida), bytes);
    }
}
