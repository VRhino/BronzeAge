use crate::economia::{posicion_de_pueblo, NodoMapa};
use crate::estado::{Asentamiento, EventoNucleo};
use crate::estado_comercio::entidad_caravana;
use crate::generadores::{Cx, GeneradorDeEventos};
use crate::memoria::Sitio;
use base::{Mil, Punto};
use comercio::caravana::EstadoCaravana;
use militar::datos::ReglasVision;
use vision::{Donde, Movil, Muestra, Observador, Vision};

pub const BANDERA_AEDAS: u32 = u32::MAX - 1;

pub(crate) fn ojos_de_plaza<'a>(vision: &'a ReglasVision, nodos: &'a [NodoMapa], a: &'a Asentamiento, funciona: bool) -> impl Iterator<Item = (Sitio, Punto, Mil)> + 'a {
    let pueblos = a.economia.pueblos.iter().filter(|p| p.funciona()).filter_map(move |p| Some((Sitio::Pueblo(p.id), posicion_de_pueblo(nodos, p)?, vision.pueblo)));
    let avanzadas = a.economia.avanzadas.iter().filter(|x| x.funciona()).map(move |x| (Sitio::Avanzada(x.id), x.posicion, vision.avanzada[x.etapa.indice()]));
    std::iter::once((Sitio::Plaza(a.id), a.posicion, vision.ciudad)).chain(pueblos).chain(avanzadas).filter(move |_| funciona)
}

#[derive(Clone)]
pub struct GeneradorVision {
    previa: Muestra,
    pub muestreos: u64,
    pub entradas: u64,
    pub salidas: u64,
}

impl GeneradorVision {
    pub fn nuevo() -> Self {
        Self {
            previa: Muestra::default(),
            muestreos: 0,
            entradas: 0,
            salidas: 0,
        }
    }
}

impl Default for GeneradorVision {
    fn default() -> Self {
        Self::nuevo()
    }
}

impl GeneradorDeEventos for GeneradorVision {
    fn replica(&self) -> Box<dyn GeneradorDeEventos> {
        Box::new(self.clone())
    }

    fn muestrear(&mut self, cx: &mut Cx<'_>) {
        let t = cx.ahora();
        let estado = cx.estado();
        let (mut ojos, mut moviles) = (Vec::new(), Vec::new());
        for e in estado.ejercitos.values() {
            let en_el_mapa = e.columna.participantes.iter().any(|p| estado.militar.heroes.get(&p.heroe).is_some_and(|h| h.heroe.presencia.ubicacion == militar::presencia::Ubicacion::Columna(e.id)));
            if !en_el_mapa || e.columna.faccion.is_none() {
                continue;
            }
            let donde = if e.marchando() { Donde::Plan(&e.plan) } else { Donde::Fijo(e.posicion) };
            let participantes: Vec<u64> = e.columna.participantes.iter().map(|p| p.heroe).collect();
            let radio = vision::radios::columna(estado.militar.soldados_de(&participantes, &e.columna.escuadras) > 0);
            ojos.push(Observador { faccion: e.bandera(), radio, donde, ve_grandes: true });
            moviles.push(Movil::new(e.id, e.bandera(), donde));
        }
        for a in estado.asentamientos.values() {
            let mira = ojos_de_plaza(&estado.reglas.economia.militar.vision, cx.nodos, a, estado.ausencia.funciona(a));
            ojos.extend(mira.map(|(s, p, radio)| Observador { ve_grandes: !matches!(s, Sitio::Pueblo(_)), ..Observador::fijo(a.faccion, p, radio) }));
        }
        ojos.extend(estado.memoria.miradas.iter().filter(|m| m.activa(t)).map(|m| Observador::fijo(m.faccion, m.centro, m.radio)));
        let reglas = &estado.reglas.economia.comercio.flota;
        for c in estado.comercio.flota.iter().filter(|c| matches!(c.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando)) {
            let (Some(plan), Some(origen)) = (c.plan.as_ref(), estado.asentamientos.get(&(c.origen as u64))) else { continue };
            let mut m = Movil::new(entidad_caravana(c.id), origen.faccion, Donde::Plan(plan));
            if c.estado == EstadoCaravana::EnTransito && c.es_grande(reglas) {
                m.atencion = Some(vision::radios::CARAVANA_GRANDE);
            }
            moviles.push(m);
        }
        for a in &estado.aedas {
            let donde = a.plan.as_ref().map_or(Donde::Fijo(a.posicion), Donde::Plan);
            moviles.push(Movil::new(crate::estado::entidad_aeda(a.id), BANDERA_AEDAS, donde));
        }
        let alianzas = estado.politica.relaciones.activas().filter(|r| r.tipo != politica::relaciones::TipoRelacion::Guerra).map(|r| (r.a, r.b));
        let muestra = Vision::con_alianzas(alianzas).muestrear(t, &ojos, &moviles);
        let cambios = vision::diff(&self.previa, &muestra);
        self.muestreos += 1;
        let mut nuevos = Vec::new();
        let mut contactos = estado.contactos_vision.clone();
        for (faccion, c) in &cambios.por_faccion {
            self.entradas += c.entran.len() as u64;
            self.salidas += c.salen.len() as u64;
            for &visto in &c.entran {
                let Some(otro) = estado.ejercitos.get(&visto) else { continue };
                if otro.bandera() != *faccion && contactos.insert((*faccion, otro.bandera())) {
                    nuevos.push((*faccion, otro.bandera(), visto));
                }
            }
        }
        self.previa = muestra;
        if !nuevos.is_empty() {
            *cx.contactos_vision() = contactos;
        }
        for (a, b, visto) in nuevos {
            cx.emitir(EventoNucleo {
                facciones: vec![a],
                ..EventoNucleo::nuevo("vision.contacto", t, vec![("faccionQueVe", a as i64), ("faccionVista", b as i64), ("visto", visto as i64)])
            });
        }
    }
}
