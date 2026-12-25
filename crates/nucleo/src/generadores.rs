use crate::estado::{Carga, Clase, Estado, EventoNucleo, Tocados};
use base::{Instante, Plan};
use cola::Clave;

#[derive(Clone, Default)]
pub(crate) struct Transicion {
    pub tocados: Tocados,
    pub eventos: Vec<EventoNucleo>,
    pub arruinadas: Vec<(u64, u32)>,
    pub duenos_de_cedidas: Vec<u64>,
}

impl Transicion {
    pub fn tocar(&mut self, clase: Clase, id: u64) {
        self.tocados.marcar(clase, id);
    }
    pub fn tocar_todos(&mut self, clase: Clase, ids: impl IntoIterator<Item = u64>) {
        ids.into_iter().for_each(|id| self.tocados.marcar(clase, id));
    }
    pub fn emitir(&mut self, estado: &Estado, mut evento: EventoNucleo) {
        evento.completar(estado, &self.arruinadas);
        self.eventos.push(evento);
    }
}

pub struct Cx<'a> {
    pub(crate) estado: &'a mut Estado,
    pub(crate) tr: &'a mut Transicion,
    pub(crate) generador: u16,
    pub(crate) nodos: &'a [crate::economia::NodoMapa],
}

impl Cx<'_> {
    pub fn ahora(&self) -> Instante {
        self.estado.ahora
    }
    pub fn estado(&self) -> &Estado {
        self.estado
    }
    pub fn generacion(&self, entidad: u64) -> u32 {
        self.estado.generaciones.actual(entidad)
    }
    pub fn programar(&mut self, instante: Instante, prioridad: u8, entidad: u64, tipo: u16, a: u64, b: u64) {
        let clave = self.estado.generaciones.clave(entidad);
        self.programar_con(instante, prioridad, clave, tipo, a, b);
    }
    pub fn programar_con(&mut self, instante: Instante, prioridad: u8, clave: Clave, tipo: u16, a: u64, b: u64) {
        let carga = Carga::Externa { generador: self.generador, tipo, a, b };
        self.estado.cola.programar(instante, prioridad, clave, carga);
    }
    pub fn emitir(&mut self, evento: EventoNucleo) {
        self.tr.emitir(self.estado, evento);
    }
    pub fn contactos_vision(&mut self) -> &mut std::collections::BTreeSet<(u32, u32)> {
        &mut self.estado.contactos_vision
    }
}

pub trait GeneradorDeEventos: Send + Sync {
    fn replica(&self) -> Box<dyn GeneradorDeEventos>;
    fn plan_vigente(&mut self, _ejercito: u64, _plan: &Plan) {}
    fn plan_cambiado(&mut self, _cx: &mut Cx<'_>, _ejercito: u64, _plan: &Plan) {}
    fn plan_retirado(&mut self, _cx: &mut Cx<'_>, _ejercito: u64) {}
    fn al_vencer(&mut self, _cx: &mut Cx<'_>, _entidad: u64, _tipo: u16, _a: u64, _b: u64) {}
    fn muestrear(&mut self, _cx: &mut Cx<'_>) {}
}
