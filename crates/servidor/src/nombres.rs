//! Los nombres de los héroes que viajan con cada mensaje (`MensajeDeServidor.nombres_heroes`, 2026-10-27, pedido por el cliente de jugador).
//!
//! Cada sesión envía el nombre una vez, al encontrar la primera referencia estructurada al héroe.

use contrato::v1::MensajeDeServidor;
use prost::Message;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, RwLock};

/// El directorio compartido de nombres de héroe, por id numérico. Vacío: ningún mensaje lleva nombres.
#[derive(Clone, Debug, Default)]
pub struct NombresHeroes(Arc<RwLock<HashMap<u64, String>>>);

impl NombresHeroes {
    /// Apunta el nombre del héroe `id`.
    pub fn poner(&self, id: u64, nombre: &str) {
        self.0.write().unwrap_or_else(|e| e.into_inner()).insert(id, nombre.to_owned());
    }

    /// Marca en `dados` los nombres que la conexión recibe por primera vez.
    pub fn de(&self, bytes: &[u8], dados: &mut HashSet<u64>) -> BTreeMap<String, String> {
        let mut ids = ids_de_heroe(bytes);
        ids.retain(|id| !dados.contains(id));
        if ids.is_empty() {
            return BTreeMap::new();
        }
        let d = self.0.read().unwrap_or_else(|e| e.into_inner());
        let nombres: BTreeMap<u64, String> = ids.into_iter().filter_map(|id| Some((id, d.get(&id)?.clone()))).collect();
        dados.extend(nombres.keys());
        nombres.into_iter().map(|(id, n)| (format!("heroe-{id}"), n)).collect()
    }

    /// Añade a un `MensajeDeServidor` ya codificado los nombres de los héroes que nombra y que la conexión aún no mandó (`dados`, uno por conexión). Un campo
    /// repetido (el mapa) al final de los bytes es Protobuf válido: el que decodifica lo junta con lo demás.
    pub fn anadir(&self, bytes: &mut Vec<u8>, dados: &mut HashSet<u64>) {
        let nombres = self.de(bytes, dados);
        if !nombres.is_empty() {
            MensajeDeServidor { nombres_heroes: nombres.into_iter().collect(), ..Default::default() }.encode(bytes).expect("un Vec crece lo que haga falta");
        }
    }
}

fn ids_de_heroe(bytes: &[u8]) -> std::collections::BTreeSet<u64> {
    let mut ids = std::collections::BTreeSet::new();
    contrato::campos::referencias_de_heroe(bytes, |id| {
        if let Some(n) = crate::centralita::id_de_heroe(id) { ids.insert(n); }
    });
    ids
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_nombres_de_los_heroes_nombrados_van_al_final_y_se_decodifican_con_el_mensaje() {
        let d = NombresHeroes::default();
        d.poner(7, "Arkanthos");
        d.poner(12, "Vrhino");
        use contrato::v1::{mensaje_de_servidor::Cuerpo, AmigosConectados, Aviso};
        let m = MensajeDeServidor {
            cuerpo: Some(Cuerpo::Aviso(Aviso { codigo: "heroe-12".into(), mensaje: "heroe-9".into(), ..Default::default() })),
            ..Default::default()
        };
        let mut bytes = m.encode_to_vec();
        let antes = bytes.clone();
        let mut dados = HashSet::new();
        d.anadir(&mut bytes, &mut dados);
        assert_eq!(bytes, antes);
        let m = MensajeDeServidor {
            secuencia: 4,
            cuerpo: Some(Cuerpo::AmigosConectados(AmigosConectados {
                conectados: vec!["heroe-12".into(), "heroe-7x".into(), "heroe-12".into()],
                desconectados: vec!["heroe-9".into()],
            })),
            ..Default::default()
        };
        let mut bytes = m.encode_to_vec();
        d.anadir(&mut bytes, &mut dados);
        let vuelta = MensajeDeServidor::decode(bytes.as_slice()).unwrap();
        assert_eq!(vuelta.cuerpo, m.cuerpo);
        assert_eq!(vuelta.nombres_heroes, [("heroe-12".to_owned(), "Vrhino".to_owned())].into());
        // La misma conexión ya lo mandó: no vuelve a ir; el 9, cuando tenga nombre, sí. Otra conexión (otro `dados`) lo recibe de nuevo.
        d.poner(9, "Nueve");
        let mut bytes = m.encode_to_vec();
        d.anadir(&mut bytes, &mut dados);
        assert_eq!(MensajeDeServidor::decode(bytes.as_slice()).unwrap().nombres_heroes, [("heroe-9".to_owned(), "Nueve".to_owned())].into());
        let mut bytes = m.encode_to_vec();
        d.anadir(&mut bytes, &mut dados);
        assert_eq!(bytes, m.encode_to_vec());
        let mut bytes = m.encode_to_vec();
        d.anadir(&mut bytes, &mut HashSet::new());
        assert_eq!(MensajeDeServidor::decode(bytes.as_slice()).unwrap().nombres_heroes.len(), 2);
    }
}
