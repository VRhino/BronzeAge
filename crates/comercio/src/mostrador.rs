use crate::datos::Reglas;
use crate::orden_mercado::{EstadoOrden, OrdenMercado, TipoOrden};
use crate::precio::tasa;
use crate::encargo::{LineaDejar, LineaRecoger};
use crate::tipos::{de, sumar, total, AsentamientoId, Carga, OrdenId};
use asentamiento::datos::{por, UNO};
use asentamiento::{Almacen, Recurso};
use base::{entero, entero_arriba, Instante, Mil, UNIDAD};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carro {
    pub oro: Mil,
    pub oro_ocupa: bool,
    pub recurso: Mil,
    pub espacio: Mil,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContextoMostrador {
    pub ahora: Instante,
    pub es_lider: bool,
    pub en_puerta: bool,
    pub mercado_activo: bool,
    pub misma_faccion: bool,
    pub factor_comision_externa: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorMostrador {
    NoEsLider,
    OrdenAjena,
    OrdenNoActiva,
    OrdenCaducada,
    FueraDeLaPuerta,
    SinMercado,
    CantidadNoPositiva,
    PrecioNoPositivo,
    NadaQueServir,
    SoloACambio,
    OrdenesNoCasan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Servido {
    pub cantidad: Mil,
    pub valor: Mil,
    pub comision: Mil,
    pub oro_movido: Mil,
    pub delta_carro_recurso: Mil,
    pub delta_carro_oro: Mil,
    pub cumplida: bool,
}

pub(crate) fn por_arriba(a: Mil, b: i64) -> Mil {
    ((a as i128 * b as i128 + UNO as i128 - 1) / UNO as i128).min((Mil::MAX - UNIDAD) as i128) as Mil
}

fn max_por_oro(oro: Mil, pn: i64) -> Mil {
    (oro.max(0) as i128 * UNO as i128 / pn as i128) as Mil
}

pub fn comerciar(
    r: &Reglas,
    orden: &mut OrdenMercado,
    plaza_id: AsentamientoId,
    plaza: &mut Almacen,
    carro: &Carro,
    pedida: Mil,
    c: &ContextoMostrador,
) -> Result<Servido, ErrorMostrador> {
    if !c.es_lider {
        return Err(ErrorMostrador::NoEsLider);
    }
    comprobar(orden, plaza_id, c)?;
    servir(r, orden, plaza, carro, pedida, c.misma_faccion, c.factor_comision_externa)
}

fn comprobar(orden: &OrdenMercado, plaza_id: AsentamientoId, c: &ContextoMostrador) -> Result<(), ErrorMostrador> {
    if orden.asentamiento != plaza_id {
        return Err(ErrorMostrador::OrdenAjena);
    }
    if orden.estado != EstadoOrden::Activa {
        return Err(ErrorMostrador::OrdenNoActiva);
    }
    if c.ahora >= orden.expira_en {
        return Err(ErrorMostrador::OrdenCaducada);
    }
    if !c.en_puerta {
        return Err(ErrorMostrador::FueraDeLaPuerta);
    }
    if !c.mercado_activo {
        return Err(ErrorMostrador::SinMercado);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn comerciar_a_cambio(
    r: &Reglas,
    venta: &mut OrdenMercado,
    compra: &mut OrdenMercado,
    plaza_id: AsentamientoId,
    plaza: &mut Almacen,
    carro: &Carro,
    pedida: Mil,
    c: &ContextoMostrador,
) -> Result<(Servido, Servido), ErrorMostrador> {
    if !c.es_lider {
        return Err(ErrorMostrador::NoEsLider);
    }
    comprobar(venta, plaza_id, c)?;
    comprobar(compra, plaza_id, c)?;
    servir_a_cambio(r, venta, compra, plaza, carro, pedida, c.misma_faccion, c.factor_comision_externa)
}

fn ultima(desde: Mil, hasta: Mil, vale: impl Fn(Mil) -> bool) -> Mil {
    if hasta <= desde || vale(hasta) {
        return hasta;
    }
    let (mut si, mut no) = (desde, hasta);
    while no - si > 1 {
        let medio = si + (no - si) / 2;
        if vale(medio) {
            si = medio;
        } else {
            no = medio;
        }
    }
    si
}

#[allow(clippy::too_many_arguments)]
fn servir_a_cambio(
    r: &Reglas,
    venta: &mut OrdenMercado,
    compra: &mut OrdenMercado,
    plaza: &mut Almacen,
    carro: &Carro,
    pedida: Mil,
    misma_faccion: bool,
    factor_comision_externa: i64,
) -> Result<(Servido, Servido), ErrorMostrador> {
    if pedida <= 0 {
        return Err(ErrorMostrador::CantidadNoPositiva);
    }
    if venta.tipo != TipoOrden::Venta || compra.tipo != TipoOrden::Compra || venta.asentamiento != compra.asentamiento || venta.recurso == compra.recurso {
        return Err(ErrorMostrador::OrdenesNoCasan);
    }
    let tasa = tasa(&r.comision, misma_faccion, factor_comision_externa);
    let (pv, pc) = (venta.precio_unitario, compra.precio_unitario);
    let (neto_venta, neto_compra) = (por(pv, UNO + tasa), por(pc, UNO - tasa));
    if neto_venta <= 0 || neto_compra <= 0 {
        return Err(ErrorMostrador::PrecioNoPositivo);
    }
    let cubre = |dado: Mil| entero(Mil::try_from(i128::from(dado) * i128::from(neto_compra) / i128::from(pv)).unwrap_or(Mil::MAX));
    let oro_de = |q: Mil, dado: Mil| entero_arriba(por_arriba((q - cubre(dado)).max(0), neto_venta));
    let tope_dado = entero(carro.recurso.min(compra.pendiente()).min(plaza.espacio(compra.recurso)).max(0));
    let dado_para = |q: Mil| entero_arriba(Mil::try_from((i128::from(q) * i128::from(pv) + i128::from(neto_compra) - 1) / i128::from(neto_compra)).unwrap_or(Mil::MAX).min(Mil::MAX - UNIDAD)).min(tope_dado);
    let limite_oro = carro.oro.min(plaza.espacio(Recurso::Oro));
    let cabe = |q: Mil| {
        let dado = dado_para(q);
        let oro = oro_de(q, dado);
        let pagado = if carro.oro_ocupa { oro } else { 0 };
        dado > 0 && oro <= limite_oro && q - dado - pagado <= carro.espacio.max(0)
    };
    let pedibles = entero(pedida.min(venta.pendiente()).min(venta.apartado)).max(0) / UNIDAD;
    let con_oro = ultima(0, pedibles, |n| oro_de(n * UNIDAD, dado_para(n * UNIDAD)) <= limite_oro);
    let cubierta = cubre(tope_dado) / UNIDAD;
    let mut n = ultima(cubierta, con_oro, |n| cabe(n * UNIDAD));
    if n <= cubierta {
        n = ultima(0, con_oro.min(cubierta), |n| cabe(n * UNIDAD));
    }
    let q = n * UNIDAD;
    if q <= 0 || !cabe(q) {
        return Err(ErrorMostrador::NadaQueServir);
    }
    let dado = dado_para(q);
    let oro = oro_de(q, dado);
    venta.apartado -= q;
    venta.cantidad_cumplida += q;
    plaza.agregar(Recurso::Oro, oro);
    compra.cantidad_cumplida += dado;
    plaza.agregar(compra.recurso, dado);
    let valor_compra = por(dado, pc);
    let suelta = compra.apartado.min(entero(valor_compra)).min(plaza.espacio(Recurso::Oro));
    compra.apartado -= suelta;
    plaza.agregar(Recurso::Oro, suelta);
    let recargo = (oro - por((q - cubre(dado)).max(0), pv)).max(0);
    let descuento = por(valor_compra, tasa);
    for (orden, comision) in [(&mut *venta, recargo), (&mut *compra, descuento)] {
        if misma_faccion {
            orden.comision_propia += comision;
        } else {
            orden.comision_ajena += comision;
        }
    }
    let venta_cumplida = venta.cantidad_cumplida >= venta.cantidad;
    let compra_cumplida = compra.cantidad_cumplida >= compra.cantidad || (!compra.a_cambio && entero_arriba(por_arriba(UNIDAD, neto_compra)) > compra.apartado);
    for (orden, cumplida) in [(venta, venta_cumplida), (compra, compra_cumplida)] {
        if cumplida {
            orden.estado = EstadoOrden::Cumplida;
        }
    }
    Ok((
        Servido { cantidad: q, valor: por(q, pv), comision: recargo, oro_movido: oro, delta_carro_recurso: q, delta_carro_oro: -oro, cumplida: venta_cumplida },
        Servido { cantidad: dado, valor: valor_compra, comision: descuento, oro_movido: 0, delta_carro_recurso: -dado, delta_carro_oro: 0, cumplida: compra_cumplida },
    ))
}

fn servir(r: &Reglas, orden: &mut OrdenMercado, plaza: &mut Almacen, carro: &Carro, pedida: Mil, misma_faccion: bool, factor_comision_externa: i64) -> Result<Servido, ErrorMostrador> {
    if pedida <= 0 {
        return Err(ErrorMostrador::CantidadNoPositiva);
    }
    if orden.a_cambio {
        return Err(ErrorMostrador::SoloACambio);
    }
    let tasa = tasa(&r.comision, misma_faccion, factor_comision_externa);
    let vende = orden.tipo == TipoOrden::Venta;
    let precio_neto = if vende { por(orden.precio_unitario, UNO + tasa) } else { por(orden.precio_unitario, UNO - tasa) };
    if precio_neto <= 0 {
        return Err(ErrorMostrador::PrecioNoPositivo);
    }
    let oro_de = |q: Mil| entero_arriba(por_arriba(q, precio_neto));
    let crece = |q: Mil| {
        let oro = if carro.oro_ocupa { oro_de(q) } else { 0 };
        if vende { q - oro } else { oro - q }
    };

    let mut q = pedida.min(orden.pendiente());
    if vende {
        q = q.min(orden.apartado).min(max_por_oro(carro.oro, precio_neto));
        q = q.min(max_por_oro(plaza.espacio(Recurso::Oro), precio_neto));
    } else {
        q = q.min(carro.recurso).min(plaza.espacio(orden.recurso)).min(max_por_oro(orden.apartado, precio_neto));
    }
    let oro_por_unidad = if carro.oro_ocupa { precio_neto } else { 0 };
    let por_unidad = if vende { UNO - oro_por_unidad } else { oro_por_unidad - UNO };
    if por_unidad > 0 {
        q = q.min((carro.espacio.max(0) as i128 * UNO as i128 / por_unidad as i128) as Mil);
    }
    let paga = |q: Mil| if vende { oro_de(q) <= carro.oro.min(plaza.espacio(Recurso::Oro)) } else { oro_de(q) <= orden.apartado };
    q = entero(q);
    while q > 0 && (!paga(q) || (por_unidad > 0 && crece(q) > carro.espacio.max(0))) {
        q -= UNIDAD;
    }
    if q <= 0 {
        return Err(ErrorMostrador::NadaQueServir);
    }
    let oro_movido = oro_de(q);
    let valor = por(q, orden.precio_unitario);
    let comision = por(valor, tasa);
    if vende {
        orden.apartado -= q;
        plaza.agregar(Recurso::Oro, oro_movido);
    } else {
        orden.apartado -= oro_movido;
        plaza.agregar(orden.recurso, q);
    }
    orden.cantidad_cumplida += q;
    let cobrada = if vende { oro_movido - valor } else { valor - oro_movido }.max(0);
    if misma_faccion {
        orden.comision_propia += cobrada;
    } else {
        orden.comision_ajena += cobrada;
    }
    let cumplida = orden.cantidad_cumplida >= orden.cantidad || (!vende && oro_de(UNIDAD) > orden.apartado);
    if cumplida {
        orden.estado = EstadoOrden::Cumplida;
    }
    let (delta_carro_recurso, delta_carro_oro) = if vende { (q, -oro_movido) } else { (-q, oro_movido) };
    Ok(Servido { cantidad: q, valor, comision, oro_movido, delta_carro_recurso, delta_carro_oro, cumplida })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContextoParada {
    pub plaza_id: AsentamientoId,
    pub ahora: Instante,
    pub factor_comision_externa: i64,
    pub capacidad: Mil,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trato {
    pub orden: OrdenId,
    pub servido: Servido,
}

struct Pedido {
    recurso: Recurso,
    tipo: TipoOrden,
    limite: i64,
    falta: Mil,
}

fn aplicar(a_bordo: &mut Carga, recurso: Recurso, delta: Mil) {
    let n = de(a_bordo, recurso) + delta;
    if n > 0 {
        a_bordo.insert(recurso, n);
    } else {
        a_bordo.remove(&recurso);
    }
}

fn atender(r: &Reglas, ordenes: &mut [OrdenMercado], plaza: &mut Almacen, a_bordo: &mut Carga, bolsa: &mut Mil, c: &ContextoParada, p: Pedido) -> Vec<Trato> {
    let mut tratos = Vec::new();
    let mut elegidas = elegibles(ordenes, c, p.tipo, p.recurso, p.limite);
    elegidas.retain(|&i| !ordenes[i].a_cambio);
    let mut falta = p.falta;
    for i in elegidas {
        if falta <= 0 {
            break;
        }
        let carro = Carro { oro: *bolsa, oro_ocupa: false, recurso: de(a_bordo, p.recurso), espacio: (c.capacidad - total(a_bordo)).max(0) };
        let Ok(servido) = servir(r, &mut ordenes[i], plaza, &carro, falta, false, c.factor_comision_externa) else { continue };
        *bolsa += servido.delta_carro_oro;
        aplicar(a_bordo, p.recurso, servido.delta_carro_recurso);
        falta -= servido.cantidad;
        tratos.push(Trato { orden: ordenes[i].id, servido });
    }
    tratos
}

fn elegibles(ordenes: &[OrdenMercado], c: &ContextoParada, tipo: TipoOrden, recurso: Recurso, limite: i64) -> Vec<usize> {
    let signo = if tipo == TipoOrden::Compra { -1 } else { 1 };
    let mut v: Vec<usize> = (0..ordenes.len())
        .filter(|&i| {
            let o = &ordenes[i];
            o.asentamiento == c.plaza_id && o.vigente(c.ahora) && o.tipo == tipo && o.recurso == recurso && signo * o.precio_unitario <= signo * limite
        })
        .collect();
    v.sort_by_key(|&i| (signo * ordenes[i].precio_unitario, ordenes[i].id));
    v
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Trueco {
    pub tratos: Vec<Trato>,
    pub dado: Carga,
    pub traido: Carga,
}

#[allow(clippy::too_many_arguments)]
pub fn trocar(r: &Reglas, dejar: &[LineaDejar], recoger: &[LineaRecoger], ordenes: &mut [OrdenMercado], plaza: &mut Almacen, a_bordo: &mut Carga, c: &ContextoParada) -> Trueco {
    let mut t = Trueco::default();
    for l in recoger {
        let Some(maximo) = l.precio_max else { continue };
        for d in dejar {
            let Some(minimo) = d.precio_min else { continue };
            for i in elegibles(ordenes, c, TipoOrden::Venta, l.recurso, maximo) {
                for j in elegibles(ordenes, c, TipoOrden::Compra, d.recurso, minimo) {
                    let falta = l.cantidad - de(&t.traido, l.recurso);
                    let lleva = de(a_bordo, d.recurso);
                    let ofrece = d.tope.map_or(lleva, |tope| (tope - de(&t.dado, d.recurso)).min(lleva));
                    if falta <= 0 || ofrece <= 0 {
                        continue;
                    }
                    let carro = Carro { oro: 0, oro_ocupa: false, recurso: ofrece, espacio: (c.capacidad - total(a_bordo)).max(0) };
                    let Ok([venta, compra]) = ordenes.get_disjoint_mut([i, j]) else { continue };
                    let Ok((v, p)) = servir_a_cambio(r, venta, compra, plaza, &carro, falta, false, c.factor_comision_externa) else { continue };
                    aplicar(a_bordo, l.recurso, v.delta_carro_recurso);
                    aplicar(a_bordo, d.recurso, p.delta_carro_recurso);
                    sumar(&mut t.traido, l.recurso, v.cantidad);
                    sumar(&mut t.dado, d.recurso, p.cantidad);
                    t.tratos.extend([Trato { orden: compra.id, servido: p }, Trato { orden: venta.id, servido: v }]);
                }
            }
        }
    }
    t
}

pub fn vender(r: &Reglas, lineas: &[LineaDejar], ordenes: &mut [OrdenMercado], plaza: &mut Almacen, a_bordo: &mut Carga, bolsa: &mut Mil, c: &ContextoParada) -> Vec<Trato> {
    let mut tratos = Vec::new();
    for l in lineas {
        let Some(limite) = l.precio_min else { continue };
        let lleva = de(a_bordo, l.recurso);
        let falta = l.tope.map_or(lleva, |t| t.min(lleva));
        tratos.extend(atender(r, ordenes, plaza, a_bordo, bolsa, c, Pedido { recurso: l.recurso, tipo: TipoOrden::Compra, limite, falta }));
    }
    tratos
}

pub fn comprar(r: &Reglas, lineas: &[LineaRecoger], ordenes: &mut [OrdenMercado], plaza: &mut Almacen, a_bordo: &mut Carga, bolsa: &mut Mil, c: &ContextoParada) -> Vec<Trato> {
    let mut tratos = Vec::new();
    for l in lineas {
        let Some(limite) = l.precio_max else { continue };
        tratos.extend(atender(r, ordenes, plaza, a_bordo, bolsa, c, Pedido { recurso: l.recurso, tipo: TipoOrden::Venta, limite, falta: l.cantidad }));
    }
    tratos
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::orden_mercado::OrdenMercado;

    const PLAZA: u32 = 5;

    fn reglas() -> Reglas {
        Reglas::cargar()
    }

    fn ctx() -> ContextoMostrador {
        ContextoMostrador { ahora: 10, es_lider: true, en_puerta: true, mercado_activo: true, misma_faccion: true, factor_comision_externa: UNO }
    }

    fn orden(tipo: TipoOrden, cantidad: Mil, precio: i64) -> OrdenMercado {
        OrdenMercado::colocar(&reglas().mercado, 1, PLAZA, tipo, Recurso::Madera, cantidad, Some(precio), 0, 0, true, true, Mil::MAX, Mil::MAX, false, None).unwrap()
    }

    fn almacen(madera: Mil, oro: Mil) -> Almacen {
        let mut a = Almacen::nuevo(10_000_000);
        a.poner(Recurso::Madera, madera);
        a.poner(Recurso::Oro, oro);
        a
    }

    fn carro(oro: Mil, recurso: Mil, espacio: Mil) -> Carro {
        Carro { oro, oro_ocupa: true, recurso, espacio }
    }

    fn de_uno_en_uno(r: &Reglas, venta: &OrdenMercado, compra: &OrdenMercado, plaza: &Almacen, carro: &Carro, pedida: Mil, misma: bool) -> Option<(Mil, Mil, Mil)> {
        let tasa = tasa(&r.comision, misma, UNO);
        let (pv, pc) = (venta.precio_unitario, compra.precio_unitario);
        let (neto_venta, neto_compra) = (por(pv, UNO + tasa), por(pc, UNO - tasa));
        let tope = entero(carro.recurso.min(compra.pendiente()).min(plaza.espacio(compra.recurso)).max(0));
        let mut q = entero(pedida.min(venta.pendiente()).min(venta.apartado));
        while q > 0 {
            let dado = entero_arriba(((q as i128 * pv as i128 + neto_compra as i128 - 1) / neto_compra as i128) as Mil).min(tope);
            let cubre = entero((dado as i128 * neto_compra as i128 / pv as i128) as Mil);
            let oro = entero_arriba(por_arriba((q - cubre).max(0), neto_venta));
            let pagado = if carro.oro_ocupa { oro } else { 0 };
            if dado > 0 && oro <= carro.oro.min(plaza.espacio(Recurso::Oro)) && q - dado - pagado <= carro.espacio.max(0) {
                return Some((q, dado, oro));
            }
            q -= UNIDAD;
        }
        None
    }

    #[test]
    fn el_recorte_del_pago_con_ordenes_es_el_mismo_que_de_uno_en_uno() {
        let r = reglas();
        let mut azar = base::Rng::nuevo(7);
        let mut hasta = |n: u64| azar.por_debajo(n) as i64;
        let (mut servidos, mut sin_nada, mut recortados) = (0, 0, 0);
        for caso in 0..5_000 {
            let mut venta = OrdenMercado::colocar(&r.mercado, 1, PLAZA, TipoOrden::Venta, Recurso::Madera, 400 * UNIDAD, Some(1 + hasta(4_000_000)), 0, 0, true, true, Mil::MAX, Mil::MAX, false, None).unwrap();
            let mut compra = OrdenMercado::colocar(&r.mercado, 2, PLAZA, TipoOrden::Compra, Recurso::Piedra, 400 * UNIDAD, Some(1 + hasta(4_000_000)), 0, 0, true, true, 0, Mil::MAX, true, None).unwrap();
            venta.apartado = hasta(401) * UNIDAD;
            compra.cantidad_cumplida = hasta(400) * UNIDAD;
            let mut plaza = almacen(0, 10_000_000 - hasta(1_500) * UNIDAD);
            plaza.poner(Recurso::Piedra, 10_000_000 - hasta(600) * UNIDAD);
            let mut c = carro(hasta(1_200) * UNIDAD, hasta(600 * UNIDAD as u64), hasta(300 * UNIDAD as u64));
            c.oro_ocupa = hasta(2) == 0;
            let pedida = 1 + hasta(500 * UNIDAD as u64);
            let misma = hasta(2) == 0;
            let esperado = de_uno_en_uno(&r, &venta, &compra, &plaza, &c, pedida, misma);
            let salido = servir_a_cambio(&r, &mut venta.clone(), &mut compra, &mut plaza, &c, pedida, misma, UNO);
            match esperado {
                Some((q, dado, oro)) => {
                    let (v, p) = salido.unwrap_or_else(|e| panic!("caso {caso}: {e:?}, se esperaba {q}"));
                    assert_eq!((v.cantidad, p.cantidad, v.oro_movido), (q, dado, oro), "caso {caso}");
                    servidos += 1;
                    recortados += i32::from(q < entero(pedida.min(venta.pendiente()).min(venta.apartado)));
                }
                None => {
                    assert_eq!(salido.unwrap_err(), ErrorMostrador::NadaQueServir, "caso {caso}");
                    sin_nada += 1;
                }
            }
        }
        assert!(servidos > 1_000 && sin_nada > 30 && recortados > 500, "{servidos} {sin_nada} {recortados}");
    }

    fn oro_total(plaza: &Almacen, carro_oro: Mil, s: Option<&Servido>) -> Mil {
        plaza.cantidad(Recurso::Oro) + carro_oro + s.map_or(0, |s| s.delta_carro_oro)
    }

    #[test]
    fn la_plaza_vende_comprando_se_paga_de_mas() {
        let r = reglas();
        let mut o = orden(TipoOrden::Venta, 100_000, 1_000_000);
        let mut plaza = almacen(0, 0);
        let s = comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(500_000, 0, 1_000_000), 50_000, &ctx()).unwrap();
        assert_eq!((s.cantidad, s.oro_movido, s.comision, s.valor), (50_000, 52_000, 1_500, 50_000));
        assert_eq!((s.delta_carro_recurso, s.delta_carro_oro), (50_000, -52_000));
        assert_eq!((plaza.cantidad(Recurso::Madera), plaza.cantidad(Recurso::Oro)), (0, 52_000), "el oro cobrado entra en el almacén, con la comisión; la mercancía salió de lo apartado");
        assert_eq!((o.cantidad_cumplida, o.apartado, o.estado), (50_000, 50_000, EstadoOrden::Activa));
        assert_eq!((o.comision_propia, o.comision_ajena), (2_000, 0), "lo pagado de más sobre el precio");
    }

    #[test]
    fn la_plaza_compra_vendiendo_se_cobra_de_menos_y_externa_paga_8() {
        let r = reglas();
        let mut o = orden(TipoOrden::Compra, 100_000, 2_000_000);
        let mut plaza = almacen(0, 0);
        let c = ContextoMostrador { misma_faccion: false, ..ctx() };
        let s = comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(0, 40_000, 1_000_000), 40_000, &c).unwrap();
        assert_eq!((s.cantidad, s.oro_movido, s.comision), (40_000, 74_000, 6_400));
        assert_eq!((s.delta_carro_recurso, s.delta_carro_oro), (-40_000, 74_000));
        assert_eq!((plaza.cantidad(Recurso::Madera), plaza.cantidad(Recurso::Oro), o.apartado), (40_000, 0, 200_000 - 74_000), "el oro sale de lo apartado, no del almacén");
        assert_eq!((o.comision_propia, o.comision_ajena), (0, 6_000), "lo cobrado de menos a quien es de otra Facción");
    }

    #[test]
    fn las_politicas_de_la_plaza_tocan_solo_la_tasa_externa() {
        let r = reglas();
        let mut o = orden(TipoOrden::Venta, 100_000, 1_000_000);
        let mut plaza = almacen(0, 0);
        let c = ContextoMostrador { misma_faccion: false, factor_comision_externa: 600_000, ..ctx() };
        let s = comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(500_000, 0, 1_000_000), 10_000, &c).unwrap();
        assert_eq!(s.oro_movido, 11_000, "8 % × 0,6 = 4,8 %: 10,48 de oro, cobrados como 11");
    }

    #[test]
    fn sirve_lo_que_puede_cada_tope_y_el_oro_se_conserva() {
        let r = reglas();
        let mut o = orden(TipoOrden::Venta, 100_000, 1_000_000);
        let mut plaza = almacen(0, 0);
        let (c0, antes) = (carro(10_000, 0, 1_000_000), oro_total(&plaza, 10_000, None));
        let s = comerciar(&r, &mut o, PLAZA, &mut plaza, &c0, 100_000, &ctx()).unwrap();
        assert_eq!(s.cantidad, 9_000);
        assert!(s.oro_movido <= 10_000);
        assert_eq!(oro_total(&plaza, 10_000, Some(&s)), antes, "el oro se conserva");
        let mut o = orden(TipoOrden::Venta, 100_000, 1_000_000);
        o.apartado = 7_000;
        let mut plaza = almacen(100_000, 0);
        assert_eq!(comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(1_000_000, 0, 1_000_000), 100_000, &ctx()).unwrap().cantidad, 7_000);
        let mut o = orden(TipoOrden::Venta, 20_000, 1_000_000);
        let mut plaza = almacen(0, 0);
        let s = comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(1_000_000, 0, 1_000_000), 50_000, &ctx()).unwrap();
        assert_eq!(s.cantidad, 20_000);
        assert!(s.cumplida && o.estado == EstadoOrden::Cumplida);
        let mut o = orden(TipoOrden::Compra, 100_000, 1_000_000);
        o.apartado = 10_000;
        let mut plaza = almacen(0, 1_000_000);
        assert_eq!(comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(0, 100_000, 1_000_000), 100_000, &ctx()).unwrap().cantidad, 10_000, "10 de oro a 0,97: 10 unidades (9,7 → 10 de oro); 11 ya costarían 11");
        let mut o = orden(TipoOrden::Compra, 100_000, 1_000_000);
        let mut plaza = almacen(0, 0);
        assert_eq!(comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(0, 3_000, 1_000_000), 100_000, &ctx()).unwrap().cantidad, 3_000);
        let mut plaza = almacen(9_990_000, 0);
        assert_eq!(comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(0, 50_000, 1_000_000), 100_000, &ctx()).unwrap().cantidad, 10_000, "solo cabían 10");
    }

    #[test]
    fn el_oro_ocupa_carro_el_techo_fisico() {
        let r = reglas();
        let mut o = orden(TipoOrden::Compra, 100_000, 3_000_000);
        let mut plaza = almacen(0, 0);
        let s = comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(0, 100_000, 10_000), 100_000, &ctx()).unwrap();
        assert!(s.delta_carro_oro + s.delta_carro_recurso <= 10_000, "no se pasa del espacio");
        assert!(s.delta_carro_oro + s.delta_carro_recurso > 10_000 - 2, "y casi lo llena: {s:?}");
        assert_eq!(s.cantidad, 5_000);
        let mut o = orden(TipoOrden::Compra, 100_000, 3_000_000);
        assert_eq!(comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(0, 100_000, 0), 100_000, &ctx()), Err(ErrorMostrador::NadaQueServir));
        let mut o = orden(TipoOrden::Venta, 100_000, 500_000);
        let mut plaza = almacen(0, 0);
        let s = comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(1_000_000, 0, 4_850), 100_000, &ctx()).unwrap();
        assert_eq!(s.cantidad, 10_000);
    }

    #[test]
    fn falla_si_no_puede_servir_nada() {
        let r = reglas();
        let mut o = orden(TipoOrden::Venta, 100_000, 1_000_000);
        let mut plaza = almacen(0, 0);
        assert_eq!(comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(0, 0, 1_000_000), 1_000, &ctx()), Err(ErrorMostrador::NadaQueServir), "sin oro en el carro");
        o.apartado = 0;
        assert_eq!(comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(1_000_000, 0, 1_000_000), 1_000, &ctx()), Err(ErrorMostrador::NadaQueServir), "sin nada apartado");
        assert_eq!(o.cantidad_cumplida, 0, "un fallo no toca la orden");
    }

    #[test]
    fn las_condiciones_se_comprueban_en_orden() {
        let r = reglas();
        let mut o = orden(TipoOrden::Venta, 100_000, 1_000_000);
        let mut plaza = almacen(1_000, 0);
        let ca = carro(1_000_000, 0, 1_000_000);
        let expira = o.expira_en;
        let mut prueba = |o: &mut OrdenMercado, c: ContextoMostrador, p: Mil| comerciar(&r, o, PLAZA, &mut plaza, &ca, p, &c);
        assert_eq!(prueba(&mut o, ContextoMostrador { es_lider: false, ..ctx() }, 1_000), Err(ErrorMostrador::NoEsLider));
        assert_eq!(prueba(&mut o, ContextoMostrador { ahora: expira, ..ctx() }, 1_000), Err(ErrorMostrador::OrdenCaducada));
        assert_eq!(prueba(&mut o, ContextoMostrador { en_puerta: false, ..ctx() }, 1_000), Err(ErrorMostrador::FueraDeLaPuerta));
        assert_eq!(prueba(&mut o, ContextoMostrador { mercado_activo: false, ..ctx() }, 1_000), Err(ErrorMostrador::SinMercado));
        assert_eq!(prueba(&mut o, ctx(), 0), Err(ErrorMostrador::CantidadNoPositiva));
        let mut ajena = o.clone();
        ajena.asentamiento = 99;
        assert_eq!(prueba(&mut ajena, ctx(), 1_000), Err(ErrorMostrador::OrdenAjena));
        let mut cerrada = o.clone();
        cerrada.estado = EstadoOrden::Cumplida;
        assert_eq!(prueba(&mut cerrada, ctx(), 1_000), Err(ErrorMostrador::OrdenNoActiva));
    }

    #[test]
    fn una_comision_que_se_come_el_precio_no_se_liquida() {
        let r = reglas();
        let mut plaza = almacen(0, 0);
        let mut o = orden(TipoOrden::Compra, 100_000, 1_000_000);
        let c = ContextoMostrador { misma_faccion: false, factor_comision_externa: 13 * UNO, ..ctx() };
        assert_eq!(comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(0, 1_000, 1_000_000), 1_000, &c), Err(ErrorMostrador::PrecioNoPositivo));
    }

    #[test]
    fn la_compra_no_paga_mas_de_lo_apartado() {
        let r = reglas();
        let mut o = orden(TipoOrden::Compra, 3_000, 500_000);
        assert_eq!(o.apartado, 2_000);
        let mut plaza = almacen(0, 0);
        for _ in 0..2 {
            comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(0, 3_000, 1_000_000), 1_000, &ctx()).unwrap();
        }
        assert_eq!((o.cantidad_cumplida, o.apartado, o.estado), (2_000, 0, EstadoOrden::Cumplida));
    }

    #[test]
    fn varias_tomas_cierran_la_orden_y_conservan_el_oro() {
        let r = reglas();
        let mut o = orden(TipoOrden::Venta, 30_000, 1_700_000);
        let mut plaza = almacen(0, 5_000);
        let mut oro_carro = 200_000;
        let total_antes = plaza.cantidad(Recurso::Oro) + oro_carro;
        let mut vendido = 0;
        for _ in 0..10 {
            let ca = carro(oro_carro, 0, 1_000_000);
            match comerciar(&r, &mut o, PLAZA, &mut plaza, &ca, 7_777, &ctx()) {
                Ok(s) => {
                    oro_carro += s.delta_carro_oro;
                    vendido += s.cantidad;
                }
                Err(e) => {
                    assert_eq!(e, ErrorMostrador::OrdenNoActiva);
                    break;
                }
            }
            assert_eq!(plaza.cantidad(Recurso::Oro) + oro_carro, total_antes, "el oro se conserva a cada toma");
        }
        assert_eq!(vendido, 30_000);
        assert_eq!(o.estado, EstadoOrden::Cumplida);
        assert_eq!(o.apartado, 0, "se sirvió todo lo apartado");
    }

    fn pareja(madera_a: i64, cobre_a: i64, a_cambio: bool, externa: bool) -> (OrdenMercado, OrdenMercado, ContextoMostrador) {
        let r = reglas().mercado;
        let venta = OrdenMercado::colocar(&r, 1, PLAZA, TipoOrden::Venta, Recurso::Madera, 500_000, Some(madera_a), 0, 0, true, true, Mil::MAX, Mil::MAX, false, None).unwrap();
        let compra = OrdenMercado::colocar(&r, 2, PLAZA, TipoOrden::Compra, Recurso::Cobre, 100_000, Some(cobre_a), 0, 0, true, true, Mil::MAX, Mil::MAX, a_cambio, None).unwrap();
        (venta, compra, ContextoMostrador { misma_faccion: !externa, ..ctx() })
    }

    #[test]
    fn el_ejemplo_del_diseno_40_de_cobre_dan_92_de_madera_y_micenas_conserva_su_oro() {
        let r = reglas();
        let (mut venta, mut compra, c) = pareja(2_000_000, 5_000_000, false, true);
        let mut plaza = almacen(0, 7_000);
        let apartado = compra.apartado;
        let (v, p) = comerciar_a_cambio(&r, &mut venta, &mut compra, PLAZA, &mut plaza, &carro(0, 40_000, 1_000_000), 500_000, &c).unwrap();
        assert_eq!((v.cantidad, v.oro_movido, p.cantidad), (92_000, 0, 40_000), "200 de valor, 16 de comisión, 184 en madera a 2");
        assert_eq!((v.delta_carro_recurso, v.delta_carro_oro, p.delta_carro_recurso), (92_000, 0, -40_000));
        assert_eq!((venta.cantidad_cumplida, venta.apartado, compra.cantidad_cumplida), (92_000, 408_000, 40_000), "las dos órdenes bajan lo servido");
        assert_eq!(compra.apartado, apartado - 200_000);
        assert_eq!((plaza.cantidad(Recurso::Oro), plaza.cantidad(Recurso::Cobre)), (7_000 + 200_000, 40_000), "el oro apartado para esos 40 vuelve; el suyo no se toca");
        assert_eq!((v.comision, p.comision), (0, 16_000), "la comisión, una sola vez");
    }

    #[test]
    fn con_20_de_cobre_y_ganas_de_92_de_madera_el_resto_se_paga_en_oro() {
        let r = reglas();
        let (mut venta, mut compra, c) = pareja(2_000_000, 5_000_000, false, true);
        let mut plaza = almacen(0, 0);
        let (v, p) = comerciar_a_cambio(&r, &mut venta, &mut compra, PLAZA, &mut plaza, &carro(500_000, 20_000, 1_000_000), 92_000, &c).unwrap();
        assert_eq!((v.cantidad, p.cantidad, v.oro_movido), (92_000, 20_000, 100_000), "20 de cobre cubren 46; los otros 46 cuestan 46 × 2 × 1,08 = 99,36");
        assert_eq!(v.delta_carro_oro, -100_000);
        assert_eq!(plaza.cantidad(Recurso::Oro), 100_000 + 100_000, "el oro de la madera y el apartado que se suelta");
    }

    #[test]
    fn el_trato_a_cambio_se_recorta_a_la_orden_al_carro_y_al_almacen() {
        let r = reglas();
        let (mut venta, mut compra, c) = pareja(2_000_000, 5_000_000, false, false);
        let mut plaza = almacen(0, 1_000_000);
        plaza.poner(Recurso::Cobre, plaza.capacidad(Recurso::Cobre) - 10_000);
        let (v, p) = comerciar_a_cambio(&r, &mut venta, &mut compra, PLAZA, &mut plaza, &carro(0, 40_000, 1_000_000), 500_000, &c).unwrap();
        assert_eq!((v.cantidad, p.cantidad), (24_000, 10_000), "solo caben 10 de cobre: 10 × 5 × 0,97 = 48,5 → 24 de madera (redondeo hacia abajo)");
        let (mut venta, mut compra, c) = pareja(2_000_000, 5_000_000, false, false);
        let (v, p) = comerciar_a_cambio(&r, &mut venta, &mut compra, PLAZA, &mut almacen(0, 1_000_000), &carro(0, 40_000, 30_000), 500_000, &c).unwrap();
        assert!(v.cantidad - p.cantidad <= 30_000, "lo que crece el carro cabe: {v:?} {p:?}");
    }

    #[test]
    fn la_orden_a_cambio_solo_se_sirve_con_el_trato_a_cambio_y_no_suelta_oro() {
        let r = reglas();
        let (mut venta, mut compra, c) = pareja(2_000_000, 5_000_000, true, true);
        let mut plaza = almacen(0, 0);
        assert_eq!(comerciar(&r, &mut compra, PLAZA, &mut plaza, &carro(0, 40_000, 1_000_000), 40_000, &c), Err(ErrorMostrador::SoloACambio));
        let (v, p) = comerciar_a_cambio(&r, &mut venta, &mut compra, PLAZA, &mut plaza, &carro(0, 40_000, 1_000_000), 500_000, &c).unwrap();
        assert_eq!((v.cantidad, p.cantidad), (92_000, 40_000));
        assert_eq!((plaza.cantidad(Recurso::Oro), compra.apartado, compra.estado), (0, 0, EstadoOrden::Activa), "una ciudad con 0 de oro consigue cobre");
    }

    #[test]
    fn el_trato_a_cambio_pide_una_venta_y_una_compra_de_la_misma_plaza_y_distinto_recurso() {
        let r = reglas();
        let (venta, compra, c) = pareja(2_000_000, 5_000_000, false, true);
        let intento = |v: &mut OrdenMercado, p: &mut OrdenMercado| comerciar_a_cambio(&r, v, p, PLAZA, &mut almacen(0, 0), &carro(0, 40_000, 1_000_000), 10_000, &c);
        assert_eq!(intento(&mut compra.clone(), &mut venta.clone()), Err(ErrorMostrador::OrdenesNoCasan));
        let mut mismo = compra.clone();
        mismo.recurso = venta.recurso;
        assert_eq!(intento(&mut venta.clone(), &mut mismo), Err(ErrorMostrador::OrdenesNoCasan));
    }

    #[test]
    fn la_caravana_hace_el_mismo_trato_sin_heroe() {
        let r = reglas();
        let (venta, compra, _) = pareja(2_000_000, 5_000_000, false, true);
        let mut libro = vec![venta, compra];
        let mut plaza = almacen(0, 0);
        let mut bordo = a_bordo(&[(Recurso::Cobre, 40_000)]);
        let t = trocar(&r, &[dejar(Recurso::Cobre, None, Some(1_000_000))], &[recoger(MADERA, 500_000, Some(5_000_000))], &mut libro, &mut plaza, &mut bordo, &ctx_parada());
        assert_eq!((de(&bordo, MADERA), de(&bordo, Recurso::Cobre)), (92_000, 0));
        assert_eq!((de(&t.traido, MADERA), de(&t.dado, Recurso::Cobre), t.tratos.len()), (92_000, 40_000, 2));
    }

    fn oferta(id: OrdenId, tipo: TipoOrden, recurso: Recurso, cantidad: Mil, precio: i64, a_cambio: bool) -> OrdenMercado {
        OrdenMercado::colocar(&reglas().mercado, id, PLAZA, tipo, recurso, cantidad, Some(precio), 0, 0, true, true, Mil::MAX, Mil::MAX, a_cambio, None).unwrap()
    }

    fn parada_ajena(libro: &mut [OrdenMercado], bordo: &mut Carga, dejan: &[LineaDejar]) -> (Trueco, Mil) {
        let r = reglas();
        let mut plaza = Almacen::nuevo(10_000_000);
        let (mut bolsa, c) = (1_000_000, ctx_parada());
        let pide = 80_000;
        let t = trocar(&r, dejan, &[recoger(Recurso::Estano, pide, Some(10_000_000))], libro, &mut plaza, bordo, &c);
        vender(&r, dejan, libro, &mut plaza, bordo, &mut bolsa, &c);
        let resto = pide - de(&t.traido, Recurso::Estano);
        comprar(&r, &[recoger(Recurso::Estano, resto, Some(10_000_000))], libro, &mut plaza, bordo, &mut bolsa, &c);
        (t, 1_000_000 - bolsa)
    }

    #[test]
    fn la_carga_paga_primero_con_todo_lo_que_lleva_y_el_oro_solo_el_resto() {
        let mut libro = vec![
            oferta(1, TipoOrden::Venta, Recurso::Estano, 200_000, 6_200_000, false),
            oferta(2, TipoOrden::Compra, Recurso::Vino, 89_000, 3_800_000, false),
            oferta(3, TipoOrden::Compra, Recurso::Aceite, 100_000, 4_200_000, true),
        ];
        let mut bordo = a_bordo(&[(Recurso::Vino, 120_000), (Recurso::Aceite, 35_000)]);
        let (t, oro) = parada_ajena(&mut libro, &mut bordo, &[dejar(Recurso::Vino, None, Some(1_000_000)), dejar(Recurso::Aceite, None, Some(1_000_000))]);
        assert_eq!((de(&t.dado, Recurso::Vino), de(&t.dado, Recurso::Aceite)), (89_000, 34_000), "paga con las dos mercancías");
        assert_eq!((de(&bordo, Recurso::Estano), de(&bordo, Recurso::Vino), de(&bordo, Recurso::Aceite)), (80_000, 31_000, 1_000), "el aceite que sobra, 3,9 de valor, no llega para otra unidad de estaño");
        assert_eq!((de(&t.traido, Recurso::Estano), oro), (71_000, 61_000), "50 con vino y 21 con aceite; los 9 que faltan, 9 × 6,2 × 1,08 = 60,3 de oro");
    }

    #[test]
    fn con_una_sola_mercancia_que_no_llega_el_resto_sale_en_oro() {
        let mut libro = vec![oferta(1, TipoOrden::Venta, Recurso::Estano, 200_000, 6_200_000, false), oferta(2, TipoOrden::Compra, Recurso::Vino, 200_000, 3_800_000, false)];
        let mut bordo = a_bordo(&[(Recurso::Vino, 40_000)]);
        let (t, oro) = parada_ajena(&mut libro, &mut bordo, &[dejar(Recurso::Vino, None, Some(1_000_000))]);
        assert_eq!((de(&t.dado, Recurso::Vino), de(&t.traido, Recurso::Estano)), (40_000, 22_000));
        assert_eq!((de(&bordo, Recurso::Estano), de(&bordo, Recurso::Vino), oro), (80_000, 0, 389_000), "58 en oro a 6,2 × 1,08 = 388,4");
    }

    #[test]
    fn es_determinista() {
        let r = reglas();
        let hacer = || {
            let mut o = orden(TipoOrden::Compra, 100_000, 1_234_567);
            let mut plaza = almacen(0, 777_777);
            comerciar(&r, &mut o, PLAZA, &mut plaza, &carro(0, 55_555, 12_345), 99_999, &ctx()).unwrap()
        };
        assert_eq!(hacer(), hacer());
    }

    const MADERA: Recurso = Recurso::Madera;

    fn ctx_parada() -> ContextoParada {
        ContextoParada { plaza_id: PLAZA, ahora: 10, factor_comision_externa: UNO, capacidad: 1_000_000 }
    }

    fn en_libro(id: OrdenId, tipo: TipoOrden, cantidad: Mil, precio: i64) -> OrdenMercado {
        OrdenMercado { id, ..orden(tipo, cantidad, precio) }
    }

    fn a_bordo(cosas: &[(Recurso, Mil)]) -> Carga {
        cosas.iter().copied().collect()
    }

    fn dejar(recurso: Recurso, tope: Option<Mil>, precio_min: Option<i64>) -> LineaDejar {
        LineaDejar { recurso, tope, precio_min }
    }

    fn recoger(recurso: Recurso, cantidad: Mil, precio_max: Option<i64>) -> LineaRecoger {
        LineaRecoger { recurso, cantidad, precio_max }
    }

    fn cantidades(tratos: &[Trato]) -> Vec<(OrdenId, Mil)> {
        tratos.iter().map(|t| (t.orden, t.servido.cantidad)).collect()
    }

    #[test]
    fn vender_toma_primero_la_orden_que_mejor_paga_y_empata_por_id() {
        let r = reglas();
        let mut libro = vec![en_libro(2, TipoOrden::Compra, 10_000, 2_000_000), en_libro(1, TipoOrden::Compra, 10_000, 2_000_000), en_libro(3, TipoOrden::Compra, 10_000, 3_000_000)];
        let mut plaza = almacen(0, 1_000_000);
        let mut bordo = a_bordo(&[(MADERA, 25_000)]);
        let mut bolsa = 0;
        let tratos = vender(&r, &[dejar(MADERA, None, Some(1_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert_eq!(cantidades(&tratos), [(3, 10_000), (1, 10_000), (2, 5_000)], "sin tope vende todo lo que lleva");
        assert_eq!(de(&bordo, MADERA), 0);
        assert!(!bordo.contains_key(&MADERA), "la entrada a 0 se quita");
    }

    #[test]
    fn comprar_toma_primero_la_orden_mas_barata_y_empata_por_id() {
        let r = reglas();
        let mut libro = vec![en_libro(2, TipoOrden::Venta, 10_000, 2_000_000), en_libro(1, TipoOrden::Venta, 10_000, 2_000_000), en_libro(3, TipoOrden::Venta, 10_000, 1_000_000)];
        let mut plaza = almacen(100_000, 0);
        let mut bordo = a_bordo(&[]);
        let mut bolsa = 1_000_000;
        let tratos = comprar(&r, &[recoger(MADERA, 25_000, Some(5_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert_eq!(cantidades(&tratos), [(3, 10_000), (1, 10_000), (2, 5_000)]);
        assert_eq!(de(&bordo, MADERA), 25_000);
    }

    #[test]
    fn el_precio_minimo_al_vender_excluye_las_ordenes_que_pagan_menos() {
        let r = reglas();
        let mut libro = vec![en_libro(1, TipoOrden::Compra, 10_000, 1_000_000), en_libro(2, TipoOrden::Compra, 10_000, 2_000_000), en_libro(3, TipoOrden::Compra, 10_000, 3_000_000)];
        let mut plaza = almacen(0, 1_000_000);
        let mut bordo = a_bordo(&[(MADERA, 30_000)]);
        let mut bolsa = 0;
        let tratos = vender(&r, &[dejar(MADERA, None, Some(2_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert_eq!(cantidades(&tratos), [(3, 10_000), (2, 10_000)], "el precio mínimo es inclusivo");
        assert_eq!(de(&bordo, MADERA), 10_000);
        assert_eq!(libro[0].cantidad_cumplida, 0);
    }

    #[test]
    fn el_precio_maximo_al_comprar_excluye_las_ordenes_que_cuestan_mas() {
        let r = reglas();
        let mut libro = vec![en_libro(1, TipoOrden::Venta, 10_000, 1_000_000), en_libro(2, TipoOrden::Venta, 10_000, 2_000_000), en_libro(3, TipoOrden::Venta, 10_000, 3_000_000)];
        let mut plaza = almacen(100_000, 0);
        let mut bordo = a_bordo(&[]);
        let mut bolsa = 1_000_000;
        let tratos = comprar(&r, &[recoger(MADERA, 30_000, Some(2_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert_eq!(cantidades(&tratos), [(1, 10_000), (2, 10_000)], "el precio máximo es inclusivo");
        assert_eq!(libro[2].cantidad_cumplida, 0);
    }

    #[test]
    fn vender_respeta_el_tope_de_la_linea_y_lo_que_lleva() {
        let r = reglas();
        let mut libro = vec![en_libro(1, TipoOrden::Compra, 100_000, 2_000_000)];
        let mut plaza = almacen(0, 1_000_000);
        let mut bordo = a_bordo(&[(MADERA, 10_000)]);
        let mut bolsa = 0;
        let tratos = vender(&r, &[dejar(MADERA, Some(4_000), Some(1_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert_eq!(cantidades(&tratos), [(1, 4_000)]);
        assert_eq!(de(&bordo, MADERA), 6_000);
        let tratos = vender(&r, &[dejar(MADERA, Some(50_000), Some(1_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert_eq!(cantidades(&tratos), [(1, 6_000)]);
    }

    #[test]
    fn comprar_respeta_la_cantidad_de_la_linea() {
        let r = reglas();
        let mut libro = vec![en_libro(1, TipoOrden::Venta, 100_000, 1_000_000)];
        let mut plaza = almacen(100_000, 0);
        let mut bordo = a_bordo(&[]);
        let mut bolsa = 1_000_000;
        let tratos = comprar(&r, &[recoger(MADERA, 6_000, Some(2_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert_eq!(cantidades(&tratos), [(1, 6_000)]);
        assert_eq!(de(&bordo, MADERA), 6_000);
    }

    #[test]
    fn comprar_se_queda_en_lo_que_alcanza_la_bolsa() {
        let r = reglas();
        let mut libro = vec![en_libro(1, TipoOrden::Venta, 100_000, 1_000_000)];
        let mut plaza = almacen(100_000, 0);
        let mut bordo = a_bordo(&[]);
        let mut bolsa = 5_000;
        let tratos = comprar(&r, &[recoger(MADERA, 100_000, Some(2_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert_eq!(cantidades(&tratos), [(1, 4_000)]);
        assert_eq!((bolsa, de(&bordo, MADERA)), (0, 4_000));
        assert!(!bordo.contains_key(&Recurso::Oro));
    }

    #[test]
    fn comprar_no_usa_el_oro_que_lleva_la_caravana_como_mercancia() {
        let r = reglas();
        let mut libro = vec![en_libro(1, TipoOrden::Venta, 100_000, 1_000_000)];
        let mut plaza = almacen(100_000, 0);
        let mut bordo = a_bordo(&[(Recurso::Oro, 100_000)]);
        let mut bolsa = 0;
        let tratos = comprar(&r, &[recoger(MADERA, 10_000, Some(2_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert!(tratos.is_empty());
        assert_eq!((de(&bordo, Recurso::Oro), bolsa), (100_000, 0));
    }

    #[test]
    fn vender_mete_el_oro_en_la_bolsa_sin_tocar_el_carro() {
        let r = reglas();
        let mut libro = vec![en_libro(1, TipoOrden::Compra, 100_000, 3_000_000)];
        let mut plaza = almacen(0, 1_000_000);
        let mut bordo = a_bordo(&[(MADERA, 10_000)]);
        let mut bolsa = 0;
        let tratos = vender(&r, &[dejar(MADERA, None, Some(1_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ContextoParada { capacidad: 14_000, ..ctx_parada() });
        assert_eq!(cantidades(&tratos), [(1, 10_000)]);
        assert!(bordo.is_empty());
        assert!(bolsa > 0 && bolsa == tratos[0].servido.oro_movido);
        assert_eq!(libro[0].apartado + bolsa, 300_000, "el oro se conserva: el que paga la plaza sale de lo apartado");
    }

    #[test]
    fn comprar_se_queda_en_lo_que_cabe_en_la_caravana() {
        let r = reglas();
        let mut libro = vec![en_libro(1, TipoOrden::Venta, 100_000, 500_000)];
        let mut plaza = almacen(100_000, 0);
        let mut bordo = a_bordo(&[(MADERA, 10_000)]);
        let mut bolsa = 10_000;
        let tratos = comprar(&r, &[recoger(MADERA, 100_000, Some(1_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ContextoParada { capacidad: 12_000, ..ctx_parada() });
        assert_eq!(cantidades(&tratos), [(1, 2_000)]);
        assert_eq!(total(&bordo), 12_000);
        assert_eq!(bolsa, 10_000 - tratos[0].servido.oro_movido);
    }

    #[test]
    fn una_orden_se_cumple_a_medias_y_la_otra_entera() {
        let r = reglas();
        let mut libro = vec![en_libro(1, TipoOrden::Compra, 10_000, 3_000_000), en_libro(2, TipoOrden::Compra, 10_000, 2_000_000)];
        let mut plaza = almacen(0, 1_000_000);
        let mut bordo = a_bordo(&[(MADERA, 15_000)]);
        let mut bolsa = 0;
        let tratos = vender(&r, &[dejar(MADERA, None, Some(1_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert_eq!(cantidades(&tratos), [(1, 10_000), (2, 5_000)]);
        assert!(tratos[0].servido.cumplida && !tratos[1].servido.cumplida);
        assert_eq!((libro[0].estado, libro[0].cantidad_cumplida), (EstadoOrden::Cumplida, 10_000));
        assert_eq!((libro[1].estado, libro[1].cantidad_cumplida), (EstadoOrden::Activa, 5_000));
    }

    #[test]
    fn las_ordenes_de_otra_plaza_caducadas_o_no_activas_no_cuentan() {
        let r = reglas();
        let valida = en_libro(1, TipoOrden::Compra, 100_000, 2_000_000);
        let mut otra_plaza = en_libro(2, TipoOrden::Compra, 100_000, 9_000_000);
        otra_plaza.asentamiento = PLAZA + 1;
        let mut caducada = en_libro(3, TipoOrden::Compra, 100_000, 9_000_000);
        caducada.expira_en = 10;
        let mut cumplida = en_libro(4, TipoOrden::Compra, 100_000, 9_000_000);
        cumplida.estado = EstadoOrden::Cumplida;
        let mut libro = vec![otra_plaza, caducada, cumplida, valida];
        let mut plaza = almacen(0, 1_000_000);
        let mut bordo = a_bordo(&[(MADERA, 10_000)]);
        let mut bolsa = 0;
        let tratos = vender(&r, &[dejar(MADERA, None, Some(1_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert_eq!(cantidades(&tratos), [(1, 10_000)]);
        assert!(libro[..3].iter().all(|o| o.cantidad_cumplida == 0));
    }

    #[test]
    fn una_linea_sin_precio_o_de_oro_no_comercia() {
        let r = reglas();
        let mut libro = vec![en_libro(1, TipoOrden::Compra, 100_000, 2_000_000), en_libro(2, TipoOrden::Venta, 100_000, 2_000_000)];
        let mut plaza = almacen(100_000, 1_000_000);
        let mut bordo = a_bordo(&[(MADERA, 10_000), (Recurso::Oro, 100_000)]);
        let mut bolsa = 100_000;
        let antes = (bordo.clone(), plaza.clone(), bolsa);
        let vendido = vender(&r, &[dejar(MADERA, None, None), dejar(Recurso::Oro, None, Some(1))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        let comprado = comprar(&r, &[recoger(MADERA, 10_000, None), recoger(Recurso::Oro, 10_000, Some(5_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert!(vendido.is_empty() && comprado.is_empty());
        assert_eq!((bordo, plaza, bolsa), antes);
        assert!(libro.iter().all(|o| o.cantidad_cumplida == 0));
    }

    #[test]
    fn vender_y_comprar_conservan_el_oro_total() {
        let r = reglas();
        let mut libro = vec![en_libro(1, TipoOrden::Compra, 100_000, 1_700_000), en_libro(2, TipoOrden::Venta, 100_000, 1_300_000)];
        let mut plaza = almacen(50_000, 300_000);
        let mut bordo = a_bordo(&[(MADERA, 33_333)]);
        let mut bolsa = 77_777;
        let oro_total = |plaza: &Almacen, bolsa: Mil, libro: &[OrdenMercado]| plaza.cantidad(Recurso::Oro) + bolsa + libro[0].apartado;
        let total_antes = oro_total(&plaza, bolsa, &libro);
        let vendido = vender(&r, &[dejar(MADERA, Some(20_000), Some(1_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert!(!vendido.is_empty());
        assert_eq!(oro_total(&plaza, bolsa, &libro), total_antes, "tras vender");
        let comprado = comprar(&r, &[recoger(MADERA, 30_000, Some(2_000_000))], &mut libro, &mut plaza, &mut bordo, &mut bolsa, &ctx_parada());
        assert!(!comprado.is_empty());
        assert_eq!(oro_total(&plaza, bolsa, &libro), total_antes, "tras comprar");
    }
}
