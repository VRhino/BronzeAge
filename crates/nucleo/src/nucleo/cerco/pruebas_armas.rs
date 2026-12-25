use super::pruebas::*;
use super::pruebas_l1::codigo;
use super::pruebas_l4::{amurallada, salida, sitiador};
use super::*;
use crate::comando::rechazos::*;
use crate::estado_cercos::Cita;
use asentamiento::Recurso::Madera;
use base::MS_POR_MINUTO as MIN;
use combate::cerco::Arma::{self, Ariete, Escalas, Torre};
use combate::ciclo::Contexto;

const TODAS: [&str; 2] = ["carpinteria_militar", "trabajos_asedio"];

fn saber(e: &mut Esc, tecnologias: &[&str]) {
    let tecnologias = tecnologias.iter().map(|t| (*t).to_owned()).collect();
    e.ok("admin", Comando::FijarTecnologias { faccion: ATACANTE, tecnologias });
}

fn acampado(m: &M, nivel_de_muralla: u8) -> (Esc, u64) {
    let mut e = amurallada(m, nivel_de_muralla);
    e.ok("admin", Comando::FijarRelacion { a: ATACANTE, b: DEFENSOR, relacion: Some(crate::Relacion::Guerra) });
    saber(&mut e, &TODAS);
    let id = e.con_cerco(|c| {
        c.primera_hora = c.plantado_en + 30 * 24 * 60 * MIN;
        c.almacen.insert(Madera, 1_500_000);
    });
    (e, id)
}

fn ordena(e: &mut Esc, cerco: u64, arma: Arma) -> String {
    let heroe = e.lider;
    codigo(&e.pedir("leo", Comando::ArmarEnCerco { heroe, cerco, arma })).to_owned()
}

fn minuto(e: &mut Esc, t: Instante) {
    e.n.estado.ahora = t;
    let plaza = e.plaza;
    e.n.sincronizar_cercos(plaza, t);
    e.n.cerrar_version(t, false);
}

fn madera(e: &Esc, cerco: u64) -> i64 {
    e.n.cerco(cerco).unwrap().almacen.get(&Madera).copied().unwrap_or(0)
}

#[test]
fn armar_pide_mando_tecnologia_muralla_que_la_admita_madera_y_sitio() {
    let m = con_mundo!();
    let (mut e, id) = acampado(m, 2);
    e.n.cerco_mut(id).unwrap().lider = 0;
    assert_eq!(ordena(&mut e, id, Escalas), CERCO_SOLO_REY_O_GENERAL);
    e.n.cerco_mut(id).unwrap().lider = e.lider;

    saber(&mut e, &[]);
    assert_eq!(ordena(&mut e, id, Escalas), CERCO_SIN_TECNOLOGIA);
    saber(&mut e, &TODAS[..1]);
    assert_eq!(ordena(&mut e, id, Torre), CERCO_SIN_TECNOLOGIA);
    saber(&mut e, &TODAS);

    e.n.cerco_mut(id).unwrap().almacen.insert(Madera, 1_199_000);
    assert_eq!(ordena(&mut e, id, Torre), CERCO_SIN_MATERIALES);
    e.n.cerco_mut(id).unwrap().almacen.insert(Madera, 1_500_000);

    for (armas, arma, sale) in [([4, 2, 3], Torre, "aceptada"), ([4, 2, 4], Torre, CERCO_ARMAS_AL_MAXIMO), ([4, 1, 4], Ariete, "aceptada"), ([4, 2, 4], Ariete, CERCO_ARMAS_AL_MAXIMO), ([4, 2, 4], Escalas, "aceptada")] {
        let c = e.n.cerco_mut(id).unwrap();
        (c.armas, c.armando) = (armas, None);
        c.almacen.insert(Madera, 1_500_000);
        assert_eq!(ordena(&mut e, id, arma), sale, "{armas:?} {arma:?}");
    }
    assert_eq!(ordena(&mut e, id, Escalas), CERCO_YA_SE_ARMA);
    let c = e.n.cerco_mut(id).unwrap();
    (c.armas, c.armando) = ([0, 0, 3], Some((Torre, i64::MAX)));
    assert_eq!(ordena(&mut e, id, Torre), CERCO_ARMAS_AL_MAXIMO, "la que se arma ocupa su hueco");

    for (muralla, ariete) in [(1, "aceptada"), (0, CERCO_ARMA_NO_SIRVE)] {
        let (mut e, id) = acampado(m, muralla);
        assert_eq!([Escalas, Torre, Ariete].map(|a| ordena(&mut e, id, a)), [CERCO_ARMA_NO_SIRVE, CERCO_ARMA_NO_SIRVE, ariete], "muralla {muralla}");
    }
}

#[test]
fn el_arma_se_paga_al_empezar_tarda_lo_suyo_y_solo_la_armada_va_al_asalto_y_se_gasta() {
    let m = con_mundo!();
    let (mut e, id) = acampado(m, 2);
    let t0 = e.n.ahora();
    assert_eq!(ordena(&mut e, id, Torre), "aceptada");
    assert_eq!(madera(&e, id), 300_000);
    minuto(&mut e, t0 + 239 * MIN);
    assert_eq!(e.n.cerco(id).unwrap().armas, [0; 3]);
    minuto(&mut e, t0 + 240 * MIN);
    assert_eq!((e.n.cerco(id).unwrap().armas, e.n.cerco(id).unwrap().armando), ([0, 0, 1], None));
    let lista = e.hechos("cerco.arma_lista");
    assert_eq!((lista.len(), &lista[0].facciones, &lista[0].valores), (1, &vec![ATACANTE], &vec![("arma", Dato::Texto("torre".into()))]));

    assert_eq!(ordena(&mut e, id, Escalas), "aceptada");
    let en = t0 + 260 * MIN;
    e.n.cerco_mut(id).unwrap().cita = Some(Cita { en, fase: 0, fases: 2, peso: 1 });
    minuto(&mut e, en - 10 * MIN);
    let c = e.n.cerco(id).unwrap();
    let de_la_foto = crate::Estado::deserializar(&e.n.estado().serializar(), &e.n.estado().reglas, m.0.hash()).unwrap();
    let batalla = c.batalla.expect("la convocatoria se abre");
    for estado in [e.n.estado(), &de_la_foto] {
        assert!(matches!(estado.batallas.batallas[&batalla].ticket.contexto, Contexto::Asedio { armas: [0, 0, 1], .. }), "la que se arma no va");
    }
    assert_eq!((c.armas, c.armando.map(|x| x.0)), ([0; 3], Some(Escalas)));
    assert_eq!(ordena(&mut e, id, Ariete), BATALLA_BLOQUEADO);

    let c = e.n.cerco_mut(id).unwrap();
    (c.batalla, c.armas, c.armando, c.cita) = (None, [1, 1, 1], None, Some(Cita { en, fase: 1, fases: 2, peso: 1 }));
    let c = c.clone();
    e.n.estado.batallas.batallas.clear();
    assert_eq!(ordena(&mut e, id, Ariete), CERCO_EN_ASALTO, "en el Interior ya no hay muralla que asaltar");
    let ap = e.n.apertura_de_asalto(&c, en);
    let interior = e.n.abrir_batalla(en, ap);
    assert!(matches!(e.n.batalla(interior).unwrap().ticket.contexto, Contexto::Asedio { armas: [0, 0, 0], .. }));
}

#[test]
fn una_salida_ganada_destruye_la_que_se_arma_o_la_de_mas_madera_y_deja_su_hueco() {
    let m = con_mundo!();
    let (mut e, id) = acampado(m, 2);
    let sale = sitiador(&mut e, id);
    for (antes, armando, pierde, quedan) in [([2, 1, 3], Some(Escalas), Some("escalas"), [2, 1, 3]), ([2, 1, 3], None, Some("torre"), [2, 1, 2]), ([2, 1, 0], None, Some("ariete"), [2, 0, 0]), ([0; 3], None, None, [0; 3])] {
        let c = e.n.cerco_mut(id).unwrap();
        (c.armas, c.armando, c.ultima_salida_ganada) = (antes, armando.map(|a| (a, i64::MAX)), None);
        let r = salida(&mut e, sale, id);
        assert!(r.aceptada(), "{r:?}");
        let h = e.hechos("cerco.salida").pop().unwrap();
        assert_eq!(h.valores, pierde.map(|a| ("armaPerdida", Dato::Texto(a.into()))).into_iter().collect::<Vec<_>>());
        assert_eq!((e.n.cerco(id).unwrap().armas, e.n.cerco(id).unwrap().armando), (quedan, None));
    }
    e.n.cerco_mut(id).unwrap().armas = [0, 0, 4];
    assert_eq!(ordena(&mut e, id, Torre), CERCO_ARMAS_AL_MAXIMO);
    e.n.cerco_mut(id).unwrap().ultima_salida_ganada = None;
    assert!(salida(&mut e, sale, id).aceptada());
    assert_eq!(ordena(&mut e, id, Torre), "aceptada");
}

#[test]
fn el_campamento_pide_la_madera_del_arma_mas_cara_que_aun_puede_armar() {
    let m = con_mundo!();
    let (mut e, id) = acampado(m, 2);
    e.n.cerco_mut(id).unwrap().almacen.clear();
    let pide = |e: &Esc| e.n.materiales_que_faltan_en_el_campamento(e.n.cerco(id).unwrap())[&Madera];
    assert_eq!(pide(&e), 1_200_000);
    e.n.cerco_mut(id).unwrap().armas = [0, 0, 4];
    assert_eq!(pide(&e), 400_000);
    saber(&mut e, &[]);
    assert_eq!(pide(&e), 300_000, "la primera ampliación del almacén");
}
