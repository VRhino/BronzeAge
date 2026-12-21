use base::{RelojMundo, Ritmo};

#[test]
fn base_04_reanclar_a_mitad_de_minuto_conserva_el_consumo() {
    let r = Ritmo { por_minuto: -1, ..Ritmo::constante(1, 0) };
    assert_eq!(r.valor_en(60_000), 0);
    let mitad = r.reanclado(30_000, -1);
    assert_eq!(mitad.valor_en(30_000), r.valor_en(30_000));
    assert_eq!(mitad.valor_en(60_000), r.valor_en(60_000));
}

#[test]
fn base_04_dos_mitades_igual_que_el_minuto_entero() {
    let r = Ritmo { por_minuto: -181, ..Ritmo::constante(35_000, 0) };
    let mitad = r.reanclado(30_000, -181);
    assert_eq!(r.valor_en(60_000), 34_819);
    assert_eq!(mitad.valor_en(60_000), 34_819);
    assert_eq!(mitad.instante_de_valor(0, 0), r.instante_de_valor(0, 0));
}

#[test]
fn base_05_la_pared_no_anticipa_el_vencimiento() {
    let mut r = RelojMundo::nuevo(100, 50);
    r.fijar_factor(100, 1500);
    assert_eq!(r.pared_de(53), Some(102));
    let pared = r.pared_de(52).unwrap();
    assert!(r.mundo_en(pared - 1) < 52);
    assert!(r.mundo_en(pared) >= 52);
}

#[test]
fn base_05_factor_uno_y_pausa() {
    let r = RelojMundo::nuevo(100, 50);
    assert_eq!(r.pared_de(52), Some(102));
    let mut p = RelojMundo::nuevo(100, 50);
    p.pausar(100);
    assert_eq!(p.pared_de(52), None);
}
