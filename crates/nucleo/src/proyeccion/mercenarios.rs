//! Los mercenarios por contrato en el contrato 05 (Mercenarios_Por_Contrato §10): de los tipos del crate `mercenarios` y del estado de los contratos a los mensajes del proto. Qué ámbito recibe cada
//! cosa lo decide [`super::audiencia`] (y `sesiones/ambitos.rs` para los derechos); aquí solo se dice **qué es**.
//!
//! | Mensaje | Dónde |
//! |---|---|
//! | `Heroe.contrato` | solo en el `HEROE` del propio mercenario (y en `ADMIN`) |
//! | `Heroe.sequito` | solo en el `HEROE` del comandante (y en `ADMIN`): los contratos personales que paga y los permanentes que su Facción le ha cedido, cada uno con lo que el mercenario lleva puesto (`Contrato.equipamiento`), sus escuadras, su Liderazgo y dónde está ([`del_sequito`]) |
//! | `Contrato.convocatoria_id`, `Contrato.disponible_para_ejercito` | solo en el `Heroe.sequito` del comandante: en qué ejército en preparación va el mercenario y si se le puede añadir al que prepara su comandante («Tu Séquito» al salir al mundo) |
//! | `Contrato.equipo_fijado`, `Contrato.loadout_fijado_id` | lo que el comandante tiene fijado del equipo y el loadout del mercenario: en su `Heroe.contrato`, en el `Heroe.sequito` del comandante y en `Asentamiento.contratos` (cedidos) |
//! | `Heroe.elecciones_pieza` | solo en el `HEROE` de quien decide (y en `ADMIN`): las piezas que ha de elegir tras completar un contrato, con sus cifras |
//! | `Contrato.puntos_por_repartir` | donde va el contrato: los puntos de atributo que quien manda aún no ha repartido |
//! | `Contrato.tarifas` | solo en el `Heroe.sequito` del comandante, en un contrato personal sin juramentar: lo que cuesta hoy renovarlo por cada plazo y juramentarlo, con su descuento de lealtad |
//! | `EscuadraDelSequito.precio_reponer`, `Contrato.precio_reponer_todo` | solo en el `Heroe.sequito` del comandante, y solo mientras puede reponer (los dos dentro de su residencia): lo que cuesta completar cada escuadra y todas juntas |
//! | `Heroe.cesiones` | solo en el `HEROE` de a quien se propuso (y en `ADMIN`): las propuestas de cesión que le han hecho |
//! | `Heroe.mando` | solo en el `HEROE` de un jugador (y en `ADMIN`): su XP de Mando, su nivel y las plazas de su Séquito |
//! | `Heroe.ficha_mercenario` | entera en su `HEROE`; reducida (rango, renombre y grado de cada medalla) en el héroe público de la `VISTA` |
//! | `Heroe.contratado` | pública: la marca, si tiene contrato |
//! | `Asentamiento.contratos` | en el interior de la plaza de la que cuelgan, en la plaza propia de la `FACCION` (que un marcado no recibe) y en `ADMIN`; sin los Séquitos personales, que no son de ninguna plaza, y con los cedidos, que sí (quién tiene cedido a quién) |
//! | `CampamentoMercenarios.tablon` | en el `CAMPAMENTO` (y en `ADMIN`), nunca en la `VISTA` |

use super::ids;
use crate::estado::Estado;
use crate::nucleo::Nucleo;
use ::mercenarios::contrato::tarifa_en_monedas;
use ::mercenarios::lealtad::con_descuento;
use ::mercenarios::{Ambito, Cesion, Datos, Ficha, Fin, Medalla, Objetivo, Orden, Puesto, TipoOrden};
use asentamiento::Cargo;
use contrato::v1 as pb;
use militar::convocatoria::lugar_de;
use militar::heroe::Controlador;
use militar::inspeccion::MercenarioVisto;
use politica::Marca;

/// La marca de ciudadanía como la lleva el contrato (`MiembroFaccion.marca`, `Heroe.contratado`).
pub(super) fn marca(m: Marca) -> &'static str {
    match m {
        Marca::Temporal => "temporal",
        Marca::Permanente => "permanente",
        Marca::Sequito => "sequito",
    }
}

/// A qué apunta un contrato o una orden, con los ids del contrato de cada entidad.
fn objetivo(o: &Objetivo) -> pb::ObjetivoMercenario {
    use pb::objetivo_mercenario::Tipo;
    let tipo = match *o {
        Objetivo::Plaza(id) => Tipo::AsentamientoId(ids::asentamiento(id)),
        Objetivo::Pueblo(id) => Tipo::PuebloId(ids::pueblo(id)),
        Objetivo::Avanzada(id) => Tipo::AvanzadaId(ids::avanzada(id)),
        Objetivo::Caravana(id) => Tipo::CaravanaId(ids::caravana(id)),
        Objetivo::Bandidos(id) => Tipo::CampamentoId(ids::bandidos(id)),
        Objetivo::Ejercito(id) => Tipo::EjercitoId(ids::ejercito(id)),
        Objetivo::Convocatoria(id) => Tipo::ConvocatoriaId(ids::convocatoria(id)),
        Objetivo::Faccion(id) => Tipo::FaccionId(ids::faccion(id)),
        Objetivo::Heroe(id) => Tipo::HeroeId(ids::heroe(id)),
    };
    pb::ObjetivoMercenario { tipo: Some(tipo) }
}

/// El cargo con el que se firmó o se ordenó: `rey`, `embajador` o `<cargo>@as-N` (la misma clave que en `MiembroFaccion.cargos`).
fn puesto(p: Puesto) -> String {
    let local = |c: Cargo, plaza: u64| format!("{}@{}", c.clave(), ids::asentamiento(plaza));
    match p {
        Puesto::Rey => "rey".to_owned(),
        Puesto::Embajador => "embajador".to_owned(),
        Puesto::General(plaza) => local(Cargo::General, plaza),
        Puesto::Gobernador(plaza) => local(Cargo::Gobernador, plaza),
        Puesto::MaestroCaravanas(plaza) => local(Cargo::MaestroCaravanas, plaza),
    }
}

/// La orden vigente de un mercenario (§6.3).
fn orden(o: &Orden) -> pb::OrdenMercenario {
    let tipo = match o.tipo {
        TipoOrden::Guardar => "guardar",
        TipoOrden::Atacar => "atacar",
        TipoOrden::Unirse => "unirse",
    };
    pb::OrdenMercenario {
        tipo: tipo.to_owned(),
        objetivo: Some(objetivo(&o.objetivo)),
        dada_por_id: ids::heroe(o.dada_por),
        puesto: o.puesto.map(puesto),
        dada_en_ms: o.dada_en,
        vence_en_ms: o.vence,
        unido: o.unido,
    }
}

/// Por qué acabará un contrato cuando acabe la batalla del mercenario (§7).
fn fin(f: Fin) -> &'static str {
    match f {
        Fin::Plazo => "plazo",
        Fin::Despido => "despido",
        Fin::PlazaPerdida => "plaza_perdida",
        Fin::SinCiudadanos => "sin_ciudadanos",
        Fin::FaccionPerdida => "faccion_perdida",
    }
}

/// Una propuesta de cesión de `mercenario` (Mercenarios_Por_Contrato §6.7).
fn cesion(mercenario: u64, c: &Cesion) -> pb::PropuestaCesion {
    pb::PropuestaCesion { mercenario_id: ids::heroe(mercenario), comandante_id: ids::heroe(c.a), propuesta_por_id: ids::heroe(c.por), vence_en_ms: c.hasta, aceptada: c.aceptada }
}

/// Un contrato vigente (§5): lo que lleva `Heroe.contrato` y `Asentamiento.contratos`, con su propuesta de cesión si la tiene.
fn contrato(e: &Estado, c: &::mercenarios::Contrato) -> pb::Contrato {
    pb::Contrato {
        mercenario_id: ids::heroe(c.mercenario),
        faccion_id: c.faccion().map(ids::faccion).unwrap_or_default(),
        asentamiento_id: match c.ambito {
            Ambito::Plaza(plaza) => Some(ids::asentamiento(plaza)),
            Ambito::Personal => None,
        },
        trabajo: c.trabajo.id().to_owned(),
        objetivo: Some(objetivo(&c.objetivo)),
        plazo_dias: c.plazo.map(u32::from),
        firmado_por_id: ids::heroe(c.firmado_por),
        puesto_firma: c.puesto_firma.map(puesto).unwrap_or_default(),
        firmado_en_ms: c.firmado_en,
        vence_en_ms: c.vence,
        campamento_base_id: ids::campamento(c.campamento_base),
        orden: c.orden.as_ref().map(orden),
        fin_aplazado: c.fin_aplazado.map(|f| fin(f).to_owned()),
        renombre: c.renombre,
        comandante_id: c.comandante().map(ids::heroe),
        cesion: e.contratos.cesiones.get(&c.mercenario).map(|x| cesion(c.mercenario, x)),
        devolucion_aplazada: c.devolucion_aplazada,
        renovacion_automatica_dias: e.contratos.renovacion_auto.get(&c.mercenario).map(|&d| u32::from(d)),
        retenido_hasta_ms: c.retenido_hasta,
        juramentado: c.juramentado,
        premios: e.contratos.fichas.get(&c.mercenario).map_or(0, |f| u32::from(f.premios)),
        tropas_de_premio: vec![],
        equipamiento: None,
        escuadras: vec![],
        liderazgo: None,
        ubicacion: None,
        convocatoria_id: None,
        disponible_para_ejercito: false,
        tarifas: vec![],
        precio_reponer_todo: None,
        equipo_fijado: e.contratos.fijado.get(&c.mercenario).map(|f| f.prestadas.keys().map(|h| pb::EquipoFijado { hueco: h.id().to_owned() }).collect()).unwrap_or_default(),
        loadout_fijado_id: e.contratos.fijado.get(&c.mercenario).and_then(|f| f.loadout).map(ids::loadout),
        puntos_por_repartir: e.militar.heroes.get(&c.mercenario).map_or(0, |h| h.heroe.puntos_de_atributo.max(0) as u32),
    }
}

/// El contrato del mercenario `m` como lo ve su comandante en `Heroe.sequito`, y solo ahí: con lo que lleva puesto, sus escuadras, su Liderazgo y dónde está (§10), lo que necesita para
/// equiparlo, fijar su loadout y saber si están juntos.
fn del_sequito(n: &Nucleo, m: u64) -> pb::Contrato {
    let e = n.estado();
    let base = contrato(e, &e.contratos.contratos[&m]);
    let Some(h) = n.heroe(m).map(|h| &h.heroe) else { return base };
    let r = &e.reglas.economia.militar;
    let activo = h.escuadras_del_loadout_activo();
    let va_en = e.militar.convocatoria_de(m);
    let prepara = e.contratos.contratos[&m].comandante().and_then(|c| e.militar.convocatoria_de(c));
    let precios = e.contratos.contratos[&m].comandante().map(|c| n.precios_de_reponer(c, m)).unwrap_or_default();
    let escuadra = |s: &militar::escuadra::Escuadra| pb::EscuadraDelSequito {
        id: ids::escuadra(s.id),
        tropa_id: s.tropa.nombre().to_owned(),
        cantidad: s.cantidad.max(0) as u32,
        nivel: u32::from(s.nivel),
        liderazgo: militar::liderazgo::coste(r, s.tropa).max(0) as u32,
        en_loadout_activo: activo.contains(&s.id),
        unidades: r.tropas.tropa(s.tropa).unidades.max(0) as u32,
        precio_reponer: precios.iter().find(|p| p.0 == s.id).map(|p| p.1),
    };
    let c = &e.contratos.contratos[&m];
    let tarifas = match c.comandante() {
        Some(cmd) if c.es_personal() && !c.juramentado => {
            let d = &e.reglas.economia.contratos;
            let descuento = lealtad(e, cmd, m).descuento_pct;
            let tarifa = |dias: u8| {
                let oro = con_descuento(n.tarifa_de(m, Some(dias)), descuento);
                pb::TarifaMercenario { plazo_dias: Some(u32::from(dias)), oro, monedas: tarifa_en_monedas(d, oro) }
            };
            d.plazos.iter().map(|p| p.dias).chain([d.juramento_dias]).map(tarifa).collect()
        }
        _ => vec![],
    };
    pb::Contrato {
        tarifas,
        precio_reponer_todo: (!precios.is_empty()).then(|| precios.iter().map(|p| p.1).sum()),
        tropas_de_premio: n.tropas_de_premio(m).into_iter().map(|t| t.nombre().to_owned()).collect(),
        equipamiento: Some(super::propios::equipamiento(&r.objetos, &h.equipo)),
        escuadras: h.escuadras.iter().map(escuadra).collect(),
        liderazgo: Some(h.liderazgo_base.max(0) as u32),
        ubicacion: Some(super::propios::ubicacion(h.presencia.ubicacion)),
        convocatoria_id: va_en.map(|c| ids::convocatoria(c.id)),
        disponible_para_ejercito: va_en.is_none() && prepara.is_some_and(|c| lugar_de(h.presencia.ubicacion) == Some(c.lugar)),
        ..base
    }
}

/// Las piezas que `heroe` ha de elegir tras completar un contrato (Mercenarios_Por_Contrato §3.7), por mercenario.
fn elecciones(e: &Estado, heroe: u64) -> Vec<pb::EleccionPieza> {
    let cat = &e.reglas.economia.militar.objetos;
    let candidata = |(hueco, pieza): &(objetos::datos::Hueco, objetos::Pieza)| pb::PiezaCandidata { hueco: hueco.id().to_owned(), pieza: Some(super::propios::pieza(cat, pieza, 1, 0)) };
    let suyas = e.contratos.elecciones.iter().filter(|(_, x)| x.decide == heroe);
    suyas.map(|(&m, x)| pb::EleccionPieza { mercenario_id: ids::heroe(m), vence_en_ms: x.vence, candidatas: x.candidatas.iter().map(candidata).collect() }).collect()
}

/// La lealtad de la pareja (`comandante`, `mercenario`) y el descuento que da hoy (§8.5).
fn lealtad(e: &Estado, comandante: u64, mercenario: u64) -> pb::LealtadSequito {
    let valor = e.contratos.lealtad.get(&(comandante, mercenario)).map_or(0, |l| l.valor);
    pb::LealtadSequito { mercenario_id: ids::heroe(mercenario), comandante_id: ids::heroe(comandante), valor: u32::from(valor), descuento_pct: e.reglas.economia.contratos.lealtad.descuento_pct(valor) }
}

/// La ficha de progresión (§8 y §9). `completa` es la de su `HEROE` y la del tablón: con el renombre del siguiente rango, las ocho medallas con su cuenta y el umbral del grado siguiente, el historial
/// (cifras, nunca nombres) y los premios sin reclamar. Sin ella (`VISTA`), solo el rango, el renombre y el grado de cada medalla.
fn ficha(d: &Datos, f: &Ficha, completa: bool) -> pb::FichaMercenario {
    let medallas = Medalla::TODAS.map(|m| {
        let grado = f.grados.get(&m).copied().unwrap_or(0);
        pb::MedallaMercenario {
            id: m.id().to_owned(),
            grado: u32::from(grado),
            cuenta: if completa { f.contadores.get(&m).copied().unwrap_or(0) } else { 0 },
            // El umbral del grado siguiente al ganado; ninguno en el oro.
            siguiente_umbral: d.umbrales(m).get(usize::from(grado)).copied().filter(|_| completa),
        }
    });
    pb::FichaMercenario {
        rango: u32::from(f.rango),
        rango_id: d.rangos[usize::from(f.rango) - 1].id.clone(),
        renombre: f.renombre,
        renombre_siguiente_rango: f.falta_para_subir(d).map(|falta| f.renombre + falta).filter(|_| completa),
        medallas: medallas.into(),
        historial: completa.then_some(pb::HistorialMercenario {
            firmados: f.historial.firmados,
            terminados: f.historial.terminados,
            despidos: f.historial.despidos,
            buenas: f.historial.buenas,
            malas: f.historial.malas,
        }),
        premios: if completa { u32::from(f.premios) } else { 0 },
    }
}

/// Un mercenario del Séquito de un miembro de grupo, para la tira del grupo: nombre, nivel y rango (0 sin ficha). `None` si el héroe ya no existe.
pub(super) fn del_miembro(n: &Nucleo, m: u64) -> Option<pb::MercenarioDelMiembro> {
    let h = n.heroe(m)?;
    Some(pb::MercenarioDelMiembro {
        heroe_id: ids::heroe(m),
        nombre: super::propios::nombre_de_heroe(n, m),
        nivel: h.heroe.nivel,
        rango: n.estado().contratos.fichas.get(&m).map_or(0, |f| u32::from(f.rango)),
    })
}

/// Lo que un héroe lleva de mercenario, en un `Heroe` con solo esos campos para completarlo con `..`: la marca (`contratado`) y la ficha, si la tiene (nace al primer ofrecimiento); y, si es
/// el héroe `propio` (`HEROE` y `ADMIN`) y no el público de la `VISTA`, su contrato y la ficha entera.
pub(super) fn del_heroe(n: &Nucleo, id: u64, propio: bool) -> pb::Heroe {
    let e = n.estado();
    let sequito = if propio { n.sequito_de(id) } else { vec![] };
    pb::Heroe {
        contrato: e.contratos.contratos.get(&id).filter(|_| propio).map(|c| contrato(e, c)),
        sequito: sequito.iter().map(|&m| del_sequito(n, m)).collect(),
        cesiones: if propio { e.contratos.cesiones.iter().filter(|(_, c)| c.a == id).map(|(&m, c)| cesion(m, c)).collect() } else { vec![] },
        lealtades: sequito.iter().map(|&m| lealtad(e, id, m)).collect(),
        lealtad_con_comandante: e.contratos.contratos.get(&id).and_then(::mercenarios::Contrato::comandante).filter(|_| propio).map(|c| lealtad(e, c, id)),
        mando: n.heroe(id).filter(|h| propio && h.heroe.controlador != Controlador::Bot).map(|_| {
            let xp = e.contratos.mando.get(&id).copied().unwrap_or(0);
            pb::Mando { xp, nivel: u32::from(e.reglas.economia.contratos.mando.nivel(xp)), plazas: n.plazas_de_sequito(id) as u32 }
        }),
        elecciones_pieza: if propio { elecciones(e, id) } else { vec![] },
        ficha_mercenario: e.contratos.fichas.get(&id).map(|f| ficha(&e.reglas.economia.contratos, f, propio)),
        contratado: contratado_de(e, id).map(str::to_owned),
        ..Default::default()
    }
}

// Sale del contrato y no de la marca: el Séquito de quien no tiene Facción no la lleva.
fn contratado_de(e: &Estado, id: u64) -> Option<&'static str> {
    e.contratos.contratos.get(&id).and_then(|c| if c.es_personal() { Some("sequito") } else { e.politica.facciones.marca_de(id).map(marca) })
}

pub(crate) fn visto_de(e: &Estado, id: u64) -> MercenarioVisto {
    let ficha = e.contratos.fichas.get(&id).map(|f| (f.rango, f.renombre, Medalla::TODAS.map(|m| f.grados.get(&m).copied().unwrap_or(0)).to_vec()));
    MercenarioVisto { contratado: contratado_de(e, id).map(str::to_owned), ficha }
}

pub(super) fn del_informe(n: &Nucleo, id: u64, visto: Option<&MercenarioVisto>) -> (Option<String>, Option<pb::FichaMercenario>) {
    let Some(v) = visto else {
        let h = del_heroe(n, id, false);
        return (h.contratado, h.ficha_mercenario);
    };
    let f = v.ficha.as_ref().map(|(rango, renombre, grados)| Ficha { rango: *rango, renombre: *renombre, grados: Medalla::TODAS.into_iter().zip(grados.iter().copied()).collect(), ..Ficha::default() });
    (v.contratado.clone(), f.map(|f| ficha(&n.estado().reglas.economia.contratos, &f, false)))
}

/// Los contratos vigentes que cuelgan de la plaza `plaza`, por héroe: los temporales y los permanentes de su pool, cedidos incluidos, con dónde está cada mercenario (2026-12-12: para escoltar o
/// guarnecer con los que están en la plaza). Los Séquitos personales no cuelgan de ninguna.
// shortcut: recorre todos los contratos por cada plaza que se proyecta; con miles de contratos, indexarlos por plaza en `EstadoContratos`.
pub(super) fn contratos_de(n: &Nucleo, plaza: u64) -> Vec<pb::Contrato> {
    let e = n.estado();
    let de_la_plaza = e.contratos.contratos.values().filter(|c| c.ambito == Ambito::Plaza(plaza));
    de_la_plaza
        .map(|c| pb::Contrato {
            tropas_de_premio: n.tropas_de_premio(c.mercenario).into_iter().map(|t| t.nombre().to_owned()).collect(),
            ubicacion: n.heroe(c.mercenario).map(|h| super::propios::ubicacion(h.heroe.presencia.ubicacion)),
            ..contrato(e, c)
        })
        .collect()
}

/// El tablón del campamento `c` (§3 y §10): una oferta por cada mercenario ofrecido en él, con el campamento, su ficha entera, su tropa, si está herido, lo que lleva puesto y lo que cobra, en oro y en monedas, por cada plazo y por el
/// permanente, que es lo que cobraría la firma de hoy ([`Nucleo::tarifa_de`]). Por orden de héroe.
pub(super) fn tablon(n: &Nucleo, c: u32) -> Vec<pb::OfertaMercenario> {
    tablon_de(n, &[c])
}

/// El tablón de los campamentos `cs` juntos, por orden de héroe: el de uno solo, o el de la región que enseña la taberna de una plaza (tanda 69 §8).
pub(super) fn tablon_de(n: &Nucleo, cs: &[u32]) -> Vec<pb::OfertaMercenario> {
    let e = n.estado();
    let plazos = e.reglas.economia.contratos.plazos.iter().map(|p| Some(p.dias)).chain([None]);
    let ofrecidos = e.contratos.ofertas.iter().filter(|(_, o)| cs.contains(&o.campamento));
    ofrecidos
        .map(|(&heroe, oferta)| {
            let h = n.heroe(heroe).expect("un ofrecido es un héroe que existe");
            let f = e.contratos.fichas.get(&heroe).expect("la ficha nace con la oferta");
            pb::OfertaMercenario {
                campamento_id: ids::campamento(oferta.campamento),
                heroe_id: ids::heroe(heroe),
                desde_ms: oferta.desde,
                ficha: Some(ficha(&e.reglas.economia.contratos, f, true)),
                tropa: h.heroe.escuadras.iter().filter(|s| s.con_soldados()).map(super::vista::escuadra_que_lleva).collect(),
                herido_hasta_ms: h.heroe.herido_hasta,
                nivel: h.heroe.nivel,
                equipamiento: Some(super::propios::equipamiento(&e.reglas.economia.militar.objetos, &h.heroe.equipo)),
                tarifas: plazos
                    .clone()
                    .map(|plazo| {
                        let oro = n.tarifa_de(heroe, plazo);
                        pb::TarifaMercenario { plazo_dias: plazo.map(u32::from), oro, monedas: tarifa_en_monedas(&e.reglas.economia.contratos, oro) }
                    })
                    .collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_ficha_publica_lleva_el_rango_el_renombre_y_el_grado_de_cada_medalla_y_nada_mas() {
        let d = Datos::cargar();
        let mut f = Ficha::nueva();
        f.sumar_renombre(&d, d.rangos[1].renombre + 5);
        f.contar(&d, Medalla::Muralla, d.umbrales(Medalla::Muralla)[0] + 1);
        f.historial.firmados = 4;
        f.premios = 1;

        let publica = ficha(&d, &f, false);
        assert_eq!((publica.rango, publica.rango_id.as_str(), publica.renombre), (2, "lanza", d.rangos[1].renombre + 5));
        assert_eq!((publica.renombre_siguiente_rango, publica.historial, publica.premios), (None, None, 0));
        assert_eq!(publica.medallas.len(), Medalla::TODAS.len());
        let muralla = publica.medallas.iter().find(|m| m.id == "muralla").expect("la medalla");
        assert_eq!((muralla.grado, muralla.cuenta, muralla.siguiente_umbral), (1, 0, None));

        let entera = ficha(&d, &f, true);
        assert_eq!(entera.renombre_siguiente_rango, Some(d.rangos[2].renombre));
        assert_eq!((entera.historial.map(|h| h.firmados), entera.premios), (Some(4), 1));
        let muralla = entera.medallas.iter().find(|m| m.id == "muralla").expect("la medalla");
        assert_eq!((muralla.grado, muralla.cuenta, muralla.siguiente_umbral), (1, d.umbrales(Medalla::Muralla)[0] + 1, Some(d.umbrales(Medalla::Muralla)[1])));
    }

    #[test]
    fn el_ultimo_rango_y_el_oro_de_una_medalla_no_tienen_siguiente() {
        let d = Datos::cargar();
        let mut f = Ficha::nueva();
        f.sumar_renombre(&d, d.rangos.last().expect("hay rangos").renombre);
        f.contar(&d, Medalla::Leal, d.umbrales(Medalla::Leal)[2]);
        let entera = ficha(&d, &f, true);
        let leal = entera.medallas.iter().find(|m| m.id == "leal").expect("la medalla");
        assert_eq!((entera.rango_id.as_str(), entera.renombre_siguiente_rango, leal.grado, leal.siguiente_umbral), ("senor_de_la_guerra", None, 3, None));
    }

    #[test]
    fn el_objetivo_y_el_puesto_llevan_los_ids_del_contrato() {
        use pb::objetivo_mercenario::Tipo;
        assert_eq!(objetivo(&Objetivo::Caravana(7)).tipo, Some(Tipo::CaravanaId("car-7".into())));
        assert_eq!(objetivo(&Objetivo::Bandidos(2)).tipo, Some(Tipo::CampamentoId("band-2".into())));
        assert_eq!(objetivo(&Objetivo::Faccion(3)).tipo, Some(Tipo::FaccionId("f-3".into())));
        assert_eq!((puesto(Puesto::Rey), puesto(Puesto::Gobernador(4)), puesto(Puesto::MaestroCaravanas(4))), ("rey".into(), "gobernador@as-4".into(), "maestroCaravanas@as-4".into()));
    }
}
