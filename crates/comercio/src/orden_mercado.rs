//! Órdenes del mercado de una plaza (Comercio_Caravanas §8.1-§8.2): ofertas en pie en **una** plaza, sin emparejamiento automático, que
//! caducan a su instante (evento) y dejan un historial de las últimas `MERCADO.historialPorPlaza` de cada plaza.
//!
//! Las órdenes **apartan** lo que prometen: la mercancía de una venta y el oro de una compra salen del almacén al colocarlas, ocupan el espacio de
//! comercio del Mercado y solo sirven a su orden; al cerrarse, lo que quede vuelve al almacén. Como mucho hay una activa por plaza, recurso y sentido.

use crate::datos::ReglasMercado;
use crate::tipos::{AsentamientoId, OrdenId};
use crate::mostrador::por_arriba;
use asentamiento::Recurso;
use base::{entero_arriba, Instante, Mil};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoOrden {
    /// La plaza quiere comprar.
    Compra,
    /// La plaza vende.
    Venta,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoOrden {
    Activa,
    Cumplida,
    Expirada,
    /// Retirada por su plaza antes de plazo (o cerrada con la plaza que cambia de dueño).
    Cancelada,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorOrden {
    /// El actor no es Tesorero ni Gobernador de la plaza (residente y dentro).
    NoAutorizado,
    /// La plaza no tiene Mercado activo.
    SinMercado,
    CantidadNoPositiva,
    /// Más de [`crate::trueque::TOPE_CANTIDAD`].
    CantidadExcesiva,
    /// Una venta exige tener hoy `≥ cantidad` de ese recurso en el almacén, que es lo que aparta.
    SinStock,
    /// Una compra exige tener hoy en el almacén el oro que aparta (`cantidad × precio`).
    SinOro,
    /// Una orden sobre el oro nunca se puede servir (el oro es a la vez lo que se paga y lo que se compra).
    RecursoOro,
    /// Una orden sin precio positivo (dado o de referencia) nunca se puede servir.
    PrecioNoPositivo,
    /// Lo que aparta no cabe en lo que le queda a la plaza del espacio de comercio de su sentido (mercancía u oro).
    SinEspacio,
    /// Ya hay una orden activa de la plaza de ese recurso y sentido.
    Repetida,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrdenMercado {
    pub id: OrdenId,
    pub asentamiento: AsentamientoId,
    pub tipo: TipoOrden,
    pub recurso: Recurso,
    pub cantidad: Mil,
    pub cantidad_cumplida: Mil,
    /// ppm de oro por unidad, siempre > 0.
    pub precio_unitario: i64,
    /// Lo que la orden tiene apartado del almacén de la plaza: mercancía en una venta, oro en una compra. Baja al servirla; lo que quede al cerrarse vuelve al almacén.
    pub apartado: Mil,
    pub creado_en: Instante,
    pub expira_en: Instante,
    pub estado: EstadoOrden,
}

impl OrdenMercado {
    /// `colocarOrdenMercado` (§8.1). `precio` es el que fija el jugador; si no, el de referencia. `disponible` es lo que hay hoy en el almacén de lo que la orden
    /// aparta (el recurso en una venta, el oro en una compra) y `espacio_libre` lo que le queda a la plaza del espacio de comercio de ese sentido (mercancía o oro). La orden no se anota en el
    /// libro ni se saca nada del almacén aquí: lo hace quien llama con [`OrdenMercado::apartado`].
    #[allow(clippy::too_many_arguments)]
    pub fn colocar(
        r: &ReglasMercado,
        id: OrdenId,
        asentamiento: AsentamientoId,
        tipo: TipoOrden,
        recurso: Recurso,
        cantidad: Mil,
        precio: Option<i64>,
        precio_referencia: i64,
        ahora: Instante,
        puede_ordenar: bool,
        tiene_mercado: bool,
        disponible: Mil,
        espacio_libre: Mil,
    ) -> Result<Self, ErrorOrden> {
        if !puede_ordenar {
            return Err(ErrorOrden::NoAutorizado);
        }
        if !tiene_mercado {
            return Err(ErrorOrden::SinMercado);
        }
        let cantidad = base::entero(cantidad); // solo unidades enteras (C3b)
        if cantidad <= 0 {
            return Err(ErrorOrden::CantidadNoPositiva);
        }
        if cantidad > crate::trueque::TOPE_CANTIDAD {
            return Err(ErrorOrden::CantidadExcesiva);
        }
        if recurso == Recurso::Oro {
            return Err(ErrorOrden::RecursoOro);
        }
        let precio_unitario = precio.unwrap_or(precio_referencia);
        if precio_unitario <= 0 {
            return Err(ErrorOrden::PrecioNoPositivo);
        }
        let apartado = if tipo == TipoOrden::Venta { cantidad } else { entero_arriba(por_arriba(cantidad, precio_unitario)) };
        if disponible < apartado {
            return Err(if tipo == TipoOrden::Venta { ErrorOrden::SinStock } else { ErrorOrden::SinOro });
        }
        if espacio_libre < apartado {
            return Err(ErrorOrden::SinEspacio);
        }
        Ok(Self {
            id,
            asentamiento,
            tipo,
            recurso,
            cantidad,
            cantidad_cumplida: 0,
            precio_unitario,
            apartado,
            creado_en: ahora,
            expira_en: ahora + r.plazo_orden,
            estado: EstadoOrden::Activa,
        })
    }

    /// Lo que aparta del almacén: el recurso en una venta, el oro en una compra.
    pub fn recurso_apartado(&self) -> Recurso {
        if self.tipo == TipoOrden::Venta {
            self.recurso
        } else {
            Recurso::Oro
        }
    }

    pub fn pendiente(&self) -> Mil {
        (self.cantidad - self.cantidad_cumplida).max(0)
    }

    /// ¿Se puede tomar en `ahora`? (`activa` y sin caducar).
    pub fn vigente(&self, ahora: Instante) -> bool {
        self.estado == EstadoOrden::Activa && ahora < self.expira_en
    }
}

/// Las órdenes en pie y el historial de las cerradas.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibroOrdenes {
    pub ordenes: Vec<OrdenMercado>,
    /// Del más viejo al más nuevo; solo las últimas `historialPorPlaza` de cada plaza.
    pub historial: Vec<OrdenMercado>,
}

impl LibroOrdenes {
    /// Anota la orden; una segunda activa de la misma plaza, recurso y sentido se rechaza (no sustituye a la primera).
    pub fn colocar(&mut self, o: OrdenMercado) -> Result<(), ErrorOrden> {
        if self.ordenes.iter().any(|x| x.estado == EstadoOrden::Activa && x.asentamiento == o.asentamiento && x.tipo == o.tipo && x.recurso == o.recurso) {
            return Err(ErrorOrden::Repetida);
        }
        self.ordenes.push(o);
        Ok(())
    }

    /// Lo que tienen apartado las órdenes activas de la plaza de ese sentido: el espacio de comercio que ocupan (las ventas, el de mercancía; las compras, el de oro).
    pub fn apartado_de(&self, plaza: AsentamientoId, tipo: TipoOrden) -> Mil {
        self.ordenes.iter().filter(|o| o.asentamiento == plaza && o.tipo == tipo && o.estado == EstadoOrden::Activa).map(|o| o.apartado).sum()
    }

    /// Suelta lo que le quede apartado a una orden, en pie o del historial: devuelve su plaza, el recurso y la cantidad que vuelven al almacén.
    pub fn soltar_apartado(&mut self, id: OrdenId) -> Option<(AsentamientoId, Recurso, Mil)> {
        let o = self.ordenes.iter_mut().chain(&mut self.historial).find(|o| o.id == id)?;
        Some((o.asentamiento, o.recurso_apartado(), std::mem::take(&mut o.apartado)))
    }

    pub fn orden(&self, id: OrdenId) -> Option<&OrdenMercado> {
        self.ordenes.iter().find(|o| o.id == id)
    }

    pub fn orden_mut(&mut self, id: OrdenId) -> Option<&mut OrdenMercado> {
        self.ordenes.iter_mut().find(|o| o.id == id)
    }

    /// El primer instante en que hay que mirar el libro (la caducidad de la orden activa más próxima).
    pub fn proxima_caducidad(&self) -> Option<Instante> {
        self.ordenes.iter().filter(|o| o.estado == EstadoOrden::Activa).map(|o| o.expira_en).min()
    }

    /// El evento de caducidad (§8.2): las `activa` con `ahora >= expira_en` pasan a `expirada` (devuelve sus ids, para
    /// `mercado.orden_expirada`) y, además, todas las que ya no están `activa` salen de las órdenes hacia el historial. Las cumplidas
    /// salen sin evento.
    pub fn caducar(&mut self, r: &ReglasMercado, ahora: Instante) -> Vec<OrdenId> {
        let mut expiradas = Vec::new();
        for o in self.ordenes.iter_mut().filter(|o| o.estado == EstadoOrden::Activa && ahora >= o.expira_en) {
            o.estado = EstadoOrden::Expirada;
            expiradas.push(o.id);
        }
        self.archivar_cerradas(r);
        expiradas
    }

    /// Mueve las cerradas (`cumplida`, `expirada` o `cancelada`) al historial (`anexarAlHistorialDeOrdenes`): de cada plaza se recuerdan solo las
    /// últimas `historialPorPlaza`.
    pub fn archivar_cerradas(&mut self, r: &ReglasMercado) {
        let (cerradas, vivas): (Vec<_>, Vec<_>) = std::mem::take(&mut self.ordenes).into_iter().partition(|o| o.estado != EstadoOrden::Activa);
        self.ordenes = vivas;
        self.historial.extend(cerradas);
        let mut plazas: Vec<AsentamientoId> = Vec::new();
        for o in &self.historial {
            if !plazas.contains(&o.asentamiento) {
                plazas.push(o.asentamiento);
            }
        }
        for p in plazas {
            let n = self.historial.iter().filter(|o| o.asentamiento == p).count();
            if n > r.historial_por_plaza {
                let mut sobran = n - r.historial_por_plaza;
                self.historial.retain(|o| {
                    if o.asentamiento == p && sobran > 0 {
                        sobran -= 1;
                        false
                    } else {
                        true
                    }
                });
            }
        }
    }

    /// Busca una orden en pie o, si no, en el historial (para dar el error correcto en el mostrador).
    pub fn buscar(&self, id: OrdenId) -> Option<&OrdenMercado> {
        self.orden(id).or_else(|| self.historial.iter().find(|o| o.id == id))
    }

    /// Las órdenes en pie de una plaza que se pueden tomar en `ahora` (el escaparate que ve quien está en su puerta).
    pub fn escaparate(&self, plaza: AsentamientoId, ahora: Instante) -> Vec<&OrdenMercado> {
        self.ordenes.iter().filter(|o| o.asentamiento == plaza && o.vigente(ahora)).collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::Reglas;

    fn r() -> ReglasMercado {
        Reglas::cargar().mercado
    }

    fn orden(id: OrdenId, plaza: u32, t: Instante) -> OrdenMercado {
        OrdenMercado::colocar(&r(), id, plaza, TipoOrden::Compra, Recurso::Madera, 10_000, Some(1_000_000), 0, t, true, true, 10_000, 10_000).unwrap()
    }

    #[test]
    fn colocar_valida_actor_mercado_cantidad_y_lo_que_aparta() {
        let r = r();
        let c = |tipo, cant, disponible, aut, mer| OrdenMercado::colocar(&r, 1, 5, tipo, Recurso::Madera, cant, None, 1_000_000, 0, aut, mer, disponible, 100_000);
        assert_eq!(c(TipoOrden::Compra, 10_000, 10_000, false, true).unwrap_err(), ErrorOrden::NoAutorizado);
        assert_eq!(c(TipoOrden::Compra, 10_000, 10_000, true, false).unwrap_err(), ErrorOrden::SinMercado);
        assert_eq!(c(TipoOrden::Compra, 0, 0, true, true).unwrap_err(), ErrorOrden::CantidadNoPositiva);
        assert_eq!(c(TipoOrden::Compra, 999, 0, true, true).unwrap_err(), ErrorOrden::CantidadNoPositiva, "menos de una unidad entera es nada (C3b)");
        assert_eq!(c(TipoOrden::Compra, crate::trueque::TOPE_CANTIDAD + 1_000, 0, true, true).unwrap_err(), ErrorOrden::CantidadExcesiva);
        assert_eq!(c(TipoOrden::Venta, 10_000, 9_000, true, true).unwrap_err(), ErrorOrden::SinStock);
        assert_eq!(c(TipoOrden::Compra, 10_000, 9_000, true, true).unwrap_err(), ErrorOrden::SinOro, "10 unidades a 1 de oro cuestan 10 de oro");
        let venta = c(TipoOrden::Venta, 10_000, 10_000, true, true).unwrap();
        assert_eq!(venta.apartado, 10_000, "la venta aparta la mercancía");
        let compra = c(TipoOrden::Compra, 10_500, 10_000, true, true).unwrap();
        assert_eq!((compra.cantidad, compra.apartado), (10_000, 10_000), "la fracción se redondea hacia abajo y la compra aparta su oro");
    }

    #[test]
    fn la_compra_aparta_el_oro_redondeado_hacia_arriba() {
        let r = r();
        // 3 unidades a 1,5 de oro: 4,5, que se apartan como 5.
        let o = OrdenMercado::colocar(&r, 1, 5, TipoOrden::Compra, Recurso::Madera, 3_000, Some(1_500_000), 0, 0, true, true, 5_000, 5_000).unwrap();
        assert_eq!(o.apartado, 5_000);
        let sin_oro = OrdenMercado::colocar(&r, 1, 5, TipoOrden::Compra, Recurso::Madera, 3_000, Some(1_500_000), 0, 0, true, true, 4_000, 5_000);
        assert_eq!(sin_oro.unwrap_err(), ErrorOrden::SinOro);
        // Un precio desorbitado no desborda: simplemente no hay oro.
        let enorme = OrdenMercado::colocar(&r, 1, 5, TipoOrden::Compra, Recurso::Madera, 50_000_000, Some(i64::MAX), 0, 0, true, true, 1_000_000_000, i64::MAX);
        assert_eq!(enorme.unwrap_err(), ErrorOrden::SinOro);
    }

    #[test]
    fn lo_apartado_ha_de_caber_en_el_espacio_de_comercio() {
        let r = r();
        let c = |espacio| OrdenMercado::colocar(&r, 1, 5, TipoOrden::Venta, Recurso::Madera, 10_000, None, 1_000_000, 0, true, true, 10_000, espacio);
        assert_eq!(c(9_000).unwrap_err(), ErrorOrden::SinEspacio);
        assert!(c(10_000).is_ok(), "justo cabe");
    }

    #[test]
    fn el_oro_y_el_precio_no_positivo_se_rechazan_aunque_no_se_de_precio() {
        let r = r();
        let c = |recurso, precio, referencia| OrdenMercado::colocar(&r, 1, 5, TipoOrden::Compra, recurso, 10_000, precio, referencia, 0, true, true, 1_000_000, 1_000_000);
        assert_eq!(c(Recurso::Oro, Some(1_000_000), 0).unwrap_err(), ErrorOrden::RecursoOro, "el oro no se comercia aunque lleve precio");
        assert_eq!(c(Recurso::Oro, None, 0).unwrap_err(), ErrorOrden::RecursoOro);
        assert_eq!(c(Recurso::Madera, Some(0), 1_000_000).unwrap_err(), ErrorOrden::PrecioNoPositivo);
        assert_eq!(c(Recurso::Madera, Some(-3), 1_000_000).unwrap_err(), ErrorOrden::PrecioNoPositivo);
        assert_eq!(c(Recurso::Madera, None, 0).unwrap_err(), ErrorOrden::PrecioNoPositivo, "también el de referencia");
        assert_eq!(c(Recurso::Piedra, None, 1_200_000).unwrap().precio_unitario, 1_200_000, "sin precio, el de referencia");
    }

    #[test]
    fn solo_una_activa_por_plaza_recurso_y_sentido() {
        let mut l = LibroOrdenes::default();
        l.colocar(orden(1, 5, 0)).unwrap();
        assert_eq!(l.colocar(orden(2, 5, 0)), Err(ErrorOrden::Repetida), "no sustituye a la primera");
        assert_eq!(l.ordenes.len(), 1);
        let venta = OrdenMercado { tipo: TipoOrden::Venta, ..orden(3, 5, 0) };
        let otro_recurso = OrdenMercado { recurso: Recurso::Piedra, ..orden(4, 5, 0) };
        assert!(l.colocar(venta).is_ok() && l.colocar(otro_recurso).is_ok() && l.colocar(orden(5, 6, 0)).is_ok(), "otro sentido, otro recurso u otra plaza sí");
        l.orden_mut(1).unwrap().estado = EstadoOrden::Cancelada;
        assert!(l.colocar(orden(6, 5, 0)).is_ok(), "una cerrada no cuenta");
    }

    #[test]
    fn el_libro_suma_lo_apartado_de_las_activas_y_lo_suelta_una_vez() {
        let mut l = LibroOrdenes::default();
        l.colocar(orden(1, 5, 0)).unwrap();
        l.colocar(OrdenMercado { recurso: Recurso::Piedra, ..orden(2, 5, 0) }).unwrap();
        l.colocar(orden(3, 6, 0)).unwrap();
        l.orden_mut(2).unwrap().estado = EstadoOrden::Cancelada;
        assert_eq!(l.apartado_de(5, TipoOrden::Compra), 10_000, "la cancelada ya no ocupa");
        assert_eq!(l.apartado_de(5, TipoOrden::Venta), 0, "las compras no ocupan el espacio de las ventas");
        assert_eq!(l.soltar_apartado(1), Some((5, Recurso::Oro, 10_000)), "una compra aparta oro");
        assert_eq!(l.soltar_apartado(1), Some((5, Recurso::Oro, 0)), "ya no queda nada");
        assert_eq!(l.soltar_apartado(9), None);
    }

    #[test]
    fn caduca_a_los_200_minutos_exactos() {
        let r = r();
        let mut l = LibroOrdenes::default();
        l.colocar(orden(1, 5, 1_000)).unwrap();
        let vence = 1_000 + 200 * 60_000;
        assert_eq!(l.orden(1).unwrap().expira_en, vence);
        assert_eq!(l.proxima_caducidad(), Some(vence));
        assert!(l.caducar(&r, vence - 1).is_empty());
        assert!(l.orden(1).unwrap().vigente(vence - 1) && !l.orden(1).unwrap().vigente(vence));
        assert_eq!(l.caducar(&r, vence), vec![1]);
        assert!(l.ordenes.is_empty());
        assert_eq!(l.historial.len(), 1);
        assert_eq!(l.historial[0].estado, EstadoOrden::Expirada);
        assert_eq!(l.proxima_caducidad(), None);
        assert_eq!(l.buscar(1).unwrap().estado, EstadoOrden::Expirada, "se encuentra también en el historial");
    }

    #[test]
    fn las_cumplidas_salen_hacia_el_historial_sin_evento() {
        let r = r();
        let mut l = LibroOrdenes::default();
        l.colocar(orden(1, 5, 0)).unwrap();
        l.colocar(OrdenMercado { recurso: Recurso::Piedra, ..orden(2, 5, 0) }).unwrap();
        l.orden_mut(1).unwrap().estado = EstadoOrden::Cumplida;
        assert!(l.caducar(&r, 10).is_empty(), "ninguna expira, y la cumplida no emite evento");
        assert_eq!(l.ordenes.iter().map(|o| o.id).collect::<Vec<_>>(), vec![2]);
        assert_eq!(l.historial.iter().map(|o| o.id).collect::<Vec<_>>(), vec![1]);
    }

    #[test]
    fn el_historial_recuerda_solo_las_ultimas_200_de_cada_plaza() {
        let r = r();
        let mut l = LibroOrdenes::default();
        for i in 0..250 {
            let mut o = orden(i, 1, 0);
            o.estado = EstadoOrden::Cumplida;
            l.colocar(o).unwrap();
        }
        for i in 1000..1010 {
            let mut o = orden(i, 2, 0);
            o.estado = EstadoOrden::Cumplida;
            l.colocar(o).unwrap();
        }
        l.archivar_cerradas(&r);
        let de = |p| l.historial.iter().filter(|o| o.asentamiento == p).map(|o| o.id).collect::<Vec<_>>();
        assert_eq!(de(1).len(), 200);
        assert_eq!((de(1)[0], de(1)[199]), (50, 249), "del más viejo al más nuevo; se pierden las 50 primeras");
        assert_eq!(de(2).len(), 10, "la otra plaza no se toca");
    }

    #[test]
    fn el_escaparate_solo_ensena_lo_vigente_de_esa_plaza() {
        let r = r();
        let mut l = LibroOrdenes::default();
        l.colocar(orden(1, 5, 0)).unwrap();
        l.colocar(orden(2, 6, 0)).unwrap();
        l.colocar(OrdenMercado { recurso: Recurso::Piedra, ..orden(3, 5, 0) }).unwrap();
        l.orden_mut(3).unwrap().estado = EstadoOrden::Cumplida;
        assert_eq!(l.escaparate(5, 10).iter().map(|o| o.id).collect::<Vec<_>>(), vec![1]);
        assert!(l.escaparate(5, 200 * 60_000).is_empty());
        let _ = r;
    }
}
