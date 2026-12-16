//! Serialización canónica del comercio (`EstadoComercio`) para el hash y las fotos. Cada estructura se desestructura **entera** (sin `..`):
//! si el crate `comercio` añade un campo, esto deja de compilar y obliga a decidir cómo se guarda.
//!
//! Formato (little endian, el de `codec`): `siguiente_acuerdo u64 · siguiente_orden u64 · siguiente_caravana u64 ·
//! acuerdos{n u64 · n × acuerdo} · libro{órdenes{n u64 · n × orden} · historial{ídem}} · flota{n u64 · n × caravana} ·
//! reputación{n u64 · n × (facción u32, valor i64, t0 i64, alianzas u32)} · última caravana{n u64 · n × (plaza u64, instante i64)} ·
//! red{aristas{n u64 · n × (x0,y0,x1,y1 i64)} · rutas{n u64 · n × (origen u32, destino u32, facción u32, aristas{n u64 · n × arista}, último
//! lanzamiento i64)}} · reparto{n u64 · n × (plaza u64, instante i64)} · mercenarios{contadores{carga} · repone{carga} (BAN27) · repone_en i64 · stock{n u64 · n ×
//! (campamento u32, carga)} · pulso opt_i64} · rutas de acarreo{n u64 · n × (pueblo u64, facción u32, puntos{n u64 · n × punto}, costes{n u64 · n × i64}, paradas{n u64 · n × (ciudad u32, distancia i64)})} (BAN42) · carros libres{n u64 · n × (plaza u64, carros{n u64 · n × (tipo u8, animal u8)})} · llamadas a casa{n u64 · n × (caravana u64, por u64, vence i64)} (BAN79) · caravanas perdidas{n u64 · n × (plaza u64, perdidas{n u64 · n × (caravana u64, nombre texto, tipo u8, causa u8, posición punto, carga, carros u32, en i64)})} (BAN82) · flujo neto{n u64 · n × (menor u32, mayor u32, recurso u8, desde i64, valor i64)} · importado{n u64 · n × (plaza u64, recurso u8, desde i64, valor i64)}`. El carro (`suministro`) y las caravanas adjuntas de cada columna viajan con la columna
//! (`estado`); la residencia, el almacén personal y el cupo diario de cada comprador, con su héroe (`codec_militar`).
//! Un acuerdo: `id u64 · a u32 · b u32 · líneas_a{n u64 · n × (recurso u8, total i64, entregada i64)} · líneas_b · creado_en i64 ·
//! aceptado_en opt_i64 · expira_en i64 · estado u8 · propuesto_por opt_u64 (BAN83)`. Una orden: `id u64 · plaza u32 · tipo u8 · recurso u8 · cantidad i64 · cumplida i64 ·
//! precio i64 · apartado i64 · creado_en i64 · expira_en i64 · estado u8`. Una carga: `n u64 · n × (recurso u8, cantidad i64)`. Una caravana: `id u64 ·
//! tipo u8 · origen u32 · destino opt_u64 · contenido{carga} · carros{n u64 · n × (tipo u8, animal u8: 255 ninguno)} · estado u8 ·
//! posición · ruta{n u64 · n × punto} · costes{n u64 · n × i64} · plan{bool · generación u32 · n u32 · n × (punto, instante i64)} · peajes{n u64 · n × (ciudad u32,
//! progreso i64)} · escalas{n u64 · n × (plaza u32, entra i64, sale i64)} (BAN68) · origen_acuerdo{bool · id u64 · lado u8} · prepara_hasta opt_i64 · escolta{n u64 · n × (id u64, héroe u64, liderazgo
//! i64)} · escolta_mercenarios{n u64 · n × héroe u64} (mercenarios en la escolta, 2026-12-07) · reservada_manual bool · anfitriona opt_u64 · antes_de_batalla u8 (255 ninguno) · pausada_desde opt_i64 · de_campamento bool · encargo{bool · modo u8 ·
//! destino u32 · salir_en opt_i64 · parada del origen · parada del destino · vueltas u32 · punta u8 · fase u8 · fin_paso opt_i64 · cancelado bool · inicio_paso opt_i64 · detener bool (estos dos desde BAN56) · llego_en opt_i64 (BAN67) · mas{n u64 · n × (plaza u32, parada)} · tramo u8 (BAN69)} (BAN52) · nombre texto (BAN55) · ultima_salida i64 · protegida_hasta opt_i64`.
//! Una parada: `recoger{n u64 · n × (recurso u8, cantidad i64, precio_max opt_i64)} · esperar_existencias bool · dejar{n u64 · n × (recurso u8, tope opt_i64,
//! precio_min opt_i64)} · desechar_sobrante bool`.

use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::codec_economia::{recurso_a_u8, recurso_de_u8};
use crate::estado_comercio::{CausaPerdida, CaravanaPerdida, EstadoComercio, EstadoMercenarios, Llamada, RutaAcarreo, Trazado};
use base::{Plan, Vertice};
use comercio::caravana::{Animal, Caravana, Carro, Escuadra, EstadoCaravana, TipoCaravana, TipoCarro};
use comercio::encargo::{Encargo, Fase, LineaDejar, LineaRecoger, Modo, Parada, ParadaEn, Punta};
use comercio::flujo::Cuenta;
use comercio::mercenarios::{MercadoMercenario, StockCampamento};
use comercio::orden_mercado::{EstadoOrden, LibroOrdenes, OrdenMercado, TipoOrden};
use comercio::red_caminos::{Arista, RedCaminos, RutaComercial};
use comercio::reputacion::Reputacion;
use comercio::trueque::{AcuerdoTrueque, EstadoTrueque, Linea};
use comercio::viaje::{Escala, Peaje};
use comercio::{Carga, Lado, Reglas};

const NINGUNO: u8 = 255;

fn estado_trueque_a_u8(e: EstadoTrueque) -> u8 {
    match e {
        EstadoTrueque::Propuesto => 0,
        EstadoTrueque::Activo => 1,
        EstadoTrueque::Cumplido => 2,
        EstadoTrueque::Expirado => 3,
        EstadoTrueque::Rechazado => 4,
        EstadoTrueque::Retirado => 5,
    }
}

fn estado_trueque_de_u8(i: u8) -> Result<EstadoTrueque, ErrorFormato> {
    Ok(match i {
        0 => EstadoTrueque::Propuesto,
        1 => EstadoTrueque::Activo,
        2 => EstadoTrueque::Cumplido,
        3 => EstadoTrueque::Expirado,
        4 => EstadoTrueque::Rechazado,
        5 => EstadoTrueque::Retirado,
        _ => return Err(ErrorFormato("estado de trueque desconocido")),
    })
}

fn lado_a_u8(l: Lado) -> u8 {
    match l {
        Lado::A => 0,
        Lado::B => 1,
    }
}

fn lado_de_u8(i: u8) -> Result<Lado, ErrorFormato> {
    match i {
        0 => Ok(Lado::A),
        1 => Ok(Lado::B),
        _ => Err(ErrorFormato("lado de trueque desconocido")),
    }
}

pub(crate) fn tipo_orden_a_u8(t: TipoOrden) -> u8 {
    match t {
        TipoOrden::Compra => 0,
        TipoOrden::Venta => 1,
    }
}

fn tipo_orden_de_u8(i: u8) -> Result<TipoOrden, ErrorFormato> {
    match i {
        0 => Ok(TipoOrden::Compra),
        1 => Ok(TipoOrden::Venta),
        _ => Err(ErrorFormato("tipo de orden desconocido")),
    }
}

fn estado_orden_a_u8(e: EstadoOrden) -> u8 {
    match e {
        EstadoOrden::Activa => 0,
        EstadoOrden::Cumplida => 1,
        EstadoOrden::Expirada => 2,
        EstadoOrden::Cancelada => 3,
    }
}

fn estado_orden_de_u8(i: u8) -> Result<EstadoOrden, ErrorFormato> {
    match i {
        0 => Ok(EstadoOrden::Activa),
        1 => Ok(EstadoOrden::Cumplida),
        2 => Ok(EstadoOrden::Expirada),
        3 => Ok(EstadoOrden::Cancelada),
        _ => Err(ErrorFormato("estado de orden desconocido")),
    }
}

fn tipo_caravana_a_u8(t: TipoCaravana) -> u8 {
    match t {
        TipoCaravana::Comercial => 0,
        TipoCaravana::Construccion => 1,
        TipoCaravana::Militar => 2,
        TipoCaravana::Contrabando => 3,
        TipoCaravana::Acarreo => 4,
    }
}

fn tipo_caravana_de_u8(i: u8) -> Result<TipoCaravana, ErrorFormato> {
    Ok(match i {
        0 => TipoCaravana::Comercial,
        1 => TipoCaravana::Construccion,
        2 => TipoCaravana::Militar,
        3 => TipoCaravana::Contrabando,
        4 => TipoCaravana::Acarreo,
        _ => return Err(ErrorFormato("tipo de caravana desconocido")),
    })
}

pub(crate) fn tipo_carro_a_u8(t: TipoCarro) -> u8 {
    match t {
        TipoCarro::Basico => 0,
        TipoCarro::Reforzado => 1,
    }
}

pub(crate) fn tipo_carro_de_u8(i: u8) -> Result<TipoCarro, ErrorFormato> {
    match i {
        0 => Ok(TipoCarro::Basico),
        1 => Ok(TipoCarro::Reforzado),
        _ => Err(ErrorFormato("tipo de carro desconocido")),
    }
}

pub(crate) fn animal_a_u8(a: Animal) -> u8 {
    match a {
        Animal::Buey => 0,
        Animal::Caballo => 1,
        Animal::Camello => 2,
    }
}

pub(crate) fn animal_de_u8(i: u8) -> Result<Animal, ErrorFormato> {
    match i {
        0 => Ok(Animal::Buey),
        1 => Ok(Animal::Caballo),
        2 => Ok(Animal::Camello),
        _ => Err(ErrorFormato("animal desconocido")),
    }
}

fn estado_caravana_a_u8(e: EstadoCaravana) -> u8 {
    match e {
        EstadoCaravana::Disponible => 0,
        EstadoCaravana::Preparando => 1,
        EstadoCaravana::EnTransito => 2,
        EstadoCaravana::Retornando => 3,
        EstadoCaravana::Aparcada => 4,
        EstadoCaravana::Adjunta => 5,
        EstadoCaravana::EnBatalla => 6,
        EstadoCaravana::Esperando => 7,
        EstadoCaravana::EnTaller => 8,
    }
}

fn estado_caravana_de_u8(i: u8) -> Result<EstadoCaravana, ErrorFormato> {
    Ok(match i {
        0 => EstadoCaravana::Disponible,
        1 => EstadoCaravana::Preparando,
        2 => EstadoCaravana::EnTransito,
        3 => EstadoCaravana::Retornando,
        4 => EstadoCaravana::Aparcada,
        5 => EstadoCaravana::Adjunta,
        6 => EstadoCaravana::EnBatalla,
        7 => EstadoCaravana::Esperando,
        8 => EstadoCaravana::EnTaller,
        _ => return Err(ErrorFormato("estado de caravana desconocido")),
    })
}

pub(crate) fn carga_escribir(w: &mut Escritor, c: &Carga) {
    w.u64(c.len() as u64);
    for (&r, &n) in c {
        w.u8(recurso_a_u8(r));
        w.i64(n);
    }
}

pub(crate) fn carga_leer(r: &mut Lector) -> Result<Carga, ErrorFormato> {
    let mut c = Carga::new();
    for _ in 0..r.cuenta()? {
        let (rec, n) = (recurso_de_u8(r.u8()?)?, r.i64()?);
        c.insert(rec, n);
    }
    Ok(c)
}

fn lineas_escribir(w: &mut Escritor, lineas: &[Linea]) {
    w.u64(lineas.len() as u64);
    for l in lineas {
        let Linea { recurso, cantidad_total, cantidad_entregada } = l;
        w.u8(recurso_a_u8(*recurso));
        w.i64(*cantidad_total);
        w.i64(*cantidad_entregada);
    }
}

fn lineas_leer(r: &mut Lector) -> Result<Vec<Linea>, ErrorFormato> {
    let mut v = Vec::new();
    for _ in 0..r.cuenta()? {
        v.push(Linea { recurso: recurso_de_u8(r.u8()?)?, cantidad_total: r.i64()?, cantidad_entregada: r.i64()? });
    }
    Ok(v)
}

fn acuerdo_escribir(w: &mut Escritor, a: &AcuerdoTrueque) {
    let AcuerdoTrueque { id, a: lado_a, b, lineas_a, lineas_b, creado_en, aceptado_en, expira_en, estado, propuesto_por } = a;
    w.u64(*id);
    w.u32(*lado_a);
    w.u32(*b);
    lineas_escribir(w, lineas_a);
    lineas_escribir(w, lineas_b);
    w.i64(*creado_en);
    w.opt_i64(*aceptado_en);
    w.i64(*expira_en);
    w.u8(estado_trueque_a_u8(*estado));
    w.opt_u64(*propuesto_por);
}

fn acuerdo_leer(r: &mut Lector) -> Result<AcuerdoTrueque, ErrorFormato> {
    Ok(AcuerdoTrueque {
        id: r.u64()?,
        a: r.u32()?,
        b: r.u32()?,
        lineas_a: lineas_leer(r)?,
        lineas_b: lineas_leer(r)?,
        creado_en: r.i64()?,
        aceptado_en: r.opt_i64()?,
        expira_en: r.i64()?,
        estado: estado_trueque_de_u8(r.u8()?)?,
        propuesto_por: r.opt_u64()?,
    })
}

fn orden_escribir(w: &mut Escritor, o: &OrdenMercado) {
    let OrdenMercado { id, asentamiento, tipo, recurso, cantidad, cantidad_cumplida, precio_unitario, apartado, creado_en, expira_en, estado } = o;
    w.u64(*id);
    w.u32(*asentamiento);
    w.u8(tipo_orden_a_u8(*tipo));
    w.u8(recurso_a_u8(*recurso));
    w.i64(*cantidad);
    w.i64(*cantidad_cumplida);
    w.i64(*precio_unitario);
    w.i64(*apartado);
    w.i64(*creado_en);
    w.i64(*expira_en);
    w.u8(estado_orden_a_u8(*estado));
}

fn orden_leer(r: &mut Lector) -> Result<OrdenMercado, ErrorFormato> {
    Ok(OrdenMercado {
        id: r.u64()?,
        asentamiento: r.u32()?,
        tipo: tipo_orden_de_u8(r.u8()?)?,
        recurso: recurso_de_u8(r.u8()?)?,
        cantidad: r.i64()?,
        cantidad_cumplida: r.i64()?,
        precio_unitario: r.i64()?,
        apartado: r.i64()?,
        creado_en: r.i64()?,
        expira_en: r.i64()?,
        estado: estado_orden_de_u8(r.u8()?)?,
    })
}

fn carro_escribir(w: &mut Escritor, k: &Carro) {
    w.u8(tipo_carro_a_u8(k.tipo));
    w.u8(k.animal.map_or(NINGUNO, animal_a_u8));
}

fn carro_leer(r: &mut Lector) -> Result<Carro, ErrorFormato> {
    let tipo = tipo_carro_de_u8(r.u8()?)?;
    let animal = match r.u8()? {
        NINGUNO => None,
        i => Some(animal_de_u8(i)?),
    };
    Ok(Carro { tipo, animal })
}

fn caravana_escribir(w: &mut Escritor, c: &Caravana) {
    let Caravana {
        id,
        tipo,
        origen,
        destino,
        contenido,
        carros,
        estado,
        posicion,
        ruta,
        costes,
        plan,
        peajes,
        escalas,
        origen_acuerdo,
        prepara_hasta,
        escolta,
        escolta_mercenarios,
        reservada_manual,
        anfitriona,
        antes_de_batalla,
        pausada_desde,
        de_campamento,
        encargo,
        nombre,
        ultima_salida,
        protegida_hasta,
    } = c;
    w.u64(*id);
    w.u8(tipo_caravana_a_u8(*tipo));
    w.u32(*origen);
    w.opt_u64(destino.map(u64::from));
    carga_escribir(w, contenido);
    w.u64(carros.len() as u64);
    carros.iter().for_each(|k| carro_escribir(w, k));
    w.u8(estado_caravana_a_u8(*estado));
    w.punto(*posicion);
    w.u64(ruta.len() as u64);
    ruta.iter().for_each(|&p| w.punto(p));
    w.u64(costes.len() as u64);
    costes.iter().for_each(|&c| w.i64(c));
    match plan {
        Some(Plan { generacion, vertices }) => {
            w.bool(true);
            w.u32(*generacion);
            w.u32(vertices.len() as u32);
            for v in vertices {
                w.punto(v.p);
                w.i64(v.en);
            }
        }
        None => w.bool(false),
    }
    w.u64(peajes.len() as u64);
    for Peaje { ciudad, progreso } in peajes {
        w.u32(*ciudad);
        w.i64(*progreso);
    }
    w.u64(escalas.len() as u64);
    for Escala { plaza, entra, sale } in escalas {
        w.u32(*plaza);
        w.i64(*entra);
        w.i64(*sale);
    }
    match origen_acuerdo {
        Some((a, lado)) => {
            w.bool(true);
            w.u64(*a);
            w.u8(lado_a_u8(*lado));
        }
        None => w.bool(false),
    }
    w.opt_i64(*prepara_hasta);
    w.u64(escolta.len() as u64);
    for Escuadra { id, heroe, liderazgo } in escolta {
        w.u64(*id);
        w.u64(*heroe);
        w.i64(*liderazgo);
    }
    w.u64(escolta_mercenarios.len() as u64);
    escolta_mercenarios.iter().for_each(|&h| w.u64(h));
    w.bool(*reservada_manual);
    w.opt_u64(anfitriona.map(u64::from));
    w.u8(antes_de_batalla.map_or(NINGUNO, estado_caravana_a_u8));
    w.opt_i64(*pausada_desde);
    w.bool(*de_campamento);
    match encargo {
        Some(e) => {
            w.bool(true);
            encargo_escribir(w, e);
        }
        None => w.bool(false),
    }
    w.texto(nombre);
    w.i64(*ultima_salida);
    w.opt_i64(*protegida_hasta);
}

pub(crate) fn modo_a_u8(m: Modo) -> u8 {
    match m {
        Modo::Ruta => 0,
        Modo::Envio => 1,
    }
}

pub(crate) fn modo_de_u8(i: u8) -> Result<Modo, ErrorFormato> {
    match i {
        0 => Ok(Modo::Ruta),
        1 => Ok(Modo::Envio),
        _ => Err(ErrorFormato("modo de encargo desconocido")),
    }
}

fn encargo_escribir(w: &mut Escritor, e: &Encargo) {
    let Encargo { modo, destino, salir_en, en_origen, en_destino, vueltas, punta, fase, fin_paso, cancelado, inicio_paso, detener, llego_en, mas, tramo } = e;
    w.u8(modo_a_u8(*modo));
    w.u32(*destino);
    w.opt_i64(*salir_en);
    parada_escribir(w, en_origen);
    parada_escribir(w, en_destino);
    w.u32(*vueltas);
    w.u8(match punta {
        Punta::Origen => 0,
        Punta::Destino => 1,
    });
    w.u8(match fase {
        Fase::Espera => 0,
        Fase::Descarga => 1,
        Fase::Carga => 2,
    });
    w.opt_i64(*fin_paso);
    w.bool(*cancelado);
    w.opt_i64(*inicio_paso);
    w.bool(*detener);
    w.opt_i64(*llego_en);
    w.u64(mas.len() as u64);
    for ParadaEn { plaza, parada } in mas {
        w.u32(*plaza);
        parada_escribir(w, parada);
    }
    w.u8(*tramo);
}

pub(crate) fn parada_escribir(w: &mut Escritor, p: &Parada) {
    let Parada { recoger, esperar_existencias, dejar, desechar_sobrante } = p;
    w.u64(recoger.len() as u64);
    for LineaRecoger { recurso, cantidad, precio_max } in recoger {
        w.u8(recurso_a_u8(*recurso));
        w.i64(*cantidad);
        w.opt_i64(*precio_max);
    }
    w.bool(*esperar_existencias);
    w.u64(dejar.len() as u64);
    for LineaDejar { recurso, tope, precio_min } in dejar {
        w.u8(recurso_a_u8(*recurso));
        w.opt_i64(*tope);
        w.opt_i64(*precio_min);
    }
    w.bool(*desechar_sobrante);
}

fn encargo_leer(r: &mut Lector) -> Result<Encargo, ErrorFormato> {
    let modo = modo_de_u8(r.u8()?)?;
    let (destino, salir_en) = (r.u32()?, r.opt_i64()?);
    let (en_origen, en_destino) = (parada_leer(r)?, parada_leer(r)?);
    let vueltas = r.u32()?;
    let punta = match r.u8()? {
        0 => Punta::Origen,
        1 => Punta::Destino,
        _ => return Err(ErrorFormato("punta de encargo desconocida")),
    };
    let fase = match r.u8()? {
        0 => Fase::Espera,
        1 => Fase::Descarga,
        2 => Fase::Carga,
        _ => return Err(ErrorFormato("fase de encargo desconocida")),
    };
    let (fin_paso, cancelado) = (r.opt_i64()?, r.bool()?);
    let (inicio_paso, detener, llego_en) = (r.opt_i64()?, r.bool()?, r.opt_i64()?);
    let mut mas = Vec::new();
    for _ in 0..r.cuenta()? {
        mas.push(ParadaEn { plaza: r.u32()?, parada: parada_leer(r)? });
    }
    let tramo = r.u8()?;
    Ok(Encargo { modo, destino, salir_en, en_origen, en_destino, vueltas, punta, fase, fin_paso, cancelado, inicio_paso, detener, llego_en, mas, tramo })
}

/// Las paradas de después del destino de una orden de encargo: `n u64 · n × (plaza u64, parada)`.
pub(crate) fn mas_escribir(w: &mut Escritor, mas: &[(u64, Parada)]) {
    w.u64(mas.len() as u64);
    for (plaza, parada) in mas {
        w.u64(*plaza);
        parada_escribir(w, parada);
    }
}

pub(crate) fn mas_leer(r: &mut Lector) -> Result<Vec<(u64, Parada)>, ErrorFormato> {
    let mut mas = Vec::new();
    for _ in 0..r.cuenta()? {
        mas.push((r.u64()?, parada_leer(r)?));
    }
    Ok(mas)
}

pub(crate) fn parada_leer(r: &mut Lector) -> Result<Parada, ErrorFormato> {
    let mut recoger = Vec::new();
    for _ in 0..r.cuenta()? {
        recoger.push(LineaRecoger { recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, precio_max: r.opt_i64()? });
    }
    let esperar_existencias = r.bool()?;
    let mut dejar = Vec::new();
    for _ in 0..r.cuenta()? {
        dejar.push(LineaDejar { recurso: recurso_de_u8(r.u8()?)?, tope: r.opt_i64()?, precio_min: r.opt_i64()? });
    }
    Ok(Parada { recoger, esperar_existencias, dejar, desechar_sobrante: r.bool()? })
}

fn id32(v: u64) -> Result<u32, ErrorFormato> {
    u32::try_from(v).map_err(|_| ErrorFormato("id de asentamiento fuera de rango"))
}

fn caravana_leer(r: &mut Lector) -> Result<Caravana, ErrorFormato> {
    let (id, tipo, origen) = (r.u64()?, tipo_caravana_de_u8(r.u8()?)?, r.u32()?);
    let destino = r.opt_u64()?.map(id32).transpose()?;
    let contenido = carga_leer(r)?;
    let mut carros = Vec::new();
    for _ in 0..r.cuenta()? {
        carros.push(carro_leer(r)?);
    }
    let estado = estado_caravana_de_u8(r.u8()?)?;
    let posicion = r.punto()?;
    let mut ruta = Vec::new();
    for _ in 0..r.cuenta()? {
        ruta.push(r.punto()?);
    }
    let mut costes = Vec::new();
    for _ in 0..r.cuenta()? {
        costes.push(r.i64()?);
    }
    let plan = if r.bool()? {
        let generacion = r.u32()?;
        let mut vertices = Vec::new();
        for _ in 0..r.u32()? {
            vertices.push(Vertice { p: r.punto()?, en: r.i64()? });
        }
        Some(Plan { generacion, vertices })
    } else {
        None
    };
    let mut peajes = Vec::new();
    for _ in 0..r.cuenta()? {
        peajes.push(Peaje { ciudad: r.u32()?, progreso: r.i64()? });
    }
    let mut escalas = Vec::new();
    for _ in 0..r.cuenta()? {
        escalas.push(Escala { plaza: r.u32()?, entra: r.i64()?, sale: r.i64()? });
    }
    let origen_acuerdo = if r.bool()? { Some((r.u64()?, lado_de_u8(r.u8()?)?)) } else { None };
    let prepara_hasta = r.opt_i64()?;
    let mut escolta = Vec::new();
    for _ in 0..r.cuenta()? {
        escolta.push(Escuadra { id: r.u64()?, heroe: r.u64()?, liderazgo: r.i64()? });
    }
    let mut escolta_mercenarios = Vec::new();
    for _ in 0..r.cuenta()? {
        escolta_mercenarios.push(r.u64()?);
    }
    let reservada_manual = r.bool()?;
    let anfitriona = r.opt_u64()?.map(id32).transpose()?;
    let antes_de_batalla = match r.u8()? {
        NINGUNO => None,
        i => Some(estado_caravana_de_u8(i)?),
    };
    let (pausada_desde, de_campamento) = (r.opt_i64()?, r.bool()?);
    let encargo = if r.bool()? { Some(encargo_leer(r)?) } else { None };
    let nombre = r.texto()?;
    let ultima_salida = r.i64()?;
    let protegida_hasta = r.opt_i64()?;
    Ok(Caravana {
        id,
        tipo,
        origen,
        destino,
        contenido,
        carros,
        estado,
        posicion,
        ruta,
        costes,
        plan,
        peajes,
        escalas,
        origen_acuerdo,
        prepara_hasta,
        escolta,
        escolta_mercenarios,
        reservada_manual,
        anfitriona,
        antes_de_batalla,
        pausada_desde,
        de_campamento,
        encargo,
        nombre,
        ultima_salida,
        protegida_hasta,
    })
}

fn arista_escribir(w: &mut Escritor, a: &Arista) {
    let ((x0, y0), (x1, y1)) = a;
    w.i64(*x0);
    w.i64(*y0);
    w.i64(*x1);
    w.i64(*y1);
}

fn arista_leer(r: &mut Lector) -> Result<Arista, ErrorFormato> {
    Ok(((r.i64()?, r.i64()?), (r.i64()?, r.i64()?)))
}

fn red_escribir(w: &mut Escritor, red: &RedCaminos) {
    let aristas: Vec<&Arista> = red.aristas().collect();
    w.u64(aristas.len() as u64);
    aristas.into_iter().for_each(|a| arista_escribir(w, a));
    let rutas: Vec<_> = red.rutas().collect();
    w.u64(rutas.len() as u64);
    for RutaComercial { origen, destino, faccion, aristas, ultimo_lanzamiento } in rutas {
        w.u32(*origen);
        w.u32(*destino);
        w.u32(*faccion);
        w.u64(aristas.len() as u64);
        aristas.iter().for_each(|a| arista_escribir(w, a));
        w.i64(*ultimo_lanzamiento);
    }
}

fn red_leer(r: &mut Lector) -> Result<RedCaminos, ErrorFormato> {
    let mut aristas = Vec::new();
    for _ in 0..r.cuenta()? {
        aristas.push(arista_leer(r)?);
    }
    let mut rutas = Vec::new();
    for _ in 0..r.cuenta()? {
        let (origen, destino, faccion) = (r.u32()?, r.u32()?, r.u32()?);
        let mut propias = Vec::new();
        for _ in 0..r.cuenta()? {
            propias.push(arista_leer(r)?);
        }
        rutas.push(RutaComercial { origen, destino, faccion, aristas: propias, ultimo_lanzamiento: r.i64()? });
    }
    Ok(RedCaminos::desde_partes(aristas, rutas))
}

fn mercenarios_escribir(w: &mut Escritor, m: &EstadoMercenarios) {
    let EstadoMercenarios { mercado, stock, pulso } = m;
    let MercadoMercenario { contadores, repone, repone_en } = mercado;
    carga_escribir(w, contadores);
    carga_escribir(w, repone);
    w.i64(*repone_en);
    w.u64(stock.len() as u64);
    for (&campamento, s) in stock {
        w.u32(campamento);
        carga_escribir(w, &s.stock);
    }
    w.opt_i64(*pulso);
}

fn mercenarios_leer(r: &mut Lector) -> Result<EstadoMercenarios, ErrorFormato> {
    let mut m = EstadoMercenarios { mercado: MercadoMercenario { contadores: carga_leer(r)?, repone: carga_leer(r)?, repone_en: r.i64()? }, ..EstadoMercenarios::default() };
    for _ in 0..r.cuenta()? {
        let campamento = r.u32()?;
        m.stock.insert(campamento, StockCampamento { stock: carga_leer(r)? });
    }
    m.pulso = r.opt_i64()?;
    Ok(m)
}

pub(crate) fn escribir(w: &mut Escritor, c: &EstadoComercio) {
    let EstadoComercio { acuerdos, libro, flota, reputacion, ultima_caravana, red, reparto, mercenarios, rutas_acarreo, carros_libres, llamadas, perdidas, flujo, importado, siguiente_acuerdo, siguiente_orden, siguiente_caravana } = c;
    w.u64(*siguiente_acuerdo);
    w.u64(*siguiente_orden);
    w.u64(*siguiente_caravana);
    w.u64(acuerdos.len() as u64);
    acuerdos.iter().for_each(|a| acuerdo_escribir(w, a));
    let LibroOrdenes { ordenes, historial } = libro;
    w.u64(ordenes.len() as u64);
    ordenes.iter().for_each(|o| orden_escribir(w, o));
    w.u64(historial.len() as u64);
    historial.iter().for_each(|o| orden_escribir(w, o));
    w.u64(flota.len() as u64);
    flota.iter().for_each(|c| caravana_escribir(w, c));
    w.u64(reputacion.len() as u64);
    for (&faccion, rep) in reputacion {
        let (valor, t0) = rep.ancla();
        w.u32(faccion);
        w.i64(valor);
        w.i64(t0);
        w.u32(rep.alianzas());
    }
    w.u64(ultima_caravana.len() as u64);
    for (&plaza, &t) in ultima_caravana {
        w.u64(plaza);
        w.i64(t);
    }
    red_escribir(w, red);
    w.u64(reparto.len() as u64);
    for (&plaza, &t) in reparto {
        w.u64(plaza);
        w.i64(t);
    }
    mercenarios_escribir(w, mercenarios);
    w.u64(rutas_acarreo.len() as u64);
    for (&pueblo, RutaAcarreo { faccion, trazado: Trazado { puntos, costes, paradas } }) in rutas_acarreo {
        w.u64(pueblo);
        w.u32(*faccion);
        w.u64(puntos.len() as u64);
        puntos.iter().for_each(|&p| w.punto(p));
        w.u64(costes.len() as u64);
        costes.iter().for_each(|&c| w.i64(c));
        w.u64(paradas.len() as u64);
        for &(ciudad, d) in paradas {
            w.u32(ciudad);
            w.i64(d);
        }
    }
    w.u64(carros_libres.len() as u64);
    for (&plaza, carros) in carros_libres {
        w.u64(plaza);
        w.u64(carros.len() as u64);
        carros.iter().for_each(|k| carro_escribir(w, k));
    }
    w.u64(llamadas.len() as u64);
    for (&caravana, l) in llamadas {
        w.u64(caravana);
        w.u64(l.por);
        w.i64(l.vence);
    }
    w.u64(perdidas.len() as u64);
    for (&plaza, lista) in perdidas {
        w.u64(plaza);
        w.u64(lista.len() as u64);
        for p in lista {
            w.u64(p.caravana);
            w.texto(&p.nombre);
            w.u8(tipo_caravana_a_u8(p.tipo));
            w.u8(p.causa as u8);
            w.punto(p.posicion);
            carga_escribir(w, &p.contenido);
            w.u32(p.carros);
            w.i64(p.en);
        }
    }
    w.u64(flujo.len() as u64);
    for (&(menor, mayor, recurso), c) in flujo {
        w.u32(menor);
        w.u32(mayor);
        w.u8(recurso_a_u8(recurso));
        w.i64(c.desde);
        w.i64(c.valor);
    }
    w.u64(importado.len() as u64);
    for (&(plaza, recurso), c) in importado {
        w.u64(plaza);
        w.u8(recurso_a_u8(recurso));
        w.i64(c.desde);
        w.i64(c.valor);
    }
}

fn causa_de_u8(i: u8) -> Result<CausaPerdida, ErrorFormato> {
    Ok(match i {
        1 => CausaPerdida::Batalla,
        3 => CausaPerdida::SinCamino,
        4 => CausaPerdida::SinPlaza,
        5 => CausaPerdida::SinPueblo,
        6 => CausaPerdida::Ruina,
        _ => return Err(ErrorFormato("causa de pérdida de caravana desconocida")),
    })
}

pub(crate) fn leer(r: &mut Lector, reglas: &Reglas) -> Result<EstadoComercio, ErrorFormato> {
    let mut c = EstadoComercio { siguiente_acuerdo: r.u64()?, siguiente_orden: r.u64()?, siguiente_caravana: r.u64()?, ..EstadoComercio::default() };
    for _ in 0..r.cuenta()? {
        c.acuerdos.push(acuerdo_leer(r)?);
    }
    for _ in 0..r.cuenta()? {
        c.libro.ordenes.push(orden_leer(r)?);
    }
    for _ in 0..r.cuenta()? {
        c.libro.historial.push(orden_leer(r)?);
    }
    for _ in 0..r.cuenta()? {
        c.flota.push(caravana_leer(r)?);
    }
    for _ in 0..r.cuenta()? {
        let (faccion, valor, t0, alianzas) = (r.u32()?, r.i64()?, r.i64()?, r.u32()?);
        c.reputacion.insert(faccion, Reputacion::desde(&reglas.reputacion, valor, t0, alianzas));
    }
    for _ in 0..r.cuenta()? {
        c.ultima_caravana.insert(r.u64()?, r.i64()?);
    }
    c.red = red_leer(r)?;
    for _ in 0..r.cuenta()? {
        c.reparto.insert(r.u64()?, r.i64()?);
    }
    c.mercenarios = mercenarios_leer(r)?;
    for _ in 0..r.cuenta()? {
        let (pueblo, faccion) = (r.u64()?, r.u32()?);
        let mut t = Trazado { puntos: vec![], costes: vec![], paradas: vec![] };
        for _ in 0..r.cuenta()? {
            t.puntos.push(r.punto()?);
        }
        for _ in 0..r.cuenta()? {
            t.costes.push(r.i64()?);
        }
        for _ in 0..r.cuenta()? {
            t.paradas.push((r.u32()?, r.i64()?));
        }
        c.rutas_acarreo.insert(pueblo, RutaAcarreo { faccion, trazado: t });
    }
    for _ in 0..r.cuenta()? {
        let plaza = r.u64()?;
        let mut carros = Vec::new();
        for _ in 0..r.cuenta()? {
            carros.push(carro_leer(r)?);
        }
        c.carros_libres.insert(plaza, carros);
    }
    for _ in 0..r.cuenta()? {
        c.llamadas.insert(r.u64()?, Llamada { por: r.u64()?, vence: r.i64()? });
    }
    for _ in 0..r.cuenta()? {
        let plaza = r.u64()?;
        let mut lista = Vec::new();
        for _ in 0..r.cuenta()? {
            lista.push(CaravanaPerdida {
                caravana: r.u64()?,
                nombre: r.texto()?,
                tipo: tipo_caravana_de_u8(r.u8()?)?,
                causa: causa_de_u8(r.u8()?)?,
                posicion: r.punto()?,
                contenido: carga_leer(r)?,
                carros: r.u32()?,
                en: r.i64()?,
            });
        }
        c.perdidas.insert(plaza, lista);
    }
    for _ in 0..r.cuenta()? {
        c.flujo.insert((r.u32()?, r.u32()?, recurso_de_u8(r.u8()?)?), Cuenta { desde: r.i64()?, valor: r.i64()? });
    }
    for _ in 0..r.cuenta()? {
        c.importado.insert((r.u64()?, recurso_de_u8(r.u8()?)?), Cuenta { desde: r.i64()?, valor: r.i64()? });
    }
    Ok(c)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use asentamiento::Recurso;
    use base::Punto;

    /// Un estado de comercio con una sola caravana.
    fn estado_con(c: Caravana) -> EstadoComercio {
        EstadoComercio { flota: vec![c], ..EstadoComercio::default() }
    }

    fn bytes_de(c: &EstadoComercio) -> Vec<u8> {
        let mut w = Escritor::default();
        escribir(&mut w, c);
        w.0
    }

    /// Un envío a medio ciclo con todos los campos del encargo en uso: hora de salida, las dos paradas con líneas de recoger y de dejar (con y sin tope, con y sin precio) y los dos
    /// interruptores, una vuelta hecha, esperando en el destino mientras carga, con su fin de paso y cancelado.
    fn encargo_completo() -> Encargo {
        let linea_recoger = |recurso, cantidad, precio_max| LineaRecoger { recurso, cantidad, precio_max };
        let linea_dejar = |recurso, tope, precio_min| LineaDejar { recurso, tope, precio_min };
        Encargo {
            modo: Modo::Envio,
            destino: 7,
            salir_en: Some(90_000),
            en_origen: Parada {
                recoger: vec![linea_recoger(Recurso::Cobre, 50_000, None), linea_recoger(Recurso::Estano, 20_000, Some(3_000_000))],
                esperar_existencias: true,
                dejar: vec![linea_dejar(Recurso::Madera, None, None), linea_dejar(Recurso::Cobre, Some(10_000), Some(1_000_000))],
                desechar_sobrante: false,
            },
            en_destino: Parada {
                recoger: vec![linea_recoger(Recurso::Estano, 5_000, Some(2_000_000))],
                esperar_existencias: false,
                dejar: vec![linea_dejar(Recurso::Estano, Some(1_000), None), linea_dejar(Recurso::Cobre, None, Some(500_000))],
                desechar_sobrante: true,
            },
            vueltas: 1,
            punta: Punta::Destino,
            fase: Fase::Carga,
            fin_paso: Some(123_456),
            cancelado: true,
            inicio_paso: Some(100_000),
            detener: true,
            llego_en: Some(95_000),
            mas: vec![ParadaEn { plaza: 9, parada: Parada { recoger: vec![linea_recoger(Recurso::Madera, 7_000, None)], ..Parada::default() } }],
            tramo: 1,
        }
    }

    fn caravana(encargo: Option<Encargo>) -> Caravana {
        Caravana { encargo, ..Caravana::nueva(3, 1, Punto::new(10, 20)) }
    }

    #[test]
    fn un_encargo_completo_da_ida_y_vuelta_campo_a_campo() {
        let original = estado_con(Caravana { nombre: "La de Tirinto".into(), protegida_hasta: Some(4_500_000), ..caravana(Some(encargo_completo())) });
        let bytes = bytes_de(&original);
        let mut r = Lector::nuevo(&bytes);
        let leido = leer(&mut r, &comercio::Reglas::cargar()).unwrap();
        r.fin().unwrap();
        let (esperado, e) = (encargo_completo(), leido.flota[0].encargo.as_ref().expect("la caravana conserva el encargo"));
        assert_eq!((e.modo, e.destino, e.salir_en), (esperado.modo, esperado.destino, esperado.salir_en));
        assert_eq!((&e.en_origen, &e.en_destino), (&esperado.en_origen, &esperado.en_destino));
        assert_eq!((e.vueltas, e.punta, e.fase, e.fin_paso, e.cancelado, e.inicio_paso, e.detener, e.llego_en), (1, Punta::Destino, Fase::Carga, Some(123_456), true, Some(100_000), true, Some(95_000)));
        assert_eq!(leido.flota[0].nombre, "La de Tirinto");
        assert_eq!(leido.flota[0], original.flota[0]);
        assert_eq!(bytes_de(&leido), bytes, "guardarla de nuevo da los mismos bytes");
    }

    #[test]
    fn los_carros_libres_dan_ida_y_vuelta() {
        let mut original = EstadoComercio::default();
        original.carros_libres.insert(7, vec![Carro { tipo: TipoCarro::Reforzado, animal: Some(Animal::Camello) }, Carro { tipo: TipoCarro::Basico, animal: None }]);
        let bytes = bytes_de(&original);
        let leido = leer(&mut Lector::nuevo(&bytes), &comercio::Reglas::cargar()).unwrap();
        assert_eq!(leido.carros_libres, original.carros_libres);
        assert_eq!(bytes_de(&leido), bytes);
    }

    #[test]
    fn las_caravanas_perdidas_dan_ida_y_vuelta() {
        let mut original = EstadoComercio::default();
        let p = CaravanaPerdida { caravana: 9, nombre: "Ánfora".into(), tipo: TipoCaravana::Acarreo, causa: CausaPerdida::SinCamino, posicion: Punto::new(3_000, 4_000), contenido: Carga::from([(Recurso::Madera, 200_000)]), carros: 2, en: 70_000 };
        original.perdidas.insert(5, vec![p.clone(), CaravanaPerdida { causa: CausaPerdida::Ruina, ..p }]);
        let bytes = bytes_de(&original);
        let leido = leer(&mut Lector::nuevo(&bytes), &comercio::Reglas::cargar()).unwrap();
        assert_eq!(leido.perdidas, original.perdidas);
        assert_eq!(bytes_de(&leido), bytes);
    }

    #[test]
    fn el_flujo_neto_y_lo_importado_dan_ida_y_vuelta() {
        let mut original = EstadoComercio::default();
        original.flujo.insert((1, 2, Recurso::Cobre), Cuenta { desde: 5, valor: -800 });
        original.importado.insert((7, Recurso::Vino), Cuenta { desde: 9, valor: 1_500 });
        let bytes = bytes_de(&original);
        let leido = leer(&mut Lector::nuevo(&bytes), &comercio::Reglas::cargar()).unwrap();
        assert_eq!((&leido.flujo, &leido.importado), (&original.flujo, &original.importado));
        assert_eq!(bytes_de(&leido), bytes);
    }

    #[test]
    fn las_llamadas_a_casa_dan_ida_y_vuelta() {
        let mut original = EstadoComercio::default();
        original.llamadas.insert(4, Llamada { por: 7, vence: 130_000 });
        let bytes = bytes_de(&original);
        let leido = leer(&mut Lector::nuevo(&bytes), &comercio::Reglas::cargar()).unwrap();
        assert_eq!(leido.llamadas, original.llamadas);
        assert_eq!(bytes_de(&leido), bytes);
    }

    #[test]
    fn una_caravana_sin_encargo_da_ida_y_vuelta_sin_encargo() {
        let original = estado_con(caravana(None));
        let bytes = bytes_de(&original);
        let leido = leer(&mut Lector::nuevo(&bytes), &comercio::Reglas::cargar()).unwrap();
        assert_eq!(leido.flota[0].encargo, None);
        assert_eq!(leido.flota[0], original.flota[0]);
    }
}
