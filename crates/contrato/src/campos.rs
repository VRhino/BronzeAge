//! Cuánto pesa cada campo de una entidad (2026-12-07, para repartir los datos por ventana): los bytes de cada campo de primer nivel del cuerpo de una `Entidad`, con su nombre
//! del `proto/`. Lee el formato de cable, no los tipos, así que vale para todas las entidades sin listarlas; los nombres salen del descriptor que deja `build.rs`.

use std::{collections::HashMap, sync::OnceLock};

use prost::Message as _;

use crate::v1::Entidad;

fn mensajes() -> &'static HashMap<String, prost_types::DescriptorProto> {
    static MENSAJES: OnceLock<HashMap<String, prost_types::DescriptorProto>> = OnceLock::new();
    MENSAJES.get_or_init(|| {
        let set = prost_types::FileDescriptorSet::decode(&include_bytes!(concat!(env!("OUT_DIR"), "/descriptor.bin"))[..]).expect("el descriptor del contrato");
        fn registrar(mensajes: &mut HashMap<String, prost_types::DescriptorProto>, prefijo: &str, m: prost_types::DescriptorProto) {
            let nombre = format!("{prefijo}.{}", m.name());
            for anidado in m.nested_type.clone() {
                registrar(mensajes, &nombre, anidado);
            }
            mensajes.insert(nombre, m);
        }
        let mut mensajes = HashMap::new();
        for f in set.file {
            let paquete = format!(".{}", f.package());
            for m in f.message_type {
                registrar(&mut mensajes, &paquete, m);
            }
        }
        mensajes
    })
}

/// Por número de campo del `oneof cuerpo` de `Entidad`: el nombre de cada campo de esa entidad, por su número.
pub(crate) fn nombres() -> &'static HashMap<u32, HashMap<u32, String>> {
    static NOMBRES: OnceLock<HashMap<u32, HashMap<u32, String>>> = OnceLock::new();
    NOMBRES.get_or_init(|| {
        let mensajes = mensajes();
        let entidad = &mensajes[".bronzeage.v1.Entidad"];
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
pub(crate) fn campos_de(b: &[u8]) -> impl Iterator<Item = (u32, std::ops::Range<usize>)> + '_ {
    let mut i = 0;
    std::iter::from_fn(move || {
        let (marca, j) = varint(b, i)?;
        let fin = match marca & 7 {
            0 => varint(b, j)?.1,
            1 => j + 8,
            2 => {
                let (n, f) = varint(b, j)?;
                f.checked_add(usize::try_from(n).ok()?)?
            }
            5 => j + 4,
            _ => return None,
        };
        if fin > b.len() { return None; }
        let inicio = i;
        i = fin;
        Some(((marca >> 3) as u32, inicio..fin))
    })
}

/// El cuerpo de una `Entidad` codificada: su número en el `oneof` y desde dónde empieza su contenido (es el único campo de `Entidad`: tras su marca y su longitud).
pub(crate) fn cuerpo_de(codificada: &[u8]) -> Option<(u32, usize)> {
    let (marca, j) = varint(codificada, 0)?;
    let (_, dentro) = varint(codificada, j)?;
    Some(((marca >> 3) as u32, dentro))
}

/// Visita las referencias a héroes del mensaje de salida ya codificado, sin interpretar texto ni bytes opacos.
pub fn referencias_de_heroe(bytes: &[u8], mut visitar: impl FnMut(&str)) {
    fn recorrer(bytes: &[u8], tipo: &str, visitar: &mut impl FnMut(&str)) {
        let Some(m) = mensajes().get(tipo) else { return };
        for (n, rango) in campos_de(bytes) {
            let campo = &bytes[rango];
            if campo[0] & 7 != 2 { continue; }
            let Some(f) = m.field.iter().find(|f| f.number() as u32 == n) else { continue };
            let Some((_, inicio)) = cuerpo_de(campo) else { continue };
            let valor = &campo[inicio..];
            use prost_types::field_descriptor_proto::Type;
            match f.r#type() {
                Type::Message => recorrer(valor, f.type_name(), visitar),
                Type::String if referencia(f.name()) => {
                    if let Ok(id) = std::str::from_utf8(valor) { visitar(id); }
                }
                _ => {}
            }
        }
    }

    fn referencia(nombre: &str) -> bool {
        matches!(nombre, "id" | "heroe_id" | "heroes_ids" | "comandante_id" | "rey_id" | "embajador_id"
            | "ciudadanos_ids" | "solicitudes_ids" | "firmado_por_id" | "propuesta_por_id" | "dada_por_id"
            | "miembros_ids" | "gran_rey_id" | "nuevo_rey_id" | "poseedor_id" | "gobernador_id" | "tesorero_id"
            | "general_id" | "maestro_obras_id" | "maestro_caravanas_id" | "fundadores_ids" | "vetados_ids"
            | "presentes_ids" | "guarnicion_jugadores_ids" | "de_heroe_id" | "jefe_id" | "llamada_por_heroe_id"
            | "lider_id" | "titular_id" | "residentes_ids" | "propuesto_por_heroe_id" | "objetivo_id" | "destino_id"
            | "solicitante_id" | "destino_heroe_id" | "autor_heroe_id" | "iniciada_por" | "propuesta_por"
            | "casas_compradas" | "amigos" | "solicitudes_amistad_recibidas" | "solicitudes_amistad_enviadas"
            | "bloqueados" | "conectados" | "desconectados" | "key" | "string_value")
    }

    recorrer(bytes, ".bronzeage.v1.MensajeDeServidor", &mut visitar);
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

    #[test]
    fn srv_08_las_claves_de_mapa_y_el_payload_de_un_hecho_nombran_heroes() {
        use crate::v1::{mensaje_de_servidor::Cuerpo as Mensaje, Delta, EventoDominio, Foto, MensajeDeServidor};
        use prost_types::{value::Kind, Struct, Value};
        let mut a = Asentamiento::default();
        a.participacion.insert("heroe-5".into(), 10);
        let payload = Struct { fields: [("sucesorId".to_owned(), Value { kind: Some(Kind::StringValue("heroe-6".into())) })].into() };
        let hecho = EventoDominio { payload: Some(payload), ..Default::default() };
        let mut vistos = Vec::new();
        for cuerpo in [Mensaje::Foto(Foto { entidades: vec![Entidad { cuerpo: Some(Cuerpo::Asentamiento(a.clone())) }], ..Default::default() }), Mensaje::Delta(Delta { eventos: vec![hecho.clone()], ..Default::default() })] {
            referencias_de_heroe(&MensajeDeServidor { cuerpo: Some(cuerpo), ..Default::default() }.encode_to_vec(), |id| vistos.push(id.to_owned()));
        }
        assert!(vistos.contains(&"heroe-5".to_owned()) && vistos.contains(&"heroe-6".to_owned()), "{vistos:?}");
    }
}
