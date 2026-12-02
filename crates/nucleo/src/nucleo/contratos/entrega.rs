//! La entrega de recursos del comandante a su Séquito (Mercenarios_Por_Contrato §3.6): del carro del comandante al almacén personal del mercenario, estando juntos.

use super::firma::Bolsa;
use super::*;
use crate::codec_economia::recurso_a_u8;
use crate::nucleo::a_mano::quitar;
use asentamiento::Recurso;
use base::{entero, UNIDAD};
use comercio::{de, sumar, total};
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;

impl Nucleo {
    /// `entregar_al_mercenario` (§3.6): `heroe`, comandante de `mercenario` (el que lo paga o aquel a quien la Facción lo cedió), le pasa `cantidad` de `recurso` de su carro al almacén
    /// personal, estando juntos: en la misma columna, con las columnas a la puerta una de otra o dentro del mismo lugar. Se entrega entero o no se entrega nada: si no cabe en el almacén
    /// personal (`almacen_personal.lleno`) o el carro no lleva tanto (`carro.no_lleva`) se rechaza. Con el carro de una columna entrega su Líder. Cuenta el hecho
    /// `mercenarios.recursos_entregados` a los dos.
    pub(super) fn entregar_al_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, recurso: Recurso, cantidad: Mil) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        if self.estado.contratos.contratos.get(&mercenario).and_then(|c| c.comandante()) != Some(heroe) {
            return Err(rechazo(MERCENARIO_SIN_CONTRATO, "ese mercenario no está en tu Séquito"));
        }
        let pedido = entero(cantidad);
        if pedido <= 0 {
            return Err(rechazo(CANTIDAD_NO_POSITIVA, "hay que entregar al menos una unidad"));
        }
        if !self.estan_juntos(heroe, mercenario, t) {
            return Err(rechazo(CAMPAMENTO_FUERA_DE_LA_PUERTA, "entregar es en persona: en la misma columna, con las columnas a la puerta una de otra o dentro del mismo lugar"));
        }
        let columna = match self.carro_del_comandante(heroe)? {
            Bolsa::Columna(c) => Some(c),
            _ => None,
        };
        let carro = columna.map_or(&self.heroe(heroe).expect("existe").carro, |c| &self.estado.ejercitos[&c].columna.carga);
        if de(carro, recurso) < pedido {
            return Err(rechazo(CARRO_NO_LLEVA, &format!("el carro no lleva {} {}", pedido / UNIDAD, recurso.nombre())));
        }
        let almacen = &self.heroe(mercenario).expect("existe").almacen_personal;
        if self.estado.reglas.economia.comercio.mercenarios.capacidad_almacen_personal - total(almacen) < pedido {
            return Err(rechazo(ALMACEN_PERSONAL_LLENO, "el almacén personal del mercenario no admite tanto"));
        }
        let carro = match columna {
            Some(c) => {
                self.tr.tocar(Clase::Ejercito, c);
                &mut self.estado.ejercitos.get_mut(&c).expect("existe").columna.carga
            }
            None => &mut self.heroe_mut(heroe).carro,
        };
        quitar(carro, recurso, pedido);
        sumar(&mut self.heroe_mut(mercenario).almacen_personal, recurso, pedido);
        self.tr.tocar(Clase::Heroe, heroe);
        self.tr.tocar(Clase::Heroe, mercenario);
        let datos = vec![("comandante", heroe as i64), ("mercenario", mercenario as i64), ("recurso", recurso_a_u8(recurso) as i64), ("cantidad", pedido)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![heroe, mercenario], ..EventoNucleo::nuevo("mercenarios.recursos_entregados", t, datos) });
        Ok(vec![])
    }

    /// ¿Están `a` y `b` juntos (columnas a la puerta una de otra, o dentro del mismo lugar)? Lo de [`Nucleo::columnas_juntas`] más estar los dos dentro de la misma plaza, campamento, pueblo o avanzada.
    fn estan_juntos(&self, a: u64, b: u64, t: Instante) -> bool {
        let dentro = |h: u64| self.heroe(h).map(|h| h.heroe.presencia.ubicacion).filter(|u| !matches!(u, Ubicacion::Columna(_) | Ubicacion::Desconectado(_)));
        self.columnas_juntas(a, b, t) || dentro(a).is_some_and(|lugar| dentro(b) == Some(lugar))
    }

    /// De dónde entrega `heroe`: el carro de la columna en que va o que trajo de visita (con su Líder) y, dentro del lugar donde reside, el que conserva o el que trajo ([`Nucleo::carro_dentro`]).
    fn carro_del_comandante(&self, heroe: u64) -> Result<Bolsa, Respuesta> {
        let Some(h) = self.heroe(heroe) else { unreachable!("quien entrega existe") };
        let residencia = match h.heroe.presencia.ubicacion {
            Ubicacion::Asentamiento(a) => Some(Residencia::Asentamiento(a)),
            Ubicacion::Mercenarios(c) => Some(Residencia::Campamento(c)),
            _ => None,
        };
        let columna = match residencia {
            Some(aqui) => self.carro_dentro(heroe, aqui)?.0,
            None => {
                let c = self.columna_que_lleva(heroe).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_SIN_COLUMNA, "se entrega del carro de tu columna: no vas en ninguna", self.estado.version))?;
                self.paga_el_lider(heroe, c)?;
                Some(c)
            }
        };
        Ok(columna.map_or(Bolsa::CarroPropio, Bolsa::Columna))
    }
}
