//! Cuánto pesa cada campo de una entidad (2026-12-07, para repartir los datos por ventana): los bytes de cada campo de primer nivel del cuerpo de una `Entidad`, con su nombre
//! del `proto/`. Lee el formato de cable, no los tipos, así que vale para todas las entidades sin listarlas; los nombres salen del descriptor que deja `build.rs`.

use std::{collections::HashMap, sync::OnceLock};

use prost::Message as _;

use crate::v1::Entidad;

/// Por número de campo del `oneof cuerpo` de `Entidad`: el nombre de cada campo de esa entidad, por su número.
pub(crate) fn nombres() -> &'static HashMap<u32, HashMap<u32, String>> {
    static NOMBRES: OnceLock<HashMap<u32, HashMap<u32, String>>> = OnceLock::new();
    NOMBRES.get_or_init(|| {
        let set = prost_types::FileDescriptorSet::decode(&include_bytes!(concat!(env!("OUT_DIR"), "/descriptor.bin"))[..]).expect("el descriptor del contrato");
        let mensajes: HashMap<String, &prost_types::DescriptorProto> =
            set.file.iter().flat_map(|f| f.message_type.iter().map(move |m| (format!(".{}.{}", f.package(), m.name()), m))).collect();
        let entidad = mensajes[".bronzeage.v1.Entidad"];
        entidad
            .field
            .iter()
            .filter_map(|c| {
                let m = mensajes.get(c.type_name())?;
                Some((c.number() as u32, m.field.iter().map(|x| (x.number() as u32, x.name().to_owned())).collect()))
            })
            .collect()
    })
}

/// Un varint desde `i`: su valor y dónde acaba.
fn varint(b: &[u8], mut i: usize) -> Option<(u64, usize)> {
    let mut v = 0u64;
    for k in 0..10 {
        let x = *b.get(i)?;
        v |= u64::from(x & 0x7f) << (7 * k);
        i += 1;
        if x & 0x80 == 0 {
            return Some((v, i));
        }
    }
    None
}

/// Los campos de primer nivel de un mensaje codificado: (número, sus bytes con su marca y su longitud), en el orden en que van; un campo repetido sale una vez por elemento.
pub(crate) fn campos_de(b: &[u8]) -> Vec<(u32, std::ops::Range<usize>)> {
    let (mut i, mut v) = (0, Vec::new());
    while i < b.len() {
        let Some((marca, j)) = varint(b, i) else { break };
        let fin = match marca & 7 {
            0 => varint(b, j).map(|(_, f)| f),
            1 => Some(j + 8),
            2 => varint(b, j).map(|(n, f)| f + n as usize),
            5 => Some(j + 4),
            _ => None,
        };
        let Some(fin) = fin.filter(|&f| f <= b.len()) else { break };
        v.push(((marca >> 3) as u32, i..fin));
        i = fin;
    }
    v
}

/// El cuerpo de una `Entidad` codificada: su número en el `oneof` y desde dónde empieza su contenido (es el único campo de `Entidad`: tras su marca y su longitud).
pub(crate) fn cuerpo_de(codificada: &[u8]) -> Option<(u32, usize)> {
    let (marca, j) = varint(codificada, 0)?;
    let (_, dentro) = varint(codificada, j)?;
    Some(((marca >> 3) as u32, dentro))
}

/// Los bytes de cada campo del cuerpo de `e`, sumados por nombre (`?` si el contrato no lo conoce). Vacío sin cuerpo.
pub fn bytes_por_campo(e: &Entidad) -> Vec<(&'static str, u64)> {
    let codificada = e.encode_to_vec();
    let Some((cuerpo, dentro)) = cuerpo_de(&codificada) else { return Vec::new() };
    let de_la_entidad = nombres().get(&cuerpo);
    let mut suma: Vec<(&'static str, u64)> = Vec::new();
    for (n, r) in campos_de(&codificada[dentro..]) {
        let bytes = r.len() as u64;
        let nombre = de_la_entidad.and_then(|m| m.get(&n)).map_or("?", String::as_str);
        match suma.iter_mut().find(|(c, _)| *c == nombre) {
            Some((_, b)) => *b += bytes,
            None => suma.push((nombre, bytes)),
        }
    }
    suma
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::v1::{entidad::Cuerpo, Asentamiento, Edificio};

    #[test]
    fn los_campos_de_una_plaza_suman_su_cuerpo_y_llevan_su_nombre() {
        let a = Asentamiento { id: "asent-1".into(), nivel: 3, edificios: vec![Edificio::default(), Edificio { id: "e-2".into(), ..Default::default() }], ..Default::default() };
        let e = Entidad { cuerpo: Some(Cuerpo::Asentamiento(a.clone())) };
        let c = bytes_por_campo(&e);
        assert_eq!(c.iter().map(|(_, b)| b).sum::<u64>(), a.encoded_len() as u64);
        assert_eq!(c.iter().map(|(n, _)| *n).collect::<Vec<_>>(), ["id", "nivel", "edificios"]);
        assert_eq!(c[1], ("nivel", 2));
    }
}
