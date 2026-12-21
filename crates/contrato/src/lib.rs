macro_rules! cambio_parcial {
    ($tipo:ident, siempre: [$($s:ident),*], campos: [$($c:ident),* $(,)?]) => {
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

        pub fn aplicar(destino: &mut pb::$tipo, datos: &pb::$tipo, campos: &[String]) {
            for c in campos {
                match c.as_str() {
                    $(stringify!($s) => destino.$s = datos.$s,)*
                    $(stringify!($c) => destino.$c = datos.$c.clone(),)*
                    _ => {}
                }
            }
        }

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
