use super::*;
use super::botin_de_objetos::Fuente;
use crate::economia::Rejilla;
use crate::estado::Dato;
use asentamiento::Recurso;
use tecnologia::alijos::{self as reglas, ErrorAlijo};

pub struct Alijo {
    pub id: String,
    pub posicion: Punto,
    pub recurso: Recurso,
    pub cantidad: Mil,
    pub monedas: i64,
}

impl Alijo {
    pub fn recurso_del_contrato(&self) -> &'static str {
        if self.monedas > 0 { "" } else { self.recurso.nombre() }
    }
}

pub(crate) struct AlijosDelMundo {
    pub(crate) lista: Vec<Alijo>,
    rejilla: Rejilla,
}

impl AlijosDelMundo {
    pub(crate) fn de(m: &Mundo, monedas_de_un_trigo: i64) -> Self {
        let lista: Vec<Alijo> = m
            .alijos()
            .iter()
            .map(|a| {
                let recurso = Recurso::desde_nombre(&a.recurso).expect("recurso de alijo validado al cargar el mundo");
                let de_monedas = recurso == Recurso::Trigo && a.cantidad == base::UNIDAD;
                Alijo {
                    id: a.id.clone(),
                    posicion: a.posicion.as_ref().map(|p| Punto::new(p.x, p.y)).unwrap_or_default(),
                    recurso,
                    cantidad: if de_monedas { 0 } else { a.cantidad },
                    monedas: if de_monedas { monedas_de_un_trigo } else { 0 },
                }
            })
            .collect();
        let (ancho, alto) = m.tamano();
        let rejilla = Rejilla::nueva(ancho, alto, lista.iter().enumerate().map(|(i, a)| (i as u32, a.posicion)));
        Self { lista, rejilla }
    }

    fn en_disco(&self, centro: Punto, radio: Mil) -> Vec<u32> {
        self.rejilla.en_disco(centro, radio, |i| self.lista[i as usize].posicion)
    }
}

impl Nucleo {
    fn alijos_del_mundo(&self) -> Option<&AlijosDelMundo> {
        self.geografia.as_ref().map(|g| &g.alijos)
    }

    pub fn alijo(&self, i: u32) -> Option<&Alijo> {
        self.alijos_del_mundo()?.lista.get(i as usize)
    }

    pub fn alijos_del_artefacto(&self) -> u32 {
        self.alijos_del_mundo().map_or(0, |a| a.lista.len() as u32)
    }

    pub fn alijo_por_id(&self, id: &str) -> Option<u32> {
        self.alijos_del_mundo()?.lista.iter().position(|a| a.id == id).map(|i| i as u32)
    }

    pub fn puede_buscar_alijos(&self, heroe: u64) -> bool {
        self.heroe(heroe).is_some_and(|h| h.faccion.is_none_or(|f| self.plazas_de(f).next().is_none()))
    }

    fn sitio_de_la_columna(&self, heroe: u64, t: Instante) -> Option<(u64, Punto)> {
        let c = self.columna_de(heroe)?;
        Some((c, self.estado.ejercitos.get(&c)?.posicion_en(t)))
    }

    pub fn alijos_a_la_vista(&self, heroe: u64, t: Instante) -> Vec<u32> {
        let (Some(todos), Some(h), Some((_, pos))) = (self.alijos_del_mundo(), self.heroe(heroe), self.sitio_de_la_columna(heroe, t)) else { return vec![] };
        if !self.puede_buscar_alijos(heroe) {
            return vec![];
        }
        let vision = self.estado.reglas.economia.militar.vision.jugador_solo;
        let cerca = todos.en_disco(pos, vision);
        let sitios: Vec<Punto> = cerca.iter().map(|&i| todos.lista[i as usize].posicion).collect();
        let abiertos: reglas::Abiertos = cerca.iter().enumerate().filter(|(_, i)| h.alijos_abiertos.contains(i)).map(|(k, _)| k as u32).collect();
        reglas::a_la_vista(&sitios, &abiertos, Some(pos), vision).map(|k| cerca[k as usize]).collect()
    }

    pub(super) fn ejecutar_alijo(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let Comando::AbrirAlijo { heroe, alijo } = p.comando else { unreachable!("solo abrir un alijo") };
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        let Some(a) = self.alijo(alijo) else { return Err(rechazo(rechazos::ALIJO_DESCONOCIDO, "ese alijo no existe")) };
        let (id, recurso, del_contrato, monedas, sitio) = (a.id.clone(), a.recurso, a.recurso_del_contrato(), a.monedas, (a.posicion, a.cantidad));
        let columna = self.sitio_de_la_columna(heroe, t);
        let hueco = columna.and_then(|(c, _)| Some(self.capacidad_de_carga(c)? - militar::total(&self.estado.ejercitos[&c].columna.carga))).unwrap_or(0);
        let mut abiertos = self.heroe(heroe).expect("autorizado").alijos_abiertos.clone();
        let apertura = match reglas::abrir(alijo, sitio, &mut abiertos, columna.map(|(_, p)| p), self.radio_puerta() + self.estado.reglas.economia.datos.tamanos.alijo, self.puede_buscar_alijos(heroe), hueco) {
            Ok(x) => x,
            Err(ErrorAlijo::NoPuedesBuscar) => return Err(rechazo(rechazos::ALIJO_NO_PUEDES_BUSCAR, "los alijos solo los abre quien no tiene Facción o es de una sin plazas")),
            Err(ErrorAlijo::YaAbierto) => return Err(rechazo(rechazos::ALIJO_YA_ABIERTO, "ese alijo ya lo abriste")),
            Err(ErrorAlijo::Lejos) => return Err(rechazo(rechazos::ALIJO_LEJOS, "hay que estar en el sitio, con la columna")),
        };
        let (columna, _) = columna.expect("en el sitio");
        self.heroe_mut(heroe).alijos_abiertos = abiertos;
        let cargado = self.cargar_botin_en(columna, &[(recurso, apertura.cargado)].into_iter().collect()).get(&recurso).copied().unwrap_or(0);
        debug_assert_eq!(cargado, apertura.cargado, "la regla y el carro dicen lo mismo de lo que cabe");
        let h = &mut self.heroe_mut(heroe).heroe;
        h.monedas = h.monedas.saturating_add(monedas);
        let datos = vec![("heroe", heroe as i64), ("cantidad", apertura.cantidad), ("cargado", cargado), ("monedas", monedas)];
        let valores = vec![("alijo", Dato::Texto(id)), ("recurso", Dato::Texto(del_contrato.into()))];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![heroe], valores, ..EventoNucleo::nuevo("alijo.abierto", t, datos) });
        self.botin_de_objetos(t, heroe, Fuente::Alijo);
        let todos = self.estado.ejercitos.get(&columna).map(Self::participantes_de).unwrap_or_else(|| vec![heroe]);
        self.avance_de_heroes(t, &todos, "alijos", 1);
        Ok(vec![])
    }
}
