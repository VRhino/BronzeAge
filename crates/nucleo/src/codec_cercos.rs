use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::codec_economia::{recurso_a_u8, recurso_de_u8};
use crate::estado_cercos::{Brecha, Cerco, Cita, Descanso, Eleccion, EstadoCercos, HoraDeAsalto, PlazaCercada, Reconquista};
use combate::cerco::Arma;

pub(crate) fn escribir(w: &mut Escritor, c: &EstadoCercos) {
    let EstadoCercos { cercos, plazas, vetos, horas, dias_cerrados } = c;
    w.u64(cercos.len() as u64);
    for x in cercos.values() {
        let Cerco { id, plaza, atacante, defensor, lider, posicion, plantado_en, desde, hora, primera_hora, pagado, dotacion, almacen, ampliaciones, sin_viveres_desde, ultima_salida_ganada, cita, batalla, eleccion, reconquista, armas, armando } = x;
        [id, plaza].iter().for_each(|&&v| w.u64(v));
        w.u32(*atacante);
        w.u32(*defensor);
        w.u64(*lider);
        w.punto(*posicion);
        w.i64(*plantado_en);
        w.i64(*desde);
        w.u8(*hora);
        w.i64(*primera_hora);
        w.u64(pagado.len() as u64);
        for &(recurso, n) in pagado {
            w.u8(recurso_a_u8(recurso));
            w.i64(n);
        }
        w.i64(dotacion.0);
        w.u64(dotacion.1 as u64);
        w.u64(almacen.len() as u64);
        for (&recurso, &n) in almacen {
            w.u8(recurso_a_u8(recurso));
            w.i64(n);
        }
        w.u8(*ampliaciones);
        w.opt_i64(*sin_viveres_desde);
        w.opt_i64(*ultima_salida_ganada);
        w.bool(cita.is_some());
        if let Some(Cita { en, fase, fases, peso }) = *cita {
            w.i64(en);
            w.u8(fase);
            w.u8(fases);
            w.i64(peso);
        }
        w.opt_u64(*batalla);
        w.bool(eleccion.is_some());
        if let Some(Eleccion { hasta, columnas, lucharon }) = eleccion {
            w.i64(*hasta);
            w.lista_u64(columnas);
            w.u64(lucharon.len() as u64);
            for (columna, heroes) in lucharon {
                w.u64(*columna);
                w.lista_u64(heroes);
            }
        }
        w.bool(*reconquista);
        armas.iter().for_each(|&n| w.u32(n));
        w.bool(armando.is_some());
        if let Some((arma, lista_en)) = *armando {
            w.u8(arma as u8);
            w.i64(lista_en);
        }
    }
    w.u64(plazas.len() as u64);
    for (&plaza, p) in plazas {
        let PlazaCercada { brechas, siguiente_brecha, ultima_brecha_en, descanso, arrasada_hasta, reconquista } = p;
        w.u64(plaza);
        w.u64(brechas.len() as u64);
        for &Brecha { id, recinto, desde, celdas, abierta_en, cierra_en } in brechas {
            [id, recinto, desde, celdas].into_iter().for_each(|v| w.u32(v));
            w.i64(abierta_en);
            w.opt_i64(cierra_en);
        }
        w.u32(*siguiente_brecha);
        w.opt_i64(*ultima_brecha_en);
        w.bool(descanso.is_some());
        if let Some(Descanso { hasta, peso }) = *descanso {
            w.i64(hasta);
            w.i64(peso);
        }
        w.opt_i64(*arrasada_hasta);
        w.bool(reconquista.is_some());
        if let Some(Reconquista { faccion, hasta }) = *reconquista {
            w.u32(faccion);
            w.i64(hasta);
        }
    }
    w.u64(vetos.len() as u64);
    for (&(faccion, plaza), &hasta) in vetos {
        w.u32(faccion);
        w.u64(plaza);
        w.i64(hasta);
    }
    w.u64(horas.len() as u64);
    for (&faccion, &HoraDeAsalto { hora, cambio }) in horas {
        w.u32(faccion);
        w.u8(hora);
        w.bool(cambio.is_some());
        if let Some((nueva, en)) = cambio {
            w.u8(nueva);
            w.i64(en);
        }
    }
    w.u64(dias_cerrados.len() as u64);
    for (&faccion, &dia) in dias_cerrados {
        w.u32(faccion);
        w.i64(dia);
    }
}

pub(crate) fn arma_de_u8(n: u8) -> Result<Arma, ErrorFormato> {
    Arma::TODAS.get(usize::from(n)).copied().ok_or(ErrorFormato("arma de asedio desconocida"))
}

pub(crate) fn leer(r: &mut Lector) -> Result<EstadoCercos, ErrorFormato> {
    let mut c = EstadoCercos::default();
    for _ in 0..r.cuenta()? {
        let (id, plaza, atacante, defensor, lider) = (r.u64()?, r.u64()?, r.u32()?, r.u32()?, r.u64()?);
        let (posicion, plantado_en, desde, hora, primera_hora) = (r.punto()?, r.i64()?, r.i64()?, r.u8()?, r.i64()?);
        let mut pagado = Vec::new();
        for _ in 0..r.cuenta()? {
            pagado.push((recurso_de_u8(r.u8()?)?, r.i64()?));
        }
        let dotacion = (r.i64()?, usize::try_from(r.u64()?).map_err(|_| ErrorFormato("dotación fuera de rango"))?);
        let mut almacen = std::collections::BTreeMap::new();
        for _ in 0..r.cuenta()? {
            almacen.insert(recurso_de_u8(r.u8()?)?, r.i64()?);
        }
        let (ampliaciones, sin_viveres_desde, ultima_salida_ganada) = (r.u8()?, r.opt_i64()?, r.opt_i64()?);
        let cita = if r.bool()? { Some(Cita { en: r.i64()?, fase: r.u8()?, fases: r.u8()?, peso: r.i64()? }) } else { None };
        let batalla = r.opt_u64()?;
        let eleccion = if r.bool()? {
            let (hasta, columnas) = (r.i64()?, r.lista_u64()?);
            let mut lucharon = Vec::new();
            for _ in 0..r.cuenta()? {
                lucharon.push((r.u64()?, r.lista_u64()?));
            }
            Some(Eleccion { hasta, columnas, lucharon })
        } else {
            None
        };
        let (reconquista, armas) = (r.bool()?, [r.u32()?, r.u32()?, r.u32()?]);
        let armando = if r.bool()? { Some((arma_de_u8(r.u8()?)?, r.i64()?)) } else { None };
        c.cercos.insert(id, Cerco { id, plaza, atacante, defensor, lider, posicion, plantado_en, desde, hora, primera_hora, pagado, dotacion, almacen, ampliaciones, sin_viveres_desde, ultima_salida_ganada, cita, batalla, eleccion, reconquista, armas, armando });
    }
    for _ in 0..r.cuenta()? {
        let plaza = r.u64()?;
        let mut brechas = Vec::new();
        for _ in 0..r.cuenta()? {
            brechas.push(Brecha { id: r.u32()?, recinto: r.u32()?, desde: r.u32()?, celdas: r.u32()?, abierta_en: r.i64()?, cierra_en: r.opt_i64()? });
        }
        let (siguiente_brecha, ultima_brecha_en) = (r.u32()?, r.opt_i64()?);
        let descanso = if r.bool()? { Some(Descanso { hasta: r.i64()?, peso: r.i64()? }) } else { None };
        let arrasada_hasta = r.opt_i64()?;
        let reconquista = if r.bool()? { Some(Reconquista { faccion: r.u32()?, hasta: r.i64()? }) } else { None };
        c.plazas.insert(plaza, PlazaCercada { brechas, siguiente_brecha, ultima_brecha_en, descanso, arrasada_hasta, reconquista });
    }
    for _ in 0..r.cuenta()? {
        c.vetos.insert((r.u32()?, r.u64()?), r.i64()?);
    }
    for _ in 0..r.cuenta()? {
        let (faccion, hora) = (r.u32()?, r.u8()?);
        let cambio = if r.bool()? { Some((r.u8()?, r.i64()?)) } else { None };
        c.horas.insert(faccion, HoraDeAsalto { hora, cambio });
    }
    for _ in 0..r.cuenta()? {
        c.dias_cerrados.insert(r.u32()?, r.i64()?);
    }
    Ok(c)
}
