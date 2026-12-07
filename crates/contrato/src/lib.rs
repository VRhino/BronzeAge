//! Contrato 05 (`bronzeage.v1`): tipos generados desde `proto/`, y lo que hace un cliente con lo que le llega (la máscara de la plaza y del campamento, la niebla parcial y el almacén de referencia).

/// Define a la vez `mascara`, `aplicar` y `todos_los_campos` de una entidad que viaja con **máscara de campos** (contrato 05 §5): `siempre` son los campos que viajan en todo cambio
/// parcial (sus versiones; el `id` va aparte, siempre), `campos` todos los demás. El literal de `mascara` nombra todos los campos sin `..`: un campo nuevo del contrato no compila hasta
/// entrar en la lista.
macro_rules! cambio_parcial {
    ($tipo:ident, siempre: [$($s:ident),*], campos: [$($c:ident),* $(,)?]) => {
        /// Del cambio de `antes` a `ahora`, los campos que cambiaron (con los de `siempre` delante) y la entidad con solo esos campos; `None` si nada cambió (las versiones solas no son un cambio).
        pub fn mascara(antes: &pb::$tipo, ahora: &pb::$tipo) -> Option<(Vec<String>, pb::$tipo)> {
            let mut campos = Vec::new();
            let datos = pb::$tipo {
                id: ahora.id.clone(),
                $($s: ahora.$s,)*
                $($c: if antes.$c != ahora.$c { campos.push(stringify!($c).to_owned()); ahora.$c.clone() } else { Default::default() },)*
            };
            (!campos.is_empty()).then(|| {
                campos.splice(0..0, [$(stringify!($s).to_owned()),*]);
                (campos, datos)
            })
        }

        /// Lo que hace el cliente con un cambio parcial: copia de `datos` los campos de la máscara (un campo con su valor por defecto se pone a él, un `optional` ausente se borra).
        pub fn aplicar(destino: &mut pb::$tipo, datos: &pb::$tipo, campos: &[String]) {
            for c in campos {
                match c.as_str() {
                    $(stringify!($s) => destino.$s = datos.$s,)*
                    $(stringify!($c) => destino.$c = datos.$c.clone(),)*
                    _ => {}
                }
            }
        }

        /// La máscara que lo cambia todo: la de quien no sabe qué tiene el cliente (la reanudación por deltas).
        pub fn todos_los_campos() -> Vec<String> {
            vec![$(stringify!($s).to_owned(),)* $(stringify!($c).to_owned()),*]
        }
    };
}

pub mod almacen;
pub mod campamento;
pub mod campos;
pub mod niebla;
pub mod parcial;
pub mod plaza;

pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/bronzeage.v1.rs"));
}

#[cfg(test)]
mod tests {
    use super::v1::*;
    use prost::Message;

    #[test]
    fn mensaje_de_sesion_ida_y_vuelta() {
        let m = MensajeDeCliente {
            cuerpo: Some(mensaje_de_cliente::Cuerpo::Ping(Ping { cliente_envio_ms: 42 })),
        };
        let bytes = m.encode_to_vec();
        assert_eq!(MensajeDeCliente::decode(bytes.as_slice()).unwrap(), m);
    }
}
