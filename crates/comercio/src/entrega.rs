use crate::datos::Reglas;
use crate::precio::{comision_de_entrega, recargo_por_reputacion, ContextoComision, TablaPrecios};
use crate::tipos::Carga;
use asentamiento::{Almacen, Recurso};
use base::Mil;

pub struct DatosEntrega<'a> {
    pub comision: ContextoComision,
    pub reputacion_origen: i64,
    pub oro_origen: Mil,
    pub precios: &'a TablaPrecios,
    pub acunable: &'a Carga,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultadoEntrega {
    pub ingresado: Carga,
    pub perdido: Carga,
    pub valor: Mil,
    pub comision: Mil,
    pub recargo: Mil,
}

pub fn entregar(r: &Reglas, contenido: &Carga, destino: &mut Almacen, capital: Option<&mut Almacen>, d: &DatosEntrega) -> ResultadoEntrega {
    let mut ingresado = Carga::new();
    let mut perdido = Carga::new();
    for (&rec, &n) in contenido.iter().filter(|(_, &n)| n > 0) {
        let entra = destino.agregar(rec, n);
        if entra > 0 {
            ingresado.insert(rec, entra);
        }
        if entra < n {
            perdido.insert(rec, n - entra);
        }
    }
    let valor = d.precios.valor(contenido);
    let calculada = comision_de_entrega(&r.comision, d.precios.valor(d.acunable), &d.comision);
    let comision = capital.unwrap_or(&mut *destino).agregar(Recurso::Oro, calculada);
    let recargo_debido = recargo_por_reputacion(&r.reputacion, calculada, d.comision.misma_faccion, d.reputacion_origen, d.oro_origen);
    let recargo = destino.agregar(Recurso::Oro, recargo_debido);
    ResultadoEntrega { ingresado, perdido, valor, comision, recargo }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::PUNTO;
    use asentamiento::datos::UNO;

    fn alm(items: &[(Recurso, Mil)]) -> Almacen {
        let mut a = Almacen::nuevo(1_000_000);
        for &(r, n) in items {
            a.poner(r, n);
        }
        a
    }

    fn carga(items: &[(Recurso, Mil)]) -> Carga {
        items.iter().copied().collect()
    }

    fn precios_a_uno(r: &Reglas) -> TablaPrecios {
        let mut a = Almacen::nuevo(10_000_000);
        for rec in r.precio.cotizados() {
            a.poner(rec, 500_000);
        }
        TablaPrecios::de(&r.precio, [&a])
    }

    fn datos<'a>(p: &'a TablaPrecios, lleva: &'a Carga, misma: bool, rep: i64, oro_origen: Mil) -> DatosEntrega<'a> {
        DatosEntrega {
            comision: ContextoComision { misma_faccion: misma, factor_comision_externa: UNO, distancia_recta: 120_000 },
            reputacion_origen: rep,
            oro_origen,
            precios: p,
            acunable: lleva,
        }
    }

    #[test]
    fn entrega_todo_y_acuna_la_comision_solo_entre_facciones() {
        let r = Reglas::cargar();
        let p = precios_a_uno(&r);
        let lleva = carga(&[(Recurso::Madera, 100_000), (Recurso::Cobre, 50_000)]);
        let mut dest = alm(&[]);
        let e = entregar(&r, &lleva, &mut dest, None, &datos(&p, &lleva, false, 0, 0));
        assert_eq!(e.valor, 250_000);
        assert_eq!(e.comision, 30_000);
        assert_eq!(dest.cantidad(Recurso::Oro), 30_000, "la comisión se acuña en el destino, en unidades enteras");
        assert_eq!((dest.cantidad(Recurso::Madera), dest.cantidad(Recurso::Cobre)), (100_000, 50_000));
        assert!(e.perdido.is_empty() && e.recargo == 0);
        let mut dest = alm(&[]);
        let e = entregar(&r, &lleva, &mut dest, None, &datos(&p, &lleva, true, 0, 0));
        assert_eq!((e.valor, e.comision), (250_000, 0));
        assert_eq!((dest.cantidad(Recurso::Oro), dest.cantidad(Recurso::Madera)), (0, 100_000));
    }

    #[test]
    fn solo_acuna_lo_acunable_y_la_carga_entra_entera() {
        let r = Reglas::cargar();
        let p = precios_a_uno(&r);
        let lleva = carga(&[(Recurso::Cobre, 100_000)]);
        let acunable = carga(&[(Recurso::Cobre, 40_000)]);
        let mut dest = alm(&[]);
        let e = entregar(&r, &lleva, &mut dest, None, &datos(&p, &acunable, false, 0, 0));
        assert_eq!((e.valor, e.comision), (300_000, 14_000));
        assert_eq!(dest.cantidad(Recurso::Cobre), 100_000);
    }

    #[test]
    fn un_trueque_de_armas_por_ganado_ya_acuna_comision() {
        let r = Reglas::cargar();
        let p = precios_a_uno(&r);
        let mut dest = alm(&[]);
        let armas = carga(&[(Recurso::ArmaMadera, 10_000)]);
        let armas = entregar(&r, &armas, &mut dest, None, &datos(&p, &armas, false, 0, 0));
        assert_eq!((armas.valor, armas.comision), (20_000, 2_000));
        let ganado = carga(&[(Recurso::Piel, 10_000)]);
        let ganado = entregar(&r, &ganado, &mut dest, None, &datos(&p, &ganado, false, 0, 0));
        assert_eq!((ganado.valor, ganado.comision), (20_000, 2_000));
        assert_eq!(dest.cantidad(Recurso::Oro), 4_000);
    }

    #[test]
    fn la_comision_se_acuna_en_la_capital_y_la_carga_y_el_recargo_van_al_destino() {
        let r = Reglas::cargar();
        let p = precios_a_uno(&r);
        let lleva = carga(&[(Recurso::Cobre, 100_000)]);
        let (mut dest, mut capital) = (alm(&[]), alm(&[(Recurso::Oro, 5_000)]));
        let e = entregar(&r, &lleva, &mut dest, Some(&mut capital), &datos(&p, &lleva, false, -40 * PUNTO, 1_000_000));
        assert_eq!((e.comision, e.recargo), (36_000, 18_000));
        assert_eq!((dest.cantidad(Recurso::Cobre), dest.cantidad(Recurso::Oro)), (100_000, 18_000), "el destino recibe la carga y el recargo, no la comisión");
        assert_eq!(capital.cantidad(Recurso::Oro), 5_000 + 36_000);
        let (mut dest, mut capital) = (alm(&[(Recurso::Oro, 1_000_000)]), alm(&[(Recurso::Oro, 990_000)]));
        let e = entregar(&r, &lleva, &mut dest, Some(&mut capital), &datos(&p, &lleva, false, 0, 0));
        assert_eq!(e.comision, 10_000, "300 × 12 % = 36, pero en la capital caben 10");
        assert_eq!(capital.cantidad(Recurso::Oro), 1_000_000);
        assert_eq!(dest.cantidad(Recurso::Oro), 1_000_000);
    }

    #[test]
    fn lo_que_no_cabe_se_pierde_y_el_abono_del_trueque_usa_lo_que_llevaba() {
        let r = Reglas::cargar();
        let p = precios_a_uno(&r);
        let mut dest = alm(&[(Recurso::Madera, 950_000)]);
        let lleva = carga(&[(Recurso::Madera, 100_000)]);
        let e = entregar(&r, &lleva, &mut dest, None, &datos(&p, &lleva, true, 0, 0));
        assert_eq!((e.ingresado[&Recurso::Madera], e.perdido[&Recurso::Madera]), (50_000, 50_000));
        assert_eq!(dest.cantidad(Recurso::Madera), 1_000_000);
        assert_eq!(lleva[&Recurso::Madera], 100_000, "el abono usa lo que llevaba, no lo que entró");
        assert_eq!(e.valor, 100_000);
    }

    #[test]
    fn la_comision_se_topa_por_la_capacidad_de_oro() {
        let r = Reglas::cargar();
        let p = precios_a_uno(&r);
        let mut dest = alm(&[(Recurso::Oro, 999_000)]);
        let lleva = carga(&[(Recurso::Cobre, 100_000)]);
        let e = entregar(&r, &lleva, &mut dest, None, &datos(&p, &lleva, false, 0, 0));
        assert_eq!(e.comision, 1_000, "300 de valor × 12 % = 36, pero solo cabe 1");
        assert_eq!(dest.cantidad(Recurso::Oro), 1_000_000);
    }

    #[test]
    fn un_trueque_de_oro_por_oro_no_acuna_nada() {
        let r = Reglas::cargar();
        let p = precios_a_uno(&r);
        let mut dest = alm(&[]);
        let lleva = carga(&[(Recurso::Oro, 100_000)]);
        let e = entregar(&r, &lleva, &mut dest, None, &datos(&p, &lleva, false, 0, 0));
        assert_eq!((e.valor, e.comision), (0, 0));
        assert_eq!(dest.cantidad(Recurso::Oro), 100_000, "solo el oro entregado");
    }

    #[test]
    fn la_mala_reputacion_paga_el_extra_de_su_bolsillo_y_se_conserva() {
        let r = Reglas::cargar();
        let p = precios_a_uno(&r);
        let mut dest = alm(&[]);
        let lleva = carga(&[(Recurso::Cobre, 100_000)]);
        let e = entregar(&r, &lleva, &mut dest, None, &datos(&p, &lleva, false, -40 * PUNTO, 1_000_000));
        assert_eq!((e.comision, e.recargo), (36_000, 18_000));
        assert_eq!(dest.cantidad(Recurso::Oro), 36_000 + 18_000);
        let mut dest = alm(&[]);
        let e = entregar(&r, &lleva, &mut dest, None, &datos(&p, &lleva, false, -40 * PUNTO, 5_000));
        assert_eq!(e.recargo, 5_000);
        let mut dest = alm(&[]);
        assert_eq!(entregar(&r, &lleva, &mut dest, None, &datos(&p, &lleva, true, -90 * PUNTO, 1_000_000)).recargo, 0);
        assert_eq!(entregar(&r, &lleva, &mut dest, None, &datos(&p, &lleva, false, -39 * PUNTO, 1_000_000)).recargo, 0);
    }

    #[test]
    fn el_oro_se_conserva_o_se_acuna_nunca_se_destruye() {
        let r = Reglas::cargar();
        let p = precios_a_uno(&r);
        let lleva = carga(&[(Recurso::Cobre, 100_000)]);
        for oro_destino in [0, 990_000, 1_000_000] {
            let mut dest = alm(&[(Recurso::Oro, oro_destino)]);
            let e = entregar(&r, &lleva, &mut dest, None, &datos(&p, &lleva, false, -90 * PUNTO, 1_000_000));
            assert_eq!(dest.cantidad(Recurso::Oro) - oro_destino, e.comision + e.recargo);
        }
    }
}
