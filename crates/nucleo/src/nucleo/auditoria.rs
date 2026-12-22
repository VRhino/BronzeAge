use super::*;
use crate::estado::Asentamiento;
use militar::heroe::Residencia;
use std::collections::BTreeSet;

pub(super) type Huellas = BTreeMap<(Clase, u64), String>;

fn huella(d: &impl std::fmt::Debug) -> String {
    format!("{d:?}")
}

fn diferencia(antes: Option<&String>, ahora: Option<&String>) -> String {
    let (Some(a), Some(b)) = (antes, ahora) else { return if antes.is_none() { "nació".into() } else { "desapareció".into() } };
    let comun = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    let desde = a[..comun].char_indices().rev().nth(60).map_or(0, |(i, _)| i);
    let corte = |s: &String| s[desde..].chars().take(160).collect::<String>();
    format!("antes «{}» ahora «{}»", corte(a), corte(b))
}

const REDONDEO_DE_UN_INSTANTE: base::Mil = 10;

fn da_un_salto(p: &base::Plan) -> bool {
    p.vertices.windows(2).any(|w| w[0].en == w[1].en && w[0].p.dist(w[1].p) > REDONDEO_DE_UN_INSTANTE)
}

impl Nucleo {
    fn huella_de_plaza(&self, a: &Asentamiento) -> String {
        let (e, eco) = (&self.estado, &a.economia);
        let edificios: Vec<_> = eco.edificios.iter().map(|b| (b.id, b.tipo, b.estado, b.completa_en, b.prioridad, b.nivel_interno, b.mejora, b.mejora_en_cola, b.danado, b.fuente)).collect();
        let vecinas: Vec<_> = e.contactos.iter().filter_map(|&(x, y)| if x == a.id { Some(y) } else { (y == a.id).then_some(x) }).filter_map(|o| e.asentamientos.get(&o).map(|o| (o.id, o.radio))).collect();
        let residentes: Vec<u64> = e.militar.residentes_de(a.id).map(|h| h.heroe.id).collect();
        let presentes: Vec<u64> = e.militar.heroes.values().filter(|h| matches!(h.heroe.presencia.ubicacion, militar::presencia::Ubicacion::Asentamiento(x) if u64::from(x) == a.id)).map(|h| h.heroe.id).collect();
        let guarnicion: Vec<u64> = self.guarnicion_de_plaza(a.id);
        let flota: Vec<u64> = e.comercio.flota.iter().filter(|c| u64::from(c.origen) == a.id).map(|c| c.id).collect();
        let aparcadas: Vec<u64> = e.comercio.flota.iter().filter(|c| c.estado == comercio::caravana::EstadoCaravana::Aparcada && c.anfitriona.is_some_and(|x| u64::from(x) == a.id)).map(|c| c.id).collect();
        let pueblos: Vec<_> = eco.pueblos.iter().map(|p| p.id).collect();
        let avanzadas: Vec<_> = eco.avanzadas.iter().map(|v| v.id).collect();
        huella(&(
            (a.faccion, a.radio, vecinas, a.nivel(), a.nivel_actual(), (a.protegida_hasta, a.conquistada_hasta), a.ocupada_hasta, &a.puerta, a.cargos, &a.fundadores, (a.permite_reabastecer_aliados, a.almacen_cerrado_a_ciudadanos, a.reclutamiento_cerrado_a_ciudadanos, &a.forja, a.estilo), e.comercio.ultima_caravana.get(&a.id)),
            (edificios, &eco.recintos, &eco.politicas, eco.ascenso, &eco.recetas_pausadas, &eco.consumo_pausado, (eco.politica_alimentaria, eco.politica_alimentaria_cambiada_en), eco.auto_pausada, eco.reserva_manual),
            (residentes, presentes, guarnicion, flota, aparcadas, pueblos, avanzadas, self.batalla_sobre(militar::presencia::Ubicacion::Asentamiento(a.id as u32)).map(|b| b.id)),
            e.participacion.get(&a.id),
            e.cercos.plazas.get(&a.id).map(|p| (&p.brechas, p.descanso)),
            (e.recurrentes.tablones.get(&crate::misiones::Dueno::Asentamiento(a.id)), std::sync::Arc::as_ptr(&e.recurrentes.catalogo)),
        ))
    }

    fn huella_de_campamento(&self, c: u32, inicial: &comercio::mercenarios::StockCampamento) -> String {
        let e = &self.estado;
        let residentes: Vec<u64> = e.militar.heroes.values().filter(|h| h.heroe.residencia == Some(Residencia::Campamento(c))).map(|h| h.heroe.id).collect();
        let presentes: Vec<u64> = e.militar.heroes.values().filter(|h| h.heroe.presencia.ubicacion == militar::presencia::Ubicacion::Mercenarios(c)).map(|h| h.heroe.id).collect();
        let vivas: Vec<u32> = self.espacio.plazas_por_faccion.keys().copied().collect();
        let tecnologias = e.tecnologia.tecnologias_del_campamento(&e.reglas.economia.tecnologia, &vivas, Instante::MIN);
        huella(&(e.comercio.mercenarios.stock.get(&c).unwrap_or(inicial), &e.comercio.mercenarios.mercado, residentes, presentes, e.militar.reclutas.get(&c), tecnologias, e.fundacion.fondos.get(&c)))
    }

    fn huellas(&self) -> Huellas {
        let e = &self.estado;
        let mut m = Huellas::new();
        m.extend(e.ejercitos.iter().map(|(&id, x)| ((Clase::Ejercito, id), huella(x))));
        for (&id, h) in &e.militar.heroes {
            let solicitudes: Vec<u32> = e.politica.facciones.iter().filter(|f| f.solicitudes.contains(&id)).map(|f| f.id).collect();
            m.insert((Clase::Heroe, id), huella(&(h, solicitudes, e.grupos.de_heroe(id).map(|g| g.id), e.grupos.invitaciones.iter().filter(|i| i.para == id).collect::<Vec<_>>())));
            m.extend(h.heroe.escuadras.iter().map(|x| ((Clase::Escuadra, x.id), huella(x))));
        }
        m.extend(e.comercio.flota.iter().map(|c| ((Clase::Caravana, c.id), huella(c))));
        m.extend(e.fundacion.caravanas.values().map(|c| ((Clase::Caravana, c.id), huella(c))));
        m.extend(e.comercio.acuerdos.iter().map(|a| ((Clase::Acuerdo, a.id), huella(a))));
        m.extend(e.comercio.libro.ordenes.iter().chain(&e.comercio.libro.historial).map(|o| ((Clase::OrdenMercado, o.id), huella(o))));
        for a in e.asentamientos.values() {
            m.insert((Clase::Asentamiento, a.id), self.huella_de_plaza(a));
            m.extend(a.economia.pueblos.iter().map(|p| ((Clase::Pueblo, p.id), huella(&(a.id, a.estilo, p.tipo, p.sitio, p.nivel, &p.estado, &p.mejora, p.rebano.as_ref().map(|r| &r.especie), p.carro, p.incidente, e.combate.guarniciones.get(&p.id))))));
            m.extend(a.economia.avanzadas.iter().map(|v| ((Clase::Avanzada, v.id), huella(&(a.id, a.estilo, v, e.combate.avanzadas.get(&v.id))))));
        }
        m.extend(e.combate.huerfanas.iter().map(|(&id, v)| ((Clase::Avanzada, id), huella(&(v, e.combate.avanzadas.get(&id))))));
        m.extend(e.combate.bandidos.iter().map(|(&id, b)| ((Clase::Bandidos, id), huella(b))));
        m.extend(e.cercos.cercos.iter().map(|(&id, c)| ((Clase::Cerco, id), huella(&(c, self.guarnicion_de_jugadores_de_cerco(id).iter().map(|e| e.id).collect::<Vec<_>>())))));
        m.extend(e.militar.convocatorias.iter().map(|(&id, c)| ((Clase::Convocatoria, id), huella(c))));
        m.extend(e.batallas.batallas.iter().map(|(&id, b)| ((Clase::Batalla, id), huella(b))));
        let n = self.geografia.as_ref().map_or(0, |g| g.mapa.campamentos.len() as u32);
        let inicial = comercio::mercenarios::StockCampamento::nuevo(&e.reglas.economia.comercio);
        m.extend((0..n).map(|c| ((Clase::Campamento, c as u64), self.huella_de_campamento(c, &inicial))));
        m.extend(crate::proyeccion::audiencia::facciones(e).into_iter().map(|f| {
            let relaciones: Vec<_> = e.politica.relaciones.iter().filter(|r| r.incluye(f)).collect();
            let aedas: Vec<_> = e.residentes.aedas.iter().filter(|a| a.faccion == f).collect();
            ((Clase::Faccion, f as u64), huella(&(e.politica.facciones.get(f), e.comercio.reputacion.get(&f), e.tecnologia.por_faccion.get(&f), relaciones, self.liga_de(f), aedas, e.residentes.cumplidas.get(&f), self.miembros_de(f), e.cercos.horas.get(&f), e.recurrentes.tablones.get(&crate::misiones::Dueno::Faccion(f)), std::sync::Arc::as_ptr(&e.recurrentes.catalogo), self.cupos_de_faccion(f))))
        }));
        m.extend(e.politica.relaciones.iter().map(|r| ((Clase::Relacion, r.id), huella(r))));
        m.extend(e.politica.titulos.iter().map(|x| ((Clase::Titulo, x.id.indice()), huella(x))));
        m.extend(e.politica.propuestas.iter().map(|p| ((Clase::Propuesta, p.id), huella(p))));
        m.extend(e.residentes.aedas.iter().map(|a| ((Clase::Residente, u64::from(a.id)), huella(a))));
        m.extend(e.grupos.grupos.values().map(|g| ((Clase::Grupo, g.id), huella(&(g, e.grupos.solicitudes.iter().filter(|s| s.grupo == g.id).collect::<Vec<_>>())))));
        let t = &e.tecnologia;
        m.insert((Clase::Tecnologia, 0), huella(&(t.era, t.era_desde, &t.logros, &t.plazas_al_cumplir, t.plazas, t.cantadas)));
        m
    }

    pub(super) fn auditar_cambios(&mut self) {
        if !self.ajustes.auditar_cambios {
            return;
        }
        let fracciones = self.fracciones_almacenadas();
        assert!(fracciones.is_empty(), "una cantidad almacenada no es entera (C3b): {:?} [{}]", fracciones, self.causa_auditada);
        let fs = &self.estado.politica.facciones;
        let descuadre: Vec<u64> = self.estado.militar.heroes.values().filter(|h| h.faccion != fs.faccion_de(h.heroe.id)).map(|h| h.heroe.id).collect();
        assert!(descuadre.is_empty(), "la Facción de los héroes {descuadre:?} no es la de su ciudadanía [{}]", self.causa_auditada);
        let mut indice: BTreeMap<u32, std::collections::BTreeSet<u64>> = BTreeMap::new();
        self.estado.asentamientos.values().for_each(|a| {
            indice.entry(a.faccion).or_default().insert(a.id);
        });
        assert_eq!(indice, self.espacio.plazas_por_faccion, "el índice de plazas por Facción no es el de las plazas [{}]", self.causa_auditada);
        let mut por_nivel = [0u32; super::logros::NIVELES_INDICE];
        self.estado.asentamientos.values().for_each(|a| por_nivel[(a.nivel_actual() as usize).min(super::logros::NIVELES_INDICE - 1)] += 1);
        assert_eq!(por_nivel, self.espacio.plazas_por_nivel, "el índice de plazas por nivel actual no es el de las plazas [{}]", self.causa_auditada);
        let mut por_alcanzado = [0u32; super::logros::NIVELES_INDICE];
        self.estado.asentamientos.values().for_each(|a| por_alcanzado[(a.nivel() as usize).min(super::logros::NIVELES_INDICE - 1)] += 1);
        assert_eq!(por_alcanzado, self.espacio.plazas_por_alcanzado, "el índice de plazas por nivel alcanzado no es el de las plazas [{}]", self.causa_auditada);
        assert_eq!(super::residentes::por_plaza(&self.estado.residentes), self.espacio.residentes_por_plaza, "el índice de residentes por plaza no es el de los residentes [{}]", self.causa_auditada);
        let ajenos: Vec<u32> = self.estado.residentes.aedas.iter().filter(|a| self.estado.asentamientos.get(&u64::from(a.plaza)).is_none_or(|p| p.faccion != a.faccion)).map(|a| a.id).collect();
        assert!(ajenos.is_empty(), "los residentes {ajenos:?} no viven en una plaza de su Facción [{}]", self.causa_auditada);
        let sin_espera: Vec<u64> = self.estado.residentes_citas.keys().copied().filter(|p| !self.estado.residentes.espera_desde.contains_key(&(*p as u32))).collect();
        assert!(sin_espera.is_empty(), "las plazas {sin_espera:?} tienen cita de llegada sin esperar [{}]", self.causa_auditada);
        let saltos = self.saltos_en_planes();
        assert!(saltos.is_empty(), "un plan cambia de sitio sin viaje: {saltos:?} [{}]", self.causa_auditada);
        let ahora = self.huellas();
        if let Some(antes) = &self.huellas_auditadas {
            for clave in antes.keys().chain(ahora.keys()).collect::<BTreeSet<_>>() {
                let tocada = self.tr.tocados.contiene(clave.0, clave.1) || (clave.0 == Clase::Asentamiento && self.tr.tocados.contiene(Clase::Interior, clave.1));
                assert!(
                    antes.get(clave) == ahora.get(clave) || tocada,
                    "{:?} {} cambió sin quedar en el registro de cambios (falta `tocar` donde lo cambia): {} [{}]",
                    clave.0,
                    clave.1,
                    self.causa_auditada,
                    diferencia(antes.get(clave), ahora.get(clave))
                );
            }
        }
        self.huellas_auditadas = Some(ahora);
    }

    fn saltos_en_planes(&self) -> Vec<(&'static str, u64)> {
        let e = &self.estado;
        let ejercitos = e.ejercitos.values().map(|x| ("ejército", x.id, &x.plan));
        let flota = e.comercio.flota.iter().filter_map(|c| Some(("caravana", c.id, c.plan.as_ref()?)));
        let fundacion = e.fundacion.caravanas.iter().filter_map(|(&id, c)| if let crate::estado_fundacion::Situacion::Retornando(p) = &c.situacion { Some(("caravana de fundación", id, p)) } else { None });
        let aedas = e.aedas.iter().filter_map(|a| Some(("Aeda", u64::from(a.id), a.plan.as_ref()?)));
        ejercitos.chain(flota).chain(fundacion).chain(aedas).filter(|(_, _, p)| da_un_salto(p)).map(|(clase, id, _)| (clase, id)).collect()
    }

    pub fn fracciones_almacenadas(&self) -> Vec<String> {
        let e = &self.estado;
        let u = base::UNIDAD;
        let mut v = Vec::new();
        let mut carga = |donde: String, c: &comercio::Carga| {
            if let Some((r, n)) = c.iter().find(|(_, n)| **n % u != 0) {
                v.push(format!("{donde} lleva {n} de {}", r.nombre()));
            }
        };
        for c in e.ejercitos.values() {
            carga(format!("el carro de la columna {}", c.id), &c.columna.carga);
        }
        for h in e.militar.heroes.values() {
            carga(format!("el carro del héroe {}", h.heroe.id), &h.carro);
            carga(format!("el almacén personal del héroe {}", h.heroe.id), &h.almacen_personal);
            for (p, r) in &h.plazas_recordadas {
                carga(format!("lo que el héroe {} recuerda de la plaza {p}", h.heroe.id), &r.almacen);
            }
        }
        for c in &e.comercio.flota {
            carga(format!("la caravana {}", c.id), &c.contenido);
        }
        for (id, s) in &e.comercio.mercenarios.stock {
            carga(format!("las existencias del campamento {id}"), &s.stock);
        }
        let lineas = e.comercio.acuerdos.iter().flat_map(|a| a.lineas_a.iter().chain(&a.lineas_b).map(move |l| (a.id, l.cantidad_total, l.cantidad_entregada)));
        v.extend(lineas.filter(|&(_, t, d)| t % u != 0 || d % u != 0).map(|(id, t, d)| format!("el trueque {id} pacta {t} y lleva entregado {d}")));
        let ordenes = e.comercio.libro.ordenes.iter().chain(&e.comercio.libro.historial);
        v.extend(ordenes.filter(|o| o.cantidad % u != 0 || o.cantidad_cumplida % u != 0).map(|o| format!("la orden {} pide {} y lleva {}", o.id, o.cantidad, o.cantidad_cumplida)));
        let mut almacen = |donde: String, a: &asentamiento::Almacen| {
            let (cantidad, _, resto) = a.partes();
            if let Some(i) = (0..asentamiento::recurso::N).find(|&i| cantidad[i] % u != 0 || !(-u + 1..u).contains(&resto[i]) || cantidad[i] + resto[i] < 0) {
                v.push(format!("{donde} guarda {} de {} con un resto de {}", cantidad[i], asentamiento::recurso::TODOS[i].nombre(), resto[i]));
            }
        };
        for a in e.asentamientos.values() {
            almacen(format!("la plaza {}", a.id), &a.economia.almacen);
            a.economia.pueblos.iter().for_each(|p| almacen(format!("el pueblo {}", p.id), &p.almacen));
            a.economia.avanzadas.iter().for_each(|x| almacen(format!("la avanzada {}", x.id), &x.almacen));
        }
        e.combate.huerfanas.iter().for_each(|(id, x)| almacen(format!("la avanzada huérfana {id}"), &x.almacen));
        v
    }

    pub(super) fn rebasar_auditoria(&mut self) {
        if self.ajustes.auditar_cambios {
            if self.interiores.is_none() {
                self.seguir_interiores();
            }
            self.huellas_auditadas = Some(self.huellas());
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use base::{Plan, Vertice};

    #[test]
    fn un_salto_es_cambiar_de_sitio_en_el_mismo_instante() {
        let plan = |x: base::Mil, en: Instante| Plan::nuevo(1, vec![Vertice { p: Punto::new(0, 0), en: 0 }, Vertice { p: Punto::new(x, 0), en }]);
        assert!(da_un_salto(&plan(1_000, 0)));
        assert!(!da_un_salto(&plan(1_000, 1)));
        assert!(!da_un_salto(&plan(REDONDEO_DE_UN_INSTANTE, 0)));
    }
}
