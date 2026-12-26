use super::{audiencia, batalla, ids, mercenarios, plan, punto, ritmo, sin_signo};
use crate::comando::ObjetivoAtaque;
use crate::estado_encargos::{Aceptacion, DuenoEncargo, EncargoDeTablon, FilaDeCerco, ObjetivoEncargo, ABASTECER, ASALTO, CARGOS_DE_ENCARGO, CORTAR, ESCOLTAR, MATERIALES, SALIDA};
use crate::proyeccion::vista::id_de_sitio;
use crate::estado::{Clase, Ejercito};
use crate::estado_cercos::Cerco;
use crate::estado_militar::{HeroeNucleo, PlazaRecordada};
use politica::relaciones::{RelacionPolitica, TipoRelacion};
use crate::memoria::TipoInformeRegion;
use crate::nucleo::{Nucleo, TokenDeJugador};
use crate::recompensas::{Elemento, Fija, Recompensa};
use asentamiento::orden::Incidente;
use asentamiento::avanzadas::{Avanzada, Estado as EstadoAvanzada, TipoObra};
use asentamiento::pueblos::{EstadoPueblo, Pueblo};
use asentamiento::{Almacen, Recurso};
use base::Mil;
use combate::cerco::Arma;
use combate::ciclo::{Batalla, EstadoBatalla};
use comercio::caravana::{Animal, Caravana, Carro, EstadoCaravana, TipoCaravana, TipoCarro};
use comercio::encargo::{Encargo, Fase, Modo, Parada, Punta};
use comercio::orden_mercado::{EstadoOrden, OrdenMercado, TipoOrden};
use contrato::v1 as pb;
use militar::convocatoria::{Convocatoria, Lugar, Seleccion};
use militar::escuadra::{Contenedor, Escuadra};
use militar::heroe::Residencia;
use objetos::datos::{Cifras, Tipo};
use objetos::{Equipo, Inventario, Pieza};
use militar::inspeccion::{Avistada, Contenido, Informe, Objetivo};
use militar::presencia::Ubicacion;
use militar::tipos::Carga;
use pb::entidad::Cuerpo;
use std::collections::BTreeMap;

pub type Proyectada = (pb::TipoEntidad, String, Cuerpo);

pub const ID_ESTADO_TECNOLOGIA: &str = "tecnologia";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Espectador {
    Heroe(Option<u64>),
    Admin,
}

pub(super) fn cantidades(c: impl IntoIterator<Item = (Recurso, Mil)>) -> pb::Cantidades {
    pb::Cantidades { por_id: c.into_iter().map(|(r, n)| (r.nombre().to_owned(), n)).collect() }
}

fn carga(c: &Carga) -> pb::Cantidades {
    cantidades(c.iter().map(|(&r, &n)| (r, n)))
}

pub(super) fn constante(valor: Mil) -> pb::Ritmo {
    ritmo(base::Ritmo::constante(valor, 0))
}

pub(super) fn existencia(a: &Almacen, r: Recurso, tendencia: Option<&asentamiento::asentamiento::Tendencia>) -> pb::Existencia {
    let i = r.indice();
    let (neto, producido, consumido, produccion) = tendencia.map_or((0, 0, 0, 0), |t| (t.almacen[i], t.producido[i], t.consumido[i], t.produccion[i]));
    // shortcut: al neto del último minuto, sin el cambio de saciedad al acabarse otro alimento; simular el almacén si el cliente lo pide.
    let baja = consumido - producido;
    pb::Existencia {
        autonomia_minutos: (baja > 0).then(|| a.visible(r) / baja),
        cantidad: Some(pb::Ritmo { en_escalones: true, maximo: Some(a.capacidad(r)), por_minuto: neto, ..constante(a.visible(r)) }),
        capacidad: a.capacidad(r),
        producido_por_minuto: producido,
        consumido_por_minuto: consumido,
        produccion_por_minuto: produccion.max(producido),
    }
}

pub(super) fn celdas(cs: &[trazado::CeldaMuro]) -> Vec<pb::CeldaMuro> {
    cs.iter()
        .map(|c| pb::CeldaMuro {
            col: c.celda.col,
            fila: c.celda.row,
            clase: match c.clase {
                trazado::ClaseCelda::Muro => pb::ClaseCelda::CeldaMuro,
                trazado::ClaseCelda::Puerta => pb::ClaseCelda::CeldaPuerta,
                trazado::ClaseCelda::Torre => pb::ClaseCelda::CeldaTorre,
            } as i32,
        })
        .collect()
}

pub(super) fn batalla_sobre(n: &Nucleo, lugar: Ubicacion) -> Option<String> {
    n.batalla_sobre(lugar).map(|b| n.uuid_de_batalla(b.id))
}

pub(super) fn nombre_de_heroe(n: &Nucleo, id: u64) -> String {
    n.estado().militar.nombres.get(&id).cloned().unwrap_or_else(|| format!("Héroe {id}"))
}

pub(super) fn aspecto_de_heroe(n: &Nucleo, id: u64) -> (bool, pb::Avatar) {
    let a = n.estado().militar.aspectos.get(&id).cloned().unwrap_or_default();
    (a.femenino, pb::Avatar { cabeza_id: a.cabeza, pelo_id: a.pelo, barba_id: a.barba, cejas_id: a.cejas })
}

pub(super) fn atributos(r: &militar::Reglas, h: &militar::heroe::Heroe) -> pb::Atributos {
    let a = h.atributos(r);
    pb::Atributos { fuerza: sin_signo(a.fuerza), destreza: sin_signo(a.destreza), armadura: sin_signo(a.armadura), vitalidad: sin_signo(a.vitalidad) }
}

fn estadisticas(c: &Cifras) -> Vec<pb::Estadistica> {
    let e = |nombre: String, valor: i64| pb::Estadistica { nombre, valor };
    let (atributos, por_dano, salud) = match c {
        Cifras::Arma { atributos, dano, penetracion } => (atributos, vec![("dano", dano), ("penetracion", penetracion)], None),
        Cifras::Armadura { atributos, defensa, salud } => (atributos, vec![("defensa", defensa)], Some(*salud)),
    };
    let mut v: Vec<pb::Estadistica> = [("fuerza", atributos.fuerza), ("destreza", atributos.destreza), ("armadura", atributos.armadura), ("vitalidad", atributos.vitalidad)].into_iter().map(|(n, x)| e(n.into(), x)).collect();
    for (que, d) in por_dano {
        v.extend([("Perforante", d.perforante), ("Cortante", d.cortante), ("Contundente", d.contundente)].into_iter().map(|(tipo, x)| e(format!("{que}{tipo}"), x)));
    }
    v.extend(salud.map(|x| e("salud".into(), x)));
    v
}

pub(super) fn pieza(cat: &objetos::Catalogo, p: &Pieza, cantidad: u32, casilla: u32) -> pb::ItemInstancia {
    let ficha = cat.objetos.get(&p.objeto).expect("toda pieza que se guarda es del catálogo (la comprueban meter y equipar)");
    let tipo = match ficha.tipo {
        Tipo::Arma { .. } => "arma",
        Tipo::Armadura { .. } => "armadura",
        Tipo::Montura => "montura",
        Tipo::Material => "material",
        Tipo::Consumible(_) => "consumible",
        Tipo::Vale(_) => "vale",
    };
    pb::ItemInstancia {
        item_definition_id: p.objeto.clone(),
        tipo: tipo.into(),
        cantidad,
        item_instance_id: p.forjada.as_ref().map(|f| ids::objeto(f.id)),
        estadisticas: p.forjada.as_ref().map(|f| estadisticas(&f.cifras)).unwrap_or_default(),
        precio: u32::try_from(ficha.precio).unwrap_or(u32::MAX),
        casilla_inventario: casilla,
    }
}

pub(super) fn equipamiento(cat: &objetos::Catalogo, e: &Equipo) -> pb::Equipamiento {
    let puesta = |p: &Option<Pieza>| p.as_ref().map(|p| pieza(cat, p, 1, 0));
    pb::Equipamiento {
        arma: Some(pieza(cat, &e.arma, 1, 0)),
        casco: puesta(&e.casco),
        torso: puesta(&e.torso),
        guantes: puesta(&e.guantes),
        pantalones: puesta(&e.pantalones),
        botas: puesta(&e.botas),
        montura: puesta(&e.montura),
    }
}

pub(super) fn inventario(cat: &objetos::Catalogo, i: &Inventario) -> Vec<pb::ItemInstancia> {
    i.casillas.iter().map(|(&n, c)| pieza(cat, &c.pieza, c.cantidad, n)).collect()
}

pub(super) fn ubicacion(u: Ubicacion) -> pb::UbicacionHeroe {
    let donde = match u {
        Ubicacion::Asentamiento(a) => pb::ubicacion_heroe::Donde::AsentamientoId(ids::asentamiento(u64::from(a))),
        Ubicacion::Columna(c) => pb::ubicacion_heroe::Donde::EjercitoId(ids::ejercito(c)),
        Ubicacion::Mercenarios(c) => pb::ubicacion_heroe::Donde::CampamentoId(ids::campamento(c)),
        Ubicacion::Pueblo(p) => pb::ubicacion_heroe::Donde::PuebloId(ids::pueblo(p)),
        Ubicacion::Avanzada(a) => pb::ubicacion_heroe::Donde::AvanzadaId(ids::avanzada(a)),
        Ubicacion::Cerco(c) => pb::ubicacion_heroe::Donde::CercoId(ids::cerco(c)),
        Ubicacion::Caravana(k) => pb::ubicacion_heroe::Donde::CaravanaId(ids::caravana(k)),
        Ubicacion::Desconectado(p) => pb::ubicacion_heroe::Donde::DesconectadoEn(punto(p)),
    };
    pb::UbicacionHeroe { donde: Some(donde) }
}

pub fn heroe(n: &Nucleo, h: &HeroeNucleo) -> pb::Heroe {
    let e = n.estado();
    let sin_tutorial = crate::misiones::DeDueno::default();
    let tutorial = n.misiones_de(crate::misiones::Dueno::Heroe(h.heroe.id)).unwrap_or(&sin_tutorial);
    let r = &e.reglas.economia.militar;
    let loadouts = h
        .heroe
        .loadouts
        .iter()
        .map(|l| pb::Loadout {
            id: ids::loadout(l.id),
            display_name: l.nombre.clone(),
            squad_ids: l.escuadras.iter().map(|&s| ids::escuadra(s)).collect(),
            activo: l.activo,
            liderazgo_total: u32::try_from(h.heroe.liderazgo_de_loadout(r, l)).unwrap_or(0),
        })
        .collect();
    let cupo_guarnicion = match h.heroe.residencia {
        Some(Residencia::Asentamiento(a)) => n.cupo_de_guarnicion(u64::from(a)).unwrap_or(0),
        _ => 0,
    };
    let residencia = h.heroe.residencia.map(residencia_id);
    let con_algo = |c: &Carga| (!c.is_empty()).then(|| carga(c));
    let sacado = n.estado().encargos.sacado.iter().filter(|(k, v)| k.0 == h.heroe.id && v.1 > n.ahora());
    pb::Heroe {
        medallas_de_encargos_hoy: n.dia_de_heroe(h.heroe.id, n.ahora()).medallas,
        encargos_con_participacion_hoy: n.dia_de_heroe(h.heroe.id, n.ahora()).con_participacion,
        semana: Some(semana(n, h.heroe.id)),
        sacado_de_ciudades: sacado.map(|(&(_, ciudad, r), &(cantidad, hasta_ms))| pb::SacadoDeCiudad { ciudad_id: ids::asentamiento(ciudad), recurso: r.nombre().to_owned(), cantidad, hasta_ms }).collect(),
        id: ids::heroe(h.heroe.id),
        version: n.version_de(Clase::Heroe, h.heroe.id),
        jugador_id: (!h.sintetico && !h.del_motor()).then(|| h.cuenta.clone()),
        es_bot: h.heroe.controlador == militar::heroe::Controlador::Bot,
        display_name: nombre_de_heroe(n, h.heroe.id),
        class_definition_id: h.heroe.clase(r).to_owned(),
        femenino: aspecto_de_heroe(n, h.heroe.id).0,
        avatar: Some(aspecto_de_heroe(n, h.heroe.id).1),
        nivel: h.heroe.nivel,
        experiencia_hacia_siguiente_nivel: h.heroe.falta_para_subir(r).max(0).unsigned_abs(),
        puntos_de_atributo_sin_gastar: sin_signo(h.heroe.puntos_de_atributo),
        atributos_base: Some(atributos(r, &h.heroe)),
        liderazgo_base: sin_signo(h.heroe.liderazgo_base),
        ubicacion: Some(ubicacion(h.heroe.presencia.ubicacion)),
        almacen_personal: Some(carga(&h.almacen_personal)),
        capacidad_almacen_personal: n.estado().reglas.economia.comercio.mercenarios.capacidad_almacen_personal,
        cupo_campamento: (!h.cupo.comprado.is_empty()).then(|| pb::CupoCampamento {
            dia: u32::try_from(h.cupo.dia).unwrap_or(0),
            comprado: h.cupo.comprado.iter().map(|(r, &n)| (r.nombre().to_owned(), u32::try_from(n).unwrap_or(u32::MAX))).collect(),
        }),
        racion_en_ms: h.heroe.racion_en,
        viveres: Some(constante(base::entero_arriba(h.heroe.viveres))),
        bandidos_destruidos_en_ms: e.combate.destruidos.get(&h.heroe.id).cloned().unwrap_or_default(),
        alijos_abiertos: h.alijos_abiertos.iter().filter_map(|&i| n.alijo(i).map(|a| a.id.clone())).collect(),
        herido_hasta_ms: h.heroe.herido_hasta,
        volver_a_base_desde_ms: h.volver_a_base_en.map(|u| u + n.estado().reglas.economia.militar.movimiento.volver_a_base),
        desconecta_en_ms: h.heroe.presencia.desconecta_en,
        medalla_experiencia_pct: h.medalla.map(|m| u32::try_from(m.pct).unwrap_or(0)),
        medalla_queda_ms: h.medalla.and_then(|m| m.desde.is_none().then_some(m.queda)),
        medalla_vence_en_ms: h.medalla.and_then(|m| Some(m.desde? + m.queda)),
        mudanza_al_fundar: n.estado().fundacion.pendientes.iter().find_map(|(&ej, p)| {
            let respuesta = *p.preguntas.get(&h.heroe.id)?;
            Some(pb::MudanzaAlFundar { ejercito_id: ids::ejercito(ej), punto: Some(punto(n.ejercito(ej)?.posicion_en(n.ahora()))), vence_en_ms: p.vence, ya_contestado: respuesta })
        }),
        fuera_carro: con_algo(&h.carro),
        escuadrones_ids: h.heroe.escuadras.iter().map(|s| ids::escuadra(s.id)).collect(),
        loadouts,
        inventario: inventario(&r.objetos, &h.heroe.mochila),
        almacen_objetos: inventario(&r.objetos, &h.heroe.almacen_objetos),
        consigna: h.heroe.consigna.iter().zip(0..).map(|(p, n)| pieza(&r.objetos, p, 1, n)).collect(),
        equipamiento: Some(equipamiento(&r.objetos, &h.heroe.equipo)),
        monedas: h.heroe.monedas.max(0).unsigned_abs(),
        cupo_guarnicion: u32::try_from(cupo_guarnicion).unwrap_or(0),
        residencia_id: residencia,
        faccion_id: h.faccion.map(ids::faccion),
        solicitudes_faccion_ids: e.politica.facciones.iter().filter(|f| f.solicitudes.contains(&h.heroe.id)).map(|f| ids::faccion(f.id)).collect(),
        rama: tutorial.rama.map(|x| x.nombre().to_owned()),
        rama_fija: tutorial.rama_fija,
        capitulos_saltados: tutorial.saltados.iter().map(|&x| u32::from(x)).collect(),
        capitulo: tutorial.capitulo_actual(&e.misiones.catalogo).map(u32::from),
        faccion_libre_en_ms: e.politica.facciones.libre_en(&e.reglas.economia.politica, h.heroe.id, e.ahora),
        plazas_recordadas: h.plazas_recordadas.iter().map(|(&plaza, x)| (ids::asentamiento(u64::from(plaza)), interior_recordado(u64::from(plaza), x))).collect(),
        misiones: misiones(n, crate::misiones::Dueno::Heroe(h.heroe.id)),
        llamadas_caravana: llamadas_de_caravana(n, h.heroe.id),
        grupo_id: e.grupos.de_heroe(h.heroe.id).map(|g| ids::grupo(g.id)),
        invitaciones_grupo: e.grupos.invitaciones.iter().filter(|i| i.para == h.heroe.id && i.vence > n.ahora()).map(|i| pb::InvitacionGrupo { grupo_id: ids::grupo(i.grupo), de_heroe_id: ids::heroe(i.de), de_nombre: nombre_de_heroe(n, i.de), vence_en_ms: i.vence }).collect(),
        amigos: ids_de_heroes(n, h.heroe.id, |r| &r.amigos),
        solicitudes_amistad_recibidas: ids_de_heroes(n, h.heroe.id, |r| &r.recibidas),
        solicitudes_amistad_enviadas: ids_de_heroes(n, h.heroe.id, |r| &r.enviadas),
        bloqueados: ids_de_heroes(n, h.heroe.id, |r| &r.bloqueados),
        ..mercenarios::del_heroe(n, h.heroe.id, true)
    }
}

// shortcut: sin la región del mapa, añadirla si el cliente la pide.
fn grupo(n: &Nucleo, g: &crate::grupos::Grupo, quien: Espectador) -> pb::Grupo {
    let e = n.estado();
    let miembros = g.miembros.iter().filter_map(|&m| n.heroe(m)).map(|h| {
        let faccion = h.faccion.and_then(|f| e.politica.facciones.get(f));
        let plaza = match h.heroe.presencia.ubicacion {
            Ubicacion::Asentamiento(a) => Some(ids::asentamiento(u64::from(a))),
            _ => None,
        };
        pb::MiembroGrupo {
            heroe_id: ids::heroe(h.heroe.id),
            nombre: nombre_de_heroe(n, h.heroe.id),
            nivel: h.heroe.nivel,
            faccion_id: faccion.map(|f| ids::faccion(f.id)),
            faccion_nombre: faccion.map(|f| f.nombre.clone()),
            plaza_id: plaza,
            batalla_id: n.batallas().find(|b| b.activa(n.ahora()) && b.participante(h.heroe.id).is_some() && !b.salio(h.heroe.id)).map(|b| n.uuid_de_batalla(b.id)),
            mercenarios: n.sequito_de(h.heroe.id).into_iter().filter_map(|m| mercenarios::del_miembro(n, m)).collect(),
            clase: h.heroe.clase(&e.reglas.economia.militar).to_owned(),
        }
    });
    let es_el_jefe = quien == Espectador::Heroe(Some(g.jefe));
    let solicitudes = e.grupos.solicitudes.iter().filter(|s| es_el_jefe && s.grupo == g.id && s.vence > n.ahora());
    pb::Grupo {
        id: ids::grupo(g.id),
        version: n.version_de(Clase::Grupo, g.id),
        jefe_id: ids::heroe(g.jefe),
        miembros: miembros.collect(),
        solicitudes: solicitudes.map(|s| pb::SolicitudGrupo { heroe_id: ids::heroe(s.heroe), nombre: nombre_de_heroe(n, s.heroe), nivel: n.heroe(s.heroe).map_or(0, |h| h.heroe.nivel), vence_en_ms: s.vence }).collect(),
    }
}

fn ids_de_heroes(n: &Nucleo, heroe: u64, lista: fn(&crate::social::Relaciones) -> &std::collections::BTreeSet<u64>) -> Vec<String> {
    n.estado().social.get(&heroe).map(|r| lista(r).iter().map(|&h| ids::heroe(h)).collect()).unwrap_or_default()
}

fn llamadas_de_caravana(n: &Nucleo, heroe: u64) -> Vec<pb::LlamadaDeCaravana> {
    let e = n.estado();
    let suya = |c: u64| e.columna_de_llamada(c).is_some_and(|columna| e.ejercitos[&columna].columna.lider == heroe);
    let viva = e.comercio.llamadas.iter().filter(|&(&c, l)| l.vence > n.ahora() && suya(c));
    viva.map(|(&c, l)| pb::LlamadaDeCaravana { caravana_id: ids::caravana(c), llamada_por_heroe_id: ids::heroe(l.por), vence_en_ms: l.vence }).collect()
}

fn residencia_id(r: Residencia) -> String {
    match r {
        Residencia::Asentamiento(a) => ids::asentamiento(u64::from(a)),
        Residencia::Campamento(c) => ids::campamento(c),
    }
}

fn recompensa_mision(e: &Elemento) -> pb::RecompensaMision {
    let (tipo, clave) = e.clave();
    let cantidad = match *e {
        Elemento::Recurso(_, n) | Elemento::Oro(n) | Elemento::Experiencia(n) | Elemento::Tropa(_, n) => n,
        Elemento::Objeto(_, n) => i64::from(n),
        Elemento::Monedas(n) => i64::try_from(n).unwrap_or(i64::MAX),
    };
    pb::RecompensaMision { tipo: tipo.into(), clave: clave.into(), cantidad }
}

fn fija(r: &Recompensa) -> (u64, i64) {
    match r.fija {
        None => (0, 0),
        Some(Fija::Participacion(p)) => (p, 0),
        Some(Fija::Experiencia(x)) => (0, x),
    }
}

pub fn misiones(n: &Nucleo, d: crate::misiones::Dueno) -> Vec<pb::Mision> {
    use crate::misiones::DeDueno;
    let r = &n.estado().misiones.catalogo;
    let vacio = DeDueno::default();
    let x = n.misiones_de(d).unwrap_or(&vacio);
    r.de(d.clase())
        .filter_map(|(i, m)| {
            let estado = if x.reclamadas.contains(&i) {
                pb::EstadoMision::MisionReclamada
            } else if x.cumplidas.contains(&i) {
                pb::EstadoMision::MisionCumplida
            } else if x.activa(r, i) {
                pb::EstadoMision::MisionActiva
            } else {
                return None;
            };
            let hecha = estado != pb::EstadoMision::MisionActiva;
            let (participacion, recompensa_experiencia) = fija(&m.recompensa);
            Some(pb::Mision {
                id: m.id.clone(),
                estado: estado as i32,
                condiciones: m.condiciones.iter().map(|(c, u)| pb::CondicionMision { contador: c.clone(), avance: if hecha { *u } else { x.contador(c).min(*u) }, umbral: *u }).collect(),
                previa: m.previa.map(|p| r.misiones[p as usize].id.clone()),
                recompensa_experiencia,
                participacion,
                recompensas: m.recompensa.lista.iter().map(recompensa_mision).collect(),
                titulo: m.titulo.clone(),
                texto: m.texto.clone(),
            })
        })
        .collect()
}

fn objetivo_de_encargo(o: ObjetivoEncargo) -> pb::ObjetivoDeEncargo {
    let (tipo, objetivo_id, recurso, origen) = match o {
        ObjetivoEncargo::Porte { recurso, destino, origen } => ("porte", ids::asentamiento(destino), Some(recurso), origen),
        ObjetivoEncargo::Material { recurso, sitio } => ("material", id_de_sitio(sitio), Some(recurso), None),
        ObjetivoEncargo::Escolta { caravana } => ("escolta", ids::caravana(caravana), None, None),
        ObjetivoEncargo::Limpieza { campamento } => ("limpieza", ids::bandidos(campamento), None, None),
        ObjetivoEncargo::Guarnicion { sitio } => ("guarnicion", id_de_sitio(sitio), None, None),
        ObjetivoEncargo::Salida => ("salida", String::new(), None, None),
        ObjetivoEncargo::Asalto => ("asalto", String::new(), None, None),
        ObjetivoEncargo::Ataque { objetivo } => {
            let id = match objetivo {
                ObjetivoAtaque::Ejercito(x) => ids::ejercito(x),
                ObjetivoAtaque::Caravana(x) => ids::caravana(x),
                ObjetivoAtaque::Campamento(x) => ids::bandidos(x),
                ObjetivoAtaque::Asentamiento(x) => ids::asentamiento(x),
                ObjetivoAtaque::Pueblo(x) => ids::pueblo(x),
                ObjetivoAtaque::Avanzada(x) => ids::avanzada(x),
                ObjetivoAtaque::Cerco(x) => ids::cerco(x),
            };
            ("ataque", id, None, None)
        }
    };
    pb::ObjetivoDeEncargo { tipo: tipo.to_owned(), objetivo_id, recurso: recurso.map(|r| r.nombre().to_owned()), origen_id: origen.map(ids::asentamiento) }
}

fn encargo_de_tablon(id: u64, e: &EncargoDeTablon) -> pb::EncargoDeTablon {
    let aceptacion = |(&h, a): (&u64, &Aceptacion)| pb::AceptacionDeEncargo { heroe_id: ids::heroe(h), avance: a.avance, cumplida: a.cumplida, cobrada: a.cobrada, sacado: a.sacado, desde_ms: a.desde };
    let p = e.paga;
    pb::EncargoDeTablon {
        id: ids::encargo(id),
        objetivo: Some(objetivo_de_encargo(e.objetivo)),
        cantidad: e.cantidad,
        puestos: e.puestos,
        hasta_ms: e.hasta,
        paga: Some(pb::PagaDeEncargo { monedas: p.monedas, medallas_heroe: p.medallas_heroe, medallas_unidad: p.medallas_unidad, planos_2: p.planos_2, planos_3: p.planos_3 }),
        texto: e.texto.clone(),
        autor_id: (e.autor != 0).then(|| ids::heroe(e.autor)),
        cargo: (e.autor != 0).then(|| CARGOS_DE_ENCARGO[usize::from(e.cargo)].to_owned()),
        cerrado: e.cerrado,
        aceptaciones: e.aceptaciones.iter().map(aceptacion).collect(),
    }
}

fn semana(n: &Nucleo, heroe: u64) -> pb::SemanaDeHeroe {
    let a = &n.estado().actividad;
    let [encargos, batallas, guarnicion, sin_heroe] = a.origenes.get(&heroe).copied().unwrap_or_default();
    let dia = n.ahora().div_euclid(crate::estado::DIA);
    let sin_heroe_hoy = a.sin_heroe.get(&heroe).filter(|x| x.0 == dia).map_or(0, |x| x.1);
    pb::SemanaDeHeroe { encargos, batallas, guarnicion, sin_heroe, sin_heroe_hoy, guarnicion_al_dia: n.guarnicion_al_dia(heroe) }
}

pub(crate) fn tablon(n: &Nucleo, d: DuenoEncargo) -> pb::TablonDeEncargos {
    let encargos = n.estado().encargos.encargos.iter().filter(|(_, e)| e.dueno == d).map(|(&id, e)| encargo_de_tablon(id, e)).collect();
    let mut t = pb::TablonDeEncargos { encargos, abiertos_maximo: u32::try_from(n.tope_de_abiertos(d)).unwrap_or(u32::MAX), ..Default::default() };
    let pagadora = match d {
        DuenoEncargo::Ciudad(x) => Some(x),
        DuenoEncargo::Faccion(f) => n.capital_de(f),
        DuenoEncargo::Cerco(_) => None,
    };
    t.fondo = pagadora.map_or(0, |p| n.fondo_publicado(p));
    if let DuenoEncargo::Ciudad(plaza) = d {
        let [medallas_heroe, medallas_unidad, planos_2, planos_3] = n.cupo_restante(plaza, n.ahora());
        t.cupo = Some(pb::CupoDeEncargos { medallas_heroe, medallas_unidad, planos_2, planos_3 });
        t.borradores = n.borradores(plaza).into_iter().map(|(o, cantidad, puestos)| pb::BorradorDeEncargo { objetivo: Some(objetivo_de_encargo(o)), cantidad, puestos }).collect();
    }
    t
}

fn interior_recordado(plaza: u64, x: &PlazaRecordada) -> pb::InteriorRecordado {
    pb::InteriorRecordado {
        visto_en_ms: x.visto_en,
        almacen: x.almacen.iter().map(|(r, &n)| (r.nombre().to_owned(), pb::Existencia { cantidad: Some(constante(n)), capacidad: 0, ..Default::default() })).collect(),
        cola: x
            .cola
            .iter()
            .map(|b| pb::Edificio {
                id: ids::edificio(plaza, b.id),
                tipo: b.tipo.nombre().to_owned(),
                estado: if b.completa_en.is_some() { pb::EstadoEdificio::EdificioEnConstruccion } else { pb::EstadoEdificio::EdificioEnCola } as i32,
                completa_en_ms: b.completa_en,
                ambito: pb::AmbitoEdificio::Asentamiento as i32,
                nivel_interno: Some(u32::from(b.nivel)),
                ..Default::default()
            })
            .collect(),
        guarnicion_escuadrones_ids: x.guarnicion.iter().map(|&s| ids::escuadra(s)).collect(),
    }
}

pub fn escuadron(n: &Nucleo, e: &Escuadra) -> pb::Escuadron {
    let formaciones = &n.estado().reglas.economia.militar.formaciones;
    let contenedor = match e.contenedor {
        Contenedor::Campamento => pb::contenedor_escuadron::Donde::Campamento(true),
        Contenedor::Avanzada(a) => pb::contenedor_escuadron::Donde::AvanzadaId(ids::avanzada(a)),
        Contenedor::Cerco(c) => pb::contenedor_escuadron::Donde::CercoId(ids::cerco(c)),
        Contenedor::Pueblo(x) => pb::contenedor_escuadron::Donde::PuebloId(ids::pueblo(x)),
        Contenedor::Plaza(x) => pb::contenedor_escuadron::Donde::AsentamientoId(ids::asentamiento(x)),
        Contenedor::Ejercito(c) => pb::contenedor_escuadron::Donde::EjercitoId(ids::ejercito(c)),
        Contenedor::Escolta(c) => pb::contenedor_escuadron::Donde::CaravanaId(ids::caravana(c)),
        Contenedor::Fuera => pb::contenedor_escuadron::Donde::Fuera(true),
    };
    let def = n.estado().reglas.economia.militar.tropas.tropa(e.tropa);
    pb::Escuadron {
        id: ids::escuadra(e.id),
        version: n.version_de(Clase::Escuadra, e.id),
        nombre: def.nombre.clone(),
        heroe_id: ids::heroe(e.heroe),
        origen: match e.origen {
            militar::catalogo::Origen::Pesants => "pesants",
            militar::catalogo::Origen::Artesanos => "artesanos",
            militar::catalogo::Origen::Nobleza => "nobleza",
        }
        .into(),
        tropa_id: e.tropa.nombre().into(),
        cantidad: sin_signo(e.cantidad),
        nivel: u32::from(e.nivel),
        experiencia: e.experiencia,
        moral: Some(ritmo(e.moral)),
        formacion: formaciones.id(formaciones.vigente(e.tropa, e.formacion)).to_owned(),
        contenedor: Some(pb::ContenedorEscuadron { donde: Some(contenedor) }),
        en_guarnicion: e.en_guarnicion,
        reserva_batalla: e.reserva_batalla.map(|b| pb::ReservaBatalla { battle_id: n.uuid_de_batalla(b) }),
        // shortcut: el precio depende de la residencia y solo se vuelve a mandar cuando cambia la escuadra, tocar las cedidas del héroe al cambiar su residencia si el cliente lo pide.
        precio_reponer: Some(n.precio_de_reponer_cedida(e)).filter(|c| !c.is_empty()).map(|c| pb::Cantidades { por_id: c.into_iter().map(|(r, x)| (r.nombre().to_owned(), x)).collect() }),
        ..Default::default()
    }
}

pub(super) fn avistadas(a: &[Avistada]) -> Vec<pb::GuarnicionInforme> {
    a.iter().map(|x| pb::GuarnicionInforme { tropa_id: x.tropa.nombre().to_owned(), cantidad: sin_signo(x.cantidad), heroe_id: ids::heroe(x.heroe) }).collect()
}

fn objetivo_de_informe(i: &Informe) -> String {
    match i.objetivo {
        Objetivo::Ejercito(x) => ids::ejercito(x),
        Objetivo::Caravana(x) => ids::caravana(x),
        Objetivo::Asentamiento(x) => ids::asentamiento(x),
    }
}

pub fn id_de_informe(heroe: u64, i: &Informe) -> String {
    ids::informe(heroe, &objetivo_de_informe(i))
}

pub fn informe_de_inspeccion(n: &Nucleo, heroe: u64, i: &Informe) -> pb::InformeInspeccion {
    use pb::informe_inspeccion::Contenido as C;
    let objetivo = objetivo_de_informe(i);
    let contenido = match &i.contenido {
        Contenido::Columna { faccion, heroes, escuadras } => C::Columna(pb::InspeccionColumna {
            faccion_id: faccion.map(ids::faccion),
            heroes_ids: heroes.iter().map(|h| ids::heroe(h.heroe)).collect(),
            escuadras: avistadas(escuadras),
            heroes: heroes
                .iter()
                .map(|h| {
                    let (contratado, ficha_mercenario) = mercenarios::del_informe(n, h.heroe, h.mercenario.as_ref());
                    let suyas = escuadras.iter().filter(|s| s.heroe == h.heroe);
                    let escuadras = suyas.map(|s| pb::EscuadraQueLleva { tropa_id: s.tropa.nombre().to_owned(), cantidad: sin_signo(s.cantidad), nivel: u32::from(s.nivel) }).collect();
                    pb::HeroeInspeccionado { heroe_id: ids::heroe(h.heroe), nivel: h.nivel, herido_hasta_ms: h.herido_hasta, contratado, ficha_mercenario, escuadras }
                })
                .collect(),
        }),
        Contenido::Caravana { escoltada, recursos } => C::Caravana(pb::InspeccionCaravana { escoltada: *escoltada, recursos: recursos.iter().map(|r| r.nombre().to_owned()).collect() }),
        Contenido::Plaza { faccion, heroes, guarnicion, recintos, decisiones } => C::Plaza(pb::InspeccionPlaza {
            faccion_id: ids::faccion(*faccion),
            heroes_ids: heroes.iter().map(|&h| ids::heroe(h)).collect(),
            guarnicion: avistadas(guarnicion),
            recintos: recintos.iter().map(|r| pb::RecintoInforme { nivel: u32::from(r.nivel), celdas: celdas(&r.celdas), avance: r.avance }).collect(),
            decisiones: super::interior::decisiones_de_ciudad(&n.estado().reglas.economia.datos, decisiones.iter()),
        }),
    };
    pb::InformeInspeccion {
        id: ids::informe(heroe, &objetivo),
        version: n.version_de(Clase::Heroe, heroe),
        heroe_id: ids::heroe(heroe),
        objetivo_id: objetivo,
        visto_en_ms: i.visto_en,
        expira_en_ms: i.expira_en,
        donde: Some(punto(i.donde)),
        contenido: Some(contenido),
    }
}

pub fn ejercito(n: &Nucleo, e: &Ejercito) -> pb::Ejercito {
    let mut x = super::ejercito_base(e);
    x.version = e.version;
    x.persiguiendo = e.persiguiendo.map(|presa| {
        let es_caravana = crate::estado_comercio::es_entidad_caravana(presa);
        let id = if es_caravana { ids::caravana(crate::estado_comercio::id_de_entidad(presa)) } else { ids::ejercito(presa) };
        let destino = e.plan.vertices.last().map_or_else(|| e.posicion_en(n.ahora()), |v| v.p);
        pb::Persecucion { presa_es_caravana: es_caravana, presa_id: id, destino: Some(punto(destino)) }
    });
    x.en_batalla = e.en_batalla;
    x.marcha_forzada = e.columna.forzada;
    x.tropas = n.escuadras_de_columna(e.id).into_iter().map(|s| pb::GuarnicionInforme { tropa_id: s.tropa.nombre().to_owned(), cantidad: sin_signo(s.cantidad), heroe_id: ids::heroe(s.heroe) }).collect();
    x.caravana_fundacion_id = n.estado().fundacion.de_columna(e.id).map(ids::caravana);
    x.fundacion_pendiente_hasta_ms = n.estado().fundacion.pendientes.get(&e.id).map(|p| p.vence);
    x.batalla_id = e.en_batalla.then(|| n.batallas().find(|b| b.activa(n.ahora()) && b.bloqueo.ejercitos.contains(&e.id)).map(|b| n.uuid_de_batalla(b.id))).flatten();
    x.dentro_de = n.heroe(e.columna.lider).and_then(|h| match h.heroe.presencia.ubicacion {
        Ubicacion::Asentamiento(a) => Some(ids::asentamiento(u64::from(a))),
        Ubicacion::Pueblo(p) => Some(ids::pueblo(p)),
        Ubicacion::Avanzada(a) => Some(ids::avanzada(a)),
        Ubicacion::Cerco(c) => Some(ids::cerco(c)),
        Ubicacion::Mercenarios(c) => Some(ids::campamento(c)),
        Ubicacion::Caravana(k) => Some(ids::caravana(k)),
        Ubicacion::Columna(_) | Ubicacion::Desconectado(_) => None,
    });
    x
}

pub fn caravana_de_fundacion(n: &Nucleo, c: &crate::estado_fundacion::CaravanaFundacion) -> pb::Caravana {
    use crate::estado_fundacion::{Origen, Situacion};
    let (e, t) = (n.estado(), n.ahora());
    let (estado, posicion, en_plan) = match &c.situacion {
        Situacion::Disponible => (pb::EstadoCaravana::CaravanaDisponible, c.posicion, None),
        Situacion::Adjunta(x) => (pb::EstadoCaravana::CaravanaAdjunta, e.ejercitos.get(x).map_or(c.posicion, |x| x.posicion_en(t)), None),
        Situacion::Retornando(p) => (pb::EstadoCaravana::CaravanaRetornando, c.posicion_en(t), Some(plan(p))),
    };
    let (origen, campamento) = match c.origen {
        Origen::Plaza(a) => (ids::asentamiento(a), None),
        Origen::Campamento(k) => (ids::campamento(k), Some(ids::campamento(k))),
        Origen::Ninguno => (String::new(), None),
    };
    pb::Caravana {
        id: ids::caravana(c.id),
        version: n.version_de(Clase::Caravana, c.id),
        tipo: pb::TipoCaravana::CaravanaDeFundacion as i32,
        origen_asentamiento_id: origen,
        origen_campamento_id: campamento,
        faccion_id: c.faccion.map(ids::faccion),
        contenido: Some(carga(&c.contenido)),
        posicion: Some(punto(posicion)),
        plan: en_plan,
        titular_id: Some(ids::heroe(c.titular)),
        caduca_en_ms: c.caduca_en,
        aportes: c.aportes.iter().map(|(&h, m)| (ids::heroe(h), carga(m))).collect(),
        estado: estado as i32,
        escoltada: matches!(c.situacion, Situacion::Adjunta(_)),
        ..Default::default()
    }
}

pub(super) fn carro(k: &Carro) -> pb::CarroCaravana {
    pb::CarroCaravana {
        tipo_carro: if k.tipo == TipoCarro::Basico { "basico" } else { "reforzado" }.into(),
        animal: k.animal.map(|a| match a {
            Animal::Buey => "buey",
            Animal::Caballo => "caballo",
            Animal::Camello => "camello",
        }
        .to_owned()),
    }
}

pub(super) fn tipo_caravana(t: TipoCaravana) -> pb::TipoCaravana {
    match t {
        TipoCaravana::Comercial => pb::TipoCaravana::CaravanaComercial,
        TipoCaravana::Construccion => pb::TipoCaravana::CaravanaDeFundacion,
        TipoCaravana::Acarreo => pb::TipoCaravana::CaravanaDeAcarreo,
        TipoCaravana::Militar | TipoCaravana::Contrabando => pb::TipoCaravana::NoEspecificado,
    }
}

pub fn caravana(n: &Nucleo, c: &Caravana) -> pb::Caravana {
    let (e, t) = (n.estado(), n.ahora());
    let faccion = e.asentamientos.get(&u64::from(c.origen)).map(|a| ids::faccion(a.faccion));
    let estado = match if c.estado == EstadoCaravana::EnBatalla { c.antes_de_batalla.unwrap_or(EstadoCaravana::EnTransito) } else { c.estado } {
        EstadoCaravana::Disponible => pb::EstadoCaravana::CaravanaDisponible,
        EstadoCaravana::EnTaller => pb::EstadoCaravana::CaravanaEnTaller,
        EstadoCaravana::Preparando => pb::EstadoCaravana::CaravanaPreparando,
        EstadoCaravana::Adjunta => pb::EstadoCaravana::CaravanaAdjunta,
        EstadoCaravana::Aparcada => pb::EstadoCaravana::CaravanaAparcada,
        EstadoCaravana::EnTransito | EstadoCaravana::EnBatalla => pb::EstadoCaravana::CaravanaEnTransito,
        EstadoCaravana::Retornando => pb::EstadoCaravana::CaravanaRetornando,
        EstadoCaravana::Esperando => pb::EstadoCaravana::CaravanaEsperando,
    };
    let tipo = tipo_caravana(c.tipo);
    let pueblo = (c.tipo == TipoCaravana::Acarreo).then(|| e.asentamientos.values().flat_map(|a| &a.economia.pueblos).find(|p| p.carro == Some(c.id)).map(|p| ids::pueblo(p.id))).flatten();
    pb::Caravana {
        id: ids::caravana(c.id),
        version: n.version_de(Clase::Caravana, c.id),
        tipo: tipo as i32,
        origen_asentamiento_id: ids::asentamiento(u64::from(c.origen)),
        faccion_id: faccion,
        destino_asentamiento_id: c.destino.map(|d| ids::asentamiento(u64::from(d))),
        contenido: Some(carga(&c.contenido)),
        posicion: Some(punto(n.posicion_de_caravana(c.id, t).unwrap_or(c.posicion))),
        plan: c.plan.as_ref().filter(|p| !p.vertices.is_empty() && c.estado != EstadoCaravana::Adjunta).map(plan),
        estado: estado as i32,
        carros: c
            .carros
            .iter()
            .map(carro)
            .collect(),
        escolta_ids: c.escolta.iter().map(|s| ids::escuadra(s.id)).collect(),
        escolta: c
            .escolta
            .iter()
            .map(|s| {
                let (tropa, cantidad) = n.escuadra(s.id).map_or((String::new(), 0), |(_, x)| (x.tropa.nombre().to_owned(), sin_signo(x.cantidad)));
                pb::GuarnicionInforme { tropa_id: tropa, cantidad, heroe_id: ids::heroe(s.heroe) }
            })
            .collect(),
        escolta_mercenarios: c
            .escolta_mercenarios
            .iter()
            .map(|&m| pb::MercenarioEnCaravana {
                heroe_id: ids::heroe(m),
                escuadras: n
                    .heroe(m)
                    .map(|h| h.heroe.escuadras.iter().filter(|s| matches!(s.contenedor, militar::escuadra::Contenedor::Ejercito(_)) && s.con_soldados()))
                    .into_iter()
                    .flatten()
                    .map(|s| pb::GuarnicionInforme { tropa_id: s.tropa.nombre().to_owned(), cantidad: sin_signo(s.cantidad), heroe_id: ids::heroe(m) })
                    .collect(),
            })
            .collect(),
        capacidad: Some(n.capacidad_de_caravana(c)),
        protegida_hasta_ms: c.protegida_hasta,
        en_creacion: c.en_creacion,
        prepara_hasta_ms: c.prepara_hasta,
        pueblo_id: pueblo,
        encargo: c.encargo.as_ref().map(encargo),
        nombre: Some(c.nombre.clone()).filter(|x| !x.is_empty()),
        escoltada: c.estado == EstadoCaravana::Adjunta || !c.escolta.is_empty() || !c.escolta_mercenarios.is_empty(),
        peajes: match (&c.plan, c.estado) {
            (Some(p), EstadoCaravana::EnTransito) => c
                .peajes
                .iter()
                .filter_map(|x| {
                    let en = c.escalas.iter().find(|e| e.plaza == x.ciudad).map(|e| e.entra).or_else(|| comercio::viaje::instante_de_progreso(p, x.progreso))?;
                    Some(pb::Peaje { asentamiento_id: ids::asentamiento(u64::from(x.ciudad)), en_ms: en })
                })
                .collect(),
            _ => vec![],
        },
        ..Default::default()
    }
}

fn encargo(e: &Encargo) -> pb::Encargo {
    let parada = |p: &Parada| pb::ParadaEncargo {
        recoger: p.recoger.iter().map(|l| pb::LineaRecoger { recurso: l.recurso.nombre().to_owned(), cantidad: l.cantidad, precio_max: l.precio_max }).collect(),
        esperar_existencias: p.esperar_existencias,
        dejar: p.dejar.iter().map(|l| pb::LineaDejar { recurso: l.recurso.nombre().to_owned(), tope: l.tope, precio_min: l.precio_min }).collect(),
        desechar_sobrante: p.desechar_sobrante,
    };
    pb::Encargo {
        modo: match e.modo {
            Modo::Ruta => "ruta",
            Modo::Envio => "envio",
        }
        .to_owned(),
        destino_asentamiento_id: ids::asentamiento(u64::from(e.destino)),
        salir_en_ms: e.salir_en,
        parada_origen: Some(parada(&e.en_origen)),
        parada_destino: Some(parada(&e.en_destino)),
        vueltas: e.vueltas,
        parada_actual: match e.punta {
            Punta::Origen => "origen",
            Punta::Destino => "destino",
        }
        .to_owned(),
        fase: match e.fase {
            Fase::Espera => "espera",
            Fase::Descarga => "descarga",
            Fase::Carga => "carga",
        }
        .to_owned(),
        fin_paso_ms: e.fin_paso,
        cancelado: e.cancelado,
        inicio_paso_ms: e.inicio_paso.filter(|_| e.fin_paso.is_some()),
        detener: e.detener,
        mas_paradas: e.mas.iter().map(|p| pb::ParadaEncargoEn { asentamiento_id: ids::asentamiento(u64::from(p.plaza)), parada: Some(parada(&p.parada)) }).collect(),
        tramo: if e.punta == Punta::Destino { u32::from(e.tramo) } else { 0 },
        dias: e.cuenta.dias.iter().map(|d| pb::DiaDeRuta { dia: d.dia, vueltas: d.vueltas, entregado: Some(carga(&d.entregado)), cobrado: d.cobrado, pagado: d.pagado }).collect(),
        robos: e.cuenta.robos.iter().map(|r| pb::RoboEnRuta { en_ms: r.en, punto: Some(punto(r.punto)), carga: Some(carga(&r.carga)) }).collect(),
    }
}

fn seleccion(n: &Nucleo, heroe: u64, s: &Seleccion) -> pb::SeleccionDeSalida {
    let h = n.heroe(heroe);
    let tropa = |e: u64| h.and_then(|h| h.heroe.escuadra(e)).map(|x| x.tropa.nombre().to_owned()).unwrap_or_default();
    pb::SeleccionDeSalida {
        escuadron_ids: s.escuadras.iter().map(|&e| ids::escuadra(e)).collect(),
        carga: Some(carga(&s.carga)),
        tropa_ids: s.escuadras.iter().map(|&e| tropa(e)).collect(),
        cantidades: s.escuadras.iter().map(|&e| h.and_then(|h| h.heroe.escuadra(e)).map_or(0, |x| sin_signo(x.cantidad))).collect(),
    }
}

pub fn convocatoria(n: &Nucleo, c: &Convocatoria, quien: Espectador, version: u64) -> pb::Convocatoria {
    let ve = |heroe: u64| match quien {
        Espectador::Admin => true,
        Espectador::Heroe(v) => v == Some(c.lider) || v == Some(heroe),
    };
    let (lugar_es_campamento, lugar_id) = match c.lugar {
        Lugar::Asentamiento(a) => (false, ids::asentamiento(u64::from(a))),
        Lugar::Campamento(k) => (true, ids::campamento(k)),
    };
    pb::Convocatoria {
        id: ids::convocatoria(c.id),
        version,
        faccion_id: ids::faccion(c.faccion),
        lugar_es_campamento,
        lugar_id,
        lider_id: ids::heroe(c.lider),
        politica_de_union: super::politica(c.politica) as i32,
        integrantes: c.integrantes.iter().map(|i| pb::IntegranteConvocatoria { heroe_id: ids::heroe(i.heroe), unido_en_ms: i.unido_en, seleccion: Some(seleccion(n, i.heroe, &i.seleccion)) }).collect(),
        peticiones: c
            .peticiones
            .iter()
            .filter(|p| ve(p.heroe))
            .map(|p| pb::PeticionConvocatoria { heroe_id: ids::heroe(p.heroe), pedido_en_ms: p.pedido_en, expira_en_ms: p.expira_en, seleccion: Some(seleccion(n, p.heroe, &p.seleccion)) })
            .collect(),
        creada_en_ms: c.creada_en,
        capacidad_carga: c.integrantes.len() as i64 * n.capacidad_carro(),
    }
}

pub fn batalla(n: &Nucleo, b: &Batalla, quien: Espectador) -> pb::Batalla {
    let estado = match b.estado {
        EstadoBatalla::Convocando => pb::EstadoBatalla::BatallaConvocando,
        EstadoBatalla::Asignada => pb::EstadoBatalla::BatallaAsignada,
        EstadoBatalla::EnCurso => pb::EstadoBatalla::BatallaEnCurso,
        EstadoBatalla::Aplicada => pb::EstadoBatalla::BatallaAplicada,
        EstadoBatalla::Cancelada => pb::EstadoBatalla::BatallaCancelada,
        EstadoBatalla::Fallida => pb::EstadoBatalla::BatallaFallida,
    };
    let e = n.estado();
    let (viewer, admin) = match quien {
        Espectador::Heroe(v) => (v, false),
        Espectador::Admin => (None, true),
    };
    let suyo = |h: u64| e.militar.heroes.get(&h).is_some_and(|x| viewer.is_some() && audiencia::principal(e, x) == viewer);
    let propio = b.heroes_que_combaten().find(|&h| suyo(h));
    let salida = b.salidas.iter().find(|s| suyo(s.heroe)).filter(|_| propio.is_none());
    let entera = admin || propio.is_some() || salida.is_some();
    let asignacion_propia = propio.filter(|_| b.activa(n.ahora())).and_then(|h| match n.token_de_jugador(h, b.id) {
        TokenDeJugador::Token { instancia, token, expira_en } => Some(pb::AsignacionPropia { instancia: Some(pb::InstanciaDeBatalla { host: instancia.host, puerto: u32::from(instancia.puerto), protocolo: instancia.protocolo }), token, expira_en_ms: expira_en, asignada_en_ms: b.asignada_en }),
        _ => None,
    });
    pb::Batalla {
        id: n.uuid_de_batalla(b.id),
        version: n.version_de(Clase::Batalla, b.id),
        estado: estado as i32,
        iniciada_por: if n.heroe(b.iniciada_por).is_some() { ids::heroe(b.iniciada_por) } else { String::new() },
        punto: Some(punto(b.punto)),
        ticket: entera.then(|| batalla::ticket(n, b)),
        incorporaciones: if entera { b.incorporaciones.iter().map(|i| batalla::incorporacion(n, b, i)).collect() } else { Vec::new() },
        bloqueo_ejercito_ids: b.bloqueo.ejercitos.iter().map(|&e| ids::ejercito(e)).collect(),
        bloqueo_caravana_ids: b.bloqueo.caravanas.iter().map(|&c| ids::caravana(c)).collect(),
        bloqueo_asentamiento_id: b.bloqueo.asentamiento.map(|a| ids::asentamiento(u64::from(a))),
        bloqueo_campamento_id: b.bloqueo.campamento.map(|c| ids::bandidos(u64::from(c))),
        expira_en_ms: b.expira_en,
        convocatoria_hasta_ms: b.convocatoria_hasta,
        iniciada_en_ms: b.iniciada_en,
        resultado: b.resultado.as_ref().filter(|_| entera).map(|r| batalla::resultado(n, b, r)),
        aplicada_en_ms: b.aplicada_en,
        cerrada_en_ms: b.cerrada_en,
        lado_propio: propio.and_then(|h| b.lado_de(h)).or_else(|| salida.and_then(|s| b.lado_de_quien_salio(s.heroe))).map(|l| batalla::lado(l) as i32),
        lado_para_unirse: (propio.is_none() && salida.is_none()).then(|| viewer.and_then(|v| n.lado_para_unirse(v, b.id))).flatten().map(|l| batalla::lado(l) as i32),
        asignacion_propia,
        asignacion: b.asignacion.as_ref().filter(|_| admin).map(|a| batalla::asignacion_sin_tokens(n, b, a)),
        salida_propia: salida.map(|s| pb::SalidaPropia { motivo: batalla::motivo(s.motivo) as i32, derrotado: s.derrotado, en_ms: s.en }),
        resumen: (!entera).then(|| batalla::resumen(n, b)),
    }
}

pub fn faccion(n: &Nucleo, f: u32) -> pb::Faccion {
    let e = n.estado();
    let rep = e.comercio.reputacion.get(&f).map_or_else(|| base::Ritmo::constante(0, 0), |r| r.ritmo());
    let milesimas = |v: Mil| v / 1_000;
    let (hora_de_asalto, hora_de_asalto_nueva, hora_nueva_en_ms) = horas_de_asalto(n, f);
    let base = pb::Faccion {
        id: ids::faccion(f),
        version: n.version_de(Clase::Faccion, u64::from(f)),
        liga: n.liga_de(f).map(|l| pb::LigaDeFaccion { miembros_ids: l.miembros.into_iter().map(ids::faccion).collect(), tiene_vasallaje: l.tiene_vasallaje, gran_rey_id: l.gran_rey.map(ids::faccion) }),
        nivel: n.nivel_de_faccion(f),
        capital_id: n.capital_de(f).map(ids::asentamiento),
        reputacion: Some(ritmo(base::Ritmo { valor_en_t0: milesimas(rep.valor_en_t0), por_minuto: milesimas(rep.por_minuto), maximo: rep.maximo.map(milesimas), minimo: rep.minimo.map(milesimas), ..rep })),
        hora_de_asalto,
        hora_de_asalto_nueva,
        hora_nueva_en_ms,
        ..Default::default()
    };
    let Some(x) = e.politica.facciones.get(f) else { return base };
    let prestigio = &e.reglas.economia.politica.prestigio;
    let heroes = |v: &[u64]| v.iter().map(|&h| ids::heroe(h)).collect();
    let cupos = n.cupos_de_faccion(f);
    pb::Faccion {
        nombre: x.nombre.clone(),
        sigilo: Some(sigilo(&x.sigilo)),
        rey_id: x.rey.map(ids::heroe),
        embajador_id: x.embajador.map(ids::heroe),
        capital_designada_en_ms: x.capital_designada_en,
        experiencia: x.experiencia,
        ciudadanos_ids: heroes(&x.ciudadanos),
        // shortcut: nivel y clase son los de la última vez que cambió la Facción, tocarla al subir de nivel o cambiar de arma si el cliente lo pide.
        solicitudes: x.solicitudes.iter().filter_map(|&h| n.heroe(h)).map(|h| pb::SolicitanteDeIngreso { heroe_id: ids::heroe(h.heroe.id), nivel: h.heroe.nivel, clase: h.heroe.clase(&e.reglas.economia.militar).to_owned() }).collect(),
        tratos_de_hoy: tratos_de_hoy(n, f),
        derrotada_por: x.derrota.map(|d| match d {
            politica::faccion::Derrota::Por(g) => ids::faccion(g),
            politica::faccion::Derrota::Colapso => String::new(),
        }),
        admite_otras_en_ataques: x.admite_otras_en_ataques,
        prestigio: x.prestigio,
        tope_alianzas: prestigio.tope_de_alianzas(x.prestigio),
        informes_region: informes_de_region(n, f),
        acuerdos_comerciales: e.politica.relaciones.acuerdos_de(f).map(|(con, desde)| pb::AcuerdoComercial { faccion_id: ids::faccion(con), desde_ms: desde }).collect(),
        misiones: misiones(n, crate::misiones::Dueno::Faccion(f)),
        miembros: n.miembros_de(f).into_iter().map(|m| pb::MiembroFaccion { heroe_id: ids::heroe(m.heroe), residencia_id: m.residencia.map(residencia_id), cargos: m.cargos, participacion: m.participacion, marca: x.marcas.get(&m.heroe).map(|&marca| mercenarios::marca(marca).to_owned()), rango: x.rango(m.heroe).map(|r| r.nombre().to_owned()), clase: m.clase }).collect(),
        encargos: Some(tablon(n, DuenoEncargo::Faccion(f))),
        puerta: x.admision.nombre().to_owned(),
        busca: x.busca.clone(),
        abandono_en_ms: n.abandono_cae_en(f),
        relevo_rey_en_ms: x.rey.and_then(|r| n.heroe(r)?.heroe.presencia.fuera_desde).map(|u| u + e.reglas.economia.politica.relevo_rey),
        es_bot: n.es_faccion_de_bots(f),
        cap_fundacion: Some(pb::CapFundacion { cap: cupos.cap, plazas: cupos.plazas, caravanas: cupos.caravanas }),
        cupos_de_nivel: cupos.niveles.into_iter().map(|(nivel, cupo, ocupadas)| pb::CupoDeNivel { nivel, cupo, ocupadas }).collect(),
        capacidad: Some(pb::CapacidadDeFaccion {
            miembros: x.sin_marca().count() as u32,
            miembros_maximo: politica::nivel::maximo_miembros(&e.reglas.economia.politica.nivel, base.nivel),
            permanentes: x.permanentes() as u32,
            permanentes_maximo: politica::nivel::maximo_permanentes(&e.reglas.economia.politica.nivel, base.nivel),
        }),
        ..base
    }
}

fn tratos_de_hoy(n: &Nucleo, f: u32) -> Vec<pb::TratoDeHoy> {
    let hoy = n.ahora().div_euclid(crate::estado::DIA);
    let hasta_ms = (hoy + 1) * crate::estado::DIA;
    let tratos = n.estado().comercio.primer_trato.iter().filter(|&(&(a, b), &dia)| dia == hoy && (a == f || b == f));
    tratos.map(|(&(a, b), _)| pb::TratoDeHoy { faccion_id: ids::faccion(if a == f { b } else { a }), hasta_ms }).collect()
}

fn horas_de_asalto(n: &Nucleo, f: u32) -> (u32, Option<u32>, Option<i64>) {
    let cambio = n.estado().cercos.horas.get(&f).and_then(|x| x.cambio).filter(|&(_, en)| en > n.ahora());
    (u32::from(n.hora_de(f, n.ahora())), cambio.map(|(hora, _)| u32::from(hora)), cambio.map(|(_, en)| en))
}

fn informes_de_region(n: &Nucleo, f: u32) -> Vec<pb::InformeRegion> {
    let e = n.estado();
    let intel = &e.reglas.economia.militar.intel;
    let de_f = e.memoria.informes_region.range((f, 0, TipoInformeRegion::Plazas)..=(f, u8::MAX, TipoInformeRegion::Ordenes));
    de_f.map(|(&(_, region, tipo), &comprado)| {
        let ordenes = tipo == TipoInformeRegion::Ordenes;
        let tipo = if ordenes { "ordenes" } else { "plazas" }.to_owned();
        pb::InformeRegion { region: u32::from(region), tipo, comprado_en_ms: comprado, caduca_en_ms: ordenes.then_some(comprado + intel.caducidad_region), libre_en_ms: comprado + intel.enfriamiento_region }
    })
    .collect()
}

pub(super) fn sigilo(s: &politica::sigilo::Sigilo) -> pb::Sigilo {
    pb::Sigilo {
        forma_id: s.forma.clone(),
        campo_id: s.campo.clone(),
        emblema_id: s.emblema.clone(),
        color_primario_id: s.color_primario.clone(),
        color_secundario_id: s.color_secundario.clone(),
        color_emblema_id: s.color_emblema.clone(),
        orla_id: s.orla.clone(),
        color_orla_id: s.color_orla.clone(),
    }
}

pub fn facciones_que_buscan(n: &Nucleo) -> Vec<pb::FaccionDelDirectorio> {
    const DIA: i64 = 24 * 60 * base::MS_POR_MINUTO;
    let e = n.estado();
    let mut v: Vec<pb::FaccionDelDirectorio> = directorio_facciones(n)
        .into_iter()
        .zip(e.politica.facciones.iter())
        .filter(|(_, f)| n.admite_gente(f.id))
        .map(|(d, f)| {
            let cuentas: std::collections::BTreeSet<&str> = f.sin_marca().filter(|&h| n.conectado_en(h, DIA) && !n.es_bot(h)).filter_map(|h| n.heroe(h)).map(|h| h.cuenta.as_str()).collect();
            let ciudad = n.capital_de(f.id).and_then(|c| e.asentamientos.get(&c)).map(|a| punto(a.posicion));
            pb::FaccionDelDirectorio { conectados_hoy: u32::try_from(cuentas.len()).unwrap_or(u32::MAX), ciudad, ..d }
        })
        .collect();
    v.sort_by_key(|d| (d.conectados_hoy == 0, d.conectados_hoy > 0 && d.ciudad.is_none(), d.ciudadanos));
    v
}

pub fn directorio_facciones(n: &Nucleo) -> Vec<pb::FaccionDelDirectorio> {
    n.estado()
        .politica
        .facciones
        .iter()
        .map(|x| (x, horas_de_asalto(n, x.id)))
        .map(|(x, (hora_de_asalto, hora_de_asalto_nueva, hora_nueva_en_ms))| pb::FaccionDelDirectorio {
            id: ids::faccion(x.id),
            nombre: x.nombre.clone(),
            sigilo: Some(sigilo(&x.sigilo)),
            nivel: n.nivel_de_faccion(x.id),
            ciudadanos: x.sin_marca().count() as u32,
            ciudadanos_maximo: politica::nivel::maximo_miembros(&n.estado().reglas.economia.politica.nivel, n.nivel_de_faccion(x.id)),
            derrotada: x.derrota.is_some(),
            es_bot: n.es_faccion_de_bots(x.id),
            hora_de_asalto,
            hora_de_asalto_nueva,
            hora_nueva_en_ms,
            puerta: x.admision.nombre().to_owned(),
            busca: x.busca.clone(),
            conectados_hoy: 0,
            ciudad: None,
        })
        .collect()
}

pub fn faccion_publica(n: &Nucleo, f: u32) -> pb::Faccion {
    pb::Faccion { experiencia: 0, capital_designada_en_ms: None, capital_id: None, misiones: vec![], miembros: vec![], encargos: None, cap_fundacion: None, cupos_de_nivel: vec![], capacidad: None, informes_region: vec![], solicitudes: vec![], tratos_de_hoy: vec![], abandono_en_ms: None, relevo_rey_en_ms: None, ..faccion(n, f) }
}

pub fn tecnologias(n: &Nucleo, f: u32) -> pb::TecnologiasFaccion {
    let e = n.estado();
    let r = &e.reglas.economia.tecnologia;
    let nombres = |c: tecnologia::Conjunto| {
        let mut v: Vec<String> = c.iter().map(|t| r.def(t).id.clone()).collect();
        v.sort();
        v
    };
    let propias = e.tecnologia.de(r, f);
    let mut adoptadas = nombres(r.de_arranque);
    adoptadas.extend(nombres(tecnologia::Conjunto(propias.adoptadas.0 & !r.de_arranque.0)));
    let mut detalle: Vec<pb::TecnologiaRevelada> = n
        .reveladas_con_detalle(f)
        .into_iter()
        .map(|(x, descubridora, cumplidas)| pb::TecnologiaRevelada { tecnologia_id: r.def(x).id.clone(), descubridora_faccion_id: descubridora.map(ids::faccion).unwrap_or_default(), cumplidas })
        .collect();
    detalle.sort_by(|a, b| a.tecnologia_id.cmp(&b.tecnologia_id));
    pb::TecnologiasFaccion {
        faccion_id: ids::faccion(f),
        version: n.version_de(Clase::Faccion, u64::from(f)),
        aparecidas: nombres(propias.aparecidas),
        adoptadas,
        reveladas: nombres(propias.reveladas),
        detalle_reveladas: detalle,
        epicas_posibles: nombres(n.epicas_posibles(f)),
    }
}

pub fn estado_tecnologia(n: &Nucleo, quien: Espectador) -> pb::EstadoTecnologia {
    let e = n.estado();
    let (r, t) = (&e.reglas.economia.tecnologia, &e.tecnologia);
    let admin = quien == Espectador::Admin;
    let id = |x: usize| r.def(x as tecnologia::TecId).id.clone();
    let mut logros_cumplidos: Vec<pb::LogroCumplido> = t
        .logros
        .iter()
        .enumerate()
        .filter_map(|(x, en)| Some((x as tecnologia::TecId, (*en)?)))
        .flat_map(|(x, en)| t.partes_del_logro(r, x).map(move |(c, umbral)| pb::LogroCumplido { contador: c.nombre().to_owned(), umbral: umbral as i64, en_ms: en }))
        .collect();
    logros_cumplidos.sort_by(|a, b| (a.en_ms, &a.contador, a.umbral).cmp(&(b.en_ms, &b.contador, b.umbral)));
    let primeros = t
        .primeros
        .iter()
        .enumerate()
        .filter(|&(x, _)| admin || t.cantadas.contiene(x as tecnologia::TecId))
        .filter_map(|(x, p)| p.map(|p| (id(x), pb::PrimeroEnLograr { faccion_id: ids::faccion(p.faccion), en_ms: p.en })))
        .collect();
    let mut cantadas: Vec<String> = t.cantadas.iter().map(|x| id(x as usize)).collect();
    cantadas.sort();
    pb::EstadoTecnologia {
        era: r.eras[t.era as usize].id.clone(),
        era_desde_ms: t.era_desde,
        contadores: tecnologia::contador::Contador::TODOS.into_iter().map(|c| (c.nombre().to_owned(), t.contador(c) as i64)).collect(),
        logros: if admin { t.logros.iter().enumerate().filter_map(|(x, en)| Some((id(x), (*en)?))).collect() } else { Default::default() },
        primeros,
        cantadas,
        logros_cumplidos,
        era_minimo_hasta_ms: t.fin_del_plazo(r).map(|_| t.era_desde + r.eras[t.era as usize].minimo),
        era_plazo_hasta_ms: t.fin_del_plazo(r),
        ciudades_activas: t.ciudades.iter().map(|c| c.unwrap_or(0)).collect(),
        logros_pendientes: t.umbrales_pendientes(r).map(|(c, umbral)| pb::LogroPendiente { contador: c.nombre().to_owned(), umbral: umbral as i64 }).collect(),
    }
}

pub fn aeda_residente(n: &Nucleo, a: &tecnologia::residentes::AedaResidente, quien: Espectador) -> pb::AedaResidente {
    let r = &n.estado().reglas.economia.tecnologia;
    let epica = a.epica.as_ref().map(|x| {
        let capitulos = r.def(x.tec).epica.as_ref().map_or(&[][..], |d| &d.capitulos[..]);
        pb::EpicaEnCurso {
            tecnologia_id: r.def(x.tec).id.clone(),
            capitulo: u32::from(x.capitulo),
            hechos: x.hechos,
            ultimo_hecho_en_ms: x.ultimo_hecho_en,
            claves: if quien == Espectador::Admin { x.claves.iter().map(|c| clave_de_epica(n, r, c)).collect() } else { Vec::new() },
            capitulos: capitulos.len() as u32,
            hechos_necesarios: capitulos.get(usize::from(x.capitulo)).map_or(0, |c| c.cantidad),
        }
    });
    pb::AedaResidente {
        id: ids::aeda_residente(a.id),
        version: n.version_de(Clase::Residente, u64::from(a.id)),
        nombre: a.nombre().into(),
        asentamiento_id: ids::asentamiento(u64::from(a.plaza)),
        faccion_id: ids::faccion(a.faccion),
        llegada_en_ms: a.llegada_en,
        epica,
    }
}

fn clave_de_epica(n: &Nucleo, r: &tecnologia::Reglas, c: &tecnologia::epicas::Clave) -> String {
    use tecnologia::epicas::Clave as K;
    match *c {
        K::Defensa { plaza, en } => format!("defensa:{}:{en}", ids::asentamiento(u64::from(plaza))),
        K::Conquista { plaza, en } => format!("conquista:{}:{en}", ids::asentamiento(u64::from(plaza))),
        K::Batalla { a, b, en } => format!("batalla:{}:{}:{en}", ids::ejercito(a), ids::ejercito(b)),
        K::Unity { tipo, batalla } => format!("{}:{}", tipo.nombre(), n.uuid_de_batalla(batalla)),
        K::Obra { plaza, edificio, nivel } => format!("obra:{}:{nivel}", ids::edificio(u64::from(plaza), edificio)),
        K::Ascenso { plaza, nivel } => format!("ascenso:{}:{nivel}", ids::asentamiento(u64::from(plaza))),
        K::Adopcion { faccion, tec } => format!("adopcion:{}:{}", ids::faccion(faccion), r.def(tec).id),
        K::Caravana(c) => format!("caravana:{}", ids::caravana(c)),
    }
}

pub fn aeda_itinerante(a: &tecnologia::itinerantes::AedaItinerante) -> pb::AedaItinerante {
    pb::AedaItinerante {
        id: ids::aeda(a.id),
        version: 0,
        posicion: Some(punto(a.posicion)),
        en_asentamiento_id: a.en.map(|p| ids::asentamiento(u64::from(p))),
        hasta_ms: a.hasta,
        destino_id: a.destino.map(|p| ids::asentamiento(u64::from(p))),
        plan: a.plan.as_ref().map(plan),
        recientes: a.recientes.iter().map(|&p| ids::asentamiento(u64::from(p))).collect(),
    }
}

pub fn alijo(n: &Nucleo, i: u32) -> Option<pb::Alijo> {
    n.alijo(i).map(|a| pb::Alijo { id: a.id.clone(), posicion: Some(punto(a.posicion)), cantidad: a.cantidad, recurso: a.recurso_del_contrato().into(), monedas: a.monedas })
}

pub fn relacion(n: &Nucleo, r: &RelacionPolitica) -> pb::RelacionPolitica {
    pb::RelacionPolitica {
        id: ids::relacion(r.id),
        version: n.version_de(Clase::Relacion, r.id),
        tipo: match r.tipo {
            TipoRelacion::Alianza => pb::TipoRelacion::RelacionAlianza,
            TipoRelacion::Vasallaje => pb::TipoRelacion::RelacionVasallaje,
            TipoRelacion::Guerra => pb::TipoRelacion::RelacionGuerra,
        } as i32,
        faccion_a_id: ids::faccion(r.a),
        faccion_b_id: ids::faccion(r.b),
        tributo: r.tributo.map(|t| pb::Tributo { recurso: t.recurso.nombre().to_owned(), cantidad_por_minuto: t.cantidad_por_minuto }),
        creado_en_ms: r.creada_en,
        estado: if r.activa() { pb::EstadoRelacion::RelacionActiva } else { pb::EstadoRelacion::RelacionRota } as i32,
        rota_por: r.rota_por.map(ids::faccion),
        rota_en_ms: r.rota_en,
        paz_propuesta_por: r.paz_propuesta_por.map(ids::faccion),
    }
}

pub fn propuesta(n: &Nucleo, p: &politica::Propuesta) -> pb::Propuesta {
    use pb::propuesta::Clase as C;
    use politica::propuestas::{Clase as Cp, Pacto};
    let clase = match &p.clase {
        Cp::Relacion { pacto, a, b, tributo } => C::Relacion(pb::PropuestaRelacion {
            tipo: if *pacto == Pacto::Vasallaje { pb::TipoRelacion::RelacionVasallaje } else { pb::TipoRelacion::RelacionAlianza } as i32,
            faccion_a_id: ids::faccion(*a),
            faccion_b_id: ids::faccion(*b),
            tributo: tributo.map(|t| pb::Tributo { recurso: t.recurso.nombre().to_owned(), cantidad_por_minuto: t.cantidad_por_minuto }),
        }),
        Cp::Comercio { a, b } => C::Relacion(pb::PropuestaRelacion { tipo: pb::TipoRelacion::RelacionComercio as i32, faccion_a_id: ids::faccion(*a), faccion_b_id: ids::faccion(*b), tributo: None }),
        Cp::Anexion { absorbente, absorbida } => C::Anexion(pb::PropuestaAnexion { absorbente_id: ids::faccion(*absorbente), absorbida_id: ids::faccion(*absorbida) }),
        Cp::Fusion { a, b, nombre, rey } => C::Fusion(pb::PropuestaFusion { faccion_a_id: ids::faccion(*a), faccion_b_id: ids::faccion(*b), nuevo_nombre: nombre.clone(), nuevo_rey_id: ids::heroe(*rey) }),
    };
    pb::Propuesta {
        id: ids::propuesta(p.id),
        version: n.version_de(Clase::Propuesta, p.id),
        propuesta_por: ids::heroe(p.propuesta_por),
        creada_en_ms: p.creada_en,
        expira_en_ms: p.expira_en,
        clase: Some(clase),
    }
}

pub fn pueblo(n: &Nucleo, madre: u64, p: &Pueblo) -> pb::Pueblo {
    let e = n.estado();
    let recurso = p.recurso(&e.reglas.economia.datos);
    let guarnicion = e.combate.guarniciones.get(&p.id);
    let rinde = produccion_de_pueblo(n, madre, p);
    let existencia_de = |r: Recurso| pb::Existencia { produccion_por_minuto: rinde.iter().filter(|&&(x, _)| x == r).map(|&(_, v)| v).sum(), ..existencia(&p.almacen, r, None) };
    pb::Pueblo {
        id: ids::pueblo(p.id),
        version: n.version_de(Clase::Pueblo, p.id),
        asentamiento_madre_id: ids::asentamiento(madre),
        nodo_id: p.nodo().map(ids::nodo).unwrap_or_default(),
        tipo_extractor: p.nombre_de_tipo().into(),
        posicion: n.posicion_de_pueblo(p.id).map(punto),
        almacen_local: Some(existencia_de(recurso)),
        carro_acarreo_id: p.carro.map(ids::caravana),
        guarnicion_escuadron_id: guarnicion.map(|g| ids::escuadra(g.escuadra.id)),
        guarnicion_repone_en_ms: guarnicion.and_then(|g| g.repone_en),
        batalla_id: batalla_sobre(n, Ubicacion::Pueblo(p.id)),
        sin_sujetar_hasta_ms: p.saqueado_hasta,
        version_interior: n.version_interior(madre).unwrap_or(0),
        nivel_aldea: Some(p.nivel),
        fertilidad: match p.sitio {
            asentamiento::pueblos::Sitio::Punto { fertilidad, .. } => Some(fertilidad / 1000),
            asentamiento::pueblos::Sitio::Nodo(_) => None,
        },
        cultivo: match p.sitio {
            asentamiento::pueblos::Sitio::Punto { cultivo, .. } => Some(cultivo.nombre().to_owned()),
            asentamiento::pueblos::Sitio::Nodo(_) => None,
        },
        almacen_por_recurso: if p.es_aldea() {
            p.recursos(&e.reglas.economia.datos).into_iter().map(|r| (r.nombre().to_owned(), existencia_de(r))).collect()
        } else {
            Default::default()
        },
        rebano_especie: p.rebano.as_ref().map(|r| r.especie.clone()),
        rebano_cabezas: p.rebano.as_ref().map(|r| r.cabezas),
        guarnicion_jugadores_ids: n.guarnicion_de_jugadores_de_pueblo(p.id).iter().map(|s| ids::escuadra(s.id)).collect(),
        cupo_guarnicion_por_heroe: e.reglas.economia.datos.pueblos.cupo_de_guarnicion(p.nivel),
        planta: Vec::new(),
        trazado: None,
        nivel_madre: None,
        estilo_epoca_madre: None,
        nombre: p.nombre.clone(),
        incidente: incidente(p.incidente),
    }
}

pub fn incidente(i: Option<Incidente>) -> Option<pb::Incidente> {
    i.map(|i| match i {
        Incidente::Resistencia { desde } => pb::Incidente { tipo: pb::TipoIncidente::Resistencia as i32, gravedad: 0, desde, nivel_plaza: 0 },
        Incidente::Ocupacion { desde, gravedad, nivel_plaza } => pb::Incidente { tipo: pb::TipoIncidente::Ocupacion as i32, gravedad: u32::from(gravedad), desde, nivel_plaza },
    })
}

fn produccion_de_pueblo(n: &Nucleo, madre: u64, p: &Pueblo) -> Vec<(Recurso, Mil)> {
    let e = n.estado();
    let Some(a) = e.asentamientos.get(&madre) else { return vec![] };
    let rt = &e.reglas.economia.tecnologia;
    let adoptadas = e.tecnologia.de(rt, a.faccion).adoptadas;
    a.economia.produccion_de_pueblo(&e.reglas.economia.datos, p, &|r| tecnologia::adopcion::factor_produccion(rt, adoptadas, r))
}

fn requerido(costo: &[(Recurso, Mil)]) -> pb::Cantidades {
    cantidades(costo.iter().copied())
}

pub fn obra_de_pueblo(n: &Nucleo, madre: u64, p: &Pueblo) -> Option<pb::ObraDeMapa> {
    let (estado, tipo, destino) = match (&p.estado, &p.mejora) {
        (EstadoPueblo::Activo, Some(m)) => (m, pb::TipoObra::ObraMejoraAldea, Some(ids::pueblo(p.id))),
        (EstadoPueblo::Activo, None) => return None,
        (e, _) => (e, if p.es_aldea() { pb::TipoObra::ObraAldea } else { pb::TipoObra::ObraPueblo }, None),
    };
    let (req, ent, termina) = match estado {
        EstadoPueblo::Pendiente { requerido: r, entregado } => (r.clone(), entregado.clone(), None),
        EstadoPueblo::EnObra { completa_en } => {
            let r = &n.estado().reglas.economia;
            let pedido = asentamiento::asentamiento::Asentamiento::costo_de_obra(&r.datos, p, &comercio::acarreo::coste_reposicion(&r.comercio.flota));
            (pedido.clone(), pedido, Some(*completa_en))
        }
        EstadoPueblo::Activo => (Vec::new(), Vec::new(), None),
    };
    Some(pb::ObraDeMapa {
        id: ids::obra(p.id),
        version: n.version_de(Clase::Pueblo, p.id),
        asentamiento_madre_id: ids::asentamiento(madre),
        tipo: tipo as i32,
        posicion: n.posicion_de_pueblo(p.id).map(punto),
        nodo_id: p.nodo().map(ids::nodo),
        destino_id: destino,
        requerido: Some(requerido(&req)),
        entregado: Some(requerido(&ent)),
        termina_en_ms: termina,
        cultivo: match (tipo, p.sitio) {
            (pb::TipoObra::ObraAldea, asentamiento::pueblos::Sitio::Punto { cultivo, .. }) => Some(cultivo.nombre().to_owned()),
            _ => None,
        },
        ..Default::default()
    })
}

pub fn avanzada(n: &Nucleo, madre: Option<u64>, v: &Avanzada) -> pb::Avanzada {
    let e = n.estado();
    let g = e.combate.avanzadas.get(&v.id);
    let elegida = |escalon: u8| g.and_then(|g| g.elegidas.get(&escalon)).map(|t| t.nombre().to_owned());
    pb::Avanzada {
        id: ids::avanzada(v.id),
        version: n.version_de(Clase::Avanzada, v.id),
        asentamiento_madre_id: madre.map(ids::asentamiento).unwrap_or_default(),
        etapa: v.etapa.indice() as u32 + 1,
        posicion: Some(punto(v.posicion)),
        estado: if v.en_ruinas() { pb::EstadoAvanzada::AvanzadaEnRuinas } else { pb::EstadoAvanzada::AvanzadaActiva } as i32,
        radio_vision: e.reglas.economia.militar.vision.avanzada[v.etapa.indice()],
        guarnicion_serie_ids: g.into_iter().flat_map(|g| &g.escuadras).map(|s| ids::escuadra(s.id)).collect(),
        tropa_elegida_escalon2: elegida(2),
        invulnerable_hasta_ms: match v.estado {
            EstadoAvanzada::EnRuinas { invulnerable_hasta } => invulnerable_hasta,
            _ => None,
        },
        tropa_elegida_por_escalon: g.into_iter().flat_map(|g| &g.elegidas).map(|(&k, t)| (u32::from(k), t.nombre().to_owned())).collect::<BTreeMap<_, _>>().into_iter().collect(),
        guarnicion_jugadores_ids: n.guarnicion_de_jugadores_de_avanzada(v.id).iter().map(|s| ids::escuadra(s.id)).collect(),
        batalla_id: batalla_sobre(n, Ubicacion::Avanzada(v.id)),
        almacen_por_recurso: asentamiento::recurso::TODOS
            .iter()
            .filter(|&&r| v.almacen.capacidad(r) > 0)
            .map(|&r| (r.nombre().to_owned(), existencia(&v.almacen, r, None)))
            .collect(),
        estilo_epoca_madre: madre.and_then(|m| e.asentamientos.get(&m)).map(|a| super::estilo_epoca(a.estilo)),
        incidente: incidente(v.incidente),
        ..Default::default()
    }
}

pub fn obra_de_avanzada(n: &Nucleo, madre: Option<u64>, v: &Avanzada) -> Option<pb::ObraDeMapa> {
    let o = v.obra.as_ref()?;
    let tipo = match o.tipo {
        TipoObra::Construir => pb::TipoObra::ObraAvanzada,
        TipoObra::Mejorar => pb::TipoObra::ObraMejoraAvanzada,
        TipoObra::Reparar => pb::TipoObra::ObraReparacion,
    };
    Some(pb::ObraDeMapa {
        id: ids::obra(v.id),
        version: n.version_de(Clase::Avanzada, v.id),
        asentamiento_madre_id: madre.map(ids::asentamiento).unwrap_or_default(),
        tipo: tipo as i32,
        posicion: Some(punto(v.posicion)),
        destino_id: (o.tipo != TipoObra::Construir).then(|| ids::avanzada(v.id)),
        requerido: Some(requerido(&o.requerido)),
        entregado: Some(requerido(&o.entregado)),
        termina_en_ms: o.completa_en,
        ..Default::default()
    })
}

pub(super) fn del_cerco(n: &Nucleo, quien: Espectador, c: &Cerco) -> bool {
    let dentro = |h: u64| n.heroe(h).is_some_and(|x| x.heroe.presencia.ubicacion == Ubicacion::Cerco(c.id));
    match quien {
        Espectador::Admin => true,
        Espectador::Heroe(h) => h.is_some_and(dentro) || de_su_faccion(n, quien, c.atacante),
    }
}

pub(crate) fn del_defensor(n: &Nucleo, quien: Espectador, c: &Cerco) -> bool {
    quien == Espectador::Admin || de_su_faccion(n, quien, c.defensor)
}

fn clasificacion(n: &Nucleo, cerco: u64, defensor: bool) -> Vec<pb::PuestoDeCerco> {
    let hoy = n.ahora().div_euclid(crate::estado::DIA);
    let puesto = |(h, f): (u64, FilaDeCerco)| pb::PuestoDeCerco {
        heroe_id: ids::heroe(h),
        puntos: f.puntos,
        abastecer: f.veces[ABASTECER],
        materiales: f.veces[MATERIALES],
        escoltas: f.veces[ESCOLTAR],
        convoyes: f.veces[CORTAR],
        salidas: f.veces[SALIDA],
        asaltos: f.veces[ASALTO],
        resto_trigo: f.resto[0],
        resto_materiales: f.resto[1],
        escoltado_hoy: f.escoltado == Some(hoy),
        rivales_hoy: if f.dia == hoy { u32::try_from(f.rivales.len()).unwrap_or(u32::MAX) } else { 0 },
    };
    n.clasificacion_de_cerco(cerco, defensor).into_iter().map(puesto).collect()
}

pub fn cerco(n: &Nucleo, c: &Cerco, suyo: bool, defiende: bool) -> pb::Cerco {
    let t = n.ahora();
    let publico = pb::Cerco {
        id: ids::cerco(c.id),
        version: n.version_de(Clase::Cerco, c.id),
        asentamiento_id: ids::asentamiento(c.plaza),
        faccion_atacante_id: ids::faccion(c.atacante),
        faccion_defensora_id: ids::faccion(c.defensor),
        lider_id: ids::heroe(c.lider),
        posicion: Some(punto(c.posicion)),
        plantado_en_ms: c.plantado_en,
        hora: u32::from(c.hora),
        primera_hora_ms: c.primera_hora,
        cita: c.cita.map(|x| pb::CitaDeAsalto { en_ms: x.en, fase: u32::from(x.fase), fases: u32::from(x.fases), peso: x.peso }),
        // shortcut: peso, peso de turno y lazo roto se rehacen al tocarse el cerco o su atacante, no al pasar el tiempo; tocar los cercos cada día si el cliente lo pide.
        peso: n.peso_de(c.atacante, t),
        peso_de_turno: n.peso_de_turno(c, t),
        lazo_roto: n.lazo_roto(c.atacante, c.defensor, t),
        eleccion_hasta_ms: c.eleccion.as_ref().map(|x| x.hasta),
        sin_salidas_hasta_ms: c.ultima_salida_ganada.map(|x| x + n.estado().reglas.economia.combate.cerco.salida_cada),
        batalla_id: c.batalla.map(|b| n.uuid_de_batalla(b)),
        reconquista: c.reconquista,
        ..Default::default()
    };
    let publico = if defiende {
        let faltan = n.materiales_que_faltan_en_la_ciudad(c.plaza);
        pb::Cerco { clasificacion_defensora: clasificacion(n, c.id, true), faltan_en_la_ciudad: Some(cantidades(faltan)), ..publico }
    } else {
        publico
    };
    if !suyo {
        return publico;
    }
    pb::Cerco {
        clasificacion: clasificacion(n, c.id, false),
        encargos: Some(tablon(n, DuenoEncargo::Cerco(c.id))),
        faltan_en_el_campamento: Some(cantidades(n.materiales_que_faltan_en_el_campamento(c))),
        almacen: Some(cantidades(c.almacen.iter().map(|(&r, &x)| (r, x)))),
        consumo_por_minuto: n.consumo_de_cerco(c),
        sin_viveres_desde_ms: c.sin_viveres_desde,
        guarnicion_ids: n.guarnicion_de_jugadores_de_cerco(c.id).iter().map(|s| ids::escuadra(s.id)).collect(),
        ampliaciones_de_almacen: u32::from(c.ampliaciones),
        armas: Some(batalla::armas_de_asedio(c.armas)),
        armando: c.armando.map(|(arma, lista_en_ms)| pb::ArmaEnObra { arma: match arma {
                Arma::Escalas => pb::ArmaDeAsedio::ArmaEscalas,
                Arma::Ariete => pb::ArmaDeAsedio::ArmaAriete,
                Arma::Torre => pb::ArmaDeAsedio::ArmaTorre,
            } as i32,
            lista_en_ms }),
        opciones_de_fin: n.opciones_de_fin(c).map(|o| pb::OpcionesDeFin {
            oro: o.oro,
            nivel_al_arrasar: o.nivel_al_arrasar,
            sin_vasallaje: o.sin_vasallaje.map(Into::into),
            tributo_maximo_por_minuto: Some(cantidades(o.tributo_maximo)),
        }),
        ..publico
    }
}

pub fn campamento_bandidos(n: &Nucleo, b: &crate::estado_combate::CampamentoBandidos) -> pb::CampamentoBandidos {
    use crate::estado_combate::OrigenBandidos;
    let r = &n.estado().reglas.economia.combate;
    pb::CampamentoBandidos {
        id: ids::bandidos(b.id),
        version: n.version_de(Clase::Bandidos, b.id),
        posicion: Some(punto(b.posicion)),
        bosque_id: b.bosque.map(|x| format!("bosque-{x}")).unwrap_or_default(),
        asentamiento_id: if let OrigenBandidos::Plaza(a) | OrigenBandidos::Fundacional(a) | OrigenBandidos::Descontento(a) = b.origen { Some(ids::asentamiento(a)) } else { None },
        campamento_mercenarios_id: if let OrigenBandidos::Anillo(c) = b.origen { Some(ids::campamento(c)) } else { None },
        veta_id: if let OrigenBandidos::Veta(v) = b.origen { Some(format!("veta-{v}")) } else { None },
        nivel: u32::from(b.nivel),
        poder: sin_signo(combate::bandidos::nivel_de(r, b.nivel).poder / 1000),
        origen: origen_de_campamento(b.origen) as i32,
    }
}

pub(super) fn origen_de_campamento(origen: crate::estado_combate::OrigenBandidos) -> pb::OrigenCampamento {
    use crate::estado_combate::OrigenBandidos;
    match origen {
        OrigenBandidos::Fundacional(_) => pb::OrigenCampamento::OrigenFundacional,
        OrigenBandidos::Descontento(_) => pb::OrigenCampamento::OrigenDescontento,
        _ => pb::OrigenCampamento::NoEspecificado,
    }
}

pub fn orden_de_mercado(n: &Nucleo, o: &OrdenMercado) -> pb::OrdenMercado {
    let estado = match o.estado {
        EstadoOrden::Activa => pb::EstadoOrden::OrdenActiva,
        EstadoOrden::Cumplida => pb::EstadoOrden::OrdenCumplida,
        EstadoOrden::Expirada => pb::EstadoOrden::OrdenExpirada,
        EstadoOrden::Cancelada => pb::EstadoOrden::OrdenCancelada,
    };
    pb::OrdenMercado {
        id: ids::orden_de_mercado(o.id),
        version: n.version_de(Clase::OrdenMercado, o.id),
        asentamiento_id: ids::asentamiento(u64::from(o.asentamiento)),
        es_compra: o.tipo == TipoOrden::Compra,
        recurso: o.recurso.nombre().into(),
        cantidad: o.cantidad,
        cantidad_cumplida: o.cantidad_cumplida,
        precio_unitario: o.precio_unitario,
        apartado: o.apartado,
        comision_propia: o.comision_propia,
        comision_ajena: o.comision_ajena,
        creado_en_ms: o.creado_en,
        expira_en_ms: o.expira_en,
        estado: estado as i32,
        a_cambio: o.a_cambio,
    }
}

pub fn titulo(n: &Nucleo, x: &politica::titulos::Titulo) -> pb::Titulo {
    pb::Titulo {
        titulo_id: x.id.clave().into(),
        version: n.version_de(Clase::Titulo, x.id.indice()),
        nombre: x.id.nombre().into(),
        poseedor_id: ids::faccion(x.poseedor),
        valor_metrica: x.valor,
    }
}

pub struct Proyeccion {
    pub existen: Vec<Proyectada>,
    pub posibles: Vec<(pb::TipoEntidad, String)>,
}

pub(crate) fn de_su_faccion(n: &Nucleo, quien: Espectador, f: u32) -> bool {
    let Espectador::Heroe(Some(h)) = quien else { return false };
    let marcado = n.estado().politica.facciones.get(f).is_some_and(|x| x.marcas.contains_key(&h));
    !marcado && n.heroe(h).is_some_and(|x| x.faccion == Some(f))
}

pub const CAMPOS_DE_PLAZA_PROPIA: [&str; 51] = [
    "version_interior",
    "racha_mantenimiento_sano",
    "poblacion",
    "almacen",
    "medidor_mantenimiento",
    "nutricion",
    "edificios",
    "ascenso",
    "casas_compradas",
    "guarnicion_ids",
    "guarnicion",
    "cupo_guarnicion",
    "auto_construccion_pausada",
    "decisiones", "decisiones_elegibles", "via_rapida",
    "ultima_caravana_creada_en_ms",
    "insolvencia_ascenso",
    "consumo_pausado",
    "comida_poblacion",
    "comida_guarnicion",
    "necesidad_poblacion",
    "necesidad_guarnicion",
    "saciedad",
    "politica_alimentaria",
    "politica_alimentaria_libre_desde_ms",
    "estado_alimentario",
    "cobertura_instantanea",
    "cobertura_media",
    "tramo_nutricion_desde",
    "mortalidad_activa",
    "umbral_recuperacion",
    "bonus_bonanza",
    "multiplicador_crecimiento",
    "multiplicador_talleres",
    "multiplicador_recaudacion",
    "mantenimiento",
    "mano_de_obra",
    "extraccion_con_todos",
    "espacio_comercio_usado",
    "espacio_comercio_total",
    "espacio_comercio_oro_usado",
    "tomada",
    "relevos",
    "retomada_hasta_ms",
    "empuje_hasta_ms",
    "levantamiento",
    "oro_protegido",
    "tesoro_sin_saqueo_hasta_ms",
    "fiesta",
    "fiesta_descanso_hasta_ms",
];

pub fn levantamiento(n: &Nucleo, plaza: u64, con_hora: bool) -> Option<pb::LevantamientoConvocado> {
    let batalla_en = n.estado().combate.levantamientos.get(&plaza)?.batalla_en?;
    Some(pb::LevantamientoConvocado { batalla_en_ms: con_hora.then_some(batalla_en) })
}

pub fn solo_lo_propio(x: &pb::Asentamiento) -> pb::Asentamiento {
    let mut solo = pb::Asentamiento { id: x.id.clone(), version: x.version, ..Default::default() };
    contrato::plaza::aplicar(&mut solo, x, &CAMPOS_DE_PLAZA_PROPIA.map(str::to_owned));
    solo
}

pub fn plaza_propia(n: &Nucleo, id: u64, ficha: pb::Asentamiento) -> pb::Asentamiento {
    let Some(i) = super::interior::asentamiento(n, id) else { return ficha };
    pb::Asentamiento {
        version_interior: i.version_interior,
        racha_mantenimiento_sano: i.racha_mantenimiento_sano,
        poblacion: i.poblacion,
        almacen: i.almacen,
        medidor_mantenimiento: i.medidor_mantenimiento,
        nutricion: i.nutricion,
        edificios: i.edificios,
        ascenso: i.ascenso,
        casas_compradas: i.casas_compradas,
        guarnicion_ids: i.guarnicion_ids,
        guarnicion: i.guarnicion,
        cupo_guarnicion: i.cupo_guarnicion,
        auto_construccion_pausada: i.auto_construccion_pausada,
        decisiones: i.decisiones,
        decisiones_elegibles: i.decisiones_elegibles,
        via_rapida: i.via_rapida,
        base_por_nivel: i.base_por_nivel,
        ultima_caravana_creada_en_ms: i.ultima_caravana_creada_en_ms,
        insolvencia_ascenso: i.insolvencia_ascenso,
        consumo_pausado: i.consumo_pausado,
        comida_poblacion: i.comida_poblacion,
        comida_guarnicion: i.comida_guarnicion,
        necesidad_poblacion: i.necesidad_poblacion,
        necesidad_guarnicion: i.necesidad_guarnicion,
        saciedad: i.saciedad,
        politica_alimentaria: i.politica_alimentaria,
        politica_alimentaria_libre_desde_ms: i.politica_alimentaria_libre_desde_ms,
        estado_alimentario: i.estado_alimentario,
        cobertura_instantanea: i.cobertura_instantanea,
        cobertura_media: i.cobertura_media,
        tramo_nutricion_desde: i.tramo_nutricion_desde,
        mortalidad_activa: i.mortalidad_activa,
        umbral_recuperacion: i.umbral_recuperacion,
        bonus_bonanza: i.bonus_bonanza,
        multiplicador_crecimiento: i.multiplicador_crecimiento,
        multiplicador_talleres: i.multiplicador_talleres,
        multiplicador_recaudacion: i.multiplicador_recaudacion,
        mantenimiento: i.mantenimiento,
        mano_de_obra: i.mano_de_obra,
        extraccion_con_todos: i.extraccion_con_todos,
        espacio_comercio_usado: i.espacio_comercio_usado,
        espacio_comercio_total: i.espacio_comercio_total,
        espacio_comercio_oro_usado: i.espacio_comercio_oro_usado,
        contratos: i.contratos,
        estilo_epoca: i.estilo_epoca,
        tomada: i.tomada,
        relevos: i.relevos,
        retomada_hasta_ms: i.retomada_hasta_ms,
        empuje_hasta_ms: i.empuje_hasta_ms,
        levantamiento: i.levantamiento,
        oro_protegido: i.oro_protegido,
        tesoro_sin_saqueo_hasta_ms: i.tesoro_sin_saqueo_hasta_ms,
        fiesta: i.fiesta,
        fiesta_descanso_hasta_ms: i.fiesta_descanso_hasta_ms,
        encargos: i.encargos.map(|t| pb::TablonDeEncargos { borradores: vec![], fondo: n.fondo_publicado(id), ..t }),
        ..ficha
    }
}

pub fn proyectar(n: &Nucleo, quien: Espectador, clase: Clase, id: u64) -> Proyeccion {
    use pb::TipoEntidad as T;
    let e = n.estado();
    let un = |tipo: T, id: String, cuerpo: Option<Cuerpo>| Proyeccion { posibles: vec![(tipo, id.clone())], existen: cuerpo.into_iter().map(|c| (tipo, id.clone(), c)).collect() };
    match clase {
        Clase::Ejercito => un(T::Ejercito, ids::ejercito(id), e.ejercitos.get(&id).map(|x| Cuerpo::Ejercito(ejercito(n, x)))),
        Clase::Asentamiento => un(
            T::Asentamiento,
            ids::asentamiento(id),
            e.asentamientos.get(&id).map(|a| {
                let ficha = pb::Asentamiento { cargos: Some(super::interior::cargos(&a.cargos)), fundadores_ids: a.fundadores.iter().map(|&h| ids::heroe(h)).collect(), levantamiento: levantamiento(n, a.id, false), ..super::ficha_de_asentamiento(a, &n.lazos_zona(a.id), batalla_sobre(n, Ubicacion::Asentamiento(a.id as u32))) };
                let ficha = super::con_brechas_y_descanso(n, a.id, ficha);
                Cuerpo::Asentamiento(if de_su_faccion(n, quien, a.faccion) { plaza_propia(n, a.id, ficha) } else { ficha })
            }),
        ),
        Clase::Heroe => {
            let mut p = un(T::Heroe, ids::heroe(id), n.heroe(id).map(|h| Cuerpo::Heroe(heroe(n, h))));
            let informes = n.informes_de_inspeccion(id).into_iter().map(|i| informe_de_inspeccion(n, id, i));
            p.existen.extend(informes.map(|i| (T::InformeInspeccion, i.id.clone(), Cuerpo::InformeInspeccion(i))));
            p
        }
        Clase::Escuadra => un(T::Escuadron, ids::escuadra(id), n.escuadra(id).map(|(_, s)| Cuerpo::Escuadron(escuadron(n, s)))),
        Clase::Caravana => {
            let cuerpo = e.comercio.caravana(id).map(|c| caravana(n, c)).or_else(|| e.fundacion.caravanas.get(&id).map(|c| caravana_de_fundacion(n, c)));
            un(T::Caravana, ids::caravana(id), cuerpo.map(Cuerpo::Caravana))
        }
        Clase::Convocatoria => un(T::Convocatoria, ids::convocatoria(id), e.militar.convocatorias.get(&id).map(|c| Cuerpo::Convocatoria(convocatoria(n, c, quien, n.version_de(Clase::Convocatoria, id))))),
        Clase::OrdenMercado => un(
            T::OrdenMercado,
            ids::orden_de_mercado(id),
            e.comercio.libro.ordenes.iter().chain(&e.comercio.libro.historial).find(|o| o.id == id).map(|o| Cuerpo::OrdenMercado(orden_de_mercado(n, o))),
        ),
        Clase::Batalla => un(T::Batalla, n.uuid_de_batalla(id), n.batalla(id).map(|b| Cuerpo::Batalla(batalla(n, b, quien)))),
        Clase::Relacion => un(T::RelacionPolitica, ids::relacion(id), e.politica.relaciones.get(id).filter(|r| r.activa()).map(|r| Cuerpo::Relacion(relacion(n, r)))),
        Clase::Propuesta => un(T::Propuesta, ids::propuesta(id), e.politica.propuestas.get(id).map(|p| Cuerpo::Propuesta(propuesta(n, p)))),
        Clase::Faccion => {
            let f = id as u32;
            let marcado = matches!(quien, Espectador::Heroe(Some(h)) if e.politica.facciones.get(f).is_some_and(|x| x.marcas.contains_key(&h)));
            let existen = if !audiencia::existe_faccion(e, f) {
                Vec::new()
            } else if marcado {
                vec![(T::Faccion, ids::faccion(f), Cuerpo::Faccion(faccion_publica(n, f)))]
            } else {
                vec![(T::Faccion, ids::faccion(f), Cuerpo::Faccion(faccion(n, f))), (T::TecnologiaFaccion, ids::faccion(f), Cuerpo::Tecnologias(tecnologias(n, f)))]
            };
            Proyeccion { posibles: vec![(T::Faccion, ids::faccion(f)), (T::TecnologiaFaccion, ids::faccion(f))], existen }
        }
        Clase::Grupo => un(T::Grupo, ids::grupo(id), e.grupos.grupos.get(&id).map(|g| Cuerpo::Grupo(grupo(n, g, quien)))),
        Clase::Residente => un(T::Aeda, ids::aeda_residente(id as u32), e.residentes.get(id as u32).map(|a| Cuerpo::AedaResidente(aeda_residente(n, a, quien)))),
        Clase::Tecnologia => un(T::EstadoTecnologia, ID_ESTADO_TECNOLOGIA.into(), Some(Cuerpo::EstadoTecnologia(estado_tecnologia(n, quien)))),
        Clase::Titulo => {
            let t = politica::titulos::TituloId::de_indice(id);
            let x = t.and_then(|t| e.politica.titulos.iter().find(|x| x.id == t));
            let clave = t.map_or_else(|| format!("titulo-{id}"), |t| t.clave().to_string());
            un(T::Titulo, clave, x.map(|x| Cuerpo::Titulo(titulo(n, x))))
        }
        Clase::Pueblo => {
            let (pueblo_id, obra_id) = (ids::pueblo(id), ids::obra(id));
            let mut existen = Vec::new();
            if let Some((madre, p)) = n.pueblo(id) {
                if p.activo() {
                    existen.push((T::Pueblo, pueblo_id.clone(), Cuerpo::Pueblo(pueblo(n, madre, p))));
                }
                existen.extend(obra_de_pueblo(n, madre, p).map(|o| (T::ObraDeMapa, obra_id.clone(), Cuerpo::Obra(o))));
            }
            Proyeccion { posibles: vec![(T::Pueblo, pueblo_id), (T::ObraDeMapa, obra_id)], existen }
        }
        Clase::Avanzada => {
            let (av_id, obra_id) = (ids::avanzada(id), ids::obra(id));
            let mut existen = Vec::new();
            if let Some((madre, v)) = n.avanzada(id) {
                if v.estado != EstadoAvanzada::EnConstruccion {
                    existen.push((T::Avanzada, av_id.clone(), Cuerpo::Avanzada(avanzada(n, madre, v))));
                }
                existen.extend(obra_de_avanzada(n, madre, v).map(|o| (T::ObraDeMapa, obra_id.clone(), Cuerpo::Obra(o))));
            }
            Proyeccion { posibles: vec![(T::Avanzada, av_id), (T::ObraDeMapa, obra_id)], existen }
        }
        Clase::Campamento => un(T::CampamentoMercenarios, ids::campamento(id as u32), super::interior::campamento_por_dentro(n, id as u32, quien).map(Cuerpo::CampamentoMercenarios)),
        Clase::Bandidos => un(T::CampamentoBandidos, ids::bandidos(id), e.combate.bandidos.get(&id).map(|b| Cuerpo::CampamentoBandidos(campamento_bandidos(n, b)))),
        Clase::Cerco => un(T::Cerco, ids::cerco(id), n.cerco(id).map(|c| Cuerpo::Cerco(cerco(n, c, del_cerco(n, quien, c), del_defensor(n, quien, c))))),
        Clase::Interior => Proyeccion { existen: Vec::new(), posibles: Vec::new() },
    }
}

pub fn todo_menos_plazas(n: &Nucleo) -> Vec<(Clase, u64)> {
    let e = n.estado();
    let mut v: Vec<(Clase, u64)> = audiencia::CLASES.into_iter().filter(|c| !matches!(c, Clase::Asentamiento | Clase::Escuadra)).flat_map(|c| audiencia::todas(e, c).into_iter().map(move |id| (c, id))).collect();
    v.extend(e.militar.heroes.values().flat_map(|h| &h.heroe.escuadras).map(|s| (Clase::Escuadra, s.id)));
    v.extend(n.avanzadas_huerfanas().map(|x| (Clase::Avanzada, x.id)));
    v.extend(n.puertas_de_campamentos().map(|(c, _)| (Clase::Campamento, u64::from(c))));
    v.extend(e.combate.bandidos.keys().map(|&b| (Clase::Bandidos, b)));
    v.extend(e.politica.titulos.iter().map(|x| (Clase::Titulo, x.id.indice())));
    v.push((Clase::Tecnologia, 0));
    v
}

pub fn cambios(n: &Nucleo, quien: Espectador, clase: Clase, id: u64, pertenece: bool) -> Vec<pb::Cambio> {
    let Proyeccion { existen, posibles } = proyectar(n, quien, clase, id);
    let existen = if pertenece { existen } else { Vec::new() };
    let actualiza = existen.iter().map(|(tipo, id, cuerpo)| pb::Cambio {
        tipo: pb::TipoCambio::CambioActualiza as i32,
        entidad: *tipo as i32,
        id: id.clone(),
        datos: Some(pb::Entidad { cuerpo: Some(cuerpo.clone()) }),
        reemplaza: true,
        ..Default::default()
    });
    let quita = posibles.into_iter().filter(|(t, i)| !existen.iter().any(|(t2, i2, _)| t2 == t && i2 == i)).map(|(t, i)| super::cambio_quita(t, i));
    actualiza.chain(quita).collect()
}
