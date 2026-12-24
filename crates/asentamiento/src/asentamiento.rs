use crate::almacen::Almacen;
use crate::avanzadas::{Avanzada, TipoObra};
use crate::catalogo::Tipo;
use crate::datos::{por, Reglas, UNO};
use crate::edificio::{Edificio, Edificios, Estado, Fuente};
use crate::mantenimiento::{self, Medidor};
use crate::orden::{Agravio, Fiesta, Orden};
use crate::poblacion::{self, Entorno, Poblacion, PoliticaAlimentaria};
use crate::politicas::Politicas;
use crate::produccion::{self, Fuentes};
use crate::recintos::{self, Recinto};
use crate::pueblos::{IngresoAcarreo, Pueblo};
use crate::recurso::{Costo, Recurso, N};
use base::{Instante, Mil, Punto, MS_POR_MINUTO};
use trazado::{CeldaMuro, ParametrosMuralla};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ascenso {
    pub nivel_objetivo: u32,
    pub iniciado_en: Instante,
    pub completa_en: Instante,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tomada {
    pub desde: Instante,
    pub suelo_poblacion: i64,
    pub nivel_reservado: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Urbano<'r> {
    pub nivel: u32,
    pub nivel_operativo: u32,
    pub completados: u32,
    pub perfil: Option<&'r str>,
    pub siguiente_id: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gratuito {
    pub id: u32,
    pub tipo: Tipo,
    pub nivel_interno: u8,
}

pub trait Sitios {
    fn proponer(&mut self, tipo: Tipo, u: &Urbano, ids: &mut u32, anclas: &mut Vec<Gratuito>) -> Option<Option<Fuente>>;
    fn tomar(&mut self, id: u32, tipo: Tipo, fuente: Option<Fuente>, u: &Urbano, ids: &mut u32) -> Option<Vec<Gratuito>>;
    fn puestos_de_mercado(&mut self, _nivel: u8, _u: &Urbano, _ids: &mut u32) -> Vec<Gratuito> {
        vec![]
    }
    fn falta_nivel(&self, _tipo: Tipo, _u: &Urbano) -> bool {
        false
    }
    fn hueco_al_mejorar(&mut self, _id: u32, _tipo: Tipo, _nivel: u8, _u: &Urbano) -> bool {
        true
    }
    fn reubicar(&mut self, _id: u32, _tipo: Tipo, _nivel: u8, _u: &Urbano) -> bool {
        true
    }
    fn reclasificar_torres(&mut self, _celdas: &mut [CeldaMuro], _nivel: u8, _p: &ParametrosMuralla) {}
}

pub struct Exterior<'a> {
    pub reglas: &'a Reglas,
    pub fuentes: &'a mut dyn Fuentes,
    pub sitios: &'a mut dyn Sitios,
    pub fertilidad: i64,
    pub tiene_tecnologia: &'a dyn Fn(&str) -> bool,
    pub factor_tecnologia: &'a dyn Fn(Recurso) -> i64,
    pub nivel_faccion: u32,
    pub maravilla_desbloqueada: bool,
    pub estatuas_permitidas: u32,
    pub es_capital: bool,
    pub sin_gobernador: bool,
    pub vasalla: bool,
    pub faccion_tiene_gran_fundicion: bool,
    pub ciudadanos: u32,
    pub distancia_capital: Mil,
    pub comida_guarnicion: Vec<(Recurso, Mil)>,
    pub nutrido: poblacion::Nutrido,
    pub felicidad_extra: i64,
    pub nobleza_extra: i64,
    pub recaudacion_extra: i64,
    pub ocupacion_conquista: bool,
    pub aedas_residentes: u32,
    pub valor_guarnicion: Mil,
    pub campamentos: u32,
    pub cupo_para_recuperar: bool,
    pub importado_24h: &'a dyn Fn(Recurso) -> Mil,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResumenReclutamiento {
    pub disponibles: [i64; 3],
    pub factor_costo: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Evento {
    EdificioCompletado { id: u32, tipo: Tipo, nivel: u8, arrasado: bool },
    EdificioGratuito { id: u32, tipo: Tipo, nivel: u8 },
    ObraIniciada { id: u32, tipo: Tipo, completa_en: Instante },
    MejoraIniciada { id: u32, nivel: u8, completa_en: Instante },
    MejoraCompletada { id: u32, nivel: u8 },
    NecesidadDetectada { id: u32, tipo: Tipo, prioridad: i64 },
    Encolada { id: u32, tipo: Tipo },
    Desencolada { id: u32 },
    ObraCancelada { id: u32, mejora: bool },
    ColaReordenada,
    PrimerosArtesanos,
    PrimerosNobles,
    Hambruna { pesants: i64, artesanos: i64, nobleza: i64 },
    PoliticaExpirada { id: String },
    MantenimientoDeficit,
    MantenimientoColapsado { nivel: u32 },
    MantenimientoRecuperado { nivel: u32 },
    Ruinas { faltantes: Vec<Recurso> },
    AscensoIniciado { objetivo: u32, completa_en: Instante },
    NivelSubio { nivel: u32 },
    PuebloMarcado { id: u64, tipo: Tipo, nodo: u32 },
    PuebloEntrega { id: u64, cantidad: Mil },
    PuebloObraIniciada { id: u64, completa_en: Instante },
    PuebloCompletado { id: u64 },
    PuebloLleno { id: u64 },
    PuebloDestruido { id: u64 },
    AldeaMarcada { id: u64, pos: Punto },
    AldeaMejoraMarcada { id: u64, nivel: u32 },
    AldeaSubio { id: u64, nivel: u32 },
    ExtractorMejoraMarcada { id: u64, nivel: u32 },
    ExtractorSubio { id: u64, nivel: u32 },
    PuebloMejoraCancelada { id: u64, nivel: u32 },
    AvanzadaObraMarcada { id: u64, tipo: TipoObra, posicion: Punto },
    AvanzadaEntrega { id: u64, cantidad: Mil },
    AvanzadaObraIniciada { id: u64, tipo: TipoObra, completa_en: Instante },
    AvanzadaCompletada { id: u64, tipo: TipoObra, etapa: crate::avanzadas::Etapa },
    AvanzadaDestruida { id: u64 },
    AvanzadaObraCancelada { id: u64, tipo: TipoObra },
    RecintoComprometido { recinto: u32, nivel: u8, celdas: usize, puertas: usize },
    RecintoMejoraIniciada { recinto: u32, nivel: u8 },
    RecintoAbandonado { recinto: u32 },
    RecintoCelda { recinto: u32, levantadas: usize, siguiente_en: Option<Instante> },
    RecintoCompletado { recinto: u32, nivel: u8, celdas: usize, puertas: usize },
    RecintoMejorado { recinto: u32, nivel: u8, celdas: usize, puertas: usize },
}

#[derive(Clone, Copy, Debug)]
pub struct Tendencia {
    pub almacen: [Mil; N],
    pub poblacion: [i64; 3],
    pub producido: [Mil; N],
    pub consumido: [Mil; N],
    pub produccion: [Mil; N],
    pub comida_poblacion: [Mil; N],
    pub comida_guarnicion: [Mil; N],
    pub necesidad_poblacion: Mil,
    pub necesidad_guarnicion: Mil,
    pub saciedad: i64,
}

pub fn con_lo_comido(prevista: Vec<(Recurso, Mil)>, comido: &[Mil; N]) -> Vec<(Recurso, Mil)> {
    let mut v = *comido;
    for (r, n) in prevista {
        v[r.indice()] = v[r.indice()].max(n);
    }
    crate::recurso::TODOS.into_iter().zip(v).filter(|&(_, n)| n > 0).collect()
}

impl Default for Tendencia {
    fn default() -> Self {
        Tendencia {
            almacen: [0; N],
            poblacion: [0; 3],
            producido: [0; N],
            consumido: [0; N],
            produccion: [0; N],
            comida_poblacion: [0; N],
            comida_guarnicion: [0; N],
            necesidad_poblacion: 0,
            necesidad_guarnicion: 0,
            saciedad: 0,
        }
    }
}

impl PartialEq for Tendencia {
    fn eq(&self, o: &Self) -> bool {
        (self.almacen, self.poblacion, self.producido, self.consumido) == (o.almacen, o.poblacion, o.producido, o.consumido)
            && (self.comida_poblacion, self.comida_guarnicion, self.necesidad_poblacion, self.necesidad_guarnicion, self.saciedad) == (o.comida_poblacion, o.comida_guarnicion, o.necesidad_poblacion, o.necesidad_guarnicion, o.saciedad)
    }
}

impl Eq for Tendencia {}

#[derive(Clone, Debug, Default)]
pub struct AvisoSolvencia(pub Vec<crate::ascenso::Insolvencia>);

impl PartialEq for AvisoSolvencia {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for AvisoSolvencia {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asentamiento {
    pub fundado_en: Instante,
    pub nivel: u32,
    pub medidor: Medidor,
    pub orden: Orden,
    pub poblacion: Poblacion,
    pub almacen: Almacen,
    pub politicas: Politicas,
    pub edificios: Vec<Edificio>,
    pub pueblos: Vec<Pueblo>,
    pub avanzadas: Vec<Avanzada>,
    pub recintos: Vec<Recinto>,
    pub ingresos_acarreo: Vec<IngresoAcarreo>,
    pub siguiente_edificio: u32,
    pub ascenso: Option<Ascenso>,
    pub recetas_pausadas: Vec<Recurso>,
    pub consumo_pausado: Vec<Recurso>,
    pub politica_alimentaria: PoliticaAlimentaria,
    pub politica_alimentaria_cambiada_en: Option<Instante>,
    pub auto_pausada: bool,
    pub reserva_manual: [Mil; N],
    pub ocupado: bool,
    pub tomada: Option<Tomada>,
    pub retomada_hasta: Option<Instante>,
    pub ultima_fiesta: Option<(Fiesta, Instante)>,
    pub tesoro_sin_saqueo_hasta: Option<Instante>,
    pub tesoro_vacio: bool,
    pub agravios: Vec<(Agravio, Instante)>,
    pub completados_pendientes: u32,
    pub destruido: bool,
    pub ultimo_minuto: Instante,
    pub sin_cobro_hasta: Instante,
    pub nivel_record: u32,
    pub tendencia: Tendencia,
    pub aviso_solvencia: AvisoSolvencia,
}

impl Asentamiento {
    pub fn fundar(r: &Reglas, fundado_en: Instante, materiales: &[(Recurso, Mil)], viviendas_iniciales: u32) -> Self {
        let mut almacen = Almacen::nuevo(r.capacidad_inicial);
        materiales.iter().for_each(|&(rec, n)| almacen.poner(rec, n));
        let mut edificios = vec![Edificio::nuevo(0, Tipo::CentroUrbano, Estado::Activo)];
        let mut id = 1;
        for _ in 0..viviendas_iniciales {
            edificios.push(Edificio::nuevo(id, Tipo::Vivienda, Estado::Activo));
            id += 1;
        }
        edificios.push(Edificio::nuevo(id, Tipo::Granja, Estado::Activo));
        Asentamiento {
            fundado_en,
            nivel: 1,
            medidor: Medidor::nuevo(&r.mantenimiento),
            orden: Orden::nuevo(&r.orden),
            poblacion: Poblacion::nueva(&r.poblacion),
            almacen,
            politicas: Politicas::default(),
            edificios,
            pueblos: vec![],
            avanzadas: vec![],
            recintos: vec![],
            ingresos_acarreo: vec![],
            siguiente_edificio: id + 1,
            ascenso: None,
            recetas_pausadas: vec![],
            consumo_pausado: vec![],
            politica_alimentaria: PoliticaAlimentaria::Normal,
            politica_alimentaria_cambiada_en: None,
            auto_pausada: false,
            reserva_manual: [0; N],
            ocupado: false,
            tomada: None,
            retomada_hasta: None,
            ultima_fiesta: None,
            tesoro_sin_saqueo_hasta: None,
            tesoro_vacio: false,
            agravios: vec![],
            completados_pendientes: 0,
            destruido: false,
            ultimo_minuto: fundado_en,
            sin_cobro_hasta: 0,
            nivel_record: 0,
            tendencia: Tendencia::default(),
            aviso_solvencia: AvisoSolvencia::default(),
        }
    }

    pub fn nivel_actual(&self) -> u32 {
        self.medidor.nivel_actual
    }

    pub fn urbano<'r>(&self, r: &'r Reglas) -> Urbano<'r> {
        let fundacion = r.viviendas_iniciales + 2;
        let gratuitas = &r.mantenimiento.piezas_gratuitas;
        let completados = self.edificios.iter().filter(|e| e.activo() && e.id >= fundacion && !gratuitas.contains(&e.tipo)).count() as u32;
        Urbano { nivel: self.nivel, nivel_operativo: self.nivel_actual(), completados, perfil: self.politicas.perfil_trazado(&r.politicas), siguiente_id: self.siguiente_edificio }
    }

    pub(crate) fn proponer(&mut self, x: &mut Exterior, tipo: Tipo, u: &Urbano, ev: &mut Vec<Evento>) -> Option<Option<Fuente>> {
        let mut anclas = vec![];
        let fuente = x.sitios.proponer(tipo, u, &mut self.siguiente_edificio, &mut anclas);
        self.alta_gratuitos(anclas, ev);
        fuente
    }

    pub(crate) fn alta_gratuitos(&mut self, gratuitos: Vec<Gratuito>, ev: &mut Vec<Evento>) {
        for g in gratuitos {
            let mut e = Edificio::nuevo(g.id, g.tipo, Estado::Activo);
            e.nivel_interno = g.nivel_interno;
            self.edificios.push(e);
            ev.push(Evento::EdificioGratuito { id: g.id, tipo: g.tipo, nivel: g.nivel_interno });
        }
    }

    pub fn edificio(&self, id: u32) -> Option<&Edificio> {
        self.edificios.iter().find(|e| e.id == id)
    }

    pub fn capacidades(&self, r: &Reglas) -> (Mil, Mil, Mil) {
        let (mut p, mut a, mut n) = (0, 0, 0);
        for e in self.edificios.iter().filter(|e| e.activo()) {
            let def = r.catalogo.tipo(e.tipo);
            p += def.capacidad_pesants;
            a += def.capacidad_artesanos;
            if e.tipo == Tipo::Palacio {
                n += def.nivel(e.nivel_interno).map_or(0, |l| l.capacidad_nobles);
            }
        }
        (p, a, n)
    }

    pub fn coste_mantenimiento(&self, r: &Reglas, distancia_capital: Mil) -> Costo {
        mantenimiento::coste(&r.mantenimiento, &self.edificios, self.elementos_de_mapa_activos(), self.nivel_actual(), distancia_capital, &recintos::upkeep(&r.muralla, &self.recintos))
    }

    pub fn oro_protegido(&self, r: &Reglas) -> Mil {
        self.edificios.iter().find(|e| e.tipo == Tipo::Tesoro && e.activo()).and_then(|e| r.catalogo.tipo(Tipo::Tesoro).nivel(e.nivel_interno)).map_or(0, |n| n.oro_protegido)
    }

    pub fn oro_robable(&self, r: &Reglas) -> Mil {
        (self.almacen.cantidad(Recurso::Oro) - self.oro_protegido(r)).max(0)
    }

    pub fn mano_de_obra(&self, r: &Reglas) -> (produccion::Mano, Mil) {
        let (pesants, artesanos, _) = self.poblacion.enteros();
        let pueblos = self.trabajadores_de_pueblos(r);
        (produccion::mano_de_obra(&r.catalogo, &self.edificios, pesants, artesanos, pueblos), pueblos)
    }

    pub fn extraccion_con_todos(&self, r: &Reglas, fertilidad: i64, densidad: &dyn Fn(u32) -> i64) -> Costo {
        let (factor_trigo, factor_orden) = (self.politicas.factor(&r.politicas, "factorProduccionTrigo"), self.estado_orden(r).factor_produccion);
        let mut total: Costo = vec![];
        for e in self.edificios.iter().filter(|e| e.activo()) {
            let Some((recurso, n)) = produccion::deseado(&r.catalogo, e, UNO, fertilidad, factor_trigo, factor_orden, densidad) else { continue };
            match total.iter_mut().find(|(x, _)| *x == recurso) {
                Some(t) => t.1 += n,
                None => total.push((recurso, n)),
            }
        }
        total
    }

    pub(crate) fn entorno_poblacion(&self, r: &Reglas, x: &Exterior) -> Entorno {
        let (cap_p, cap_a, cap_n) = self.capacidades(r);
        let pol = &r.politicas;
        Entorno {
            capacidad_pesants: cap_p,
            capacidad_artesanos: cap_a,
            capacidad_nobles: cap_n,
            techo: r.nivel.techo(self.nivel),
            hay_transformacion: self.edificios.iter().any(|e| e.activo() && e.tipo.pide_artesanos()),
            hay_palacio: self.edificios.activos(Tipo::Palacio) > 0,
            ciudadanos: x.ciudadanos,
            politica: self.politica_alimentaria,
            felicidad: por(self.politicas.factor(pol, "factorCrecimientoPoblacion"), x.felicidad_extra),
            orden: self.estado_orden(r).factor_demografico,
            factor_nobleza: x.nobleza_extra,
            factor_recaudacion: por(self.politicas.factor(pol, "factorRecaudacion"), x.recaudacion_extra),
            suelo: 0,
            empuje: false,
            cesta: self.poblacion.cesta_de_impuestos(&r.poblacion, x.importado_24h),
        }
    }

    pub fn empuje_hasta(&self, r: &Reglas) -> Instante {
        self.fundado_en + r.poblacion.duracion_empuje
    }

    pub fn en_empuje(&self, r: &Reglas, t: Instante) -> bool {
        t < self.empuje_hasta(r)
    }

    pub fn reserva(&self, r: &Reglas, x: &Exterior, con_manual: bool) -> [Mil; N] {
        let comida = [con_lo_comido(self.comida_de_poblacion(r), &self.tendencia.comida_poblacion), x.comida_guarnicion.clone()].concat();
        let c = &r.construccion;
        let mut res = produccion::reserva_dinamica(&self.coste_mantenimiento(r, x.distancia_capital), &comida, c.horizonte_mantenimiento_min, c.horizonte_comida_min);
        if con_manual {
            res.iter_mut().zip(self.reserva_manual).for_each(|(a, m)| *a += m);
        }
        res
    }

    pub fn comida_de_poblacion(&self, r: &Reglas) -> Vec<(Recurso, Mil)> {
        self.poblacion.comida_prevista(&r.poblacion, self.politica_alimentaria, &self.consumo_pausado, &self.almacen)
    }

    pub fn saciedad(&self, r: &Reglas) -> i64 {
        self.poblacion.saciedad(&r.poblacion, self.politica_alimentaria, &self.consumo_pausado, &self.almacen)
    }

    pub fn resumen_de_reclutamiento(&self, r: &Reglas) -> ResumenReclutamiento {
        let (pesants, artesanos, nobleza) = self.poblacion.enteros();
        let mano = produccion::mano_de_obra(&r.catalogo, &self.edificios, pesants, artesanos, self.trabajadores_de_pueblos(r));
        let (pesants_libres, artesanos_libres) = produccion::disponibles_para_reclutar(&mano, pesants, artesanos);
        ResumenReclutamiento {
            disponibles: [pesants_libres, artesanos_libres, nobleza],
            factor_costo: self.politicas.factor(&r.politicas, "factorCostoReclutamiento"),
        }
    }

    pub fn avanzar_minuto(&mut self, t: Instante, x: &mut Exterior) -> Vec<Evento> {
        let mut ev = vec![];
        if self.destruido {
            return ev;
        }
        let r = x.reglas;
        if let Some(tomada) = self.tomada {
            self.avanzar_tomada(t, r, x, tomada, &mut ev);
            return ev;
        }

        self.avanzar_orden(t, r, x);

        self.completar_pueblos(t, r, &mut ev);
        self.terminar_mejoras(t, r, x, &mut ev);
        self.arrancar_obras(t, r, &mut ev);

        let (pesants, artesanos, _) = self.poblacion.enteros();
        let mano = produccion::mano_de_obra(&r.catalogo, &self.edificios, pesants, artesanos, self.trabajadores_de_pueblos(r));
        let reserva_auto = self.reserva(r, x, true);
        let pausadas = self.recetas_pausadas.clone();
        let paradas = self.recetas_paradas(r);
        let ctx = produccion::Contexto { fertilidad: x.fertilidad, factor_trigo: self.politicas.factor(&r.politicas, "factorProduccionTrigo"), factor_talleres: self.politicas.factor(&r.politicas, "factorProduccionTalleres"), factor_tecnologia: x.factor_tecnologia, tiene_tecnologia: x.tiene_tecnologia, recetas_pausadas: &pausadas, recetas_paradas: &paradas, factor_nutricion: self.poblacion.banda(&r.poblacion.alimentaria).factor_produccion, factor_orden: self.estado_orden(r).factor_produccion };
        produccion::extraer_y_cultivar(&r.catalogo, &mut self.edificios, &mut self.almacen, &mano, &ctx, x.fuentes);
        self.extraer_pueblos(r, &mano, &ctx, x.fuentes, &mut ev);
        for (recurso, n) in produccion::recetas(&r.catalogo, &mut self.edificios, &mut self.almacen, &mano, &ctx, &reserva_auto) {
            x.fuentes.fabricado(recurso, n);
        }
        if !self.auto_pausada {
            self.encolar_mejoras_automaticas(r, x, &reserva_auto);
            self.evaluar_necesidades(t, x, &reserva_auto, &mut ev);
        }
        if self.recintos.iter().any(|r| r.vence(t)) {
            self.avanzar_recintos(t, x, &reserva_auto, &mut ev);
        }

        let mut entorno = Entorno { empuje: self.en_empuje(r, t), ..self.entorno_poblacion(r, x) };
        let mut sucesos = vec![];
        x.nutrido = self.poblacion.nutrir(&r.poblacion, &entorno, &self.consumo_pausado, &mut self.almacen, &mut sucesos);
        self.poblacion.crecer(&r.poblacion, &entorno, x.nutrido.modificadores, &mut sucesos);
        entorno.cesta = self.poblacion.cesta_de_impuestos(&r.poblacion, x.importado_24h);
        self.almacen.producir(Recurso::Oro, self.poblacion.recaudacion_por_minuto(&r.poblacion, &entorno));
        for s in sucesos {
            ev.push(match s {
                poblacion::Suceso::PrimerosArtesanos => Evento::PrimerosArtesanos,
                poblacion::Suceso::PrimerosNobles => Evento::PrimerosNobles,
                poblacion::Suceso::Hambruna { pesants, artesanos, nobleza } => Evento::Hambruna { pesants, artesanos, nobleza },
            });
        }

        let coste = self.coste_mantenimiento(r, x.distancia_capital);
        let vida = (t - self.fundado_en) / MS_POR_MINUTO;
        let antes = self.medidor.valor;
        let exento = self.ocupado || t < self.sin_cobro_hasta;
        self.tesoro_vacio = vida >= r.mantenimiento.gracia_minutos && !exento && coste.iter().any(|&(rec, n)| rec == Recurso::Oro && self.almacen.disponible(rec) < n);
        let techo = if x.cupo_para_recuperar { self.nivel } else { self.nivel.min(self.medidor.nivel_actual) };
        match mantenimiento::avanzar_minuto(&r.mantenimiento, &mut self.medidor, techo, &coste, &mut self.almacen, vida, exento) {
            mantenimiento::Resultado::Deficit if self.medidor.valor < antes => ev.push(Evento::MantenimientoDeficit),
            mantenimiento::Resultado::Colapsado => ev.push(Evento::MantenimientoColapsado { nivel: self.medidor.nivel_actual }),
            mantenimiento::Resultado::Recuperado => ev.push(Evento::MantenimientoRecuperado { nivel: self.medidor.nivel_actual }),
            mantenimiento::Resultado::Ruinas { faltantes } => {
                self.destruido = true;
                ev.push(Evento::Ruinas { faltantes });
            }
            _ => {}
        }
        self.ultimo_minuto = t;
        ev
    }

    fn avanzar_tomada(&mut self, t: Instante, r: &Reglas, x: &mut Exterior, tomada: Tomada, ev: &mut Vec<Evento>) {
        let entorno = Entorno { suelo: tomada.suelo_poblacion, ..self.entorno_poblacion(r, x) };
        let mut sucesos = vec![];
        x.nutrido = self.poblacion.nutrir(&r.poblacion, &entorno, &self.consumo_pausado, &mut self.almacen, &mut sucesos);
        ev.extend(sucesos.into_iter().filter_map(|s| match s {
            poblacion::Suceso::Hambruna { pesants, artesanos, nobleza } => Some(Evento::Hambruna { pesants, artesanos, nobleza }),
            _ => None,
        }));
        let dias = |instante: Instante| (instante - tomada.desde) / r.orden.tomada.deterioro;
        if dias(t) > dias(self.ultimo_minuto) && self.medidor.nivel_actual > 1 {
            self.medidor.nivel_actual -= 1;
        }
        self.ultimo_minuto = t;
    }

    pub fn cumplir_fines(&mut self, t: Instante, x: &mut Exterior) -> Vec<Evento> {
        let mut ev = vec![];
        if self.destruido || self.tomada.is_some() {
            return ev;
        }
        let r = x.reglas;
        self.completar_obras(t, r, x, &mut ev);
        self.terminar_mejoras(t, r, x, &mut ev);
        self.terminar_ascenso(t, &mut ev);
        self.cumplir_avanzadas(t, r, &mut ev);
        self.levantar_recintos(t, x, &mut ev);
        if ev.iter().any(|e| matches!(e, Evento::EdificioCompletado { .. } | Evento::MejoraCompletada { .. })) {
            self.arrancar_obras(t, r, &mut ev);
        }
        ev
    }

    pub fn caducar_politicas(&mut self, t: Instante) -> Vec<Evento> {
        self.politicas.caducar(t).into_iter().map(|p| Evento::PoliticaExpirada { id: p.id }).collect()
    }

    pub fn avanzar_hasta(&mut self, t: Instante, x: &mut Exterior) -> Vec<Evento> {
        let desde = self.ultimo_minuto;
        let obras = self.edificios.iter().filter(|e| e.estado == Estado::EnConstruccion).filter_map(|e| e.completa_en);
        let mut instantes: Vec<Instante> = obras.chain(self.edificios.iter().filter_map(|e| e.mejora.map(|m| m.completa_en))).chain(self.ascenso.map(|a| a.completa_en)).chain(self.fines_de_avanzadas()).chain(self.fines_de_recintos()).filter(|&f| f > desde && f <= t).collect();
        instantes.sort_unstable();
        instantes.dedup();
        let mut ev: Vec<Evento> = instantes.into_iter().flat_map(|f| self.cumplir_fines(f, x)).collect();
        ev.extend(self.avanzar_minuto(t, x));
        ev.extend(self.caducar_politicas(t));
        ev
    }

    pub fn tomar_completados(&mut self) -> u32 {
        std::mem::take(&mut self.completados_pendientes)
    }

}

pub struct SitiosLibres;

impl Sitios for SitiosLibres {
    fn proponer(&mut self, tipo: Tipo, _: &Urbano, _: &mut u32, _: &mut Vec<Gratuito>) -> Option<Option<Fuente>> {
        (!tipo.es_de_pueblo() && tipo != Tipo::Lenera).then_some(None)
    }
    fn tomar(&mut self, _: u32, _: Tipo, _: Option<Fuente>, _: &Urbano, _: &mut u32) -> Option<Vec<Gratuito>> {
        Some(vec![])
    }
}
