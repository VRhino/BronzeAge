use crate::datos::ReglasMercado;
use crate::tipos::{AsentamientoId, OrdenId};
use crate::mostrador::por_arriba;
use asentamiento::Recurso;
use base::{entero_arriba, Instante, Mil};

pub const TOPE_CANTIDAD: Mil = 50_000 * base::UNIDAD;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoOrden {
    Compra,
    Venta,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoOrden {
    Activa,
    Cumplida,
    Expirada,
    Cancelada,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorOrden {
    NoAutorizado,
    SinMercado,
    CantidadNoPositiva,
    CantidadExcesiva,
    SinStock,
    SinOro,
    RecursoOro,
    PrecioNoPositivo,
    SinEspacio,
    Repetida,
    DuracionInvalida,
    ACambioSoloCompra,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrdenMercado {
    pub id: OrdenId,
    pub asentamiento: AsentamientoId,
    pub tipo: TipoOrden,
    pub recurso: Recurso,
    pub cantidad: Mil,
    pub cantidad_cumplida: Mil,
    pub precio_unitario: i64,
    pub apartado: Mil,
    pub comision_propia: Mil,
    pub comision_ajena: Mil,
    pub creado_en: Instante,
    pub expira_en: Instante,
    pub estado: EstadoOrden,
    pub a_cambio: bool,
}

impl OrdenMercado {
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
        a_cambio: bool,
        duracion: Option<Instante>,
    ) -> Result<Self, ErrorOrden> {
        if !puede_ordenar {
            return Err(ErrorOrden::NoAutorizado);
        }
        if !tiene_mercado {
            return Err(ErrorOrden::SinMercado);
        }
        let cantidad = base::entero(cantidad);
        if cantidad <= 0 {
            return Err(ErrorOrden::CantidadNoPositiva);
        }
        if cantidad > TOPE_CANTIDAD {
            return Err(ErrorOrden::CantidadExcesiva);
        }
        if recurso == Recurso::Oro {
            return Err(ErrorOrden::RecursoOro);
        }
        let precio_unitario = precio.unwrap_or(precio_referencia);
        if precio_unitario <= 0 {
            return Err(ErrorOrden::PrecioNoPositivo);
        }
        if a_cambio && tipo == TipoOrden::Venta {
            return Err(ErrorOrden::ACambioSoloCompra);
        }
        let duracion = duracion.unwrap_or(r.plazo_orden);
        if duracion <= 0 || duracion > r.plazo_orden_maximo {
            return Err(ErrorOrden::DuracionInvalida);
        }
        let apartado = match tipo {
            _ if a_cambio => 0,
            TipoOrden::Venta => cantidad,
            TipoOrden::Compra => entero_arriba(por_arriba(cantidad, precio_unitario)),
        };
        if disponible < apartado {
            return Err(if tipo == TipoOrden::Venta { ErrorOrden::SinStock } else { ErrorOrden::SinOro });
        }
        if apartado > 0 && espacio_libre < apartado {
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
            comision_propia: 0,
            comision_ajena: 0,
            creado_en: ahora,
            expira_en: ahora + duracion,
            estado: EstadoOrden::Activa,
            a_cambio,
        })
    }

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

    pub fn vigente(&self, ahora: Instante) -> bool {
        self.estado == EstadoOrden::Activa && ahora < self.expira_en
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibroOrdenes {
    pub ordenes: Vec<OrdenMercado>,
    pub historial: Vec<OrdenMercado>,
}

impl LibroOrdenes {
    pub fn colocar(&mut self, o: OrdenMercado) -> Result<(), ErrorOrden> {
        if self.ordenes.iter().any(|x| x.estado == EstadoOrden::Activa && x.asentamiento == o.asentamiento && x.tipo == o.tipo && x.recurso == o.recurso) {
            return Err(ErrorOrden::Repetida);
        }
        self.ordenes.push(o);
        Ok(())
    }

    pub fn apartado_de(&self, plaza: AsentamientoId, tipo: TipoOrden) -> Mil {
        self.ordenes.iter().filter(|o| o.asentamiento == plaza && o.tipo == tipo && o.estado == EstadoOrden::Activa).map(|o| o.apartado).sum()
    }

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

    pub fn proxima_caducidad(&self) -> Option<Instante> {
        self.ordenes.iter().filter(|o| o.estado == EstadoOrden::Activa).map(|o| o.expira_en).min()
    }

    pub fn caducar(&mut self, r: &ReglasMercado, ahora: Instante) -> Vec<OrdenId> {
        let mut expiradas = Vec::new();
        for o in self.ordenes.iter_mut().filter(|o| o.estado == EstadoOrden::Activa && ahora >= o.expira_en) {
            o.estado = EstadoOrden::Expirada;
            expiradas.push(o.id);
        }
        self.archivar_cerradas(r);
        expiradas
    }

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

    pub fn buscar(&self, id: OrdenId) -> Option<&OrdenMercado> {
        self.orden(id).or_else(|| self.historial.iter().find(|o| o.id == id))
    }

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
        OrdenMercado::colocar(&r(), id, plaza, TipoOrden::Compra, Recurso::Madera, 10_000, Some(1_000_000), 0, t, true, true, 10_000, 10_000, false, None).unwrap()
    }

    #[test]
    fn colocar_valida_actor_mercado_cantidad_y_lo_que_aparta() {
        let r = r();
        let c = |tipo, cant, disponible, aut, mer| OrdenMercado::colocar(&r, 1, 5, tipo, Recurso::Madera, cant, None, 1_000_000, 0, aut, mer, disponible, 100_000, false, None);
        assert_eq!(c(TipoOrden::Compra, 10_000, 10_000, false, true).unwrap_err(), ErrorOrden::NoAutorizado);
        assert_eq!(c(TipoOrden::Compra, 10_000, 10_000, true, false).unwrap_err(), ErrorOrden::SinMercado);
        assert_eq!(c(TipoOrden::Compra, 0, 0, true, true).unwrap_err(), ErrorOrden::CantidadNoPositiva);
        assert_eq!(c(TipoOrden::Compra, 999, 0, true, true).unwrap_err(), ErrorOrden::CantidadNoPositiva, "menos de una unidad entera es nada (C3b)");
        assert_eq!(c(TipoOrden::Compra, TOPE_CANTIDAD + 1_000, 0, true, true).unwrap_err(), ErrorOrden::CantidadExcesiva);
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
        let o = OrdenMercado::colocar(&r, 1, 5, TipoOrden::Compra, Recurso::Madera, 3_000, Some(1_500_000), 0, 0, true, true, 5_000, 5_000, false, None).unwrap();
        assert_eq!(o.apartado, 5_000);
        let sin_oro = OrdenMercado::colocar(&r, 1, 5, TipoOrden::Compra, Recurso::Madera, 3_000, Some(1_500_000), 0, 0, true, true, 4_000, 5_000, false, None);
        assert_eq!(sin_oro.unwrap_err(), ErrorOrden::SinOro);
        let enorme = OrdenMercado::colocar(&r, 1, 5, TipoOrden::Compra, Recurso::Madera, 50_000_000, Some(i64::MAX), 0, 0, true, true, 1_000_000_000, i64::MAX, false, None);
        assert_eq!(enorme.unwrap_err(), ErrorOrden::SinOro);
    }

    #[test]
    fn lo_apartado_ha_de_caber_en_el_espacio_de_comercio() {
        let r = r();
        let c = |espacio| OrdenMercado::colocar(&r, 1, 5, TipoOrden::Venta, Recurso::Madera, 10_000, None, 1_000_000, 0, true, true, 10_000, espacio, false, None);
        assert_eq!(c(9_000).unwrap_err(), ErrorOrden::SinEspacio);
        assert!(c(10_000).is_ok(), "justo cabe");
    }

    #[test]
    fn el_oro_y_el_precio_no_positivo_se_rechazan_aunque_no_se_de_precio() {
        let r = r();
        let c = |recurso, precio, referencia| OrdenMercado::colocar(&r, 1, 5, TipoOrden::Compra, recurso, 10_000, precio, referencia, 0, true, true, 1_000_000, 1_000_000, false, None);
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
    fn la_duracion_es_un_dato_de_la_orden_tres_dias_sin_pedir_y_siete_como_maximo() {
        let r = r();
        let c = |d| OrdenMercado::colocar(&r, 1, 5, TipoOrden::Venta, Recurso::Madera, 10_000, Some(1_000_000), 0, 1_000, true, true, 10_000, 10_000, false, d);
        let dia = 24 * 60 * 60_000;
        assert_eq!(c(None).unwrap().expira_en, 1_000 + 3 * dia);
        assert_eq!(c(Some(dia)).unwrap().expira_en, 1_000 + dia);
        assert_eq!(c(Some(7 * dia)).unwrap().expira_en, 1_000 + 7 * dia);
        assert_eq!(c(Some(7 * dia + 1)).unwrap_err(), ErrorOrden::DuracionInvalida);
        assert_eq!(c(Some(0)).unwrap_err(), ErrorOrden::DuracionInvalida);
    }

    #[test]
    fn la_orden_a_cambio_es_de_compra_y_no_aparta_ni_ocupa() {
        let r = r();
        let c = |tipo| OrdenMercado::colocar(&r, 1, 5, tipo, Recurso::Cobre, 10_000, Some(5_000_000), 0, 0, true, true, 0, -1, true, None);
        assert_eq!(c(TipoOrden::Compra).unwrap().apartado, 0, "sin oro y sin espacio libre");
        assert_eq!(c(TipoOrden::Venta).unwrap_err(), ErrorOrden::ACambioSoloCompra);
    }

    #[test]
    fn caduca_a_los_tres_dias_exactos() {
        let r = r();
        let mut l = LibroOrdenes::default();
        l.colocar(orden(1, 5, 1_000)).unwrap();
        let vence = 1_000 + 3 * 24 * 60 * 60_000;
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
        assert!(l.escaparate(5, 3 * 24 * 60 * 60_000).is_empty());
        let _ = r;
    }
}
