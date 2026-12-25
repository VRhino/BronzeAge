use super::*;
use crate::comando::FinDeAsalto;
use crate::estado_cercos::{Eleccion, Reconquista};
use asentamiento::datos::por;
use asentamiento::recurso::TODOS;
use asentamiento::Recurso;
use base::Mil;
use comercio::reputacion::Suceso;
use militar::Carga as Mercancia;
use politica::relaciones::{TipoRelacion, Tributo};

const MOTIVO_SIN_CASTIGO: i64 = 1;
const MOTIVO_ASALTO_PERDIDO: i64 = 3;
const MOTIVO_NO_PRESENTADO: i64 = 4;
const MOTIVO_QUEDARSELA: i64 = 5;
const MOTIVO_VASALLA: i64 = 7;
const MOTIVO_ARRASARLA: i64 = 8;

pub struct OpcionesDeFin {
    pub oro: Mil,
    pub nivel_al_arrasar: u32,
    pub sin_vasallaje: Option<&'static str>,
    pub tributo_maximo: Mercancia,
}

impl Nucleo {
    pub(super) fn ejecutar_finales(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let Comando::ElegirFinDeCerco { heroe, cerco, fin, tributo } = p.comando else { unreachable!("solo se llama con ElegirFinDeCerco") };
        self.autorizar_heroe(p, heroe, false)?;
        let c = self.cerco_o_rechazo(cerco)?;
        let suya = self.estado.asentamientos.get(&c.plaza).is_some_and(|a| a.faccion == c.defensor);
        if !suya || !c.eleccion.as_ref().is_some_and(|e| t < e.hasta) {
            return Err(rechazo(rechazos::CERCO_SIN_ELECCION, "no hay nada que elegir en este cerco"));
        }
        if !p.admin && !self.elige_el_final(heroe, c.atacante, c.lider) {
            return Err(rechazo(rechazos::CERCO_NO_ELIGES_TU, "elige el Rey atacante o, si no está, el Líder del cerco"));
        }
        match fin {
            FinDeAsalto::Quedarsela => self.quedarsela(t, cerco),
            FinDeAsalto::Arrasarla => self.arrasarla(t, cerco),
            FinDeAsalto::Vasalla => {
                let defensor = c.defensor;
                if let Some(codigo) = self.sin_vasallaje(c) {
                    return Err(rechazo(codigo, "esa Facción ya es vasalla de otra o su capital es otra ciudad"));
                }
                let tributo = tributo.map(|(recurso, cantidad_por_minuto)| Tributo { recurso, cantidad_por_minuto });
                if let Some(x) = tributo {
                    if x.cantidad_por_minuto < 0 {
                        return Err(rechazo(rechazos::CANTIDAD_NO_POSITIVA, "el tributo no puede ser negativo"));
                    }
                    if x.cantidad_por_minuto > self.tributo_maximo(defensor, x.recurso) {
                        return Err(rechazo(rechazos::CERCO_TRIBUTO_EXCESIVO, "el tributo pasa del máximo de lo que produce la vasalla"));
                    }
                }
                self.hacer_vasalla(t, cerco, tributo);
            }
        }
        Ok(vec![])
    }

    fn sin_vasallaje(&self, c: &Cerco) -> Option<&'static str> {
        if self.estado.politica.relaciones.senora_de(c.defensor).is_some() {
            Some(rechazos::CERCO_VASALLAJE_IMPOSIBLE)
        } else {
            (self.capital_de(c.defensor) != Some(c.plaza)).then_some(rechazos::CERCO_NO_ES_LA_CAPITAL)
        }
    }

    fn tributo_maximo(&self, vasalla: u32, recurso: Recurso) -> Mil {
        let i = recurso.indice();
        let producido: Mil = self.plazas_de(vasalla).map(|a| a.economia.tendencia.produccion[i].max(a.economia.tendencia.producido[i])).sum();
        por(producido, self.estado.reglas.economia.combate.cerco.tributo_maximo)
    }

    fn nivel_al_arrasar(&self, plaza: u64) -> u32 {
        let tabla = self.estado.reglas.economia.combate.cerco.nivel_tras_arrasar;
        let nivel = self.estado.asentamientos[&plaza].nivel() as usize;
        tabla[nivel.clamp(1, tabla.len()) - 1]
    }

    pub fn opciones_de_fin(&self, c: &Cerco) -> Option<OpcionesDeFin> {
        c.eleccion.as_ref()?;
        let a = self.estado.asentamientos.get(&c.plaza).filter(|a| a.faccion == c.defensor)?;
        let (_, heroes) = self.vencedores(c);
        let r = &self.estado.reglas.economia;
        let oro = if self.casas_de(&heroes).is_empty() { 0 } else { combate::conquista::oro_saqueable(&r.combate, &r.datos, &a.economia, self.ahora()) };
        let sin_vasallaje = self.sin_vasallaje(c);
        Some(OpcionesDeFin {
            oro,
            nivel_al_arrasar: self.nivel_al_arrasar(c.plaza),
            sin_vasallaje,
            tributo_maximo: if sin_vasallaje.is_some() { Mercancia::new() } else { TODOS.into_iter().map(|r| (r, self.tributo_maximo(c.defensor, r))).filter(|&(_, n)| n > 0).collect() },
        })
    }

    fn elige_el_final(&self, heroe: u64, atacante: u32, lider: u64) -> bool {
        let rey = self.estado.politica.facciones.get(atacante).and_then(|f| f.rey);
        let conectado = |h: u64| self.heroe(h).is_some_and(|x| !x.heroe.presencia.fuera() && x.heroe.presencia.desconecta_en.is_none());
        rey == Some(heroe) || heroe == lider && self.heroe(heroe).is_some_and(|x| x.faccion == Some(atacante)) && !rey.is_some_and(conectado)
    }

    pub(in crate::nucleo) fn reconciliar_cercos(&mut self, plaza: u64, t: Instante) {
        let ids: Vec<u64> = self.cercos_de(plaza).map(|c| c.id).collect();
        let Some(dueno) = self.estado.asentamientos.get(&plaza).map(|a| a.faccion) else {
            for id in ids {
                self.desmontar_cerco(t, id, MOTIVO_SIN_CASTIGO);
            }
            self.estado.cercos.plazas.remove(&plaza);
            return;
        };
        for id in ids {
            let c = &self.estado.cercos.cercos[&id];
            if c.batalla.is_some() {
                continue;
            }
            let (atacante, defensor) = (c.atacante, c.defensor);
            let cambia = defensor != dueno;
            let sigue = self.estado.politica.facciones.existe(atacante) && if cambia { !self.son_amigas(atacante, dueno) } else { self.estado.politica.relaciones.en_guerra(atacante, defensor) };
            if !sigue {
                self.desmontar_cerco(t, id, MOTIVO_SIN_CASTIGO);
            } else if cambia {
                self.cambiar_de_defensor(t, id, dueno);
            }
        }
    }

    fn cambiar_de_defensor(&mut self, t: Instante, id: u64, dueno: u32) {
        let atacante = self.estado.cercos.cercos[&id].atacante;
        if !self.estado.politica.relaciones.en_guerra(atacante, dueno) {
            self.declarar_guerra(t, atacante, dueno);
        }
        let hora = self.hora_de(dueno, t);
        let primera = combate::cerco::primera_hora(t + self.estado.reglas.economia.combate.cerco.aviso_minimo, hora, self.estado.desfase_local);
        self.estado.encargos.cercos.retain(|&(x, defensor, _), _| x != id || !defensor);
        let c = self.cerco_mut(id).expect("existe");
        (c.defensor, c.desde, c.hora, c.primera_hora, c.cita, c.eleccion) = (dueno, t, hora, primera, None, None);
        let c = c.clone();
        self.avisar_de_cerco(t, "cerco.cambia_de_defensor", &c, vec![]);
    }

    pub(super) fn mirar_elecciones(&mut self, plaza: u64, t: Instante) {
        let vencidas: Vec<u64> = self.cercos_de(plaza).filter(|c| c.eleccion.as_ref().is_some_and(|e| t >= e.hasta)).map(|c| c.id).collect();
        for id in vencidas {
            self.quedarsela(t, id);
        }
        let eligiendo: Vec<u64> = self.cercos_de(plaza).filter(|c| c.eleccion.is_some()).map(|c| c.id).collect();
        self.tr.tocar_todos(Clase::Cerco, eligiendo);
    }

    pub fn abrir_eleccion(&mut self, t: Instante, cerco: u64, columnas: Vec<u64>, lucharon: Vec<(u64, Vec<u64>)>) {
        let hasta = t + self.estado.reglas.economia.combate.cerco.eleccion;
        let Some(c) = self.cerco_mut(cerco) else { return };
        (c.batalla, c.eleccion) = (None, Some(Eleccion { hasta, columnas, lucharon }));
        let c = c.clone();
        self.avisar_de_cerco(t, "cerco.eleccion", &c, vec![("hasta", hasta)]);
    }

    pub fn perder_asalto(&mut self, t: Instante, cerco: u64, presentado: bool, jugado: bool) {
        let Some(c) = self.cerco(cerco).cloned() else { return };
        let r = self.estado.reglas.economia.combate.cerco.clone();
        if let Some(a) = self.estado.asentamientos.get_mut(&c.plaza).filter(|a| a.faccion == c.defensor) {
            for (&recurso, &n) in &c.almacen {
                a.economia.almacen.agregar(recurso, por(n, r.botin_del_defensor));
            }
            self.tr.tocar(Clase::Asentamiento, c.plaza);
        }
        self.estado.cercos.vetos.insert((c.atacante, c.plaza), t + r.veto);
        if !presentado {
            self.aplicar_reputacion(t, c.atacante, Suceso::NoPresentarseAlAsalto { puntos: r.no_presentarse_reputacion });
        } else if jugado {
            self.dar_descanso(c.plaza, c.cita.map_or(0, |x| x.peso), t);
        }
        self.desmontar_cerco(t, cerco, if presentado { MOTIVO_ASALTO_PERDIDO } else { MOTIVO_NO_PRESENTADO });
    }

    fn vencedores(&self, c: &Cerco) -> (Vec<u64>, Vec<u64>) {
        let columnas: Vec<u64> = c.eleccion.iter().flat_map(|e| &e.columnas).copied().filter(|id| self.estado.ejercitos.contains_key(id)).collect();
        let heroes = columnas.iter().flat_map(|id| Self::participantes_de(&self.estado.ejercitos[id])).collect();
        (columnas, heroes)
    }

    fn quedarsela(&mut self, t: Instante, id: u64) {
        let c = self.estado.cercos.cercos[&id].clone();
        let (columnas, heroes) = self.vencedores(&c);
        let lucharon = c.eleccion.as_ref().map_or(&[][..], |e| &e.lucharon);
        self.saquear_oro(t, c.plaza, &heroes);
        let robado = self.conquistar_plaza(t, c.plaza, c.atacante, columnas.first().copied().unwrap_or(0), lucharon);
        self.repartir_en_columnas(&columnas, &robado);
        let almacen = &mut self.estado.asentamientos.get_mut(&c.plaza).expect("conquistada").economia.almacen;
        for (&recurso, &n) in &c.almacen {
            almacen.agregar(recurso, n);
        }
        let hasta = t + self.estado.reglas.economia.combate.cerco.plazo_reconquista;
        self.estado.cercos.plazas.entry(c.plaza).or_default().reconquista = Some(Reconquista { faccion: c.defensor, hasta });
        let otros: Vec<u64> = self.cercos_de(c.plaza).filter(|x| x.reconquista).map(|x| x.id).collect();
        for otro in otros {
            self.cerco_mut(otro).expect("recién listado").reconquista = false;
        }
        self.desmontar_cerco(t, id, MOTIVO_QUEDARSELA);
        self.reconciliar_cercos(c.plaza, t);
    }

    fn arrasarla(&mut self, t: Instante, id: u64) {
        let c = self.estado.cercos.cercos[&id].clone();
        let (columnas, heroes) = self.vencedores(&c);
        self.saquear_oro(t, c.plaza, &heroes);
        self.devolver_almacen_del_campamento(t, &columnas, &c);
        let nivel = self.nivel_al_arrasar(c.plaza);
        self.avisar_de_cerco(t, "cerco.arrasada", &c, vec![("nivel", i64::from(nivel))]);
        self.desmontar_cerco(t, id, MOTIVO_ARRASARLA);
        if nivel == 0 {
            self.arruinar(t, c.plaza, MotivoRuina::Arrasada, Some(c.atacante));
        } else {
            self.arrasar_plaza(t, c.plaza, nivel);
        }
    }

    fn devolver_almacen_del_campamento(&mut self, t: Instante, columnas: &[u64], c: &Cerco) {
        let antes: Vec<Mercancia> = columnas.iter().map(|x| self.estado.ejercitos[x].columna.carga.clone()).collect();
        self.repartir_en_columnas(columnas, &c.almacen);
        for (&columna, antes) in columnas.iter().zip(antes) {
            let carga = &self.estado.ejercitos[&columna].columna.carga;
            let cogido: Vec<(Recurso, Mil)> = c.almacen.keys().map(|r| (*r, carga.get(r).copied().unwrap_or(0) - antes.get(r).copied().unwrap_or(0))).collect();
            self.comprado_para_encargos(t, columna, c.plaza, &cogido);
        }
    }

    fn arrasar_plaza(&mut self, t: Instante, plaza: u64, nivel: u32) {
        self.bajar_nivel_de_plaza(t, plaza, nivel);
        let (cr, datos) = (self.estado.reglas.economia.combate.clone(), self.estado.reglas.economia.datos.clone());
        combate::conquista::aplicar_arrasado(&cr, &datos, &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia, t);
        let fila = self.estado.cercos.plazas.entry(plaza).or_default();
        fila.brechas.clear();
        fila.arrasada_hasta = Some(t + cr.cerco.descanso_arrasada);
        let citados: Vec<u64> = self.cercos_de(plaza).filter(|c| c.libre() && c.cita.is_some()).map(|c| c.id).collect();
        for id in citados {
            self.cerco_mut(id).expect("recién listado").cita = None;
        }
        self.reparar_muralla_danada(t, plaza);
        self.revisar_residentes(plaza, t);
        self.tr.tocar(Clase::Asentamiento, plaza);
    }

    fn hacer_vasalla(&mut self, t: Instante, id: u64, tributo: Option<Tributo>) {
        let c = self.estado.cercos.cercos[&id].clone();
        let (columnas, heroes) = self.vencedores(&c);
        let r = self.estado.reglas.economia.combate.cerco.clone();
        if let Some(guerra) = self.estado.politica.relaciones.activa_entre(c.atacante, c.defensor).map(|x| x.id) {
            self.estado.politica.relaciones.terminar(guerra);
            self.tocar_relacion(t, guerra);
        }
        let nueva = self.estado.siguiente_id;
        let politica::Politica { facciones, relaciones, .. } = &mut self.estado.politica;
        relaciones.crear(facciones, nueva, TipoRelacion::Vasallaje, c.atacante, c.defensor, tributo, t).expect("sin guerra ni señora");
        relaciones.vetar_rebelion(nueva, t + r.sin_rebelion);
        self.gastar_ids_hasta(Some(nueva));
        self.tocar_relacion(t, nueva);
        self.devolver_almacen_del_campamento(t, &columnas, &c);
        if self.sin_mercenarios(&heroes) >= r.descanso_heroes {
            self.dar_descanso(c.plaza, c.cita.map_or(0, |x| x.peso), t);
        }
        self.avisar_de_cerco(t, "cerco.vasallaje", &c, vec![("relacion", nueva as i64)]);
        self.desmontar_cerco(t, id, MOTIVO_VASALLA);
    }
}
