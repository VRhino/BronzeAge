use crate::avenidas::BARRIO_CIVICO;
use crate::azar::{cos_sen_1000, hash, sorteo, sorteo_corto};
use crate::ciudad::{en_ventana, idx, Ciudad, CAMINO, CELDAS};
use crate::colocacion::Cand;
use crate::geom::{Celda, Huella, Rect, HUELLA_POR_DEFECTO};
use crate::relieve::{tope_de_distancia2, LLANO_DE_ANCLA_CM};
use crate::tipos::*;
use base::isqrt;

const RANURAS: u32 = 5;
const HILERAS_DEL_MERCADO: i32 = 14;
const HUELLA_DEL_PALACIO: Huella = Huella::new(4, 4);
const TOPE_DE_LA_CIUDAD_CAMINERA: i128 = 33;
const FONDO_DEL_BARRIO: i32 = 3;
const FONDO_DEL_MERCADO: i32 = 4;
const FONDO_DEL_POZO: i32 = 2;

type Vale<'a> = &'a dyn Fn(&Rect) -> bool;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Propuesta {
    pub ancla: Option<(Pedido, Colocacion)>,
    pub sitio: Colocacion,
}

impl Ciudad {
    pub fn proponer(&self, p: &Pedido, id_ancla: u32, opciones: &[OpcionAncla]) -> Option<Propuesta> {
        let relieve = self.relieve().filter(|_| p.categoria.tiene_barrio() && !p.rol.es_ancla());
        let en_llano = relieve.and_then(|r| {
            let mut c = self.clone();
            (0..CELDAS).filter(|&i| r.empinada(i)).for_each(|i| c.suelo.reservado[i] = true);
            c.proponer_en(p, id_ancla, opciones)
        });
        en_llano.or_else(|| self.proponer_en(p, id_ancla, opciones))
    }

    fn proponer_en(&self, p: &Pedido, id_ancla: u32, opciones: &[OpcionAncla]) -> Option<Propuesta> {
        let libre = self.sin_suelo_ajeno(p.categoria);
        let en_nucleo = |sitio| Propuesta { ancla: None, sitio };
        if p.rol.es_ancla() {
            return libre.sitio_del_mercado(p).map(en_nucleo);
        }
        if !p.categoria.tiene_barrio() {
            let civico = if p.categoria == Categoria::Civico { libre.sitio_civico(p) } else { None };
            return civico.or_else(|| libre.siguiente_sitio(p)).map(en_nucleo);
        }
        let campo = libre.suelo.campo(libre.params().cap_corredor_urbano);
        let afines = libre.mapa_de_afines(p);
        let muro = libre.interior_de_recinto();
        let dentro = |r: &Rect| muro.as_ref().is_none_or(|d| r.celdas().all(|x| idx(x).is_some_and(|i| d[i])));
        let mia = |r: &Rect| libre.en_mi_orilla(r);
        let cualquiera = |_: &Rect| true;
        let mut anclas: Vec<&Pieza> = libre.piezas().iter().filter(|a| a.rol.es_ancla() && a.categoria == p.categoria).collect();
        anclas.sort_by_key(|a| (libre.lejania(p.perfil, &a.rect), a.id));
        let sale_a_la_calle = |c: &Ciudad, s: &Cand| s.nivel <= 1 || c.suelo.corredor(&s.rect, c.params().cap_corredor_urbano).is_some();
        let en_hilera = |fondo: i32, a_calle: bool, vale: Vale| {
            anclas
                .iter()
                .find_map(|a| libre.atraccion_dura(&a.rect, p, &afines, &campo, fondo).into_iter().find(|s| vale(&s.rect) && (!a_calle || s.nivel <= 1) && sale_a_la_calle(&libre, s)))
                .map(|s| en_nucleo(s.colocacion()))
        };
        let brota = |vale: Vale| {
            let (op, sitio) = libre.rama(&Pedido { id: id_ancla, ..*p }, opciones, FONDO_DEL_BARRIO, libre.params().porcentaje_libre_del_nucleo, vale)?;
            let ancla = Pedido { id: id_ancla, tipo: op.tipo, rol: Rol::AnclaSaturacion, huella: op.huella, ..*p };
            let mut con = libre.clone();
            con.colocar(&ancla, sitio).ok()?;
            let campo = con.suelo.campo(con.params().cap_corredor_urbano);
            let nucleo = con.atraccion_dura(&sitio.rect, p, &afines, &campo, con.params().fondo_manzana);
            nucleo.iter().find(|s| vale(&s.rect) && sale_a_la_calle(&con, s)).map(|s| Propuesta { ancla: Some((ancla, sitio)), sitio: s.colocacion() })
        };
        let hileras = (libre.params().fondo_manzana + 1)..=if p.categoria == Categoria::Mercado { HILERAS_DEL_MERCADO } else { libre.params().hileras_maximas };
        let nucleo = libre.params().fondo_manzana;
        let amurallada = muro.is_some();
        en_hilera(nucleo, false, &dentro)
            .or_else(|| if amurallada { brota(&|r| dentro(r) && mia(r)).or_else(|| brota(&dentro)) } else { None })
            .or_else(|| hileras.clone().find_map(|f| en_hilera(f, true, &dentro)))
            .or_else(|| if amurallada { en_hilera(nucleo, false, &mia).or_else(|| en_hilera(nucleo, false, &cualquiera)) } else { None })
            .or_else(|| brota(&mia))
            .or_else(|| brota(&cualquiera))
            .or_else(|| hileras.clone().find_map(|f| en_hilera(f, false, &cualquiera)))
    }

    pub fn construir(&mut self, p: &Pedido, id_ancla: u32, opciones: &[OpcionAncla]) -> Option<Propuesta> {
        let propuesta = self.proponer(p, id_ancla, opciones)?;
        if let Some((ancla, sitio)) = &propuesta.ancla {
            self.colocar(ancla, *sitio).ok()?;
        }
        self.colocar(p, propuesta.sitio).ok()?;
        Some(propuesta)
    }

    fn sin_suelo_ajeno(&self, cat: Categoria) -> Ciudad {
        let mut c = self.clone();
        for i in self.suelo_reservado_a_otros(cat).iter().flat_map(Rect::celdas).filter_map(idx) {
            c.suelo.reservado[i] = true;
        }
        c
    }

    fn en_mi_orilla(&self, r: &Rect) -> bool {
        self.agua().is_none_or(|a| idx(Celda::new(r.col, r.row)).is_none_or(|i| !a.otra_orilla[i]))
    }

    fn lejania(&self, perfil: Perfil, r: &Rect) -> i128 {
        let (x, y) = ((2 * r.col + r.ancho).abs() as i128, (2 * r.row + r.alto).abs() as i128);
        let (a_lo_largo, a_lo_ancho) = if self.lado_civico().hacia().0 == 0 { (x, y) } else { (y, x) };
        if self.agua().is_some_and(|a| a.es_mar()) {
            let costera = |a: i128, c: i128| isqrt(a * a * 14_000 + c * c * 100_000 / 14);
            return match perfil {
                Perfil::Gremial => {
                    let (a, c) = (a_lo_largo * 14 / 10, a_lo_ancho * 10 / 14);
                    88 * a.max(c) + a + c
                }
                Perfil::Caminera => costera(a_lo_largo * 12 / 10, a_lo_ancho * 9 / 10),
                _ => costera(a_lo_largo, a_lo_ancho),
            };
        }
        match perfil {
            Perfil::Caminera => isqrt(a_lo_largo * a_lo_largo * 100_000 / 32 + a_lo_ancho * a_lo_ancho * 12_000) + if a_lo_largo > 2 * TOPE_DE_LA_CIUDAD_CAMINERA { 1_000_000 } else { 0 },
            Perfil::Gremial => 88 * a_lo_largo.max(a_lo_ancho) + a_lo_largo + a_lo_ancho,
            _ => isqrt((x * x + y * y) * 10_000),
        }
    }

    fn sitio_del_mercado(&self, p: &Pedido) -> Option<Colocacion> {
        let opcion = [OpcionAncla { tipo: p.tipo, huella: p.huella }];
        let junto_a_la_calle_mayor = |r: &Rect| r.ensanchado(4).celdas().filter_map(idx).any(|i| self.suelo.red[i] == CAMINO);
        let busca = |porcentaje: i32, vale: Vale| self.rama(p, &opcion, FONDO_DEL_MERCADO, porcentaje, vale).map(|(_, sitio)| sitio);
        busca(80, &|r| self.en_mi_orilla(r) && junto_a_la_calle_mayor(r))
            .or_else(|| busca(80, &junto_a_la_calle_mayor))
            .or_else(|| busca(80, &|r| self.en_mi_orilla(r)))
            .or_else(|| [80, 50, 25, 0].into_iter().find_map(|n| busca(n, &|_| true)))
            .or_else(|| self.siguiente_sitio(&Pedido { categoria: Categoria::Generico, rol: Rol::Normal, ..*p }))
    }

    fn sitio_civico(&self, p: &Pedido) -> Option<Colocacion> {
        if !self.es_ciudad() {
            return None;
        }
        let (zona, plaza, cu) = (self.desde_el_centro(BARRIO_CIVICO)?, self.plaza_mayor()?, self.centro()?.rect.ensanchado(1));
        let cabe = |r: &Rect| r.celdas().all(|x| zona.contiene(x)) && self.suelo.rect_libre(r) && !r.solapa(&cu);
        let en = |h: Huella| zona.celdas().map(move |c| Rect::new(c.col, c.row, h.ancho, h.alto)).filter(cabe);
        let hay_palacio = self.piezas().iter().any(|q| q.categoria == Categoria::Civico && (q.rect.ancho, q.rect.alto) == (HUELLA_DEL_PALACIO.ancho, HUELLA_DEL_PALACIO.alto));
        let palacios: Vec<Rect> = if hay_palacio || p.huella == HUELLA_DEL_PALACIO { Vec::new() } else { en(HUELLA_DEL_PALACIO).collect() };
        let deja_palacio = |r: &Rect| palacios.is_empty() || palacios.iter().any(|q| !q.solapa(&r.ensanchado(1)));
        let con_calle = |r: &Rect| self.suelo.tiene_frente(r) || self.suelo.corredor(r, self.params().cap_corredor_urbano).is_some();
        Self::orientaciones(p)
            .into_iter()
            .flat_map(|(h, rotado)| en(h).map(move |rect| Colocacion { rect, rotado }))
            .filter(|s| con_calle(&s.rect) && deja_palacio(&s.rect))
            .min_by_key(|s| (s.rect.hueco(&plaza), -s.rect.borde_compartido(&plaza), hash(self.semilla(), "civico", &[s.rect.col as i64, s.rect.row as i64, p.tipo as i64])))
    }

    fn rama(&self, p: &Pedido, opciones: &[OpcionAncla], fondo: i32, porcentaje_libre: i32, vale: Vale) -> Option<(OpcionAncla, Colocacion)> {
        let en_llano = self.relieve().and_then(|r| {
            let tope2 = tope_de_distancia2(self.piezas().len());
            [LLANO_DE_ANCLA_CM, 2 * LLANO_DE_ANCLA_CM].into_iter().find_map(|cm| {
                let llano = |q: &Rect| {
                    let alrededor = q.ensanchado(2);
                    q.ancho * q.alto == 1 || r.desnivel(&alrededor) <= cm * alrededor.ancho.max(alrededor.alto)
                };
                let cerca = |q: &Rect| {
                    let (x, y) = (i64::from(q.col + q.ancho / 2), i64::from(q.row + q.alto / 2));
                    x * x + y * y <= tope2
                };
                self.rama_en(p, opciones, fondo, porcentaje_libre, &|q: &Rect| vale(q) && cerca(q) && llano(q))
            })
        });
        en_llano.or_else(|| self.rama_en(p, opciones, fondo, porcentaje_libre, vale))
    }

    fn rama_en(&self, p: &Pedido, opciones: &[OpcionAncla], fondo: i32, porcentaje_libre: i32, vale: Vale) -> Option<(OpcionAncla, Colocacion)> {
        let prm = self.params();
        let separacion = prm.separacion_seguridad_anclas + (p.perfil == Perfil::Nucleos) as i32;
        let mut semillas: Vec<&Pieza> = self.piezas().iter().filter(|a| a.rol.es_ancla()).collect();
        let gremio = p.perfil == Perfil::Gremial && matches!(p.categoria, Categoria::Industria | Categoria::Militar);
        semillas.sort_by_key(|a| (gremio && a.categoria != p.categoria, self.lejania(p.perfil, &a.rect), a.id));
        let campo = self.suelo.campo(prm.cap_corredor_urbano);
        let libre = |c: Celda| {
            let r = Rect::new(c.col, c.row, 1, 1);
            self.suelo.rect_libre(&r) && vale(&r)
        };
        let admite = |q: &Rect, fondo: i32| {
            let nucleo = q.ensanchado(fondo);
            en_ventana(q, 1)
                && self.suelo.rect_libre(q)
                && vale(q)
                && semillas.iter().all(|o| q.hueco(&o.rect) >= separacion)
                && nucleo.celdas().filter(|&c| libre(c)).count() * 100 >= (porcentaje_libre * nucleo.ancho * nucleo.alto).unsigned_abs() as usize
                && (self.suelo.tiene_frente(q) || q.adyacentes().into_iter().filter_map(idx).any(|i| campo[i] > 0))
        };
        let rotacion = sorteo_corto(self.semilla(), "rotacion-eje", &[], 72) as i32;
        let primera = usize::try_from(sorteo(self.semilla(), "tipo-ancla", &[semillas.len() as i64], opciones.len().max(1) as u64)).expect("es menor que las opciones");
        (0..opciones.len()).map(|j| opciones[(primera + j) % opciones.len()]).find_map(|op| {
            let fondo = if op.huella == HUELLA_POR_DEFECTO { FONDO_DEL_POZO } else { fondo };
            let mut mejor: Option<((bool, i128), Colocacion)> = None;
            for s in &semillas {
                let mut ranuras: [u32; RANURAS as usize] = [0, 1, 2, 3, 4];
                for i in (1..RANURAS).rev() {
                    ranuras.swap(i as usize, sorteo_corto(self.semilla(), "ranura", &[s.id as i64, i as i64], i + 1) as usize);
                }
                let giro = sorteo_corto(self.semilla(), "giro", &[s.id as i64], 72) as i32;
                let girada = sorteo(self.semilla(), "orientacion-ancla", &[s.id as i64, semillas.len() as i64], 2) == 1;
                let mut hechas = [false; RANURAS as usize];
                for r in prm.separacion_minima_anclas..=3 * prm.separacion_minima_anclas {
                    for k in ranuras {
                        if hechas[k as usize] {
                            continue;
                        }
                        let hacia = cos_sen_1000(-90 + rotacion + giro + 72 * k as i32);
                        let sitio = [girada, !girada].into_iter().filter(|&g| !g || !op.huella.es_cuadrada()).map(|rotado| Colocacion { rect: a_distancia(&s.rect, hacia, r, if rotado { op.huella.girada() } else { op.huella }), rotado }).find(|c| admite(&c.rect, fondo));
                        let Some(sitio) = sitio else { continue };
                        if p.perfil == Perfil::Nucleos {
                            return Some((op, sitio));
                        }
                        hechas[k as usize] = true;
                        let nota = (gremio && s.categoria != p.categoria, self.lejania(p.perfil, &sitio.rect));
                        if mejor.is_none_or(|m| nota < m.0) {
                            mejor = Some((nota, sitio));
                        }
                    }
                }
            }
            mejor.map(|(_, sitio)| (op, sitio))
        })
    }
}

fn a_distancia(desde: &Rect, hacia: (i32, i32), celdas: i32, h: Huella) -> Rect {
    let en = |inicio: i32, lado: i32, eje: i32, propio: i32| {
        ((2 * inicio + lado) * 500 + eje * celdas - propio * 500 + 500).div_euclid(1000)
    };
    Rect::new(en(desde.col, desde.ancho, hacia.0, h.ancho), en(desde.row, desde.alto, hacia.1, h.alto), h.ancho, h.alto)
}
