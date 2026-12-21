use super::*;
use crate::estado::{entidad_titulos, Dato, PRIO_TITULOS};
use politica::titulos::{Cambio as CambioDeTitulo, Medida, Titulo, TituloId};

impl Nucleo {
    pub fn titulos(&self) -> &[Titulo] {
        &self.estado.politica.titulos
    }

    pub fn ligas(&self) -> Vec<politica::liga::Liga> {
        politica::liga::ligas(&self.estado.politica.relaciones, self.estado.politica.facciones.iter().map(|f| f.id))
    }

    pub fn medidas_de_titulos(&self) -> Vec<Medida> {
        let e = &self.estado;
        e.politica
            .facciones
            .iter()
            .map(|f| {
                let plazas: Vec<&crate::estado::Asentamiento> = self.plazas_de(f.id).collect();
                let soldados = f.ciudadanos.iter().filter_map(|h| e.militar.heroes.get(h)).flat_map(|h| &h.heroe.escuadras).map(|s| s.cantidad.max(0)).sum();
                Medida {
                    faccion: f.id,
                    plazas: plazas.len() as u32,
                    poblacion: plazas.iter().map(|a| a.economia.poblacion.total()).sum(),
                    oro: plazas.iter().map(|a| a.economia.almacen.cantidad(asentamiento::Recurso::Oro) / base::UNIDAD).sum(),
                    soldados,
                    mecenas: self.mecenazgo(f.id),
                }
            })
            .collect()
    }

    pub(super) fn armar_titulos(&mut self, t: Instante) {
        if self.estado.titulos_en.is_some() || self.estado.politica.facciones.iter().next().is_none() {
            return;
        }
        let en = t + self.estado.reglas.economia.politica.cadencia_titulos;
        let clave = self.estado.generaciones.clave(entidad_titulos());
        self.estado.cola.programar(en, PRIO_TITULOS, clave, Carga::Titulos);
        self.estado.titulos_en = Some(en);
    }

    pub(super) fn recalcular_titulos(&mut self, t: Instante) {
        self.estado.titulos_en = None;
        let margen = self.estado.reglas.economia.politica.margen_titulos;
        let nuevos = politica::titulos::calcular(&self.medidas_de_titulos(), &self.ligas(), &self.estado.politica.titulos, margen);
        let anteriores = std::mem::replace(&mut self.estado.politica.titulos, nuevos);
        let nuevos = &self.estado.politica.titulos;
        for id in TituloId::TODOS {
            let (antes, ahora) = (anteriores.iter().find(|x| x.id == id), nuevos.iter().find(|x| x.id == id));
            if antes != ahora {
                self.tr.tocar(Clase::Titulo, id.indice());
            }
        }
        for c in politica::titulos::narrar(&anteriores, &self.estado.politica.titulos.clone()) {
            let (codigo, titulo, datos) = match c {
                CambioDeTitulo::Nace { titulo, faccion, valor } => ("titulo.nace", titulo, vec![("faccion", i64::from(faccion)), ("valor", valor)]),
                CambioDeTitulo::CambiaManos { titulo, previo, actual } => ("titulo.cambia_manos", titulo, vec![("faccion", i64::from(actual)), ("faccionAnterior", i64::from(previo))]),
            };
            let valores = vec![("titulo", Dato::Texto(titulo.clave().into())), ("nombre", Dato::Texto(titulo.nombre().into()))];
            self.tr.emitir(&self.estado, EventoNucleo { valores, publico: true, ..EventoNucleo::nuevo(codigo, t, datos) });
        }
    }
}
