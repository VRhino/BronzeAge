use crate::v1 as pb;
use prost::Message;

const HUECO_EN_UN_TRAMO: usize = 8;

fn tramos(antes: &[u8], ahora: &[u8]) -> Vec<pb::TramoDeNiebla> {
    let mut v: Vec<pb::TramoDeNiebla> = Vec::new();
    let mut i = 0;
    while i < ahora.len() {
        if antes[i] == ahora[i] {
            i += 1;
            continue;
        }
        let mut fin = i + 1;
        while fin < ahora.len() && ahora[fin..].iter().zip(&antes[fin..]).take(HUECO_EN_UN_TRAMO).any(|(a, b)| a != b) {
            fin += 1;
        }
        v.push(pb::TramoDeNiebla { desde: i as u32, datos: ahora[i..fin].to_vec() });
        i = fin;
    }
    v
}

pub fn cambio_de_niebla(antes: &pb::NieblaProyectada, ahora: &pb::NieblaProyectada) -> pb::NieblaProyectada {
    let dimensiones = |x: &pb::NieblaProyectada| (x.tamano_celda, x.columnas, x.filas, x.celdas.len(), x.visibles.len());
    if dimensiones(antes) != dimensiones(ahora) || antes.parcial || ahora.parcial {
        return ahora.clone();
    }
    let (tramos_celdas, tramos_visibles) = (tramos(&antes.celdas, &ahora.celdas), tramos(&antes.visibles, &ahora.visibles));
    let parcial = pb::NieblaProyectada { tamano_celda: ahora.tamano_celda, columnas: ahora.columnas, filas: ahora.filas, parcial: true, tramos_celdas, tramos_visibles, ..Default::default() };
    if parcial.encoded_len() < ahora.encoded_len() { parcial } else { ahora.clone() }
}

pub fn aplicar_niebla(destino: &mut Option<pb::NieblaProyectada>, llega: &pb::NieblaProyectada) -> bool {
    if !llega.parcial {
        *destino = Some(llega.clone());
        return true;
    }
    let Some(d) = destino.as_mut() else { return false };
    if d.parcial || (d.tamano_celda, d.columnas, d.filas) != (llega.tamano_celda, llega.columnas, llega.filas) {
        return false;
    }
    for (mascara, tramos) in [(&d.celdas, &llega.tramos_celdas), (&d.visibles, &llega.tramos_visibles)] {
        if tramos.iter().any(|t| mascara.get(t.desde as usize..).is_none_or(|resto| t.datos.len() > resto.len())) {
            return false;
        }
    }
    for (mascara, tramos) in [(&mut d.celdas, &llega.tramos_celdas), (&mut d.visibles, &llega.tramos_visibles)] {
        for t in tramos {
            mascara[t.desde as usize..t.desde as usize + t.datos.len()].copy_from_slice(&t.datos);
        }
    }
    true
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn niebla(celdas: &[u8], visibles: &[u8]) -> pb::NieblaProyectada {
        pb::NieblaProyectada { tamano_celda: 5_000, columnas: 8 * celdas.len() as u32, filas: 1, celdas: celdas.to_vec(), visibles: visibles.to_vec(), ..Default::default() }
    }

    #[test]
    fn la_niebla_parcial_lleva_solo_los_tramos_que_cambiaron_y_aplicada_da_la_nueva() {
        let mut antes = vec![0u8; 400];
        antes[10] = 0xFF;
        let (mut celdas, mut visibles) = (antes.clone(), antes.clone());
        celdas[11] = 1;
        visibles[100] = 3;
        visibles[104] = 3;
        visibles[300] = 7;
        let (a, b) = (niebla(&antes, &antes), niebla(&celdas, &visibles));
        let c = cambio_de_niebla(&a, &b);
        assert!(c.parcial && c.celdas.is_empty() && c.visibles.is_empty());
        assert_eq!(c.tramos_celdas.iter().map(|t| (t.desde, t.datos.len())).collect::<Vec<_>>(), [(11, 1)]);
        assert_eq!(c.tramos_visibles.iter().map(|t| (t.desde, t.datos.len())).collect::<Vec<_>>(), [(100, 5), (300, 1)]);
        let mut cliente = Some(a.clone());
        aplicar_niebla(&mut cliente, &c);
        assert_eq!(cliente.as_ref(), Some(&b));
        assert!(cambio_de_niebla(&b, &b).tramos_celdas.is_empty() && cambio_de_niebla(&b, &b).tramos_visibles.is_empty());
        let todo = niebla(&[0xAA; 400], &[0x55; 400]);
        assert_eq!(cambio_de_niebla(&a, &todo), todo);
        assert_eq!(cambio_de_niebla(&a, &niebla(&[1; 10], &[1; 10])), niebla(&[1; 10], &[1; 10]));
        let mut cliente = Some(a);
        aplicar_niebla(&mut cliente, &todo);
        assert_eq!(cliente, Some(todo));
    }

    #[test]
    fn con_08_rechaza_el_parcial_sin_base_o_con_un_tramo_fuera_de_la_segunda_mascara() {
        let mut cambio = niebla(&[], &[]);
        cambio.columnas = 8;
        cambio.parcial = true;
        cambio.tramos_celdas.push(pb::TramoDeNiebla { desde: 0, datos: vec![1] });
        cambio.tramos_visibles.push(pb::TramoDeNiebla { desde: 1, datos: vec![2] });
        let original = niebla(&[0], &[0]);
        let mut destino = Some(original.clone());
        assert!(!aplicar_niebla(&mut destino, &cambio));
        assert_eq!(destino, Some(original));
        let mut vacio = None;
        assert!(!aplicar_niebla(&mut vacio, &cambio));
        assert!(vacio.is_none());
    }

    #[test]
    fn con_09_el_parcial_debe_ahorrar_bytes_codificados() {
        let antes = niebla(&[0; 149], &[0; 149]);
        let mut ahora = antes.clone();
        for mascara in [&mut ahora.celdas, &mut ahora.visibles] {
            mascara[1..131].fill(1);
            mascara[139] = 1;
            mascara[148] = 1;
        }
        let cambio = cambio_de_niebla(&antes, &ahora);
        assert!(cambio.encoded_len() <= ahora.encoded_len());
        let mut cliente = Some(antes);
        aplicar_niebla(&mut cliente, &cambio);
        assert_eq!(cliente, Some(ahora));
    }
}
