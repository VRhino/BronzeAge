use crate::codec::{ErrorFormato, Escritor, Lector};
use asentamiento::catalogo::TIPOS;
use trazado::{celdas_de_la_ventana, AguaDelSitio, Categoria, Ciudad, Lado, Parametros, Pieza, Recinto, Rect, Relieve, Rol, LAYOUT_VERSION};

fn categoria_a_u8(c: Categoria) -> u8 {
    match c {
        Categoria::Afueras => 0,
        Categoria::Generico => 1,
        Categoria::Residencial => 2,
        Categoria::Industria => 3,
        Categoria::Militar => 4,
        Categoria::Mercado => 5,
        Categoria::Civico => 6,
    }
}

fn categoria_de_u8(i: u8) -> Result<Categoria, ErrorFormato> {
    Ok(match i {
        0 => Categoria::Afueras,
        1 => Categoria::Generico,
        2 => Categoria::Residencial,
        3 => Categoria::Industria,
        4 => Categoria::Militar,
        5 => Categoria::Mercado,
        6 => Categoria::Civico,
        _ => return Err(ErrorFormato("categoría de pieza desconocida")),
    })
}

fn rol_a_u8(r: Rol) -> u8 {
    match r {
        Rol::Normal => 0,
        Rol::Centro => 1,
        Rol::AnclaPrimaria => 2,
        Rol::AnclaSaturacion => 3,
    }
}

fn rol_de_u8(i: u8) -> Result<Rol, ErrorFormato> {
    Ok(match i {
        0 => Rol::Normal,
        1 => Rol::Centro,
        2 => Rol::AnclaPrimaria,
        3 => Rol::AnclaSaturacion,
        _ => return Err(ErrorFormato("rol de pieza desconocido")),
    })
}

pub(crate) fn frente_a_u8(l: Lado) -> u8 {
    match l {
        Lado::Norte => 0,
        Lado::Este => 1,
        Lado::Sur => 2,
        Lado::Oeste => 3,
    }
}

pub(crate) fn frente_de_u8(i: u8) -> Result<Lado, ErrorFormato> {
    Lado::TODOS.get(i as usize).copied().ok_or(ErrorFormato("frente de edificio desconocido"))
}

pub(crate) fn escribir(w: &mut Escritor, c: &Ciudad) {
    w.u32(LAYOUT_VERSION);
    w.u64(c.semilla());
    let Parametros {
        largo_fila_min,
        largo_fila_max,
        radio_afueras_min_ul,
        ancho_banda_afueras_ul,
        separacion_minima_anclas,
        separacion_seguridad_anclas,
        porcentaje_libre_del_nucleo,
        hileras_maximas,
        reserva_del_mercado,
        largo_calle_mayor,
        largo_maximo_de_puente,
        explanada_de_puerta,
        ancho_calle,
        cap_corredor_urbano,
        cap_corredor_afueras,
        fondo_manzana,
        radio_inicial_ul,
        crecimiento_por_edificio_ul,
        maximo_por_nivel_ul,
        viviendas_iniciales,
    } = c.params();
    [largo_fila_min, largo_fila_max, radio_afueras_min_ul, ancho_banda_afueras_ul, separacion_minima_anclas, separacion_seguridad_anclas].iter().for_each(|&&x| w.i32(x));
    [porcentaje_libre_del_nucleo, hileras_maximas, reserva_del_mercado, largo_calle_mayor].iter().for_each(|&&x| w.i32(x));
    w.u32(*largo_maximo_de_puente);
    [explanada_de_puerta, ancho_calle].iter().for_each(|&&x| w.i32(x));
    w.u16(*cap_corredor_urbano);
    w.u16(*cap_corredor_afueras);
    w.i32(*fondo_manzana);
    w.i32(*radio_inicial_ul);
    w.i32(*crecimiento_por_edificio_ul);
    maximo_por_nivel_ul.iter().for_each(|&x| w.i32(x));
    w.u32(*viviendas_iniciales);

    w.u64(c.piezas().len() as u64);
    for p in c.piezas() {
        let Pieza { id, tipo, categoria, rol, rect, rotado, frente } = p;
        w.u32(*id);
        w.u16(*tipo);
        w.u8(categoria_a_u8(*categoria));
        w.u8(rol_a_u8(*rol));
        let Rect { col, row, ancho, alto } = rect;
        [col, row, ancho, alto].iter().for_each(|&&x| w.i32(x));
        w.bool(*rotado);
        w.u8(frente_a_u8(*frente));
    }
    w.bool(c.agua().is_some());
    if let Some(a) = c.agua() {
        let AguaDelSitio { celdas, mar, puente_hecho } = a.sitio();
        w.bool(*mar);
        w.bool(*puente_hecho);
        let octetos: Vec<u8> = celdas.chunks(8).map(|k| k.iter().enumerate().fold(0, |b, (i, &x)| b | (x as u8) << i)).collect();
        w.bytes(&octetos);
    }
    w.bool(c.relieve().is_some());
    if let Some(r) = c.relieve() {
        w.bytes(&r.decimetros().flat_map(i16::to_le_bytes).collect::<Vec<u8>>());
    }
}

fn leer_agua(r: &mut Lector) -> Result<AguaDelSitio, ErrorFormato> {
    let (mar, puente_hecho, octetos) = (r.bool()?, r.bool()?, r.bytes()?);
    let cuantas = celdas_de_la_ventana().count();
    if octetos.len() != cuantas.div_ceil(8) {
        return Err(ErrorFormato("el agua de la ciudad no mide lo que su ventana"));
    }
    Ok(AguaDelSitio { celdas: (0..cuantas).map(|i| octetos[i / 8] >> (i % 8) & 1 == 1).collect(), mar, puente_hecho })
}

pub(crate) fn leer(r: &mut Lector, recintos: Vec<Recinto>) -> Result<Ciudad, ErrorFormato> {
    let version = r.u32()?;
    if version != LAYOUT_VERSION {
        return Err(ErrorFormato("la foto guarda una ciudad con otra revisión de la geometría (LAYOUT_VERSION)"));
    }
    let semilla = r.u64()?;
    let params = Parametros {
        largo_fila_min: r.i32()?,
        largo_fila_max: r.i32()?,
        radio_afueras_min_ul: r.i32()?,
        ancho_banda_afueras_ul: r.i32()?,
        separacion_minima_anclas: r.i32()?,
        separacion_seguridad_anclas: r.i32()?,
        porcentaje_libre_del_nucleo: r.i32()?,
        hileras_maximas: r.i32()?,
        reserva_del_mercado: r.i32()?,
        largo_calle_mayor: r.i32()?,
        largo_maximo_de_puente: r.u32()?,
        explanada_de_puerta: r.i32()?,
        ancho_calle: r.i32()?,
        cap_corredor_urbano: r.u16()?,
        cap_corredor_afueras: r.u16()?,
        fondo_manzana: r.i32()?,
        radio_inicial_ul: r.i32()?,
        crecimiento_por_edificio_ul: r.i32()?,
        maximo_por_nivel_ul: [r.i32()?, r.i32()?, r.i32()?, r.i32()?, r.i32()?],
        viviendas_iniciales: r.u32()?,
    };
    if params.largo_fila_min < 1 || params.largo_fila_max < params.largo_fila_min || params.ancho_calle < 1 || params.fondo_manzana < 1 || params.separacion_minima_anclas < 1 {
        return Err(ErrorFormato("parámetros de la ciudad inválidos"));
    }
    let mut piezas = Vec::new();
    for _ in 0..r.cuenta()? {
        let (id, tipo) = (r.u32()?, r.u16()?);
        if tipo as usize >= TIPOS.len() {
            return Err(ErrorFormato("tipo de pieza desconocido"));
        }
        let (categoria, rol) = (categoria_de_u8(r.u8()?)?, rol_de_u8(r.u8()?)?);
        let rect = Rect::new(r.i32()?, r.i32()?, r.i32()?, r.i32()?);
        if rect.ancho < 1 || rect.alto < 1 {
            return Err(ErrorFormato("pieza sin superficie"));
        }
        piezas.push(Pieza { id, tipo, categoria, rol, rect, rotado: r.bool()?, frente: frente_de_u8(r.u8()?)? });
    }
    let agua = if r.bool()? { Some(leer_agua(r)?) } else { None };
    let mut ciudad = Ciudad::desde_partes(semilla, params, version, piezas, recintos, agua).map_err(|_| ErrorFormato("la ciudad guardada es incoherente (piezas repetidas, superpuestas o fuera de la ventana)"))?;
    if r.bool()? {
        let decimetros: Vec<i16> = r.bytes()?.chunks_exact(2).map(|d| i16::from_le_bytes([d[0], d[1]])).collect();
        ciudad.poner_relieve(Relieve::nuevo(&decimetros).ok_or(ErrorFormato("el relieve de la ciudad no mide lo que su ventana"))?);
    }
    Ok(ciudad)
}
