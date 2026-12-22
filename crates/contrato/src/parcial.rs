use std::{
    collections::{hash_map::DefaultHasher, BTreeMap},
    hash::Hasher,
};

use prost::Message as _;

use crate::{
    campos::{campos_de, cuerpo_de, nombres},
    v1::{entidad::Cuerpo, Entidad},
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Huella(Vec<(u32, u64)>);

#[derive(Debug, PartialEq)]
pub enum Envio {
    Entera,
    Parcial(Vec<String>, Box<Entidad>),
    Nada,
}

fn por_campo(e: &Entidad) -> Option<(u32, BTreeMap<u32, Vec<u8>>)> {
    let b = e.encode_to_vec();
    let (cuerpo, dentro) = cuerpo_de(&b)?;
    let mut campos: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
    for (n, r) in campos_de(&b[dentro..]) {
        campos.entry(n).or_default().extend_from_slice(&b[dentro..][r]);
    }
    Some((cuerpo, campos))
}

fn resumen(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    h.write(bytes);
    h.finish()
}

fn numero(cuerpo: u32, nombre: &str) -> Option<u32> {
    nombres().get(&cuerpo)?.iter().find(|(_, x)| x.as_str() == nombre).map(|(&n, _)| n)
}

fn entidad(cuerpo: u32, campos: &BTreeMap<u32, Vec<u8>>) -> Entidad {
    let dentro: Vec<u8> = campos.values().flatten().copied().collect();
    let mut b = Vec::with_capacity(dentro.len() + 12);
    prost::encoding::encode_key(cuerpo, prost::encoding::WireType::LengthDelimited, &mut b);
    prost::encoding::encode_varint(dentro.len() as u64, &mut b);
    b.extend_from_slice(&dentro);
    Entidad::decode(&b[..]).expect("los campos salen de una entidad del contrato")
}

pub fn envio(antes: Option<&Huella>, e: &Entidad) -> (Huella, Envio) {
    let Some((cuerpo, campos)) = por_campo(e) else { return (Huella::default(), Envio::Entera) };
    let ahora = Huella(campos.iter().map(|(&n, b)| (n, resumen(b))).collect());
    let (id, version) = (numero(cuerpo, "id"), numero(cuerpo, "version"));
    let de = |h: &Huella, n: u32| h.0.iter().find(|(x, _)| *x == n).map(|&(_, r)| r);
    let Some(antes) = antes.filter(|h| id.is_none_or(|n| de(&ahora, n) == de(h, n))) else { return (ahora, Envio::Entera) };
    let mut cambiados: Vec<u32> = ahora.0.iter().chain(&antes.0).map(|&(n, _)| n).filter(|&n| Some(n) != id && Some(n) != version && de(&ahora, n) != de(antes, n)).collect();
    cambiados.sort_unstable();
    cambiados.dedup();
    if cambiados.is_empty() {
        return (ahora, Envio::Nada);
    }
    let nombre = |n: u32| nombres()[&cuerpo][&n].clone();
    let mascara: Vec<String> = version.map(nombre).into_iter().chain(cambiados.iter().map(|&n| nombre(n))).collect();
    let datos: BTreeMap<u32, Vec<u8>> = campos.into_iter().filter(|(n, _)| Some(*n) == id || Some(*n) == version || cambiados.contains(n)).collect();
    (ahora, Envio::Parcial(mascara, Box::new(entidad(cuerpo, &datos))))
}

pub fn aplicar(destino: &mut Cuerpo, datos: &Cuerpo, campos: &[String]) -> bool {
    let (Some((cuerpo, mut tiene)), Some((de_datos, nuevos))) = (por_campo(&Entidad { cuerpo: Some(destino.clone()) }), por_campo(&Entidad { cuerpo: Some(datos.clone()) })) else { return false };
    if cuerpo != de_datos {
        return false;
    }
    for c in campos.iter().filter(|c| c.as_str() != "id") {
        let Some(n) = numero(cuerpo, c) else { continue };
        match nuevos.get(&n) {
            Some(b) => drop(tiene.insert(n, b.clone())),
            None => drop(tiene.remove(&n)),
        }
    }
    *destino = entidad(cuerpo, &tiene).cuerpo.expect("con cuerpo");
    true
}

pub fn sin_version(c: &mut Cuerpo) {
    let Some((cuerpo, mut campos)) = por_campo(&Entidad { cuerpo: Some(c.clone()) }) else { return };
    if let Some(n) = numero(cuerpo, "version") {
        campos.remove(&n);
        *c = entidad(cuerpo, &campos).cuerpo.expect("con cuerpo");
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::v1::{Equipamiento, Heroe, ItemInstancia};

    fn heroe(nivel: u32, casco: Option<&str>) -> Entidad {
        let pieza = |id: &str| ItemInstancia { item_definition_id: id.into(), ..Default::default() };
        let equipamiento = Some(Equipamiento { arma: Some(pieza("lanza")), casco: casco.map(pieza), ..Default::default() });
        Entidad { cuerpo: Some(Cuerpo::Heroe(Heroe { id: "heroe-1".into(), version: u64::from(nivel), display_name: "Ana".into(), nivel, equipamiento, ..Default::default() })) }
    }

    #[test]
    fn solo_viaja_lo_que_cambio_y_aplicado_deja_la_de_ahora() {
        let (h, primero) = envio(None, &heroe(1, Some("casco")));
        assert_eq!(primero, Envio::Entera);
        let ahora = heroe(2, None);
        let (h2, Envio::Parcial(campos, datos)) = envio(Some(&h), &ahora) else { panic!("parcial") };
        assert_eq!(campos, ["version", "nivel", "equipamiento"]);
        let Some(Cuerpo::Heroe(x)) = &datos.cuerpo else { panic!() };
        assert!(x.display_name.is_empty() && x.id == "heroe-1");
        let mut tiene = heroe(1, Some("casco")).cuerpo.unwrap();
        assert!(aplicar(&mut tiene, datos.cuerpo.as_ref().unwrap(), &campos));
        assert_eq!(Some(tiene), ahora.cuerpo);
        assert_eq!(envio(Some(&h2), &ahora).1, Envio::Nada);
    }

    #[test]
    fn un_campo_repetido_en_la_mascara_no_se_borra() {
        let ahora = heroe(2, None);
        let mut tiene = heroe(1, None).cuerpo.unwrap();
        aplicar(&mut tiene, ahora.cuerpo.as_ref().unwrap(), &["version", "nivel", "nivel"].map(String::from));
        assert_eq!(Some(tiene), ahora.cuerpo);
    }

    #[test]
    fn la_huella_de_otra_entidad_obliga_a_mandarla_entera() {
        let (h, _) = envio(None, &heroe(1, None));
        let mut otro = heroe(1, None);
        let Some(Cuerpo::Heroe(x)) = &mut otro.cuerpo else { panic!("heroe") };
        x.id = "heroe-2".into();
        assert_eq!(envio(Some(&h), &otro).1, Envio::Entera);
    }

    #[test]
    fn un_campo_que_vuelve_a_su_valor_por_defecto_viaja_en_la_mascara_y_se_borra() {
        let (h, _) = envio(None, &heroe(3, None));
        let (_, Envio::Parcial(campos, datos)) = envio(Some(&h), &heroe(0, None)) else { panic!("parcial") };
        assert_eq!(campos, ["version", "nivel"]);
        let mut tiene = heroe(3, None).cuerpo.unwrap();
        aplicar(&mut tiene, datos.cuerpo.as_ref().unwrap(), &campos);
        assert_eq!(Some(tiene), heroe(0, None).cuerpo);
    }

    #[test]
    #[ignore = "mide: huella y máscara de una plaza grande, frente a codificarla (CON-01, CON-13)"]
    fn medir_envio_de_una_plaza_grande() {
        use crate::v1::{Asentamiento, Edificio};
        for n in [50u32, 500] {
            let a = Asentamiento {
                id: "as-1".into(),
                version: 1,
                edificios: (0..n).map(|i| Edificio { id: format!("ed-1-{i}"), ancho: 6, alto: 12, ..Default::default() }).collect(),
                presentes_ids: (0..n).map(|i| format!("heroe-{i}")).collect(),
                ..Default::default()
            };
            let e = Entidad { cuerpo: Some(Cuerpo::Asentamiento(a.clone())) };
            let mut b = a.clone();
            (b.version, b.nombre) = (2, Some("Pilos".into()));
            let ahora = Entidad { cuerpo: Some(Cuerpo::Asentamiento(b)) };
            let (huella, _) = envio(None, &e);
            let veces = 1_000;
            let t = std::time::Instant::now();
            for _ in 0..veces {
                std::hint::black_box(std::hint::black_box(&ahora).encode_to_vec());
            }
            let codificar = t.elapsed() / veces;
            let t = std::time::Instant::now();
            for _ in 0..veces {
                std::hint::black_box(envio(Some(&huella), std::hint::black_box(&ahora)));
            }
            let parcial = t.elapsed() / veces;
            let t = std::time::Instant::now();
            for _ in 0..veces {
                std::hint::black_box(envio(Some(&huella), std::hint::black_box(&e)));
            }
            eprintln!("{n} edificios y presentes, {} B: codificar {codificar:?}, envío con un campo cambiado {parcial:?}, sin cambios {:?}", ahora.encoded_len(), t.elapsed() / veces);
        }
    }

    #[test]
    fn con_11_un_campo_desconocido_no_impide_aplicar_los_conocidos() {
        let mut tiene = heroe(1, None).cuerpo.unwrap();
        assert!(aplicar(&mut tiene, heroe(4, None).cuerpo.as_ref().unwrap(), &["futuro".into(), "nivel".into()]));
        let Cuerpo::Heroe(h) = tiene else { panic!() };
        assert_eq!((h.nivel, h.version), (4, 1));
    }
}
