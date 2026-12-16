//! El interior de una plaza y de un campamento de mercenarios, vistos desde dentro (contrato 05 §3, 4H T3c): los ámbitos `ASENTAMIENTO` y `CAMPAMENTO`.
//!
//! - [`asentamiento`]: la plaza completa. El almacén y la población van **en escalones** (la economía va por minuto): cada contador lleva el valor del servidor y su tendencia «+N/min» (el neto real del
//!   último paso de minuto, guardado por plaza: `asentamiento::asentamiento::Tendencia`); la población es entera por clase. Con ellos, el medidor de mantenimiento y la nutrición (más la marca de recuperación), los edificios con
//!   su cola y sus fines exactos, las mejoras, los recintos de muralla y su obra, el trazado urbano, las políticas, el ascenso, el acceso por relación, la guarnición, quiénes están dentro, las
//!   caravanas aparcadas y la flota, y el asedio si lo hay. Es función del estado, no del instante en que se pide: dos proyecciones del mismo estado son iguales.
//! - [`mascara`] y [`aplicar`]: la plaza viaja con **cambios parciales con máscara** (decisión 2 del autor): del cambio solo van los campos que cambiaron, y la máscara dice cuáles, de modo que el paso
//!   de minuto manda el almacén, la población y poco más, no la ciudad entera. `aplicar` es lo que hace el cliente.
//! - [`campamento`]: el campamento de mercenarios completo (viaja entero, como todo lo demás): reclutas, stock en venta, contadores del mercado, residentes y presentes, préstamos y tropas que ofrece.
//!
//! Del sistema 5 (5E y 5H) viajan también los cargos, los fundadores, la puerta con sus vetos, si abre su almacén a los aliados y cuándo creó su última caravana.
//!
//! DUDA: el trazado de una pieza va en milésimas de unidad local como la del ticket (`Edificio.posicion` = centro de
//! su huella); la prioridad de un edificio en cola es su puntuación, recortada a 32 bits; la fuente de una Leñera se nombra `parcela-<n>`; de los edificios fijos de un campamento (taberna, mercado...) el motor solo conoce sus viviendas y su edificio militar; las celdas de cada recinto van enteras con su
//! `avance` (el cliente deduce las que están en pie y las que faltan) y el progreso de una mejora de recinto no se dibuja.

use super::propios::{batalla_sobre, cantidades, carro, celdas, constante, existencia, tipo_caravana, Espectador};
use super::{ficha_de_asentamiento, ids, punto};
use crate::estado::Clase;
use crate::nucleo::Nucleo;
use asentamiento::edificio::{Estado as EstadoEdificio, Fuente};
use asentamiento::recetas_unicas::receta_activa;
use asentamiento::recurso::TODOS;
use contrato::v1 as pb;
use militar::presencia::Ubicacion;
use std::collections::BTreeMap;
use std::sync::Arc;

fn ritmo_en_escalones(valor: base::Mil, tendencia: base::Mil, maximo: Option<base::Mil>) -> pb::Ritmo {
    pb::Ritmo { en_escalones: true, maximo, minimo: Some(0), por_minuto: tendencia, ..constante(valor) }
}

/// El grupo de la puerta en el contrato.
fn grupo_de_puerta(g: politica::Grupo) -> pb::GrupoPuerta {
    match g {
        politica::Grupo::Neutrales => pb::GrupoPuerta::GrupoNeutrales,
        politica::Grupo::Aliados => pb::GrupoPuerta::GrupoAliados,
        politica::Grupo::Enemigos => pb::GrupoPuerta::GrupoEnemigos,
        politica::Grupo::Aedas => pb::GrupoPuerta::GrupoAedas,
    }
}

/// Los titulares de los cargos locales de una plaza (5E): viajan en su interior y, desde fuera, en la ficha de las plazas propias (`FACCION`).
pub(crate) fn cargos(c: &politica::Cargos) -> pb::Cargos {
    use asentamiento::Cargo::*;
    let t = |x| c.titular(x).map(ids::heroe);
    pb::Cargos { gobernador_id: t(Gobernador), tesorero_id: t(Tesorero), general_id: t(General), maestro_obras_id: t(MaestroObras), maestro_caravanas_id: t(MaestroCaravanas) }
}

fn rect(r: &trazado::RectLocal) -> pb::RectLocal {
    pb::RectLocal { x: r.x, y: r.y, ancho: r.ancho.max(0) as u32, alto: r.alto.max(0) as u32 }
}


/// El trazado urbano de la plaza (calles, caminos y radio): va en su interior y, en `VISTA`, a quien está dentro de una plaza ajena (2026-10-29). `None` si ya no existe.
pub(crate) fn trazado_de(n: &Nucleo, id: u64) -> Option<pb::TrazadoUrbano> {
    Some(trazado_de_vista(&n.vista_ciudad(id)?))
}

/// El trazado de una vista de ciudad (la de una plaza, o la planta de un campamento o de un pueblo).
pub(crate) fn trazado_de_vista(v: &crate::urbanismo::VistaCiudad) -> pb::TrazadoUrbano {
    pb::TrazadoUrbano {
        layout_version: trazado::LAYOUT_VERSION,
        unidades_por_celda: trazado::CELDA_UL as u32,
        radio_ul: v.radio_ul,
        calles: v.calles.iter().map(rect).collect(),
        caminos: v.caminos.iter().map(rect).collect(),
    }
}

/// Una pieza de la planta de un campamento o de un pueblo (presentación pura): su id es el del lugar con el de la pieza (`camp-N-K`, `pueblo-N-K`).
pub(crate) fn pieza_de_planta(lugar: &str, x: &crate::urbanismo::PiezaVista) -> pb::Edificio {
    pb::Edificio {
        id: format!("{lugar}-{}", x.id),
        tipo: x.tipo.nombre().to_owned(),
        posicion: Some(punto(x.centro)),
        estado: pb::EstadoEdificio::EdificioActivo as i32,
        ambito: pb::AmbitoEdificio::Asentamiento as i32,
        rotado: x.rotado,
        ancho: x.rect.ancho.max(0) as u32,
        alto: x.rect.alto.max(0) as u32,
        ..Default::default()
    }
}

/// Un edificio de la plaza `id` como lo ve quien está dentro de ella, con su huella en la ciudad: en `ASENTAMIENTO` va tal cual; la plaza ajena vista desde dentro (`vista::plaza_desde_dentro`)
/// le quita lo que no se ve.
pub(crate) fn edificio(id: u64, b: &asentamiento::edificio::Edificio, ciudad: &crate::urbanismo::VistaCiudad) -> pb::Edificio {
    let pieza = ciudad.piezas.iter().find(|x| x.id == b.id);
    pb::Edificio {
        id: ids::edificio(id, b.id),
        tipo: b.tipo.nombre().to_owned(),
        posicion: pieza.map(|x| punto(x.centro)),
        estado: match b.estado {
            EstadoEdificio::EnCola => pb::EstadoEdificio::EdificioEnCola,
            EstadoEdificio::EnConstruccion => pb::EstadoEdificio::EdificioEnConstruccion,
            EstadoEdificio::Activo => pb::EstadoEdificio::EdificioActivo,
        } as i32,
        completa_en_ms: b.completa_en.filter(|_| b.estado == EstadoEdificio::EnConstruccion),
        ambito: pb::AmbitoEdificio::Asentamiento as i32,
        fuente_id: b.fuente.map(|Fuente::Parcela(x)| ids::parcela(x)),
        nivel_interno: Some(u32::from(b.nivel_interno)),
        mejora: b.mejora.map(|m| pb::MejoraEnCurso { nivel_objetivo: u32::from(m.nivel_objetivo), completa_en_ms: m.completa_en }),
        rotado: pieza.is_some_and(|x| x.rotado),
        semilla_saturada: pieza.is_some_and(|x| x.semilla_saturada),
        ancla_llena: pieza.is_some_and(|x| x.ancla_llena),
        mejora_en_cola: b.mejora_en_cola.then(|| u32::from(b.nivel_interno) + 1),
        prioridad: b.en_cola().then(|| u32::try_from(b.prioridad.max(0)).unwrap_or(u32::MAX)),
        pausado_por_almacen_lleno: b.pausado_por_almacen,
        danado: b.danado,
        buey: b.buey,
        ancho: pieza.map_or(0, |x| x.rect.ancho.max(0) as u32),
        alto: pieza.map_or(0, |x| x.rect.alto.max(0) as u32),
        ..Default::default()
    }
}

/// Los recintos de muralla de la plaza `id`: sus celdas en el orden del anillo con las que están en pie (`avance`), su nivel y la mejora en curso.
pub(crate) fn recintos(id: u64, eco: &asentamiento::asentamiento::Asentamiento) -> Vec<pb::Recinto> {
    eco.recintos
        .iter()
        .map(|r| pb::Recinto {
            id: ids::recinto(id, r.id),
            nivel: u32::from(r.nivel),
            celdas: celdas(&r.celdas),
            avance: r.levantadas() as u32,
            mejorando_a: r.mejora.map(|m| u32::from(m.nivel)),
            mejoradas: r.mejora.map(|m| (m.avance + 1).max(0) as u32),
            siguiente_celda_en_ms: r.siguiente_celda_en,
            comprometido_en_ms: r.comprometido_en,
            completado_en_ms: r.completado_en,
        })
        .collect()
}

/// La forja de la plaza y los metales que abre su Armería (Heroe_Y_Tropa §4.6): van a quien está dentro, sea o no de su Facción, y a `ADMIN`. Los metales, los de `OBJETOS.metales`
/// cuya tecnología tiene adoptada la Facción de la plaza (el de inicio, siempre); ninguno sin Armería activa.
pub(crate) fn forja_de(n: &Nucleo, a: &crate::estado::Asentamiento) -> (pb::ForjaPlaza, Vec<String>) {
    use asentamiento::edificio::Edificios;
    let e = n.estado();
    let apertura = |x: &crate::estado::AperturaForja| Some(pb::AperturaForja { abierta: x.abierta, recargo_pct: x.recargo_pct });
    let f = &a.forja;
    let forja = pb::ForjaPlaza { aliados: apertura(&f.aliados), neutrales: apertura(&f.neutrales), enemigos: apertura(&f.enemigos), fondo: f.fondo };
    let metales = if a.economia.edificios.activos(asentamiento::Tipo::Armeria) > 0 {
        e.reglas.economia.militar.objetos.metales.iter().filter(|(_, t)| t.as_ref().is_none_or(|t| e.tiene_tecnologia(a.faccion, t))).map(|(m, _)| m.clone()).collect()
    } else {
        Vec::new()
    };
    (forja, metales)
}

/// La plaza completa para quien está dentro, o `None` si ya no existe.
pub fn asentamiento(n: &Nucleo, id: u64) -> Option<pb::Asentamiento> {
    let e = n.estado();
    let a = e.asentamientos.get(&id)?;
    let (eco, datos) = (&a.economia, &e.reglas.economia.datos);
    let ciudad = n.vista_ciudad(id)?;
    let mut p = ficha_de_asentamiento(a, &n.poligono_zona(id), batalla_sobre(n, Ubicacion::Asentamiento(id as u32)));
    p.version = n.version_de(Clase::Asentamiento, id);
    p.version_interior = n.version_interior(id)?;

    p.racha_mantenimiento_sano = Some(eco.medidor.racha);
    let (t, entera) = (&eco.tendencia, |v: i64| v * 1_000);
    let (pesants, artesanos, nobleza) = eco.poblacion.enteros();
    p.poblacion = Some(pb::Poblacion {
        pesants: Some(ritmo_en_escalones(entera(pesants), entera(t.poblacion[0]), None)),
        artesanos: Some(ritmo_en_escalones(entera(artesanos), entera(t.poblacion[1]), None)),
        nobleza: Some(ritmo_en_escalones(entera(nobleza), entera(t.poblacion[2]), None)),
        en_recuperacion: eco.poblacion.recuperando,
    });
    p.almacen = TODOS.iter().map(|&r| (r.nombre().to_owned(), existencia(&eco.almacen, r, Some(t)))).collect();
    p.medidor_mantenimiento = Some(ritmo_en_escalones(eco.medidor.valor, 0, Some(100_000)));
    p.nutricion = Some(ritmo_en_escalones(eco.poblacion.nutricion, 0, Some(100_000)));

    let paradas = eco.recetas_paradas(datos);
    p.edificios = eco
        .edificios
        .iter()
        .map(|b| pb::Edificio {
            // La receta que trabaja (la de partida si no se eligió) y, si la plaza bajó de nivel y ya no cabe, que está parada (2026-11-09).
            receta: receta_activa(&datos.catalogo, b).map(|r| r.nombre().to_owned()),
            receta_parada: paradas.contains(&b.id),
            ..edificio(id, b, &ciudad)
        })
        .collect();
    p.recintos = recintos(id, eco);
    p.trazado = trazado_de(n, id);

    p.casas_compradas = e.militar.residentes_de(id).filter(|h| !n.es_personal(h.heroe.id)).map(|h| ids::heroe(h.heroe.id)).collect();
    p.presentes_ids = n.heroes().filter(|h| matches!(h.heroe.presencia.ubicacion, Ubicacion::Asentamiento(x) if u64::from(x) == id)).map(|h| ids::heroe(h.heroe.id)).collect();
    let guarnicion: Vec<&militar::escuadra::Escuadra> = n.escuadras_de_guarnicion(id).into_iter().filter(|s| s.con_soldados()).collect();
    p.guarnicion_ids = guarnicion.iter().map(|s| ids::escuadra(s.id)).collect();
    p.guarnicion = guarnicion.iter().map(|s| pb::GuarnicionInforme { tropa_id: s.tropa.nombre().to_owned(), cantidad: s.cantidad.max(0) as u32, heroe_id: ids::heroe(s.heroe) }).collect();
    p.cupo_guarnicion = u32::try_from(n.cupo_de_guarnicion(id).unwrap_or(0)).unwrap_or(0);
    p.puerta_cerrada_a = n.puerta_cerrada_a(id).unwrap_or_default().iter().map(|g| grupo_de_puerta(g) as i32).collect();
    p.vetados_ids = a.puerta.vetados.iter().map(|&h| ids::heroe(h)).collect();
    p.cargos = Some(cargos(&a.cargos));
    p.fundadores_ids = a.fundadores.iter().map(|&h| ids::heroe(h)).collect();
    // Si abre su almacén a los aliados (5D) y cuándo creó su última caravana (el cooldown de crearlas, compartido con la Caravana de Fundación), desde 5H.
    p.permite_reabastecer_aliados = a.permite_reabastecer_aliados;
    p.almacen_cerrado_a_ciudadanos = a.almacen_cerrado_a_ciudadanos;
    p.reclutamiento_cerrado_a_ciudadanos = a.reclutamiento_cerrado_a_ciudadanos;
    p.estilo_epoca = Some(super::estilo_epoca(a.estilo));
    let (forja, metales) = forja_de(n, a);
    (p.forja, p.metales_armeria) = (Some(forja), metales);
    p.ultima_caravana_creada_en_ms = e.comercio.ultima_caravana.get(&id).copied();
    p.caravanas_aparcadas_ids = e.comercio.flota.iter().filter(|c| c.estado == comercio::caravana::EstadoCaravana::Aparcada && c.anfitriona.is_some_and(|x| u64::from(x) == id)).map(|c| ids::caravana(c.id)).collect();
    p.flota_ids = e.comercio.flota.iter().filter(|c| u64::from(c.origen) == id).map(|c| ids::caravana(c.id)).collect();
    p.carros_libres = e.comercio.carros_libres.get(&id).map_or_else(Vec::new, |l| l.iter().map(carro).collect());
    // Las perdidas de las últimas 24 h (2026-12-12): la lista se poda al apuntar otra, así que aquí se filtra por la hora.
    p.caravanas_perdidas = e.comercio.perdidas.get(&id).map_or_else(Vec::new, |l| {
        l.iter()
            .filter(|x| e.ahora - x.en < crate::estado_comercio::VIDA_PERDIDA)
            .map(|x| pb::CaravanaPerdida {
                caravana_id: ids::caravana(x.caravana),
                nombre: x.nombre.clone(),
                tipo: tipo_caravana(x.tipo) as i32,
                causa: x.causa as i32,
                posicion: Some(punto(x.posicion)),
                contenido: Some(cantidades(x.contenido.iter().map(|(&r, &n)| (r, n)))),
                carros: x.carros,
                perdida_en_ms: x.en,
            })
            .collect()
    });

    let duracion = datos.politicas.duracion_minutos * base::MS_POR_MINUTO;
    p.politicas_activas = eco
        .politicas
        .activas()
        .iter()
        .map(|x| pb::PoliticaActiva { id: format!("pol-{id}-{}-{}", x.cargo.clave(), x.id), politica_id: x.id.clone(), cargo: x.cargo.clave().to_owned(), activada_en_ms: x.expira_en - duracion, expira_en_ms: x.expira_en })
        .collect();
    p.ascenso = eco.ascenso.map(|x| pb::AscensoEnCurso { nivel_objetivo: x.nivel_objetivo, iniciado_en_ms: x.iniciado_en, completa_en_ms: x.completa_en });
    p.mantenimiento = Some(cantidades(n.mantenimiento_de_plaza(id)));
    let (mano, pueblos) = eco.mano_de_obra(datos);
    p.mano_de_obra = Some(pb::ManoDeObra { ratio_pesants: mano.pesants, ratio_artesanos: mano.artesanos, requeridos_pesants: mano.requeridos_pesants, requeridos_pueblos: pueblos, requeridos_artesanos: mano.requeridos_artesanos });
    p.extraccion_con_todos = Some(cantidades(n.extraccion_de_plaza(id)));
    (p.espacio_comercio_usado, p.espacio_comercio_oro_usado, p.espacio_comercio_total) = n.espacio_de_comercio_de(id);
    p.insolvencia_ascenso = eco.aviso_solvencia.0.iter().map(|f| pb::Insolvencia { recurso: f.recurso.nombre().to_owned(), llega: f.llega, pide: f.pide }).collect();
    p.ocupacion_hasta_ms = a.ocupada_hasta;
    // Tomada (Orden_Publico §10.3): por dentro, con el suelo de su población y cuándo pierde el próximo nivel (el siguiente múltiplo del deterioro desde que quedó tomada, contado desde su último minuto).
    let deterioro = datos.orden.tomada.deterioro;
    p.tomada = eco.tomada.map(|t| pb::PlazaTomada {
        desde_ms: t.desde,
        nivel: t.nivel_reservado,
        poblacion_minima: t.suelo_poblacion,
        proximo_deterioro_ms: (eco.nivel_actual() > 1).then(|| t.desde + ((eco.ultimo_minuto - t.desde) / deterioro + 1) * deterioro),
    });
    p.retomada_hasta_ms = eco.retomada_hasta;
    p.empuje_hasta_ms = eco.en_empuje(datos, n.ahora()).then(|| eco.empuje_hasta(datos));
    p.oro_protegido = eco.oro_protegido(datos);
    p.tesoro_sin_saqueo_hasta_ms = eco.tesoro_sin_saqueo_hasta.filter(|&h| n.ahora() < h);
    p.fiesta = eco.fiesta_en_curso(datos, n.ahora()).map(|(f, hasta_ms)| pb::FiestaEnCurso { id: f.nombre().to_owned(), hasta_ms });
    p.fiesta_descanso_hasta_ms = eco.fiesta_descanso_hasta(datos, n.ahora());
    let (orden, tramo) = (&eco.orden, eco.estado_orden(datos));
    p.orden_publico = Some(pb::OrdenPublico {
        efectivo: orden.efectivo,
        hacia: orden.calculo.objetivo,
        sin_tope_de_comida: orden.calculo.estructural,
        sin_incidentes: orden.calculo.sin_incidentes,
        estado: tramo.id.clone(),
        factores: orden.calculo.factores.iter().map(|(id, puntos)| pb::FactorDeOrden { id: id.clone(), puntos: *puntos }).collect(),
        guarnicion: orden.calculo.guarnicion,
        guarnicion_requerida: orden.calculo.requerida,
        factor_produccion: tramo.factor_produccion,
        factor_demografico: tramo.factor_demografico,
    });
    p.bandidos_reaparecen_en_ms = e.combate.reaparecen.get(&id).copied();
    p.levantamiento = super::propios::levantamiento(n, id, true);
    p.auto_construccion_pausada = eco.auto_pausada;
    p.recetas_pausadas = eco.recetas_pausadas.iter().map(|r| r.nombre().to_owned()).collect();
    p.consumo_pausado = eco.consumo_pausado.iter().map(|r| r.nombre().to_owned()).collect();
    // Lo que come por minuto (2026-11-19): la población y, aparte, la guarnición (el campamento de sus residentes), que come después de ella. Desde el 2026-12-02, lo que comieron de
    // verdad en el último paso, con su necesidad y la saciedad; antes del primer paso (la saciedad aún a 0), la previsión con el almacén de ahora.
    let t = &eco.tendencia;
    let comido = |v| asentamiento::asentamiento::con_lo_comido(vec![], v);
    let (poblacion, guarnicion) = if t.saciedad > 0 {
        (comido(&t.comida_poblacion), comido(&t.comida_guarnicion))
    } else {
        let poblacion = eco.comida_de_poblacion(datos);
        let guarnicion = n.comida_de_guarnicion(id, &poblacion);
        (poblacion, guarnicion)
    };
    p.comida_poblacion = Some(cantidades(poblacion));
    p.comida_guarnicion = Some(cantidades(guarnicion));
    (p.necesidad_poblacion, p.necesidad_guarnicion, p.saciedad) = (t.necesidad_poblacion, t.necesidad_guarnicion, t.saciedad);
    let (pob, alim) = (&eco.poblacion, &datos.poblacion.alimentaria);
    p.politica_alimentaria = eco.politica_alimentaria.nombre().to_owned();
    p.politica_alimentaria_libre_desde_ms = eco.politica_alimentaria_cambiada_en.map(|t| t + alim.enfriamiento_minutos * base::MS_POR_MINUTO);
    p.estado_alimentario = pob.estado(alim).nombre().to_owned();
    (p.cobertura_instantanea, p.cobertura_media) = (pob.cobertura_instantanea(alim), pob.cobertura_media());
    p.tramo_nutricion_desde = pob.banda(alim).nutricion_desde;
    p.mortalidad_activa = pob.mortalidad_activa(&datos.poblacion);
    p.umbral_recuperacion = datos.poblacion.hambre.umbral_recuperacion;
    p.bonus_bonanza = pob.bonus_bonanza(alim, eco.politica_alimentaria);
    p.multiplicador_crecimiento = asentamiento::datos::por(pob.factor_crecimiento_estado(alim), p.bonus_bonanza);
    p.multiplicador_talleres = pob.banda(alim).factor_produccion;
    p.multiplicador_recaudacion = pob.factor_recaudacion(alim, eco.politica_alimentaria);
    p.reserva_manual = Some(cantidades(TODOS.iter().copied().zip(eco.reserva_manual).filter(|&(_, v)| v != 0)));
    p.misiones = super::propios::misiones(n, crate::misiones::Dueno::Asentamiento(id));
    p.tablon = super::propios::tablon(n, crate::misiones::Dueno::Asentamiento(id));
    // La taberna de la plaza enseña, gratis, el tablón de los campamentos de su región (tanda 69 §8).
    if n.tiene_taberna_activa(id) {
        p.mercenarios_region = super::mercenarios::tablon_de(n, &n.campamentos_de_la_region(id));
    }
    p.contratos = super::mercenarios::contratos_de(n, id);
    p.participacion = n.participacion_en(id).map_or_else(Default::default, |m| m.iter().map(|(&h, &puntos)| (ids::heroe(h), puntos)).collect());
    Some(p)
}

pub use contrato::plaza::{aplicar, mascara, todos_los_campos};

/// El cambio de la plaza `id` para un cliente que tiene `antes` (la plaza que se le mandó por última vez), y la plaza que tendrá después. Con `antes`, un cambio **parcial con máscara** de lo que
/// cambió (ninguno si nada cambió); sin `antes` (el cliente reanuda y no se sabe qué tiene), la plaza entera, que sustituye a la suya. Una plaza que ya no existe se quita.
pub fn cambio_de_plaza(n: &Nucleo, id: u64, antes: Option<&pb::Asentamiento>) -> (Option<pb::Cambio>, Option<pb::Asentamiento>) {
    let cambio = |datos: pb::Asentamiento, reemplaza: bool, campos: Vec<String>| pb::Cambio {
        tipo: pb::TipoCambio::CambioActualiza as i32,
        entidad: pb::TipoEntidad::Asentamiento as i32,
        id: ids::asentamiento(id),
        datos: Some(pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::Asentamiento(datos)) }),
        reemplaza,
        campos,
        ..Default::default()
    };
    match (asentamiento(n, id), antes) {
        (None, _) => (Some(super::cambio_quita(pb::TipoEntidad::Asentamiento, ids::asentamiento(id))), None),
        (Some(ahora), None) => (Some(cambio(ahora.clone(), true, Vec::new())), Some(ahora)),
        (Some(ahora), Some(antes)) => (mascara(antes, &ahora).map(|(campos, datos)| cambio(datos, false, campos)), Some(ahora)),
    }
}

/// El campamento de mercenarios `c` del artefacto, completo, o `None` si no existe. Los reclutas son un ritmo (crecen solos hasta el tope de sus viviendas), el stock y los contadores del mercado
/// son lo que hay ahora; lo que cada héroe lleva comprado hoy (cupo) y su almacén personal van en su `Heroe` (`HEROE`).
pub fn campamento(n: &Nucleo, c: u32) -> Option<pb::CampamentoMercenarios> {
    let e = n.estado();
    let (mr, cm) = (&e.reglas.economia.militar, &e.reglas.economia.comercio);
    let reclutas = n.reclutas_de(c);
    let stock = n.stock_de_campamento(c)?;
    let mercado = &e.comercio.mercenarios.mercado;
    let residente = |h: &crate::estado_militar::HeroeNucleo| h.heroe.residencia == Some(militar::heroe::Residencia::Campamento(c));
    let prestamos = n.heroes().flat_map(|h| h.heroe.escuadras.iter()).filter(|s| s.prestada == Some(c)).map(|s| ids::escuadra(s.id));
    // Los que están dentro ahora: residentes y visitantes.
    let dentro = |h: &crate::estado_militar::HeroeNucleo| h.heroe.presencia.ubicacion == Ubicacion::Mercenarios(c);
    let planta = n.planta_de_campamento(c)?;
    let lugar = ids::campamento(c);
    Some(pb::CampamentoMercenarios {
        planta: planta.vista.piezas.iter().map(|x| pieza_de_planta(&lugar, x)).collect(),
        trazado: Some(trazado_de_vista(&planta.vista)),
        empalizada: planta.muro.iter().map(rect).collect(),
        empalizada_puerta: planta.puerta.iter().map(rect).collect(),
        residentes_ids: n.heroes().filter(|h| residente(h)).map(|h| ids::heroe(h.heroe.id)).collect(),
        eligieron_como_inicial: n.eligieron_como_inicial(c),
        bandidos_en_ms: e.combate.anillos.get(&c).copied(),
        poblacion: Some(pb::Ritmo {
            valor_en_t0: reclutas.poblacion,
            t0_ms: reclutas.en,
            por_minuto: mr.mercenarios.poblacion_por_hora * 1_000 / 60,
            maximo: Some(militar::mercenarios::tope(mr, mr.mercenarios.viviendas)),
            minimo: Some(0),
            ..Default::default()
        }),
        mercado: Some(cantidades(stock.stock.iter().map(|(&r, &v)| (r, v)))),
        contadores_mercado: mercado.contadores.iter().map(|(r, &v)| (r.nombre().to_owned(), u32::try_from(v).unwrap_or(u32::MAX))).collect(),
        repone_en_ms: mercado.repone_en,
        presentes_ids: n.heroes().filter(|h| dentro(h)).map(|h| ids::heroe(h.heroe.id)).collect(),
        prestamos_ids: prestamos.collect(),
        tropas_ofrecidas: n.tropas_del_campamento(c)?.into_iter().map(|t| t.nombre().to_owned()).collect(),
        cupo_diario: Some(cantidades(cm.mercenarios.cupo_diario.iter().map(|(&r, &v)| (r, v)))),
        ..campamento_de_fuera(n, c)?
    })
}

/// El campamento como se pinta en el mapa desde fuera (`VISTA`; tanda 5 de tráfico, 2026-12-07): dónde está, de qué origen son sus tiendas y sus edificios. Sin la planta ni quién
/// está dentro, que cuestan y no se pintan: cada entrada o salida de un héroe lo manda de nuevo a todo el que lo tiene a la vista (escalado, 2026-12-08).
pub fn campamento_de_fuera(n: &Nucleo, c: u32) -> Option<pb::CampamentoMercenarios> {
    let (puerta, origen) = (n.puerta_de_campamento(c)?, n.origen_de_campamento(c)?);
    let militar = n.edificio_militar(c)?.nombre().to_owned();
    Some(pb::CampamentoMercenarios {
        id: ids::campamento(c),
        version: n.version_de(Clase::Campamento, u64::from(c)),
        posicion: Some(punto(puerta)),
        origen,
        // Los fijos y el militar, en el orden del TypeScript (`[...edificiosFijos, militar]`: taberna, las viviendas y el mercado; paridad P7), y la Armería de nivel 1 (2026-11-19).
        edificios: std::iter::once("taberna".to_owned())
            .chain(std::iter::repeat_n("vivienda".to_owned(), n.estado().reglas.economia.militar.mercenarios.viviendas))
            .chain(["mercado".to_owned(), militar, "armeria".to_owned()])
            .collect(),
        ..Default::default()
    })
}

/// El campamento como lo ve quien está dentro (`CAMPAMENTO`) y la administración: el de [`campamento`] con su tablón de mercenarios y el fondo de refundación por Facción (lo de sus ciudadanos, §9.1; el contrato lo lleva
/// por Facción, `f-N`). Cada sesión ve **solo el de su propia Facción**; la administración, el de todas (decisión del autor 5G-b-7). La `VISTA` no lo lleva: es lo que hay dentro.
pub fn campamento_por_dentro(n: &Nucleo, c: u32, quien: Espectador) -> Option<pb::CampamentoMercenarios> {
    CampamentoVisto::de(n, c, quien).map(|v| v.entero())
}

/// El campamento de `CAMPAMENTO` como lo tiene un cliente, en dos partes que las sesiones **comparten** (escalado, 2026-12-08: con 200 dentro, cada sesión guardaba, copiaba y comparaba
/// su campamento entero en cada entrada, salida o compra). Dos sesiones con la misma parte la tienen igual sin mirarla.
#[derive(Clone)]
pub struct CampamentoVisto {
    /// Lo que es igual para todo el que mira ([`comun`]).
    comun: Arc<pb::CampamentoMercenarios>,
    /// Lo que depende de quién mira, y nada más ([`suyo`]).
    suyo: Arc<pb::CampamentoMercenarios>,
}

impl CampamentoVisto {
    /// El de ahora para `quien`, como va en su `Foto`.
    pub fn de(n: &Nucleo, c: u32, quien: Espectador) -> Option<Self> {
        Some(CampamentoVisto { comun: Arc::new(comun(n, c, quien == Espectador::Admin)?), suyo: Arc::new(suyo(n, c, Mira::de(n, c, quien))) })
    }

    fn entero(&self) -> pb::CampamentoMercenarios {
        let s = &*self.suyo;
        pb::CampamentoMercenarios { fondos: s.fondos.clone(), precios_mercado: s.precios_mercado.clone(), reclutables: s.reclutables.clone(), ..(*self.comun).clone() }
    }
}

/// De qué depende lo que el campamento enseña distinto a cada uno ([`suyo`]): a la administración, los fondos de todas las Facciones; a un jugador, los de la suya y, si reside en él, los
/// precios de reclutar, que salen de la reputación y las plazas de su Facción.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Mira {
    Admin,
    Jugador { faccion: Option<u32>, reside: bool },
}

impl Mira {
    fn de(n: &Nucleo, c: u32, quien: Espectador) -> Self {
        match quien {
            Espectador::Admin => Mira::Admin,
            Espectador::Heroe(h) => {
                let h = h.and_then(|h| n.heroe(h));
                Mira::Jugador { faccion: h.and_then(|h| h.faccion), reside: h.is_some_and(|h| h.heroe.residencia == Some(militar::heroe::Residencia::Campamento(c))) }
            }
        }
    }
}

/// Lo del campamento por dentro que es igual para todo el que mira: el de [`campamento`] con su tablón de mercenarios ofrecidos (de fuera, la `VISTA`, no se ve) y, salvo para la
/// administración, sin quién está dentro, que no lo enseña ninguna pantalla y viajaba entero cada vez que alguien entraba o salía (tanda 5 de tráfico, 2026-12-07).
fn comun(n: &Nucleo, c: u32, admin: bool) -> Option<pb::CampamentoMercenarios> {
    let mut p = campamento(n, c)?;
    p.tablon = super::mercenarios::tablon(n, c);
    if !admin {
        p.presentes_ids.clear();
    }
    Some(p)
}

/// Lo del campamento `c` que depende de quién mira, y nada más (con su `id` y su `version`): los fondos de refundación de su Facción (la administración, los de todas) y, a un jugador, lo que
/// le cobra ([`lo_que_cobra`]).
fn suyo(n: &Nucleo, c: u32, quien: Mira) -> pb::CampamentoMercenarios {
    let de_quien = |f: &u32| match quien {
        Mira::Admin => true,
        Mira::Jugador { faccion, .. } => faccion == Some(*f),
    };
    let facciones: std::collections::BTreeSet<u32> = n.estado().fundacion.fondos.get(&c).into_iter().flatten().filter_map(|(h, _)| n.heroe(*h).and_then(|h| h.faccion)).filter(de_quien).collect();
    let (precios_mercado, reclutables) = match quien {
        Mira::Admin => Default::default(),
        Mira::Jugador { faccion, reside } => lo_que_cobra(n, c, faccion, reside),
    };
    pb::CampamentoMercenarios {
        id: ids::campamento(c),
        version: n.version_de(Clase::Campamento, u64::from(c)),
        fondos: facciones.into_iter().map(|f| (ids::faccion(f), n.fondo_de_faccion(c, f))).filter(|(_, m)| !m.is_empty()).map(|(f, m)| (f, cantidades(m))).collect(),
        precios_mercado,
        reclutables,
        ..Default::default()
    }
}

/// Un reparto de los campamentos entre las sesiones que los tienen por dentro (escalado, 2026-12-08): cada parte de cada campamento se proyecta una vez (lo común; lo suyo, una por
/// [`Mira`]) y cada máscara se calcula una vez por cada par de partes distintas, la que tiene el cliente y la de ahora. Con todos al día, a una sesión le cuesta comparar dos punteros.
#[derive(Default)]
pub struct CampamentosRepartidos {
    /// Por campamento y si mira la administración; `None`: ya no existe.
    comunes: BTreeMap<(u32, bool), Option<Arc<pb::CampamentoMercenarios>>>,
    suyos: BTreeMap<(u32, Mira), Arc<pb::CampamentoMercenarios>>,
    /// Por las direcciones de la parte de antes y la de ahora, que se guardan con su máscara para que sigan vivas (una dirección liberada se reutiliza).
    mascaras: BTreeMap<(usize, usize), (Arc<pb::CampamentoMercenarios>, Arc<pb::CampamentoMercenarios>, Mascara)>,
}

type Mascara = Option<(Vec<String>, pb::CampamentoMercenarios)>;

impl CampamentosRepartidos {
    fn suyo(&mut self, n: &Nucleo, c: u32, quien: Espectador) -> Arc<pb::CampamentoMercenarios> {
        let mira = Mira::de(n, c, quien);
        self.suyos.entry((c, mira)).or_insert_with(|| Arc::new(suyo(n, c, mira))).clone()
    }

    fn mascara(&mut self, antes: &Arc<pb::CampamentoMercenarios>, ahora: &Arc<pb::CampamentoMercenarios>) -> Mascara {
        if Arc::ptr_eq(antes, ahora) {
            return None;
        }
        let clave = (Arc::as_ptr(antes) as usize, Arc::as_ptr(ahora) as usize);
        self.mascaras.entry(clave).or_insert_with(|| (antes.clone(), ahora.clone(), contrato::campamento::mascara(antes, ahora))).2.clone()
    }

    /// ¿Tiene el cliente lo suyo del campamento `c` (lo que le cobra y sus fondos) como está ahora? Cambia sin que cambie la versión (el stock de las plazas, la reputación): la sesión
    /// lo pregunta en cada reparto.
    pub fn lo_suyo_al_dia(&mut self, n: &Nucleo, c: u32, visto: &mut CampamentoVisto, quien: Espectador) -> bool {
        let ahora = self.suyo(n, c, quien);
        let igual = self.mascara(&visto.suyo, &ahora).is_none();
        if igual {
            // La de ahora, que comparte con las demás sesiones: en el reparto siguiente se comparan todas de una vez.
            visto.suyo = ahora;
        }
        igual
    }

    /// El cambio del campamento `c` en `CAMPAMENTO` para un cliente que tiene `antes` (el que se le mandó por última vez), y el campamento que tendrá después, como [`cambio_de_plaza`] (2026-12-07,
    /// recorte de tráfico): con `antes`, un cambio **parcial con máscara** de lo que cambió (ninguno si nada cambió); sin `antes`, el campamento entero, que sustituye al suyo. Uno que ya no existe se quita.
    pub fn cambio(&mut self, n: &Nucleo, c: u32, antes: Option<&CampamentoVisto>, quien: Espectador) -> (Option<pb::Cambio>, Option<CampamentoVisto>) {
        let cambio = |datos: pb::CampamentoMercenarios, reemplaza: bool, campos: Vec<String>| pb::Cambio {
            tipo: pb::TipoCambio::CambioActualiza as i32,
            entidad: pb::TipoEntidad::CampamentoMercenarios as i32,
            id: ids::campamento(c),
            datos: Some(pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::CampamentoMercenarios(datos)) }),
            reemplaza,
            campos,
            ..Default::default()
        };
        let admin = quien == Espectador::Admin;
        let Some(comun) = self.comunes.entry((c, admin)).or_insert_with(|| comun(n, c, admin).map(Arc::new)).clone() else {
            return (Some(super::cambio_quita(pb::TipoEntidad::CampamentoMercenarios, ids::campamento(c))), None);
        };
        let ahora = CampamentoVisto { comun, suyo: self.suyo(n, c, quien) };
        let Some(antes) = antes else { return (Some(cambio(ahora.entero(), true, Vec::new())), Some(ahora)) };
        let parcial = match (self.mascara(&antes.comun, &ahora.comun), self.mascara(&antes.suyo, &ahora.suyo)) {
            (None, None) => None,
            (Some((campos, datos)), None) | (None, Some((campos, datos))) => Some(cambio(datos, false, campos)),
            (Some((comunes, mut datos)), Some((suyos, de_suyo))) => {
                contrato::campamento::aplicar(&mut datos, &de_suyo, &suyos);
                // En el orden del contrato, como la máscara del campamento entero.
                let campos = contrato::campamento::todos_los_campos().into_iter().filter(|x| comunes.contains(x) || suyos.contains(x)).collect();
                Some(cambio(datos, false, campos))
            }
        };
        (parcial, Some(ahora))
    }
}

/// Lo que el campamento `c` cobra a quien está dentro (2026-10-27): el precio de cada bien de su mercado (el de `comprar_en_campamento`, igual para todos) y, si reside en él (`reside`), cada
/// tropa de su edificio militar con su precio para los de su `faccion` y si está desbloqueada. Cambia sin que cambie la versión (el stock de las plazas, la reputación): la sesión lo compara en cada reparto.
fn lo_que_cobra(n: &Nucleo, c: u32, faccion: Option<u32>, reside: bool) -> (BTreeMap<String, i64>, Vec<pb::TropaDeCampamento>) {
    let e = n.estado();
    let (cr, mr) = (&e.reglas.economia.comercio, &e.reglas.economia.militar);
    let Some(stock) = n.stock_de_campamento(c) else { return Default::default() };
    let tabla = n.tabla_de_precios();
    let precios = stock.stock.keys().filter_map(|&r| Some((r.nombre().to_owned(), comercio::mercenarios::precio_unitario(&cr.mercenarios, r, tabla.precio(r))?))).collect();
    let reclutables = reside
        .then(|| {
            let (factor, sin_plazas) = n.condiciones_de_recluta_de(faccion, n.ahora());
            let tropas = n.tropas_del_edificio_de_campamento(c)?;
            Some(
                tropas
                    .into_iter()
                    .map(|(t, desbloqueada)| {
                        let d = mr.tropas.tropa(t);
                        pb::TropaDeCampamento {
                            tropa_id: t.nombre().to_owned(),
                            desbloqueada,
                            precio_por_soldado: militar::mercenarios::precio_por_soldado(mr, d, factor, sin_plazas),
                            precio_escuadra: militar::mercenarios::precio(mr, d, d.unidades, factor, sin_plazas),
                            unidades: u32::try_from(d.unidades.max(0)).unwrap_or(u32::MAX),
                        }
                    })
                    .collect(),
            )
        })
        .flatten()
        .unwrap_or_default();
    (precios, reclutables)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_mascara_lleva_solo_lo_que_cambia_y_aplicarla_da_la_plaza_nueva() {
        let antes = pb::Asentamiento { id: "as-1".into(), version: 3, version_interior: 7, nivel: 2, edificios: vec![pb::Edificio { id: "ed-1-0".into(), ..Default::default() }], batalla_id: Some("b".into()), ..Default::default() };
        // Cambia un escalar, se borra un opcional y un campo vuelve a su valor por defecto.
        let ahora = pb::Asentamiento { id: "as-1".into(), version: 4, version_interior: 8, nivel: 3, edificios: vec![pb::Edificio { id: "ed-1-0".into(), ..Default::default() }], batalla_id: None, nivel_actual: 0, ..Default::default() };
        let (campos, datos) = mascara(&antes, &ahora).expect("hay cambios");
        assert_eq!(campos, ["version", "version_interior", "nivel", "batalla_id"]);
        assert!(datos.edificios.is_empty(), "lo que no cambia no viaja");
        let mut cliente = antes.clone();
        aplicar(&mut cliente, &datos, &campos);
        assert_eq!(cliente, ahora);
        assert_eq!((cliente.version, cliente.version_interior), (4, 8));
        // Sin cambios no hay máscara, aunque las versiones sean otras.
        assert_eq!(mascara(&ahora, &pb::Asentamiento { version: 9, version_interior: 12, ..ahora.clone() }), None);
        // La máscara de todo lo copia todo.
        let mut vacio = pb::Asentamiento::default();
        aplicar(&mut vacio, &ahora, &todos_los_campos());
        assert_eq!(vacio.nivel, 3);
        assert_eq!((vacio.version, vacio.batalla_id), (4, None));
    }

    #[test]
    fn una_mejora_en_cola_viaja_con_su_nivel_objetivo_y_su_prioridad_sin_ser_un_edificio_nuevo() {
        let ciudad = crate::urbanismo::VistaCiudad { radio_ul: 0, piezas: vec![], calles: vec![], caminos: vec![], murallas: vec![] };
        let mut b = asentamiento::edificio::Edificio::nuevo(4, asentamiento::catalogo::Tipo::Granero, EstadoEdificio::Activo);
        b.prioridad = 900;
        let sin = edificio(1, &b, &ciudad);
        assert_eq!((sin.mejora_en_cola, sin.prioridad), (None, None));
        b.mejora_en_cola = true;
        let en_cola = edificio(1, &b, &ciudad);
        assert_eq!((en_cola.estado, en_cola.mejora_en_cola, en_cola.prioridad), (pb::EstadoEdificio::EdificioActivo as i32, Some(2), Some(900)));
    }
}
