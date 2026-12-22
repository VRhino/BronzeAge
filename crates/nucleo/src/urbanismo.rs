use asentamiento::asentamiento::{Gratuito, Sitios, Urbano};
use asentamiento::catalogo::{Tipo, TIPOS};
use asentamiento::datos::bloque_de;
use asentamiento::edificio::Fuente;
use base::Punto;
use std::collections::BTreeMap;
use trazado::{fusionar_celdas, radio_ciudad, Ancla, Categoria, CeldaMuro, ClaseCelda, Ciudad, Colocacion, EntradaFundacion, Huella, OpcionAncla, Parametros, ParametrosMuralla, Pedido, Perfil, Recinto, Rect, RectLocal, Rol, TipoPieza, CELDA_UL};

pub const DOC_TRAZADO: &str = include_str!("../../../Docs/Mechanics/Trazado_Urbano.md");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clase {
    pub categoria: Categoria,
    pub rol: Rol,
    pub rota: bool,
}

#[derive(Debug)]
pub struct Urbanismo {
    defecto: Huella,
    por_tipo: BTreeMap<Tipo, Huella>,
    forma_puesto: BTreeMap<u8, Huella>,
    puestos_por_nivel: BTreeMap<u8, Vec<u8>>,
    granja: Vec<Huella>,
    radio: (i32, i32, [i32; 5]),
    gate_industria: u32,
    gate_militar: u32,
    trazado: Parametros,
    campamento: (i32, u8),
}

fn huella_de(v: &serde_json::Value) -> Huella {
    let n = |k: &str| v[k].as_i64().unwrap_or_else(|| panic!("falta «{k}» en una huella")) as i32;
    Huella::new(n("ancho"), n("alto"))
}

impl Urbanismo {
    pub fn cargar(eco: &asentamiento::Reglas) -> Self {
        let b = |n: &str| bloque_de(DOC_TRAZADO, n).unwrap_or_else(|e| panic!("{e}"));
        let defecto = huella_de(&b("EDIFICIO_TAMANO_POR_DEFECTO"));
        let por_tipo = b("EDIFICIO_TAMANO")
            .as_object()
            .expect("EDIFICIO_TAMANO es un objeto")
            .iter()
            .map(|(k, v)| (Tipo::desde_nombre(k).unwrap_or_else(|| panic!("tipo «{k}» en EDIFICIO_TAMANO")), huella_de(v)))
            .collect();
        let forma_puesto = b("PUESTO_MERCADO_FORMA").as_object().expect("objeto").iter().map(|(k, v)| (k.parse().expect("forma numérica"), huella_de(v))).collect();
        let puestos_por_nivel = b("MERCADO_PUESTOS_POR_NIVEL")
            .as_object()
            .expect("objeto")
            .iter()
            .map(|(k, v)| (k.parse().expect("nivel numérico"), v.as_array().expect("lista").iter().map(|f| f.as_u64().expect("forma") as u8).collect()))
            .collect();
        let granja = eco.catalogo.tipo(Tipo::Granja).niveles.iter().map(|n| n.tamano.map_or(defecto, |(a, h)| Huella::new(a, h))).collect();
        let rc = b("RADIO_CIUDAD");
        let ul = |v: &serde_json::Value| v.as_i64().expect("RADIO_CIUDAD en unidades locales enteras") as i32;
        let topes: Vec<i32> = rc["maximoPorNivel"].as_array().expect("maximoPorNivel es una lista").iter().map(ul).collect();
        let radio = (ul(&rc["inicial"]), ul(&rc["crecimientoPorEdificio"]), topes.try_into().expect("maximoPorNivel: un tope por nivel 1-5"));
        let t = b("TRAZADO");
        let entero = |k: &str| t[k].as_i64().unwrap_or_else(|| panic!("falta «TRAZADO.{k}»"));
        let trazado = Parametros {
            largo_fila_min: entero("largoFilaMin") as i32,
            largo_fila_max: entero("largoFilaMax") as i32,
            radio_afueras_min_ul: entero("radioAfuerasMin") as i32,
            ancho_banda_afueras_ul: entero("anchoBandaAfueras") as i32,
            separacion_minima_anclas: entero("separacionMinimaAnclas") as i32,
            separacion_seguridad_anclas: entero("separacionSeguridadAnclas") as i32,
            ancho_calle: entero("anchoCalle") as i32,
            cap_corredor_urbano: entero("capCorredorUrbano") as u16,
            cap_corredor_afueras: entero("capCorredorAfueras") as u16,
            ..Parametros::default()
        };
        let layout = &militar::datos::bloque(militar::datos::CAMPAMENTOS, "MERCENARIOS")["layout"];
        let campamento = (
            layout["radioLocal"].as_i64().expect("MERCENARIOS.layout.radioLocal en unidades locales enteras") as i32,
            layout["nivelMercado"].as_u64().expect("MERCENARIOS.layout.nivelMercado") as u8,
        );
        Self { defecto, por_tipo, forma_puesto, puestos_por_nivel, granja, radio, gate_industria: eco.construccion.necesidades.nivel_gate_anclas_industria, gate_militar: eco.construccion.necesidades.nivel_gate_anclas_militar, trazado, campamento }
    }

    pub fn huella(&self, tipo: Tipo, nivel_interno: u8) -> Huella {
        match tipo {
            Tipo::Granja if !self.granja.is_empty() => self.granja[(nivel_interno.max(1) as usize - 1).min(self.granja.len() - 1)],
            Tipo::PuestoMercado => self.forma_puesto.get(&nivel_interno).copied().unwrap_or(self.defecto),
            _ => self.por_tipo.get(&tipo).copied().unwrap_or(self.defecto),
        }
    }

    pub fn puestos(&self, nivel_mercado: u8) -> &[u8] {
        self.puestos_por_nivel.get(&nivel_mercado).map_or(&[], Vec::as_slice)
    }

    pub fn clase(&self, tipo: Tipo) -> Option<Clase> {
        use Categoria::*;
        let (categoria, rol, rota) = match tipo {
            Tipo::CentroUrbano => (Residencial, Rol::Centro, false),
            Tipo::Granja => (Afueras, Rol::Normal, false),
            Tipo::Corral => (Afueras, Rol::Normal, true),
            Tipo::Palacio | Tipo::Almacen | Tipo::Granero | Tipo::Lenera | Tipo::Taberna | Tipo::SalaConsejo | Tipo::Tesoro => (Generico, Rol::Normal, true),
            Tipo::Vivienda => (Residencial, Rol::Normal, true),
            Tipo::Fundicion | Tipo::Curtiduria | Tipo::Armeria | Tipo::GranFundicion | Tipo::Maravilla => (Industria, Rol::Normal, true),
            Tipo::Molino | Tipo::Horno | Tipo::Quesera | Tipo::Bodega | Tipo::Prensa => (Industria, Rol::Normal, true),
            Tipo::Estatua => (Residencial, Rol::Normal, true),
            Tipo::Barracon | Tipo::GaleriaDeTiro | Tipo::Caballerizas | Tipo::Carpinteria => (Militar, Rol::Normal, true),
            Tipo::Mercado => (Mercado, Rol::AnclaPrimaria, true),
            Tipo::PuestoMercado | Tipo::AlbergueCaravanas => (Mercado, Rol::Normal, true),
            Tipo::Plaza | Tipo::Pozo | Tipo::Parque => (Residencial, Rol::AnclaSaturacion, true),
            Tipo::PlazaDeArmas => (Militar, Rol::AnclaSaturacion, true),
            Tipo::PatioDeGremios => (Industria, Rol::AnclaSaturacion, true),
            Tipo::Cantera | Tipo::Mina | Tipo::MinaCobre | Tipo::MinaEstano | Tipo::MinaHierro => return None,
        };
        Some(Clase { categoria, rol, rota })
    }

    fn nivel_para_anclas(&self, c: Categoria, nivel: u32, gate: u8) -> u8 {
        let n = nivel.min(255) as u8;
        if c == Categoria::Industria && nivel >= self.gate_industria || c == Categoria::Militar && nivel >= self.gate_militar {
            n.max(gate)
        } else {
            n
        }
    }

    fn opciones_ancla(&self, c: Categoria) -> Vec<OpcionAncla> {
        let tipos: &[Tipo] = match c {
            Categoria::Residencial => &[Tipo::Plaza, Tipo::Pozo, Tipo::Parque],
            Categoria::Militar => &[Tipo::PlazaDeArmas],
            Categoria::Industria => &[Tipo::PatioDeGremios],
            _ => &[],
        };
        tipos.iter().map(|&t| OpcionAncla { tipo: tipo_a_u16(t), huella: self.huella(t, 1) }).collect()
    }

    pub fn parametros(&self, eco: &asentamiento::Reglas) -> Parametros {
        let (radio_inicial_ul, crecimiento_por_edificio_ul, maximo_por_nivel_ul) = self.radio;
        Parametros {
            nivel_gate_anclas: eco.construccion.necesidades.nivel_gate_anclas as u8,
            viviendas_iniciales: eco.viviendas_iniciales,
            radio_inicial_ul,
            crecimiento_por_edificio_ul,
            maximo_por_nivel_ul,
            ..self.trazado
        }
    }
}

pub(crate) fn tipo_a_u16(t: Tipo) -> u16 {
    t as u8 as u16
}

fn perfil_de(nombre: &str) -> Option<Perfil> {
    Some(match nombre {
        "nucleos" => Perfil::Nucleos,
        "caminera" => Perfil::Caminera,
        "compacta" => Perfil::Compacta,
        "gremial" => Perfil::Gremial,
        _ => return None,
    })
}

pub fn semilla_de_ciudad(semilla_nucleo: u64, id_plaza: u64) -> u64 {
    trazado::hash(semilla_nucleo, "ciudad", &[id_plaza as i64])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Consulta {
    Cabe(Tipo),
    Mudar(u32, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Clave {
    rev: u32,
    radio: i32,
    siguiente_id: u32,
    gate_abierto: bool,
    perfil: Perfil,
}

#[derive(Clone, Debug, Default)]
struct Cache {
    filas: Vec<(Consulta, Clave, bool)>,
}

impl Cache {
    fn buscar(&self, c: Consulta, k: Clave) -> Option<bool> {
        self.filas.iter().find(|(q, kq, _)| *q == c && *kq == k).map(|&(_, _, r)| r)
    }
    fn poner(&mut self, c: Consulta, k: Clave, r: bool) {
        match self.filas.iter_mut().find(|(q, ..)| *q == c) {
            Some(f) => *f = (c, k, r),
            None => self.filas.push((c, k, r)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Urbe {
    ciudad: Ciudad,
    rev: u32,
    cache: Cache,
}

impl PartialEq for Urbe {
    fn eq(&self, o: &Self) -> bool {
        self.ciudad == o.ciudad
    }
}
impl Eq for Urbe {}

impl Urbe {
    pub fn fundar(reglas: &crate::ReglasEconomia, semilla_nucleo: u64, id_plaza: u64) -> Self {
        let (eco, urb) = (&reglas.datos, &reglas.urbanismo);
        let semilla = semilla_de_ciudad(semilla_nucleo, id_plaza);
        let pieza = |t: Tipo| TipoPieza { tipo: tipo_a_u16(t), huella: urb.huella(t, 1) };
        let entrada = EntradaFundacion {
            semilla,
            params: urb.parametros(eco),
            perfil: Perfil::por_tradicion(semilla),
            primer_id: 0,
            centro: pieza(Tipo::CentroUrbano),
            vivienda: pieza(Tipo::Vivienda),
            granja: pieza(Tipo::Granja),
        };
        Self::desde_ciudad(Ciudad::fundar(&entrada))
    }

    pub fn desde_ciudad(ciudad: Ciudad) -> Self {
        Self { ciudad, rev: 0, cache: Cache::default() }
    }

    pub fn ciudad(&self) -> &Ciudad {
        &self.ciudad
    }

    pub fn set_recintos(&mut self, recintos: Vec<Recinto>) {
        self.ciudad.set_recintos(recintos);
        self.rev += 1;
    }

    pub fn reclasificar_torres(&self, celdas: &mut [CeldaMuro], nivel: u8, p: &ParametrosMuralla) {
        if let Some(interior) = trazado::interior_de(&self.ciudad, celdas) {
            trazado::marcar_torres(celdas, &interior, p, nivel);
        }
    }

    pub fn quitar(&mut self, id: u32) {
        if self.ciudad.quitar(id) {
            self.rev += 1;
        }
    }

    fn perfil(&self, u: &Urbano) -> Perfil {
        u.perfil.and_then(perfil_de).unwrap_or_else(|| self.ciudad.perfil_por_tradicion())
    }

    fn clave(&self, urb: &Urbanismo, u: &Urbano, clase: Option<Clase>) -> Clave {
        let prm = self.ciudad.params();
        let mut radio = radio_ciudad(prm, u.completados, u.nivel.min(255) as u8);
        let crea_ancla = clase.is_some_and(|c| c.rol == Rol::Normal && c.categoria.tiene_barrio() && c.categoria != Categoria::Mercado);
        if clase.is_none_or(|c| c.categoria == Categoria::Afueras) {
            radio = radio.max(prm.radio_afueras_min_ul + prm.ancho_banda_afueras_ul);
        }
        Clave {
            rev: self.rev,
            radio,
            siguiente_id: if crea_ancla { u.siguiente_id } else { 0 },
            gate_abierto: crea_ancla && clase.is_some_and(|c| urb.nivel_para_anclas(c.categoria, u.nivel_operativo, prm.nivel_gate_anclas) >= prm.nivel_gate_anclas),
            perfil: self.perfil(u),
        }
    }

    pub fn falta_nivel(&self, urb: &Urbanismo, tipo: Tipo, u: &Urbano) -> bool {
        urb.clase(tipo).is_some_and(|c| c.rol == Rol::Normal && c.categoria.tiene_barrio() && !urb.opciones_ancla(c.categoria).is_empty() && !self.clave(urb, u, Some(c)).gate_abierto)
    }

    fn pedido(urb: &Urbanismo, c: Clase, id: u32, tipo: Tipo, nivel_interno: u8, k: &Clave) -> Pedido {
        Pedido { id, tipo: tipo_a_u16(tipo), categoria: c.categoria, rol: c.rol, huella: urb.huella(tipo, nivel_interno), permitir_rotacion: c.rota, perfil: k.perfil, radio_ul: k.radio }
    }

    pub fn proponer(&mut self, urb: &Urbanismo, tipo: Tipo, u: &Urbano, ids: &mut u32) -> (bool, Vec<Gratuito>) {
        let Some(clase) = urb.clase(tipo) else { return (true, vec![]) };
        if clase.rol == Rol::Centro {
            return (false, vec![]);
        }
        let u = Urbano { siguiente_id: *ids, ..*u };
        let k = self.clave(urb, &u, Some(clase));
        if let Some(r) = self.cache.buscar(Consulta::Cabe(tipo), k) {
            return (r, vec![]);
        }
        let ped = Self::pedido(urb, clase, *ids, tipo, 1, &k);
        let mut anclas = vec![];
        if clase.rol == Rol::Normal && clase.categoria.tiene_barrio() {
            let antes = self.ciudad.piezas().to_vec();
            if let Ancla::Creada(a) = self.ciudad.asegurar_ancla_para(&ped, *ids, urb.nivel_para_anclas(clase.categoria, u.nivel_operativo, self.ciudad.params().nivel_gate_anclas), &urb.opciones_ancla(clase.categoria)) {
                anclas.push(Gratuito { id: a, tipo: TIPOS[self.ciudad.pieza(a).expect("recién creada").tipo as usize], nivel_interno: 1 });
                *ids += 1;
            }
            if self.ciudad.piezas() != antes.as_slice() {
                self.rev += 1;
            }
        }
        let cabe = self.ciudad.siguiente_sitio(&ped).is_some();
        let k = self.clave(urb, &Urbano { siguiente_id: *ids, ..u }, Some(clase));
        self.cache.poner(Consulta::Cabe(tipo), k, cabe);
        (cabe, anclas)
    }

    pub fn tomar(&mut self, urb: &Urbanismo, id: u32, tipo: Tipo, u: &Urbano, ids: &mut u32) -> Option<Vec<Gratuito>> {
        let Some(clase) = urb.clase(tipo) else { return Some(vec![]) };
        let k = self.clave(urb, u, Some(clase));
        let ped = Self::pedido(urb, clase, id, tipo, 1, &k);
        let (mut gratuitos, mut sig) = (vec![], *ids);
        if clase.rol == Rol::Normal && clase.categoria.tiene_barrio() {
            let mut copia = self.ciudad.clone();
            if let Ancla::Creada(a) = copia.asegurar_ancla_para(&ped, sig, urb.nivel_para_anclas(clase.categoria, u.nivel_operativo, copia.params().nivel_gate_anclas), &urb.opciones_ancla(clase.categoria)) {
                gratuitos.push(Gratuito { id: a, tipo: TIPOS[copia.pieza(a)?.tipo as usize], nivel_interno: 1 });
                sig += 1;
            }
            copia.colocar_siguiente(&ped)?;
            self.ciudad = copia;
        } else {
            self.ciudad.colocar_siguiente(&ped)?;
        }
        self.rev += 1;
        *ids = sig;
        Some(gratuitos)
    }

    pub fn puestos(&mut self, urb: &Urbanismo, nivel_mercado: u8, u: &Urbano, ids: &mut u32) -> Vec<Gratuito> {
        let clase = urb.clase(Tipo::PuestoMercado).expect("el puesto del Mercado está en la rejilla");
        let k = self.clave(urb, u, Some(clase));
        let mut puestos = vec![];
        for &forma in urb.puestos(nivel_mercado) {
            let ped = Self::pedido(urb, clase, *ids, Tipo::PuestoMercado, forma, &k);
            if self.ciudad.colocar_siguiente(&ped).is_some() {
                self.rev += 1;
                puestos.push(Gratuito { id: *ids, tipo: Tipo::PuestoMercado, nivel_interno: forma });
                *ids += 1;
            }
        }
        puestos
    }

    fn huella_nueva(&self, urb: &Urbanismo, id: u32, tipo: Tipo, nivel: u8) -> Option<Huella> {
        if tipo != Tipo::Granja {
            return None;
        }
        let r = self.ciudad.pieza(id)?.rect;
        let h = urb.huella(tipo, nivel);
        ((r.ancho, r.alto) != (h.ancho, h.alto)).then_some(h)
    }

    pub fn hueco_al_mejorar(&mut self, urb: &Urbanismo, id: u32, tipo: Tipo, nivel: u8, u: &Urbano) -> bool {
        let Some(h) = self.huella_nueva(urb, id, tipo, nivel) else { return true };
        let k = self.clave(urb, u, None);
        if let Some(r) = self.cache.buscar(Consulta::Mudar(id, nivel), k) {
            return r;
        }
        let cabe = self.ciudad.reubicar_por_tamano(id, h, k.perfil, k.radio).is_some();
        self.cache.poner(Consulta::Mudar(id, nivel), k, cabe);
        cabe
    }

    pub fn reubicar(&mut self, urb: &Urbanismo, id: u32, tipo: Tipo, nivel: u8, u: &Urbano) -> bool {
        let Some(h) = self.huella_nueva(urb, id, tipo, nivel) else { return true };
        let k = self.clave(urb, u, None);
        if self.cache.buscar(Consulta::Mudar(id, nivel), k) == Some(false) {
            return false;
        }
        match self.ciudad.reubicar_por_tamano(id, h, k.perfil, k.radio) {
            Some(sitio) => {
                self.ciudad.reubicar(id, sitio);
                self.rev += 1;
                true
            }
            None => {
                self.cache.poner(Consulta::Mudar(id, nivel), k, false);
                false
            }
        }
    }
}

pub struct SitiosUrbe<'a> {
    pub urbe: &'a mut Urbe,
    pub urbanismo: &'a Urbanismo,
}

impl Sitios for SitiosUrbe<'_> {
    fn proponer(&mut self, tipo: Tipo, u: &Urbano, ids: &mut u32, anclas: &mut Vec<Gratuito>) -> Option<Option<Fuente>> {
        if tipo.es_de_pueblo() || tipo == Tipo::Lenera {
            return None;
        }
        let (cabe, nuevas) = self.urbe.proponer(self.urbanismo, tipo, u, ids);
        anclas.extend(nuevas);
        cabe.then_some(None)
    }
    fn tomar(&mut self, id: u32, tipo: Tipo, _: Option<Fuente>, u: &Urbano, ids: &mut u32) -> Option<Vec<Gratuito>> {
        self.urbe.tomar(self.urbanismo, id, tipo, u, ids)
    }
    fn puestos_de_mercado(&mut self, nivel: u8, u: &Urbano, ids: &mut u32) -> Vec<Gratuito> {
        self.urbe.puestos(self.urbanismo, nivel, u, ids)
    }
    fn hueco_al_mejorar(&mut self, id: u32, tipo: Tipo, nivel: u8, u: &Urbano) -> bool {
        self.urbe.hueco_al_mejorar(self.urbanismo, id, tipo, nivel, u)
    }
    fn reubicar(&mut self, id: u32, tipo: Tipo, nivel: u8, u: &Urbano) -> bool {
        self.urbe.reubicar(self.urbanismo, id, tipo, nivel, u)
    }
    fn reclasificar_torres(&mut self, celdas: &mut [CeldaMuro], nivel: u8, p: &ParametrosMuralla) {
        self.urbe.reclasificar_torres(celdas, nivel, p);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PiezaVista {
    pub id: u32,
    pub tipo: Tipo,
    pub categoria: Categoria,
    pub rol: Rol,
    pub rect: RectLocal,
    pub centro: Punto,
    pub rotado: bool,
    pub ancla_llena: bool,
    pub semilla_saturada: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecintoVista {
    pub id: u32,
    pub nivel: u8,
    pub mejorando_a: Option<u8>,
    pub muros: Vec<RectLocal>,
    pub torres: Vec<RectLocal>,
    pub puertas: Vec<RectLocal>,
    pub planificadas: Vec<RectLocal>,
}

fn vista_de_recintos(recintos: &[asentamiento::recintos::Recinto]) -> Vec<RecintoVista> {
    let celdas = |cs: &[CeldaMuro], clase: ClaseCelda| fusionar_celdas(&cs.iter().filter(|c| c.clase == clase).map(|c| c.celda).collect::<Vec<_>>());
    recintos
        .iter()
        .map(|r| {
            let (en_pie, por_levantar) = r.celdas.split_at(r.levantadas());
            RecintoVista {
                id: r.id,
                nivel: r.nivel,
                mejorando_a: r.mejora.map(|m| m.nivel),
                muros: celdas(en_pie, ClaseCelda::Muro),
                torres: celdas(en_pie, ClaseCelda::Torre),
                puertas: celdas(en_pie, ClaseCelda::Puerta),
                planificadas: fusionar_celdas(&por_levantar.iter().map(|c| c.celda).collect::<Vec<_>>()),
            }
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VistaCiudad {
    pub radio_ul: i32,
    pub piezas: Vec<PiezaVista>,
    pub calles: Vec<RectLocal>,
    pub caminos: Vec<RectLocal>,
    pub murallas: Vec<RecintoVista>,
}

impl Urbe {
    pub fn vista(&self, radio_ul: i32, recintos: &[asentamiento::recintos::Recinto]) -> VistaCiudad {
        let piezas = self
            .ciudad
            .piezas()
            .iter()
            .map(|p| PiezaVista {
                id: p.id,
                tipo: TIPOS[p.tipo as usize],
                categoria: p.categoria,
                rol: p.rol,
                rect: RectLocal { x: p.rect.col * CELDA_UL, y: p.rect.row * CELDA_UL, ancho: p.rect.ancho * CELDA_UL, alto: p.rect.alto * CELDA_UL },
                centro: p.posicion(),
                rotado: p.rotado,
                ancla_llena: p.ancla_llena,
                semilla_saturada: p.semilla_saturada,
            })
            .collect();
        VistaCiudad { radio_ul, piezas, calles: self.ciudad.calles_rectangulos(), caminos: self.ciudad.caminos_rectangulos(), murallas: vista_de_recintos(recintos) }
    }

    pub fn radio_ul(&self, u: &Urbano) -> i32 {
        radio_ciudad(self.ciudad.params(), u.completados, u.nivel.min(255) as u8)
    }
}

const RADIO_MINIMO_DE_PUEBLO_UL: i32 = 8;

fn radio_que_ocupan(piezas: &[PiezaVista]) -> i32 {
    let esquinas = piezas.iter().flat_map(|p| [(p.rect.x, p.rect.y), (p.rect.x + p.rect.ancho, p.rect.y), (p.rect.x, p.rect.y + p.rect.alto), (p.rect.x + p.rect.ancho, p.rect.y + p.rect.alto)]);
    let d2 = esquinas.map(|(x, y)| x as i128 * x as i128 + y as i128 * y as i128).max().unwrap_or(0);
    let r = base::isqrt(d2);
    (if r * r < d2 { r + 1 } else { r }) as i32
}

pub fn planta_de_pueblo(reglas: &crate::ReglasEconomia, semilla_nucleo: u64, id_pueblo: u64, extractor: Tipo, aldea: Option<(u32, u32)>) -> VistaCiudad {
    let urb = &reglas.urbanismo;
    let semilla = trazado::hash(semilla_nucleo, "pueblo", &[id_pueblo as i64]);
    let perfil = Perfil::por_tradicion(semilla);
    let base = urb.parametros(&reglas.datos);
    let casas = reglas.datos.pueblos.casas_de_la_planta as usize;
    let (granjas, corrales) = aldea.map_or((0, 0), |(g, c)| if extractor == Tipo::Corral { (g as usize, c.saturating_sub(1) as usize) } else { (g.saturating_sub(1) as usize, c as usize) });
    let resto: Vec<(Tipo, Categoria)> = std::iter::repeat_n((Tipo::Vivienda, Categoria::Residencial), casas)
        .chain([(Tipo::Almacen, Categoria::Generico), (Tipo::Corral, Categoria::Afueras)])
        .chain(std::iter::repeat_n((Tipo::Granja, Categoria::Afueras), granjas))
        .chain(std::iter::repeat_n((Tipo::Corral, Categoria::Afueras), corrales))
        .collect();
    let trazar = |radio_ul: i32| {
        let params = Parametros { radio_inicial_ul: radio_ul, radio_afueras_min_ul: radio_ul / 2, ancho_banda_afueras_ul: radio_ul / 2, ..base };
        let pedido = |id: u32, tipo: Tipo, categoria: Categoria, rol: Rol| Pedido { id, tipo: tipo_a_u16(tipo), categoria, rol, huella: urb.huella(tipo, 1), permitir_rotacion: true, perfil, radio_ul };
        let mut ciudad = Ciudad::vacia(semilla, params);
        let ancla = pedido(0, extractor, Categoria::Residencial, Rol::Centro);
        ciudad.colocar(&ancla, Colocacion { rect: Rect::desde_centro(Punto::new(0, 0), ancla.huella), rotado: false }).expect("la planta vacía admite su ancla");
        let todas = resto.iter().enumerate().all(|(id, &(tipo, categoria))| ciudad.colocar_siguiente(&pedido(id as u32 + 1, tipo, categoria, Rol::Normal)).is_some());
        todas.then(|| {
            let mut vista = Urbe::desde_ciudad(ciudad).vista(radio_ul, &[]);
            vista.radio_ul = radio_ul.max(radio_que_ocupan(&vista.piezas));
            vista
        })
    };
    let tope = base.maximo_por_nivel_ul[4];
    (RADIO_MINIMO_DE_PUEBLO_UL..=tope).step_by(base.crecimiento_por_edificio_ul as usize).find_map(trazar).expect("las piezas de un pueblo caben en una ciudad de nivel 5")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlantaCampamento {
    pub vista: VistaCiudad,
    pub muro: Vec<RectLocal>,
    pub puerta: Vec<RectLocal>,
}

pub fn planta_de_campamento(reglas: &crate::ReglasEconomia, semilla_nucleo: u64, campamento: u32, militar: Tipo, viviendas: usize) -> PlantaCampamento {
    let urb = &reglas.urbanismo;
    let semilla = trazado::hash(semilla_nucleo, "campamento", &[i64::from(campamento)]);
    let perfil = Perfil::por_tradicion(semilla);
    let (radio_ul, nivel_mercado) = urb.campamento;
    let params = Parametros { radio_inicial_ul: radio_ul, ..urb.parametros(&reglas.datos) };
    let mut ciudad = Ciudad::vacia(semilla, params);
    let mut ids = 0u32;
    let taberna = Pedido { id: 0, tipo: tipo_a_u16(Tipo::Taberna), categoria: Categoria::Residencial, rol: Rol::Centro, huella: urb.huella(Tipo::CentroUrbano, 1), permitir_rotacion: false, perfil, radio_ul };
    ciudad.colocar(&taberna, Colocacion { rect: Rect::desde_centro(Punto::new(0, 0), taberna.huella), rotado: false }).expect("la planta vacía admite su taberna");
    ids += 1;
    let colocar = |ciudad: &mut Ciudad, tipo: Tipo, nivel_interno: u8, ids: &mut u32| {
        let Some(c) = urb.clase(tipo) else { return };
        let pedido = |id| Pedido { id, tipo: tipo_a_u16(tipo), categoria: c.categoria, rol: c.rol, huella: urb.huella(tipo, nivel_interno), permitir_rotacion: c.rota, perfil, radio_ul };
        if c.rol == Rol::Normal && c.categoria.tiene_barrio() {
            if let Ancla::Creada(_) = ciudad.asegurar_ancla_para(&pedido(*ids), *ids, u8::MAX, &urb.opciones_ancla(c.categoria)) {
                *ids += 1;
            }
        }
        if ciudad.colocar_siguiente(&pedido(*ids)).is_some() {
            *ids += 1;
        }
    };
    colocar(&mut ciudad, Tipo::Mercado, 1, &mut ids);
    for &forma in urb.puestos(nivel_mercado) {
        colocar(&mut ciudad, Tipo::PuestoMercado, forma, &mut ids);
    }
    colocar(&mut ciudad, militar, 1, &mut ids);
    colocar(&mut ciudad, Tipo::Armeria, 1, &mut ids);
    for _ in 0..viviendas {
        colocar(&mut ciudad, Tipo::Vivienda, 1, &mut ids);
    }
    let mut vista = Urbe::desde_ciudad(ciudad).vista(radio_ul, &[]);
    vista.radio_ul = vista.radio_ul.max(radio_que_ocupan(&vista.piezas));
    let (muro, puerta) = empalizada_alrededor(vista.piezas.iter().map(|p| &p.rect).chain(&vista.calles));
    PlantaCampamento { vista, muro, puerta }
}

fn empalizada_alrededor<'a>(huellas: impl Iterator<Item = &'a RectLocal>) -> (Vec<RectLocal>, Vec<RectLocal>) {
    let t = CELDA_UL;
    let mut caja: Option<(i32, i32, i32, i32)> = None;
    for h in huellas {
        let (a, b, c, d) = (h.x.div_euclid(t), (h.x + h.ancho + t - 1).div_euclid(t), h.y.div_euclid(t), (h.y + h.alto + t - 1).div_euclid(t));
        caja = Some(caja.map_or((a, b, c, d), |(x0, x1, y0, y1)| (x0.min(a), x1.max(b), y0.min(c), y1.max(d))));
    }
    let Some((x0, x1, y0, y1)) = caja else { return (vec![], vec![]) };
    let (min_col, max_col, min_row, max_row) = (x0 - 2, x1 + 1, y0 - 2, y1 + 1);
    let centro = (min_col + max_col).div_euclid(2);
    let (mut muro, mut puerta) = (vec![], vec![]);
    for col in min_col..=max_col {
        for row in min_row..=max_row {
            if col != min_col && col != max_col && row != min_row && row != max_row {
                continue;
            }
            let celda = trazado::Celda { col, row };
            if row == max_row && (col == centro || col == centro + 1) { puerta.push(celda) } else { muro.push(celda) }
        }
    }
    (fusionar_celdas(&muro), fusionar_celdas(&puerta))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::ReglasEconomia;

    #[test]
    fn a_la_vivienda_le_falta_nivel_solo_por_debajo_del_de_las_anclas() {
        let r = ReglasEconomia::default();
        let urbe = Urbe::fundar(&r, 1, 7);
        let falta = |n| urbe.falta_nivel(&r.urbanismo, Tipo::Vivienda, &Urbano { nivel: n, nivel_operativo: n, completados: 0, perfil: None, siguiente_id: 20 });
        assert!(falta(1) && !falta(2));
    }

    #[test]
    fn la_celda_del_trazado_es_la_del_documento() {
        let rejilla = bloque_de(DOC_TRAZADO, "REJILLA_ASENTAMIENTO").unwrap();
        assert_eq!(rejilla["tamanoCelda"].as_i64(), Some(i64::from(CELDA_UL)), "REJILLA_ASENTAMIENTO.tamanoCelda");
    }

    #[test]
    fn el_trazado_y_la_planta_del_campamento_salen_del_documento() {
        let urb = &ReglasEconomia::default().urbanismo;
        assert_eq!(Parametros { radio_inicial_ul: 0, crecimiento_por_edificio_ul: 0, maximo_por_nivel_ul: [0; 5], nivel_gate_anclas: 0, viviendas_iniciales: 0, ..urb.trazado }, Parametros { radio_inicial_ul: 0, crecimiento_por_edificio_ul: 0, maximo_por_nivel_ul: [0; 5], nivel_gate_anclas: 0, viviendas_iniciales: 0, ..Parametros::default() });
        assert_eq!(urb.campamento, (60, 1));
    }

    #[test]
    fn la_planta_de_un_campamento_sale_de_su_indice_con_la_taberna_de_ancla_y_su_empalizada() {
        let r = ReglasEconomia::default();
        let a = planta_de_campamento(&r, 42, 3, Tipo::Barracon, 16);
        assert_eq!(a, planta_de_campamento(&r, 42, 3, Tipo::Barracon, 16), "función pura");
        assert_ne!(a.vista, planta_de_campamento(&r, 42, 4, Tipo::Barracon, 16).vista, "cada campamento tiene la suya");
        assert_eq!((a.vista.piezas[0].id, a.vista.piezas[0].tipo), (0, Tipo::Taberna), "la taberna es el ancla, en el origen");
        let de = |t: Tipo| a.vista.piezas.iter().filter(|p| p.tipo == t).count();
        assert_eq!((de(Tipo::Mercado), de(Tipo::PuestoMercado), de(Tipo::Barracon), de(Tipo::Armeria), de(Tipo::Vivienda)), (1, 5, 1, 1, 16), "el Mercado con sus 5 puestos, el militar, la Armería y las 16 viviendas");
        for militar in [Tipo::Barracon, Tipo::GaleriaDeTiro, Tipo::Caballerizas] {
            assert_eq!(planta_de_campamento(&r, 42, 3, militar, 16).vista.piezas.iter().filter(|p| p.tipo == Tipo::Armeria).count(), 1, "la Armería, sea cual sea el militar");
        }
        assert!(!a.vista.calles.is_empty());
        assert_eq!(a.puerta.iter().map(|x| x.ancho * x.alto).sum::<i32>(), 2 * CELDA_UL * CELDA_UL);
        let sur = a.muro.iter().chain(&a.puerta).map(|x| x.y).max().unwrap();
        assert!(a.puerta.iter().all(|x| x.y == sur));
        for p in &a.vista.piezas {
            assert!(a.muro.iter().any(|m| m.x < p.rect.x) && a.muro.iter().any(|m| m.y < p.rect.y), "{:?} queda dentro de la empalizada", p.rect);
        }
    }

    #[test]
    fn las_huellas_salen_del_documento() {
        let r = ReglasEconomia::default();
        let u = &r.urbanismo;
        let h = |t, n| {
            let h = u.huella(t, n);
            (h.ancho, h.alto)
        };
        assert_eq!(h(Tipo::CentroUrbano, 1), (4, 4));
        assert_eq!(h(Tipo::Vivienda, 1), (1, 1), "sin entrada: la huella por defecto");
        assert_eq!(h(Tipo::Carpinteria, 1), (4, 2));
        assert_eq!(h(Tipo::Armeria, 1), (2, 3));
        assert_eq!((h(Tipo::Granja, 1), h(Tipo::Granja, 2)), ((2, 2), (2, 2)));
        assert_eq!((h(Tipo::PuestoMercado, 1), h(Tipo::PuestoMercado, 2), h(Tipo::PuestoMercado, 3)), ((1, 2), (1, 3), (1, 1)));
        let acumulado: Vec<usize> = (1..=3).scan(1, |piezas, n| { *piezas += u.puestos(n).len(); Some(*piezas) }).collect();
        assert_eq!(acumulado, vec![6, 13, 17], "la zona queda en 6, 13 y 17 piezas contando el Mercado");
    }

    #[test]
    fn la_planta_de_un_pueblo_sale_de_su_id_con_la_mina_de_ancla_y_no_se_guarda() {
        let r = ReglasEconomia::default();
        let a = planta_de_pueblo(&r, 42, 7, Tipo::MinaCobre, None);
        assert_eq!(a, planta_de_pueblo(&r, 42, 7, Tipo::MinaCobre, None), "función pura");
        assert_ne!(a, planta_de_pueblo(&r, 42, 8, Tipo::MinaCobre, None), "cada pueblo tiene la suya");
        assert_eq!((a.piezas[0].id, a.piezas[0].tipo, a.piezas[0].centro), (0, Tipo::MinaCobre, Punto::new(1_500, 1_500)), "el ancla en el origen");
        let de = |t: Tipo| a.piezas.iter().filter(|p| p.tipo == t).count();
        assert_eq!((de(Tipo::Vivienda), de(Tipo::Almacen), de(Tipo::Corral)), (6, 1, 1), "6 casas, el almacén y el corral del buey");
        assert!(!a.calles.is_empty() || !a.caminos.is_empty());
    }

    #[test]
    fn la_planta_de_una_aldea_lleva_sus_granjas_y_sus_corrales_y_crece_con_el_nivel() {
        let r = ReglasEconomia::default();
        let de = |v: &VistaCiudad, t: Tipo| v.piezas.iter().filter(|p| p.tipo == t).count();
        let uno = planta_de_pueblo(&r, 42, 7, Tipo::Granja, Some((2, 1)));
        assert_eq!(uno.piezas[0].tipo, Tipo::Granja, "una Granja de ancla");
        assert_eq!((de(&uno, Tipo::Granja), de(&uno, Tipo::Corral)), (2, 2), "2 granjas, su corral y el del buey");
        let tres = planta_de_pueblo(&r, 42, 7, Tipo::Granja, Some((6, 3)));
        assert_eq!((de(&tres, Tipo::Granja), de(&tres, Tipo::Corral)), (6, 4));
        assert!(tres.radio_ul >= uno.radio_ul);
        let trigo = planta_de_pueblo(&r, 42, 7, Tipo::Granja, Some((2, 0)));
        assert_eq!((de(&trigo, Tipo::Granja), de(&trigo, Tipo::Corral)), (2, 1));
        let ganadera = planta_de_pueblo(&r, 42, 7, Tipo::Corral, Some((0, 2)));
        assert_eq!(ganadera.piezas[0].tipo, Tipo::Corral, "un Corral de ancla");
        assert_eq!((de(&ganadera, Tipo::Granja), de(&ganadera, Tipo::Corral)), (0, 3), "2 corrales y el del buey");
    }

    #[test]
    fn la_planta_de_un_pueblo_toma_el_radio_que_necesitan_sus_piezas() {
        let r = ReglasEconomia::default();
        for id in 0..40 {
            let a = planta_de_pueblo(&r, 42, id, Tipo::MinaHierro, None);
            assert_eq!(a.piezas.len(), 1 + 6 + 2, "pueblo {id}: caben todas, también el corral de las afueras");
            assert!(a.radio_ul > RADIO_MINIMO_DE_PUEBLO_UL, "pueblo {id}: 9 piezas con sus calles no caben en 8 u. ({} u.)", a.radio_ul);
            for p in &a.piezas {
                for (x, y) in [(p.rect.x, p.rect.y), (p.rect.x + p.rect.ancho, p.rect.y), (p.rect.x, p.rect.y + p.rect.alto), (p.rect.x + p.rect.ancho, p.rect.y + p.rect.alto)] {
                    assert!((x as i64).pow(2) + (y as i64).pow(2) <= (a.radio_ul as i64).pow(2), "pueblo {id}: {:?} fuera de {} u.", p.rect, a.radio_ul);
                }
            }
        }
    }
}
