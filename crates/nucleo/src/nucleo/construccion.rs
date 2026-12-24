use super::*;
use crate::comando::Detalle;
use crate::codec_economia::{recurso_a_u8, tipo_a_u8};
use crate::economia::{FuentesMundo, SitiosPlaza};
use crate::estado::{Dato, SucesoCombate, PRIO_ASENTAMIENTO, PRIO_CADUCA_POLITICA, PRIO_FIN_DE_OBRAS};
use crate::estado_combate::entidad_obra_de_avanzada;
use base::MS_POR_MINUTO;
use asentamiento::asentamiento::{con_lo_comido, AvisoSolvencia, Evento as EventoEco, Exterior, Tendencia};
use asentamiento::ascenso::Bloqueo;
use asentamiento::catalogo::Tipo;
use asentamiento::datos::UNO;
use asentamiento::edificio::{Edificios, Fuente};
use asentamiento::obras::ErrorObra;
use asentamiento::orden::ErrorFiesta;
use asentamiento::recetas_unicas::ErrorReceta;
use asentamiento::politicas::{Activador, ErrorPolitica};
use asentamiento::Recurso;
use std::cell::OnceCell;
use territorio::Disco;

type Comida = Vec<(Recurso, Mil)>;

const FACTOR_EXTRA: i64 = UNO;

pub(super) fn factores_extra(r: &tecnologia::Reglas, ocupacion: Option<i64>, residentes: u32) -> (i64, i64) {
    use tecnologia::residentes::{factor_felicidad, factor_nobleza};
    let n = residentes as usize;
    (asentamiento::datos::por(ocupacion.unwrap_or(UNO), factor_felicidad(r, n)), factor_nobleza(r, n))
}

struct Contadores {
    almacen: [Mil; asentamiento::recurso::N],
    poblacion: [i64; 3],
}

impl Contadores {
    fn de(e: &asentamiento::asentamiento::Asentamiento) -> Self {
        let (pesants, artesanos, nobleza) = e.poblacion.enteros();
        Contadores { almacen: asentamiento::recurso::TODOS.map(|r| e.almacen.disponible(r)), poblacion: [pesants, artesanos, nobleza] }
    }

    fn tendencia(&self, antes: &Contadores) -> Tendencia {
        let mut t = Tendencia::default();
        t.almacen.iter_mut().zip(self.almacen.iter().zip(&antes.almacen)).for_each(|(x, (ahora, antes))| *x = ahora - antes);
        t.poblacion.iter_mut().zip(self.poblacion.iter().zip(&antes.poblacion)).for_each(|(x, (ahora, antes))| *x = ahora - antes);
        t
    }
}

fn rechazo_de_obra(e: ErrorObra) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorObra::TecnologiaFaltante => (OBRA_TECNOLOGIA_FALTANTE, "la Facción no tiene la tecnología que pide el edificio"),
        ErrorObra::PrestigioInsuficiente => (OBRA_PRESTIGIO_INSUFICIENTE, "la Facción no tiene el prestigio que piden la Maravilla o una estatua más"),
        ErrorObra::SoloEnCapital => (OBRA_SOLO_EN_CAPITAL, "la estatua solo se levanta en la capital de la Facción"),
        ErrorObra::TipoNoManual => (OBRA_TIPO_NO_MANUAL, "el Centro Urbano y los puestos del Mercado no se añaden a mano"),
        ErrorObra::Unico => (OBRA_UNICO, "ya hay uno y solo puede haber uno por plaza"),
        ErrorObra::TopeAlmacenes => (OBRA_TOPE_ALMACENES, "se alcanzó el máximo de Almacenes del nivel"),
        ErrorObra::TopeViviendas => (OBRA_TOPE_VIVIENDAS, "se alcanzó el máximo de Viviendas del nivel"),
        ErrorObra::NivelInsuficiente => (OBRA_NIVEL_INSUFICIENTE, "el nivel de la plaza no alcanza para ese edificio"),
        ErrorObra::FaltaEdificio => (OBRA_FALTA_EDIFICIO, "falta el edificio que pide (el Albergue de caravanas, un Mercado)"),
        ErrorObra::SoloEnAldea => (OBRA_SOLO_EN_ALDEA, "el Corral solo se levanta en una aldea agrícola"),
        ErrorObra::SoloPorPueblo => (OBRA_SOLO_POR_PUEBLO, "los minerales y la Cantera solo se explotan con un pueblo extractor"),
        ErrorObra::TopeTransformacion => (OBRA_TOPE_TRANSFORMACION, "se alcanzó el máximo de talleres de ese tipo del nivel"),
        ErrorObra::TopePorPlaza => (OBRA_TOPE_POR_PLAZA, "la plaza ya tiene todas las bodegas (o prensas) que caben"),
        ErrorObra::GranFundicion => (OBRA_GRAN_FUNDICION, "la Gran Fundición pide nivel de Facción, ser la capital y que no haya otra"),
        ErrorObra::ColaLlena => (OBRA_COLA_LLENA, "la cola de obras está llena"),
        ErrorObra::SinSitio => (OBRA_SIN_SITIO, "no hay sitio libre en la zona para ese edificio"),
        ErrorObra::SinSitioPorNivel => (OBRA_SIN_SITIO, "no hay sitio libre para ese edificio: hay que subir de nivel la plaza"),
        ErrorObra::RecursosInsuficientes => (OBRA_RECURSOS_INSUFICIENTES, "faltan recursos (o se bajaría de la reserva)"),
        ErrorObra::NoExiste => (EDIFICIO_DESCONOCIDO, "la plaza no tiene ese edificio"),
        ErrorObra::NoEstaEnCola => (OBRA_NO_ESTA_EN_COLA, "el edificio no está en la cola de obras"),
        ErrorObra::NoEstaEnObra => (OBRA_NO_ESTA_EN_CURSO, "el edificio no tiene obra en curso"),
        ErrorObra::NoEsMejorable => (OBRA_NO_MEJORABLE, "el edificio no se puede mejorar ahora"),
    }
}

fn rechazo_de_bloqueo(b: &Bloqueo) -> (&'static str, String) {
    use rechazos::*;
    match b {
        Bloqueo::NivelMaximo => (ASCENSO_NIVEL_MAXIMO, "ya está en el nivel máximo".into()),
        Bloqueo::AscensoEnCurso => (ASCENSO_EN_CURSO, "ya hay un ascenso en curso".into()),
        Bloqueo::FaltaPoblacion => (ASCENSO_FALTA_POBLACION, "falta población".into()),
        Bloqueo::FaltanEdificios => (ASCENSO_FALTAN_EDIFICIOS, "faltan edificios".into()),
        Bloqueo::FaltaPueblo => (ASCENSO_FALTA_ALDEA, "falta un pueblo activo: una aldea agrícola o un pueblo extractor".into()),
        Bloqueo::SinCesta => (ASCENSO_SIN_CESTA, "la plaza no come entera la cesta de ese nivel".into()),
        Bloqueo::SinCupoDeFaccion => (ASCENSO_SIN_CUPO_DE_FACCION, "la Facción no tiene cupo para ese nivel".into()),
        Bloqueo::RecursosInsuficientes => (ASCENSO_RECURSOS_INSUFICIENTES, "faltan recursos para la obra de ascenso".into()),
    }
}

fn rechazo_de_politica(e: ErrorPolitica) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorPolitica::Desconocida => (POLITICA_DESCONOCIDA, "no existe esa política"),
        ErrorPolitica::NoEsDeSuPool => (POLITICA_FUERA_DE_POOL, "esa política no es de este cargo"),
        ErrorPolitica::CargoVacio => (POLITICA_CARGO_VACIO, "el cargo no está ocupado"),
        ErrorPolitica::YaActiva => (POLITICA_YA_ACTIVA, "esa política ya está activa en esta plaza"),
        ErrorPolitica::SinSlot => (POLITICA_SIN_SLOT, "el cargo no tiene slots libres"),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MotivoRuina {
    Mantenimiento(Vec<Recurso>),
    Arrasada,
    Abandonada,
    Tomada,
}

impl MotivoRuina {
    pub fn nombre(&self) -> &'static str {
        match self {
            MotivoRuina::Mantenimiento(_) => "mantenimiento",
            MotivoRuina::Arrasada => "arrasada",
            MotivoRuina::Abandonada => "abandonada",
            MotivoRuina::Tomada => "tomada",
        }
    }
}

fn evento_nucleo(id: u64, t: Instante, punto: Punto, e: &EventoEco, reglas: &asentamiento::Reglas) -> EventoNucleo {
    let (codigo, datos): (&'static str, Vec<(&'static str, i64)>) = match e {
        EventoEco::EdificioCompletado { id, tipo, nivel, .. } => ("construccion.edificio_completado", vec![("edificio", *id as i64), ("tipo", tipo_a_u8(*tipo) as i64), ("nivel", i64::from(*nivel))]),
        EventoEco::EdificioGratuito { id, tipo, nivel } => ("construccion.edificio_gratuito", vec![("edificio", *id as i64), ("tipo", tipo_a_u8(*tipo) as i64), ("nivel", *nivel as i64)]),
        EventoEco::ObraIniciada { id, tipo, completa_en } => ("construccion.obra_iniciada", vec![("edificio", *id as i64), ("tipo", tipo_a_u8(*tipo) as i64), ("completaEn", *completa_en)]),
        EventoEco::MejoraIniciada { id, nivel, completa_en } => ("construccion.mejora_iniciada", vec![("edificio", *id as i64), ("nivel", *nivel as i64), ("completaEn", *completa_en)]),
        EventoEco::MejoraCompletada { id, nivel } => ("construccion.mejora_completada", vec![("edificio", *id as i64), ("nivel", *nivel as i64)]),
        EventoEco::NecesidadDetectada { id, tipo, prioridad } => ("construccion.necesidad_detectada", vec![("edificio", *id as i64), ("tipo", tipo_a_u8(*tipo) as i64), ("prioridad", *prioridad)]),
        EventoEco::Encolada { id, tipo } => ("construccion.encolada", vec![("edificio", *id as i64), ("tipo", tipo_a_u8(*tipo) as i64)]),
        EventoEco::Desencolada { id } => ("construccion.desencolada", vec![("edificio", *id as i64)]),
        EventoEco::ObraCancelada { id, mejora } => ("construccion.obra_cancelada", vec![("edificio", *id as i64), ("mejora", *mejora as i64)]),
        EventoEco::ColaReordenada => ("construccion.cola_reordenada", vec![]),
        EventoEco::PrimerosArtesanos => ("poblacion.primeros_artesanos", vec![]),
        EventoEco::PrimerosNobles => ("poblacion.primeros_nobles", vec![]),
        EventoEco::Hambruna { pesants, artesanos, nobleza } => ("poblacion.hambruna", vec![("pesants", *pesants), ("artesanos", *artesanos), ("nobleza", *nobleza)]),
        EventoEco::PoliticaExpirada { id } => ("politica.expirada", vec![("politica", reglas.politicas.catalogo.iter().position(|p| &p.id == id).map_or(-1, |i| i as i64))]),
        EventoEco::MantenimientoDeficit => ("mantenimiento.deficit", vec![]),
        EventoEco::MantenimientoColapsado { nivel } => ("mantenimiento.colapsado", vec![("nivel", *nivel as i64)]),
        EventoEco::MantenimientoRecuperado { nivel } => ("mantenimiento.recuperado", vec![("nivel", *nivel as i64)]),
        EventoEco::Ruinas { .. } => unreachable!("la ruina la canta `arruinar`, con su motivo"),
        EventoEco::AscensoIniciado { objetivo, completa_en } => ("asentamiento.ascenso_iniciado", vec![("objetivo", *objetivo as i64), ("completaEn", *completa_en)]),
        EventoEco::NivelSubio { nivel } => ("asentamiento.nivel_subio", vec![("nivel", *nivel as i64)]),
        EventoEco::PuebloMarcado { id, tipo, nodo } => ("pueblo.marcado", vec![("pueblo", *id as i64), ("tipo", tipo_a_u8(*tipo) as i64), ("nodo", *nodo as i64)]),
        EventoEco::PuebloEntrega { id, cantidad } => ("pueblo.materiales_entregados", vec![("pueblo", *id as i64), ("cantidad", *cantidad)]),
        EventoEco::PuebloObraIniciada { id, completa_en } => ("pueblo.obra_iniciada", vec![("pueblo", *id as i64), ("completaEn", *completa_en)]),
        EventoEco::PuebloCompletado { id } => ("pueblo.completado", vec![("pueblo", *id as i64)]),
        EventoEco::PuebloLleno { id } => ("pueblo.almacen_lleno", vec![("pueblo", *id as i64)]),
        EventoEco::PuebloDestruido { id } => ("pueblo.destruido", vec![("pueblo", *id as i64)]),
        EventoEco::AldeaMarcada { id, pos } => ("aldea.marcada", vec![("pueblo", *id as i64), ("x", pos.x), ("y", pos.y)]),
        EventoEco::AldeaMejoraMarcada { id, nivel } => ("aldea.mejora_marcada", vec![("pueblo", *id as i64), ("nivel", i64::from(*nivel))]),
        EventoEco::AldeaSubio { id, nivel } => ("aldea.subio", vec![("pueblo", *id as i64), ("nivel", i64::from(*nivel))]),
        EventoEco::ExtractorMejoraMarcada { id, nivel } => ("pueblo.mejora_marcada", vec![("pueblo", *id as i64), ("nivel", i64::from(*nivel))]),
        EventoEco::ExtractorSubio { id, nivel } => ("pueblo.subio", vec![("pueblo", *id as i64), ("nivel", i64::from(*nivel))]),
        EventoEco::PuebloMejoraCancelada { id, nivel } => ("pueblo.mejora_cancelada", vec![("pueblo", *id as i64), ("nivel", i64::from(*nivel))]),
        EventoEco::AvanzadaObraMarcada { id, tipo, posicion } => ("avanzada.obra_marcada", vec![("avanzada", *id as i64), ("tipo", *tipo as i64), ("x", posicion.x), ("y", posicion.y)]),
        EventoEco::AvanzadaEntrega { id, cantidad } => ("avanzada.materiales_entregados", vec![("avanzada", *id as i64), ("cantidad", *cantidad)]),
        EventoEco::AvanzadaObraIniciada { id, tipo, completa_en } => ("avanzada.obra_iniciada", vec![("avanzada", *id as i64), ("tipo", *tipo as i64), ("completaEn", *completa_en)]),
        EventoEco::AvanzadaCompletada { id, tipo, etapa } => ("avanzada.completada", vec![("avanzada", *id as i64), ("tipo", *tipo as i64), ("etapa", etapa.indice() as i64)]),
        EventoEco::AvanzadaDestruida { id } => ("avanzada.destruida", vec![("avanzada", *id as i64), ("motivo", 0)]),
        EventoEco::AvanzadaObraCancelada { id, tipo } => ("avanzada.obra_cancelada", vec![("avanzada", *id as i64), ("tipo", *tipo as i64)]),
        EventoEco::RecintoComprometido { recinto, nivel, celdas, puertas } => ("construccion.recinto_comprometido", vec![("recinto", *recinto as i64), ("nivel", *nivel as i64), ("celdas", *celdas as i64), ("puertas", *puertas as i64)]),
        EventoEco::RecintoMejoraIniciada { recinto, nivel } => ("construccion.recinto_mejora_iniciada", vec![("recinto", *recinto as i64), ("nivel", *nivel as i64)]),
        EventoEco::RecintoAbandonado { recinto } => ("construccion.recinto_abandonado", vec![("recinto", *recinto as i64)]),
        EventoEco::RecintoCelda { recinto, levantadas, siguiente_en } => ("construccion.recinto_celda", vec![("recinto", *recinto as i64), ("levantadas", *levantadas as i64), ("siguienteEn", siguiente_en.unwrap_or(-1))]),
        EventoEco::RecintoCompletado { recinto, nivel, celdas, puertas } => ("construccion.recinto_completado", vec![("recinto", *recinto as i64), ("nivel", *nivel as i64), ("celdas", *celdas as i64), ("puertas", *puertas as i64)]),
        EventoEco::RecintoMejorado { recinto, nivel, celdas, puertas } => ("construccion.recinto_mejorado", vec![("recinto", *recinto as i64), ("nivel", *nivel as i64), ("celdas", *celdas as i64), ("puertas", *puertas as i64)]),
    };
    EventoNucleo { codigo: codigo.into(), en: t, ejercitos: vec![], asentamientos: vec![id], punto: Some(punto), datos, ..Default::default() }
}

impl Nucleo {
    pub fn economia(&self, id: u64) -> Option<&asentamiento::asentamiento::Asentamiento> {
        self.estado.asentamientos.get(&id).map(|a| &a.economia)
    }

    pub(super) fn programar_minuto(&mut self, id: u64, en: Instante) {
        let clave = self.estado.generaciones.clave(id);
        self.estado.cola.programar(en, PRIO_ASENTAMIENTO, clave, Carga::Minuto);
    }

    fn programar_fin_de_avanzada(&mut self, id: u64, en: Instante) {
        let clave = self.estado.generaciones.clave(entidad_obra_de_avanzada(id));
        self.estado.cola.programar(en, PRIO_FIN_DE_OBRAS, clave, Carga::Combate(SucesoCombate::FinObraAvanzada));
    }

    fn programar_fin(&mut self, id: u64, en: Instante) {
        let clave = self.estado.generaciones.clave(id);
        self.estado.cola.programar(en, PRIO_FIN_DE_OBRAS, clave, Carga::FinDeObras);
    }

    pub fn ciudadanos_de(&self, plaza: u64) -> u32 {
        self.residentes_en_el_paso(plaza).1
    }

    fn valor_guarnicion(&self, plaza: u64) -> Mil {
        let mr = self.militar_de(self.estado.asentamientos.get(&plaza).map(|a| a.faccion));
        self.escuadras_de_guarnicion(plaza).into_iter().map(|e| militar::liderazgo::coste(&mr, e.tropa) * base::UNIDAD * e.cantidad / mr.tropas.tropa(e.tropa).unidades).sum()
    }

    pub(super) fn comida_de_plaza(&self, plaza: u64) -> (Comida, Comida) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return (vec![], vec![]) };
        let poblacion = a.economia.comida_de_poblacion(&self.estado.reglas.economia.datos);
        let guarnicion = self.comida_de_guarnicion(plaza, &poblacion);
        let t = &a.economia.tendencia;
        (con_lo_comido(poblacion, &t.comida_poblacion), con_lo_comido(guarnicion, &t.comida_guarnicion))
    }

    pub(super) fn trigo_que_come(&self, plaza: u64) -> Mil {
        let (poblacion, guarnicion) = self.comida_de_plaza(plaza);
        poblacion.iter().chain(&guarnicion).filter(|(r, _)| *r == Recurso::Trigo).map(|(_, n)| n).sum()
    }

    pub(super) fn con_exterior<R>(&mut self, id: u64, t: Instante, f: impl FnOnce(&mut asentamiento::asentamiento::Asentamiento, &mut Exterior) -> R) -> Option<R> {
        let geo = self.geografia.as_ref()?;
        let (racion_guarnicion, ciudadanos) = self.residentes_en_el_paso(id);
        let comida_guarnicion = if racion_guarnicion > 0 { self.comida_de_plaza(id).1 } else { vec![] };
        if !self.estado.asentamientos.contains_key(&id) {
            return None;
        }
        let nivel_faccion = self.nivel_de_faccion(self.estado.asentamientos[&id].faccion);
        let (es_capital, distancia_capital, faccion_tiene_gran_fundicion) = self.exterior_de_capital(id, nivel_faccion);
        let (maravilla_desbloqueada, estatuas_permitidas) = self.prestigio_para_obras(self.estado.asentamientos[&id].faccion);
        let residentes = self.residentes_en(id);
        let valor_guarnicion = self.valor_guarnicion(id);
        let campamentos = self.descontentos_de(id).count() as u32;
        let cupo_para_recuperar = self.cupo_para_recuperar(id, nivel_faccion);
        let importado: Vec<(Recurso, Mil)> = self.estado.reglas.economia.datos.poblacion.bienes.iter().map(|b| (b.recurso, self.importado_24h(id, b.recurso, t))).collect();
        let importado_24h = |recurso: Recurso| importado.iter().find(|i| i.0 == recurso).map_or(0, |i| i.1);
        let fertilidad = self.fertilidad_de_zona(id)?;
        let vasalla = self.estado.politica.relaciones.senora_de(self.estado.asentamientos[&id].faccion).is_some();
        let mut a = self.estado.asentamientos.remove(&id)?;
        let (nivel_antes, nobleza_antes, alcanzado_antes, subida_antes) = (a.nivel_actual(), a.economia.poblacion.nobleza > 0, a.nivel(), a.economia.ascenso.map(|s| s.nivel_objetivo));
        let tramo_antes = self.tramo_de_orden(&a);
        let (r, contado) = {
            let Estado { reglas, asentamientos, parcelas_ocupadas, yacimientos, contactos, tecnologia, .. } = &mut self.estado;
            let rt = &reglas.economia.tecnologia;
            let adoptadas = tecnologia.de(rt, a.faccion).adoptadas;
            let tiene_tecnologia = |t: &str| crate::estado::adopta(rt, adoptadas, t);
            let factor_tecnologia = |rec: Recurso| tecnologia::adopcion::factor_produccion(rt, adoptadas, rec);
            let extra = factores_extra(rt, a.ocupada_hasta.map(|_| reglas.economia.combate.ocupacion.factor_crecimiento), residentes);
            let mut fuentes = FuentesMundo { mapa: &geo.mapa, nodos: yacimientos, ahora: t, catalogo: &reglas.economia.datos.catalogo, contado: [0; tecnologia::Contador::N], agotados: vec![], regenerados: vec![] };
            let mut sitios = SitiosPlaza {
                mapa: &geo.mapa,
                id,
                yo: Disco { centro: a.posicion, radio: a.radio, faccion: a.faccion },
                parcelas: &mut a.parcelas,
                urbe: &mut a.urbe,
                urbanismo: &reglas.economia.urbanismo,
                parcelas_ocupadas,
                otras: asentamientos,
                contactos,
                vecinos: OnceCell::new(),
            };
            let mut x = Exterior {
                reglas: &reglas.economia.datos,
                fuentes: &mut fuentes,
                sitios: &mut sitios,
                fertilidad,
                tiene_tecnologia: &tiene_tecnologia,
                factor_tecnologia: &factor_tecnologia,
                nivel_faccion,
                maravilla_desbloqueada,
                estatuas_permitidas,
                es_capital,
                sin_gobernador: a.cargos.titular(politica::Cargo::Gobernador).is_none(),
                vasalla,
                faccion_tiene_gran_fundicion,
                ciudadanos,
                distancia_capital,
                comida_guarnicion,
                nutrido: Default::default(),
                felicidad_extra: extra.0,
                nobleza_extra: extra.1,
                recaudacion_extra: if a.ocupada_hasta.is_some() { reglas.economia.combate.ocupacion.factor_recaudacion } else { FACTOR_EXTRA },
                ocupacion_conquista: a.conquistada_hasta.is_some_and(|h| t < h),
                aedas_residentes: residentes,
                valor_guarnicion,
                campamentos,
                cupo_para_recuperar,
                importado_24h: &importado_24h,
            };
            let r = f(&mut a.economia, &mut x);
            (r, (fuentes.contado, fuentes.agotados, fuentes.regenerados))
        };
        let (contado, agotados, regenerados) = contado;
        self.anotar_yacimientos(&a, t, &agotados, &regenerados);
        let (nivel_ahora, nobleza_ahora, faccion, alcanzado_ahora) = (a.nivel_actual(), a.economia.poblacion.nobleza > 0, a.faccion, a.nivel());
        if subida_antes != a.economia.ascenso.map(|s| s.nivel_objetivo) {
            self.tr.tocar(Clase::Faccion, u64::from(faccion));
        }
        let tramo_ahora = self.tramo_de_orden(&a);
        let con_cargo: Vec<u64> = politica::CARGOS.iter().filter_map(|&c| a.cargos.titular(c)).collect();
        self.estado.asentamientos.insert(id, a);
        self.contar_alcanzado(Some(alcanzado_antes), Some(alcanzado_ahora));
        if tramo_antes != tramo_ahora {
            self.emitir_nombrando(t, "orden.tramo_cambio", vec![id], con_cargo, vec![("plaza", id as i64), ("antes", tramo_antes as i64), ("ahora", tramo_ahora as i64)]);
        }
        if nobleza_antes != nobleza_ahora || nivel_antes != nivel_ahora {
            self.revisar_residentes(id, t);
        }
        self.contar_flujos(t, &contado);
        self.contar_nivel(t, faccion, Some(nivel_antes), Some(nivel_ahora));
        if es_capital {
            self.mirar_paso_de_capital(faccion);
        }
        Some(r)
    }

    fn tramo_de_orden(&self, a: &crate::estado::Asentamiento) -> usize {
        let r = &self.estado.reglas.economia.datos;
        let id = &a.economia.estado_orden(r).id;
        r.orden.estados.iter().position(|e| &e.id == id).expect("el estado de orden sale de la lista")
    }

    fn anotar_yacimientos(&mut self, a: &crate::estado::Asentamiento, t: Instante, agotados: &[u32], regenerados: &[u32]) {
        let Some(geo) = self.geografia.as_ref() else { return };
        let catalogo = &self.estado.reglas.economia.datos.catalogo;
        let recurso = |nodo: u32| geo.mapa.nodos.get(nodo as usize).and_then(|n| catalogo.tipo(n.tipo).produccion).map_or(-1, |(r, _)| recurso_a_u8(r) as i64);
        let mut hechos = Vec::new();
        for &nodo in regenerados {
            hechos.push(("mapa.yacimiento_regenerado", vec![("nodo", nodo as i64), ("recurso", recurso(nodo))]));
        }
        for &nodo in agotados {
            let mut datos = vec![("nodo", nodo as i64), ("recurso", recurso(nodo))];
            if let Some(p) = a.economia.pueblos.iter().find(|p| p.nodo() == Some(nodo)) {
                datos.extend([("pueblo", p.id as i64), ("tipo", tipo_a_u8(p.tipo) as i64)]);
            }
            hechos.push(("construccion.yacimiento_agotado", datos));
        }
        for (codigo, datos) in hechos {
            self.tr.emitir(&self.estado, EventoNucleo { codigo: codigo.into(), en: t, ejercitos: vec![], asentamientos: vec![a.id], punto: Some(a.posicion), datos, ..Default::default() });
        }
        if !(agotados.is_empty() && regenerados.is_empty()) {
            self.tr.tocar(Clase::Asentamiento, a.id);
        }
    }

    pub(super) fn minuto_de_plaza(&mut self, id: u64, t: Instante) {
        if !self.estado.asentamientos.contains_key(&id) {
            return;
        }
        self.programar_minuto(id, t + MS_POR_MINUTO);
        self.refrescar_huella_de_plaza(id);
        let racion = self.residentes_en_el_paso(id).0;
        let Some((sucesos, saciedad)) = self.con_exterior(id, t, |eco, x| {
            let antes = Contadores::de(eco);
            eco.almacen.registrar_flujos();
            let sucesos = eco.avanzar_minuto(t, x);
            let flujos = eco.almacen.tomar_flujos();
            let mut comida_poblacion = [0; asentamiento::recurso::N];
            x.nutrido.comido.iter().for_each(|&(r, n)| comida_poblacion[r.indice()] += n);
            let (necesidad_poblacion, saciedad) = (x.nutrido.necesidad, x.nutrido.saciedad);
            eco.tendencia = Tendencia { producido: flujos.producido, consumido: flujos.consumido, produccion: flujos.produccion, comida_poblacion, necesidad_poblacion, saciedad, ..Contadores::de(eco).tendencia(&antes) };
            eco.aviso_solvencia = AvisoSolvencia(eco.insolvencia_de_ascenso(t, x.reglas, x));
            (sucesos, x.nutrido.saciedad)
        }) else {
            return;
        };
        let ruinas = sucesos.iter().find_map(|e| if let EventoEco::Ruinas { faltantes } = e { Some(faltantes.clone()) } else { None });
        self.anotar_sucesos(id, t, &sucesos);
        if let Some(faltantes) = ruinas {
            self.arruinar(t, id, MotivoRuina::Mantenimiento(faltantes), None);
            return;
        }
        self.sincronizar_descontento(id, t);
        self.sincronizar_incidentes(id, t);
        self.sincronizar_cercos(id, t);
        self.sincronizar_levantamiento(id, t);
        for s in &sucesos {
            if let EventoEco::PuebloCompletado { id: pueblo } = s {
                self.dar_carro_a_pueblo(id, *pueblo, t);
            }
        }
        let tomada = self.es_tomada(id);
        let con_carro: Vec<u64> = if tomada { vec![] } else { self.estado.asentamientos[&id].economia.pueblos.iter().filter(|p| p.carro.is_some()).map(|p| p.id).collect() };
        for pueblo in con_carro {
            self.salir_acarreo(id, pueblo, t);
        }
        if !tomada {
            self.reponer_carros(id, t);
        }
        self.alimentar_guarnicion(id, t, racion, saciedad);
        if !tomada {
            self.repostar_en_la_zona(id, t);
            self.pagar_tributo(id, t);
        }
    }

    pub(super) fn fines_de_plaza(&mut self, id: u64, t: Instante) {
        let Some(sucesos) = self.con_exterior(id, t, |eco, x| eco.cumplir_fines(t, x)) else { return };
        self.anotar_sucesos(id, t, &sucesos);
        self.avanzada_completada(id, &sucesos, t);
        let completados = self.estado.asentamientos.get_mut(&id).map_or(0, |a| a.economia.tomar_completados());
        if completados > 0 {
            self.agrandar_zona(id, completados as i64, t);
        }
    }

    pub(super) fn caduca_politica(&mut self, id: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get_mut(&id) else { return };
        let sucesos = a.economia.caducar_politicas(t);
        self.anotar_sucesos(id, t, &sucesos);
    }

    pub(super) fn anotar_sucesos(&mut self, id: u64, t: Instante, sucesos: &[EventoEco]) {
        if sucesos.is_empty() {
            return;
        }
        for s in sucesos {
            match s {
                EventoEco::ObraIniciada { completa_en, .. } | EventoEco::MejoraIniciada { completa_en, .. } | EventoEco::AscensoIniciado { completa_en, .. } => self.programar_fin(id, *completa_en),
                EventoEco::AvanzadaObraIniciada { id: avanzada, completa_en, .. } => {
                    self.programar_fin_de_avanzada(*avanzada, *completa_en);
                    self.tr.tocar(Clase::Avanzada, *avanzada);
                }
                EventoEco::RecintoCelda { siguiente_en: Some(en), .. } => self.programar_fin(id, *en),
                EventoEco::PuebloMarcado { id: pueblo, .. }
                | EventoEco::PuebloEntrega { id: pueblo, .. }
                | EventoEco::PuebloObraIniciada { id: pueblo, .. }
                | EventoEco::PuebloCompletado { id: pueblo }
                | EventoEco::PuebloLleno { id: pueblo }
                | EventoEco::PuebloDestruido { id: pueblo }
                | EventoEco::AldeaMarcada { id: pueblo, .. }
                | EventoEco::AldeaMejoraMarcada { id: pueblo, .. }
                | EventoEco::AldeaSubio { id: pueblo, .. }
                | EventoEco::ExtractorMejoraMarcada { id: pueblo, .. }
                | EventoEco::ExtractorSubio { id: pueblo, .. }
                | EventoEco::PuebloMejoraCancelada { id: pueblo, .. } => self.tr.tocar(Clase::Pueblo, *pueblo),
                EventoEco::AvanzadaObraMarcada { id: avanzada, .. }
                | EventoEco::AvanzadaEntrega { id: avanzada, .. }
                | EventoEco::AvanzadaCompletada { id: avanzada, .. }
                | EventoEco::AvanzadaDestruida { id: avanzada }
                | EventoEco::AvanzadaObraCancelada { id: avanzada, .. } => self.tr.tocar(Clase::Avanzada, *avanzada),
                _ => {}
            }
        }
        if sucesos.iter().any(|s| matches!(s, EventoEco::RecintoComprometido { .. } | EventoEco::RecintoAbandonado { .. } | EventoEco::RecintoCelda { .. })) {
            self.sincronizar_recintos(id);
        }
        let Some(a) = self.estado.asentamientos.get(&id) else { return };
        let (punto, reglas, faccion) = (a.posicion, &self.estado.reglas.economia.datos, a.faccion);
        for e in sucesos.iter().filter(|e| !matches!(e, EventoEco::Ruinas { .. })) {
            self.tr.emitir(&self.estado, evento_nucleo(id, t, punto, e, reglas));
        }
        self.tr.tocar(Clase::Asentamiento, id);
        self.misiones_de_sucesos(id, t, sucesos);
        let datos = &self.estado.reglas.economia.datos;
        let obra_de_pueblo: Vec<(u64, Tipo)> = self.estado.asentamientos.get(&id).map(|a| a.economia.pueblos.iter().map(|p| (p.id, if p.tiene_corrales(datos) { Tipo::Corral } else { p.tipo })).collect()).unwrap_or_default();
        let tipo_de_pueblo = |p: u64| obra_de_pueblo.iter().find(|&&(x, _)| x == p).map(|&(_, t)| t);
        let pueblo_completado = sucesos.iter().any(|s| matches!(*s, EventoEco::PuebloCompletado { .. }));
        if pueblo_completado || sucesos.iter().any(|s| matches!(s, EventoEco::EdificioCompletado { .. } | EventoEco::MejoraCompletada { .. } | EventoEco::NivelSubio { .. })) {
            self.mirar_aparicion(faccion);
        }
        let mut palacio = false;
        for s in sucesos {
            let hecho = match *s {
                EventoEco::EdificioCompletado { id: e, tipo, arrasado, .. } => {
                    palacio |= tipo == Tipo::Palacio;
                    (!arrasado).then(|| tecnologia::epicas::Hecho::obra(id as u32, faccion, e, tipo, None))
                }
                EventoEco::MejoraCompletada { id: e, nivel } => {
                    let tipo = self.estado.asentamientos.get(&id).and_then(|a| a.economia.edificios.iter().find(|x| x.id == e)).map(|x| x.tipo);
                    tipo.map(|tipo| tecnologia::epicas::Hecho::obra(id as u32, faccion, e, tipo, Some(nivel)))
                }
                EventoEco::NivelSubio { nivel } => Some(tecnologia::epicas::Hecho::ascenso(id as u32, faccion, nivel.min(u8::MAX as u32) as u8)),
                EventoEco::PuebloCompletado { id: p } => tipo_de_pueblo(p).map(|tipo| tecnologia::epicas::Hecho::obra(id as u32, faccion, 0x8000_0000 | p as u32, tipo, None)),
                _ => None,
            };
            self.hecho_epico(hecho);
        }
        if palacio {
            self.revisar_residentes(id, t);
        }
        let record = self.estado.asentamientos.get(&id).map_or(0, |a| a.economia.nivel_record);
        for s in sucesos {
            if matches!(*s, EventoEco::NivelSubio { nivel } if nivel <= record) {
                continue;
            }
            if let &EventoEco::NivelSubio { nivel } = s {
                let por_nivel = self.estado.reglas.economia.politica.prestigio.ascenso_por_nivel;
                self.dar_prestigio(t, faccion, por_nivel.saturating_mul(i64::from(nivel)), super::prestigio::motivo::ASCENSO);
            }
            let hecho = match s {
                EventoEco::EdificioCompletado { arrasado: false, .. } => (politica::nivel::Hecho::EdificioCompletado, super::experiencia::motivo::EDIFICIO),
                &EventoEco::NivelSubio { nivel } => (politica::nivel::Hecho::Ascenso { nivel }, super::experiencia::motivo::ASCENSO),
                _ => continue,
            };
            self.dar_experiencia_por(t, faccion, hecho.0, hecho.1);
        }
    }

    pub fn bajar_nivel_de_plaza(&mut self, t: Instante, id: u64, nivel: u32) -> bool {
        let Estado { reglas, asentamientos, .. } = &mut self.estado;
        let Some(a) = asentamientos.get_mut(&id) else { return false };
        let (operativo, alcanzado, faccion) = (a.nivel_actual(), a.nivel(), a.faccion);
        if !a.economia.bajar_nivel(&reglas.economia.datos, nivel) {
            return false;
        }
        let (operativo_ahora, alcanzado_ahora) = (a.nivel_actual(), a.nivel());
        self.tr.tocar(Clase::Asentamiento, id);
        self.tr.tocar(Clase::Faccion, u64::from(faccion));
        self.contar_alcanzado(Some(alcanzado), Some(alcanzado_ahora));
        self.contar_nivel(t, faccion, Some(operativo), Some(operativo_ahora));
        self.revisar_residentes(id, t);
        self.mirar_misiones(t, Dueno::Asentamiento(id));
        true
    }

    pub(super) fn arruinar(&mut self, t: Instante, id: u64, motivo: MotivoRuina, ganador: Option<u32>) {
        let Some(a) = self.estado.asentamientos.get(&id) else { return };
        let faltantes = match &motivo {
            MotivoRuina::Mantenimiento(f) => f.iter().fold(0i64, |m, &r| m | 1 << recurso_a_u8(r)),
            _ => 0,
        };
        let mut datos = vec![("faltantes", faltantes)];
        datos.extend(ganador.map(|g| ("por", i64::from(g))));
        let hecho = EventoNucleo { asentamientos: vec![id], punto: Some(a.posicion), datos, valores: vec![("motivo", Dato::Texto(motivo.nombre().to_owned()))], facciones: ganador.into_iter().collect(), ..EventoNucleo::nuevo("asentamiento.ruinas", t, vec![]) };
        self.tr.emitir(&self.estado, hecho);
        self.disolver_convocatorias_de_plaza(t, id);
        let Some(a) = self.estado.asentamientos.remove(&id) else { return };
        let nivel_actual = a.nivel_actual();
        let incidentes_de_la_plaza = Nucleo::incidentes_de(&a.economia);
        self.contar_alcanzado(Some(a.nivel()), None);
        self.tr.arruinadas.push((id, a.faccion));
        for p in &a.parcelas {
            self.estado.parcelas_ocupadas.remove(p);
        }
        for p in &a.economia.pueblos {
            if let Some(n) = p.nodo() {
                self.estado.nodos_reclamados.remove(&n);
            }
            self.tr.tocar(Clase::Pueblo, p.id);
            self.olvidar_ruta_de_acarreo(p.id);
            self.liberar_guarnicion_de_pueblo(p.id, |_| true);
        }
        self.liberar_guarnicion_de_visita(id, |_| true);
        let nodos = self.geografia.as_ref().map_or(&[][..], |g| &g.mapa.nodos[..]);
        let pueblos: Vec<(u64, Punto)> = a.economia.pueblos.iter().filter_map(|p| crate::economia::posicion_de_pueblo(nodos, p).map(|pos| (p.id, pos))).collect();
        let avanzadas: Vec<(u64, Punto)> = a.economia.avanzadas.iter().map(|v| (v.id, v.posicion)).collect();
        self.vaciar_pueblos_y_avanzadas(t, id, &pueblos, &avanzadas);
        self.avanzadas_de_la_madre_arruinada(a.economia.avanzadas, t);
        self.estado.contactos.retain(|&(x, y)| x != id && y != id);
        self.quitar_plaza(id, a.faccion);
        self.residentes_tras_la_ruina(id);
        self.estado.participacion.remove(&id);
        self.estado.recurrentes.tablones.remove(&crate::misiones::Dueno::Asentamiento(id));
        self.contar_nivel(t, a.faccion, Some(nivel_actual), None);
        self.estado.generaciones.subir(id);
        self.reubicar_residentes(id, a.posicion, t);
        self.cerrar_comercio(id, comercio::ruina::Motivo::Ruina, t);
        self.reconciliar_cercos(id, t);
        self.bandidos_de_plaza_arruinada(id, t);
        self.incidentes_de_plaza_arruinada(id, incidentes_de_la_plaza, t);
        self.levantamiento_de_plaza_arruinada(id, a.faccion, a.posicion, t);
        self.tr.tocar(Clase::Faccion, u64::from(a.faccion));
        if combate::conquista::faccion_derrotada(self.plazas_de(a.faccion).count()) {
            let ganador = ganador.filter(|&g| g != a.faccion);
            self.registrar_derrota(a.faccion, ganador);
            self.diplomacia_tras_derrota(t, a.faccion);
            self.emitir_propio(t, "faccion.derrotada", vec![], vec![("faccion", a.faccion as i64), ("por", ganador.map_or(0, i64::from))]);
            self.reprogramar_anillos(t);
        }
    }

    fn cupo_ocupado(&self, id: u64, faccion: u32, objetivo: u32) -> u32 {
        self.plazas_de(faccion).filter(|o| o.id != id && (o.economia.tomada.map_or(o.nivel_actual(), |tm| tm.nivel_reservado) == objetivo || o.economia.ascenso.is_some_and(|s| s.nivel_objetivo == objetivo))).count() as u32
    }

    pub fn cupos_de_faccion(&self, faccion: u32) -> CuposDeFaccion {
        let r = &self.estado.reglas.economia.politica.nivel;
        let nivel = self.nivel_de_faccion(faccion);
        CuposDeFaccion {
            cap: politica::nivel::cap_fundacion(r, nivel),
            plazas: self.plazas_de(faccion).count() as u32,
            caravanas: self.fundaciones_de(faccion) as u32,
            niveles: (2..=5).filter_map(|o| politica::nivel::cupo_nivel(r, nivel, o).map(|c| (o, c, self.cupo_ocupado(u64::MAX, faccion, o)))).collect(),
        }
    }

    fn cupo_para_recuperar(&self, id: u64, nivel_faccion: u32) -> bool {
        let a = &self.estado.asentamientos[&id];
        let siguiente = a.nivel_actual() + 1;
        a.nivel_actual() >= a.nivel()
            || politica::nivel::cupo_nivel(&self.estado.reglas.economia.politica.nivel, nivel_faccion, siguiente).is_none_or(|c| self.cupo_ocupado(id, a.faccion, siguiente) < c)
    }

    pub(super) fn liberar_fuente(&mut self, id: u64, fuente: Option<Fuente>) {
        match fuente {
            Some(Fuente::Parcela(p)) => {
                self.estado.parcelas_ocupadas.remove(&p);
                if let Some(a) = self.estado.asentamientos.get_mut(&id) {
                    a.parcelas.remove(&p);
                }
            }
            None => {}
        }
    }

    pub(super) fn ejecutar_economia(&mut self, t: Instante, p: &Peticion) -> Result<Option<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let sin_cambios = || Respuesta::sin_cambios(v);
        let (Comando::AnadirEdificio { asentamiento, .. }
        | Comando::QuitarDeCola { asentamiento, .. }
        | Comando::CancelarConstruccion { asentamiento, .. }
        | Comando::MoverEnCola { asentamiento, .. }
        | Comando::MejorarEdificio { asentamiento, .. }
        | Comando::AsignarBuey { asentamiento, .. }
        | Comando::ElegirReceta { asentamiento, .. }
        | Comando::AlternarAutoConstruccion { asentamiento, .. }
        | Comando::AlternarReceta { asentamiento, .. }
        | Comando::PausarConsumo { asentamiento, .. }
        | Comando::ElegirPoliticaAlimentaria { asentamiento, .. }
        | Comando::CelebrarFiesta { asentamiento, .. }
        | Comando::CalibrarReserva { asentamiento, .. }
        | Comando::SolicitarAscenso { asentamiento }
        | Comando::ActivarPolitica { asentamiento, .. }) = &p.comando
        else {
            unreachable!("solo se llama con órdenes de economía")
        };
        let id = *asentamiento;
        let Some(plaza) = self.estado.asentamientos.get(&id) else { return Err(rechazo(rechazos::ASENTAMIENTO_DESCONOCIDO, ids::asentamiento(id))) };
        let faccion = plaza.faccion;
        self.autorizar_en_plaza(p, id, None)?;
        let datos = self.estado.reglas.economia.datos.clone();
        let rechazo_obra = |e: ErrorObra| {
            let (c, m) = rechazo_de_obra(e);
            rechazo(c, m.into())
        };
        let mut creada = None;
        let mut sucesos: Vec<EventoEco> = vec![];
        match &p.comando {
            Comando::AnadirEdificio { tipo, .. } => {
                let antes = self.estado.asentamientos[&id].clone();
                let (nuevo, eventos) = self
                    .con_exterior(id, t, |eco, x| {
                        let mut ev = vec![];
                        (eco.anadir_manual(t, x.reglas, x, *tipo, &mut ev), ev)
                    })
                    .expect("la plaza existe y hay mundo");
                let eid = match nuevo {
                    Ok(eid) => eid,
                    Err(e) => {
                        self.estado.asentamientos.insert(id, antes);
                        return Err(rechazo_obra(e));
                    }
                };
                creada = Some(eid as u64);
                sucesos.extend(eventos);
            }
            Comando::QuitarDeCola { edificio, .. } => {
                let plaza = self.estado.asentamientos.get_mut(&id).expect("existe");
                let fuente = plaza.economia.edificio(*edificio).and_then(|e| e.fuente);
                plaza.economia.quitar_de_cola(&datos, *edificio).map_err(rechazo_obra)?;
                if plaza.economia.edificio(*edificio).is_none() {
                    plaza.urbe.quitar(*edificio);
                    self.liberar_fuente(id, fuente);
                    sucesos.push(EventoEco::Desencolada { id: *edificio });
                }
            }
            Comando::CancelarConstruccion { edificio, .. } => {
                let plaza = self.estado.asentamientos.get_mut(&id).expect("existe");
                let fuente = plaza.economia.edificio(*edificio).and_then(|e| e.fuente);
                if plaza.economia.cancelar_obra(t, &datos, *edificio, &mut sucesos).map_err(rechazo_obra)? {
                    plaza.urbe.quitar(*edificio);
                    self.liberar_fuente(id, fuente);
                }
            }
            Comando::MoverEnCola { edificio, arriba, .. } => {
                let eco = &mut self.estado.asentamientos.get_mut(&id).expect("existe").economia;
                let antes: Vec<(u32, i64)> = eco.edificios.iter().map(|e| (e.id, e.prioridad)).collect();
                eco.mover_en_cola(*edificio, *arriba).map_err(rechazo_obra)?;
                if eco.edificios.iter().map(|e| (e.id, e.prioridad)).eq(antes) {
                    return Err(sin_cambios());
                }
                sucesos.push(EventoEco::ColaReordenada);
            }
            Comando::MejorarEdificio { edificio, .. } => {
                let (r, ev) = self
                    .con_exterior(id, t, |eco, x| {
                        let mut ev = vec![];
                        (eco.mejorar_ahora(t, x.reglas, x, *edificio, &mut ev), ev)
                    })
                    .expect("la plaza existe y hay mundo");
                r.map_err(rechazo_obra)?;
                self.emitir_propio(t, "construccion.mejora_forzada", vec![id], vec![("edificio", *edificio as i64)]);
                sucesos.extend(ev);
            }
            Comando::AsignarBuey { edificio, .. } => {
                let precio = &self.estado.reglas.economia.comercio.flota.buey.costo;
                let eco = &mut self.estado.asentamientos.get_mut(&id).expect("existe").economia;
                let molino = eco.edificios.iter_mut().find(|e| e.id == *edificio).ok_or_else(|| rechazo_obra(ErrorObra::NoExiste))?;
                if molino.tipo != Tipo::Molino {
                    return Err(rechazo(rechazos::MOLINO_NO_ES_MOLINO, format!("ed-{edificio} no es un molino")));
                }
                if molino.buey {
                    return Err(rechazo(rechazos::MOLINO_YA_TIENE_BUEY, format!("el molino ed-{edificio} ya tiene su buey")));
                }
                if !eco.almacen.pagar(precio) {
                    return Err(rechazo_obra(ErrorObra::RecursosInsuficientes));
                }
                molino.buey = true;
                self.emitir_propio(t, "construccion.buey_asignado", vec![id], vec![("edificio", *edificio as i64)]);
            }
            Comando::ElegirReceta { edificio, insumo, .. } => {
                let eco = &mut self.estado.asentamientos.get_mut(&id).expect("existe").economia;
                eco.elegir_receta(&datos, *edificio, *insumo).map_err(|e| match e {
                    ErrorReceta::NoExiste => rechazo_obra(ErrorObra::NoExiste),
                    ErrorReceta::NoSeElige => rechazo(rechazos::RECETA_NO_SE_ELIGE, format!("ed-{edificio} no elige receta: solo los talleres con varias recetas")),
                    ErrorReceta::Desconocida => rechazo(rechazos::RECETA_DESCONOCIDA, format!("ed-{edificio} no tiene ninguna receta que produzca eso")),
                    ErrorReceta::TopePorPlaza => rechazo(rechazos::RECETA_TOPE_POR_PLAZA, "la plaza ya trabaja tantas recetas distintas de ese edificio como permite su nivel".into()),
                    ErrorReceta::SinCambios => sin_cambios(),
                })?;
                self.emitir_propio(t, "construccion.receta_elegida", vec![id], vec![("edificio", *edificio as i64), ("insumo", recurso_a_u8(*insumo) as i64)]);
            }
            Comando::AlternarAutoConstruccion { pausada, .. } => {
                if !self.estado.asentamientos.get_mut(&id).expect("existe").economia.alternar_auto_construccion(*pausada) {
                    return Err(sin_cambios());
                }
                self.emitir_propio(t, "construccion.auto_alternada", vec![id], vec![("pausada", *pausada as i64)]);
            }
            Comando::AlternarReceta { recurso, pausada, .. } => {
                if !self.estado.asentamientos.get_mut(&id).expect("existe").economia.alternar_receta(*recurso, *pausada) {
                    return Err(sin_cambios());
                }
                self.emitir_propio(t, "construccion.receta_alternada", vec![id], vec![("recurso", recurso_a_u8(*recurso) as i64), ("pausada", *pausada as i64)]);
            }
            Comando::PausarConsumo { recurso, pausado, .. } => {
                match self.estado.asentamientos.get_mut(&id).expect("existe").economia.pausar_consumo(&datos, *recurso, *pausado) {
                    None => return Err(rechazo(rechazos::CONSUMO_NO_SE_PAUSA, format!("{} no es un bien de consumo que se pueda pausar", recurso.nombre()))),
                    Some(false) => return Err(sin_cambios()),
                    Some(true) => {}
                }
                self.emitir_propio(t, "consumo.pausado", vec![id], vec![("recurso", recurso_a_u8(*recurso) as i64), ("pausado", *pausado as i64)]);
            }
            Comando::CelebrarFiesta { fiesta, .. } => {
                match self.estado.asentamientos.get_mut(&id).expect("existe").economia.celebrar_fiesta(&datos, t, *fiesta) {
                    Err(ErrorFiesta::NivelInsuficiente) => return Err(rechazo(rechazos::FIESTA_NIVEL_INSUFICIENTE, format!("el nivel de la plaza no alcanza para un {}", fiesta.nombre()))),
                    Err(ErrorFiesta::EnCurso) => return Err(rechazo(rechazos::FIESTA_EN_CURSO, "ya hay una fiesta en curso: una a la vez".into())),
                    Err(ErrorFiesta::EnDescanso) => return Err(rechazo(rechazos::FIESTA_EN_DESCANSO, "la plaza descansa de su última fiesta".into())),
                    Err(ErrorFiesta::SinBienes) => return Err(rechazo(rechazos::FIESTA_SIN_BIENES, format!("faltan oro o bienes para un {}", fiesta.nombre()))),
                    Ok(()) => {}
                }
            }
            Comando::ElegirPoliticaAlimentaria { politica, .. } => {
                match self.estado.asentamientos.get_mut(&id).expect("existe").economia.elegir_politica_alimentaria(&datos, t, *politica) {
                    Err(libre_desde) => {
                        let m = format!("la política alimentaria se cambió hace poco: se podrá cambiar a partir del instante {libre_desde}");
                        return Err(Respuesta::rechazo_con(rechazos::POLITICA_ALIMENTARIA_EN_ENFRIAMIENTO, m, v, Some(Detalle::DisponibleEn { instante: libre_desde })));
                    }
                    Ok(false) => return Err(sin_cambios()),
                    Ok(true) => {}
                }
                self.emitir_propio(t, "consumo.politica_alimentaria", vec![id], vec![("politica", *politica as i64)]);
            }
            Comando::CalibrarReserva { recurso, valor, .. } => {
                let eco = &mut self.estado.asentamientos.get_mut(&id).expect("existe").economia;
                let antes = eco.reserva_manual[recurso.indice()];
                eco.calibrar_reserva(&datos, *recurso, *valor);
                if eco.reserva_manual[recurso.indice()] == antes {
                    return Err(sin_cambios());
                }
            }
            Comando::SolicitarAscenso { .. } => {
                let objetivo = self.estado.asentamientos[&id].nivel() + 1;
                let cupo = politica::nivel::cupo_nivel(&self.estado.reglas.economia.politica.nivel, self.nivel_de_faccion(faccion), objetivo);
                let sin_cupo = cupo.is_some_and(|c| self.cupo_ocupado(id, faccion, objetivo) >= c);
                let (r, ev) = self
                    .con_exterior(id, t, |eco, x| {
                        let mut ev = vec![];
                        (eco.solicitar_ascenso(t, x.reglas, sin_cupo, &mut ev), ev)
                    })
                    .expect("la plaza existe y hay mundo");
                if let Err(bloqueos) = r {
                    let (codigo, _) = rechazo_de_bloqueo(&bloqueos[0]);
                    let todos: Vec<String> = bloqueos.iter().map(|b| rechazo_de_bloqueo(b).1).collect();
                    return Err(rechazo(codigo, format!("no se puede ascender: {}", todos.join("; "))));
                }
                sucesos.extend(ev);
            }
            Comando::ActivarPolitica { politica, cargo, .. } => {
                let nivel_faccion = self.nivel_de_faccion(faccion);
                let plaza = self.estado.asentamientos.get_mut(&id).expect("existe");
                let cargo_ocupado = p.admin || plaza.cargos.ocupado(*cargo);
                let eco = &mut plaza.economia;
                let activador = Activador { cargo: *cargo, cargo_ocupado, nivel_faccion, sala_consejo: eco.edificios.activos(Tipo::SalaConsejo) > 0 };
                let expira = eco.politicas.activar(&datos.politicas, politica, &activador, t).map_err(|e| {
                    let (c, m) = rechazo_de_politica(e);
                    rechazo(c, m.into())
                })?;
                let punto = self.estado.asentamientos[&id].posicion;
                let indice = datos.politicas.catalogo.iter().position(|q| &q.id == politica).map_or(-1, |i| i as i64);
                self.tr.emitir(&self.estado, EventoNucleo { codigo: "politica.activada".into(), en: t, ejercitos: vec![], asentamientos: vec![id], punto: Some(punto), datos: vec![("politica", indice), ("expiraEn", expira)], ..Default::default() });
                let faccion = self.estado.asentamientos[&id].faccion;
                self.avance(t, Dueno::Faccion(faccion), "politicas", 1);
                let clave = self.estado.generaciones.clave(id);
                self.estado.cola.programar(expira, PRIO_CADUCA_POLITICA, clave, Carga::CaducaPolitica);
            }
            _ => unreachable!("solo se llama con órdenes de economía"),
        }
        self.anotar_sucesos(id, t, &sucesos);
        self.tr.tocar(Clase::Asentamiento, id);
        Ok(creada)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CuposDeFaccion {
    pub cap: u32,
    pub plazas: u32,
    pub caravanas: u32,
    pub niveles: Vec<(u32, u32, u32)>,
}
