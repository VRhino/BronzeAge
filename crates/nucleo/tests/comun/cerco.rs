use militar::presencia::Ubicacion;
use nucleo::{Comando, Nucleo, Peticion};

pub fn asaltar(n: &mut Nucleo, cuenta: &str, heroe: u64, plaza: u64) -> u64 {
    let antes = con_mando(n, heroe);
    let t = n.ahora();
    let pide = Comando::AbrirAsalto { heroe, asentamiento: plaza };
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("asalto-{plaza}-{t}-{}", n.version()), pide).de_admin());
    assert!(r.aceptada(), "{r:?}");
    let cerco = r.creadas[0];
    if let Some(rey) = antes {
        pasar_corona(n, heroe, rey);
    }
    let batalla = n.cerco(cerco).expect("recién plantado").batalla.expect("la convocatoria ya está abierta");
    let mut dentro: Vec<(u64, String)> = n.heroes().filter(|h| h.heroe.presencia.ubicacion == Ubicacion::Cerco(cerco)).map(|h| (h.heroe.id, h.cuenta.clone())).collect();
    dentro.sort_by_key(|(h, _)| *h != heroe);
    for (h, suya) in dentro {
        if n.heroe_en_batalla(h) || h != heroe && n.estado().contratos.contratos.contains_key(&h) {
            continue;
        }
        let actor = if h == heroe { cuenta } else { &suya };
        let r = n.aplicar_en(t, Peticion::nueva(actor, &format!("asalto-{batalla}-{h}"), Comando::UnirseABatalla { heroe: h, batalla, lado: None, escuadras: vec![] }));
        assert!(r.aceptada(), "{r:?}");
    }
    batalla
}

pub fn conquistar(n: &mut Nucleo, cuenta: &str, heroe: u64, plaza: u64) -> u64 {
    let batalla = asaltar(n, cuenta, heroe, plaza);
    acabar(n, batalla);
    batalla
}

pub fn ganar(n: &mut Nucleo, cuenta: &str, heroe: u64, plaza: u64) -> u64 {
    let batalla = asaltar(n, cuenta, heroe, plaza);
    jugar(n, batalla);
    batalla
}

fn jugar(n: &mut Nucleo, batalla: u64) {
    let en = n.batalla(batalla).and_then(|b| b.convocatoria_hasta).expect("el asalto convoca");
    n.avanzar_hasta(en);
    if let Some(expira) = n.batalla(batalla).filter(|b| b.activa(en)).map(|b| b.expira_en) {
        n.avanzar_hasta(expira);
    }
}

pub fn acabar(n: &mut Nucleo, batalla: u64) -> i64 {
    jugar(n, batalla);
    let eligiendo = |n: &Nucleo| n.estado().cercos.cercos.values().find_map(|c| c.eleccion.as_ref().map(|e| e.hasta));
    if let Some(hasta) = eligiendo(n) {
        n.avanzar_hasta(hasta);
        while eligiendo(n).is_some() {
            n.avanzar_hasta(n.ahora() + 1_000);
        }
    }
    n.ahora()
}

pub fn quedarsela(n: &mut Nucleo, plaza: u64) {
    let (cerco, heroe) = n.cercos_de(plaza).find(|c| c.eleccion.is_some()).map(|c| (c.id, c.lider)).expect("el atacante tiene que elegir");
    let pide = Comando::ElegirFinDeCerco { heroe, cerco, fin: nucleo::FinDeAsalto::Quedarsela, tributo: None };
    let r = n.aplicar_en(n.ahora(), Peticion::nueva("admin", &format!("quedarsela-{cerco}-{}", n.version()), pide).de_admin());
    assert!(r.aceptada(), "{r:?}");
}

pub fn quedarsela_ya(n: &mut Nucleo) {
    let plazas: Vec<u64> = n.estado().cercos.cercos.values().filter(|c| c.eleccion.is_some()).map(|c| c.plaza).collect();
    for plaza in plazas {
        quedarsela(n, plaza);
    }
}

pub fn coronar(n: &mut Nucleo, heroe: u64) {
    con_mando(n, heroe);
}

pub fn con_mando(n: &mut Nucleo, heroe: u64) -> Option<u64> {
    let faccion = n.heroe(heroe).and_then(|h| h.faccion)?;
    let rey = n.faccion(faccion).and_then(|f| f.rey);
    if rey == Some(heroe) {
        return None;
    }
    pasar_corona(n, rey.unwrap_or(heroe), heroe);
    rey
}

fn pasar_corona(n: &mut Nucleo, rey: u64, designado: u64) {
    let faccion = n.heroe(designado).and_then(|h| h.faccion).expect("con Facción");
    let actor = n.heroe(rey).expect("existe").cuenta.clone();
    let r = n.aplicar_en(n.ahora(), Peticion::nueva(&actor, &format!("rey-{designado}-{}", n.version()), Comando::AsignarRey { heroe: rey, faccion, designado }).de_admin());
    assert!(r.aceptada(), "{r:?}");
}
