//! Las órdenes de mando sin mirar el mundo (diseño §6.1, §6.4 y §6.5): alcance de cada cargo, qué admite cada trabajo y qué orden sustituye a cuál.

use crate::datos::Datos;
use crate::tipos::{Ambito, Contrato, Objetivo, Orden, Puesto, Situacion, TipoOrden};
use std::cmp::Reverse;

/// Por qué no vale una orden. Cada variante tiene su rechazo `mercenario.*` en el núcleo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorOrden {
    /// El objetivo no es de la clase que pide la orden o no es de quien debe ser (§6.1): `mercenario.objetivo_invalido`.
    ObjetivoInvalido,
    /// El trabajo del contrato no admite esa orden (§6.4): `mercenario.orden_fuera_de_contrato`.
    FueraDeContrato,
    /// Ningún cargo de quien ordena alcanza a ese mercenario con esa orden (§6.5): `mercenario.sin_alcance`.
    SinAlcance,
}

/// ¿Vale el objetivo para esta orden? (§6.1) `faccion` es la del contrato, que es también la de quien ordena.
fn objetivo_valido(faccion: u32, tipo: TipoOrden, objetivo: &Objetivo, s: &Situacion) -> bool {
    let propio = s.duena == Some(faccion);
    match (tipo, objetivo) {
        (TipoOrden::Guardar, Objetivo::Plaza(_) | Objetivo::Pueblo(_) | Objetivo::Avanzada(_) | Objetivo::Caravana(_)) => propio,
        (TipoOrden::Atacar, Objetivo::Bandidos(_)) => true,
        (TipoOrden::Unirse, Objetivo::Convocatoria(_) | Objetivo::Ejercito(_)) => propio,
        _ => false,
    }
}

/// ¿Vale el objetivo para lo que el comandante `comandante`, de la Facción `faccion` si tiene una, ordena a un integrante de su Séquito? (Mercenarios_Por_Contrato §3.4) Sin cargos ni rango: la da él y nadie más.
/// `guardar` pide algo de su Facción, y sin Facción no hay nada que guardar; `unirse` es a su propia columna. `atacar` no es del Séquito: lo rechaza el trabajo (`admite`).
pub fn comandante_ordena(faccion: Option<u32>, comandante: u64, tipo: TipoOrden, objetivo: &Objetivo, s: &Situacion) -> Result<(), ErrorOrden> {
    let vale = match (tipo, objetivo) {
        (TipoOrden::Guardar, Objetivo::Plaza(_) | Objetivo::Pueblo(_) | Objetivo::Avanzada(_) | Objetivo::Caravana(_)) => faccion.is_some() && s.duena == faccion,
        (TipoOrden::Atacar, _) => true,
        (TipoOrden::Unirse, Objetivo::Heroe(h)) => *h == comandante,
        _ => false,
    };
    vale.then_some(()).ok_or(ErrorOrden::ObjetivoInvalido)
}

/// ¿Alcanza este puesto a este mercenario? (§6.5, «A quién manda»)
fn alcanza(puesto: Puesto, c: &Contrato) -> bool {
    let de_la_plaza = |p: u64| c.ambito == Ambito::Plaza(p);
    match puesto {
        Puesto::Rey | Puesto::Embajador => true,
        Puesto::General(p) | Puesto::Gobernador(p) | Puesto::MaestroCaravanas(p) => de_la_plaza(p),
    }
}

/// ¿Puede este puesto dar esta orden sobre este objetivo? (§6.5, «Qué órdenes»). `ordenante` es quien la da, para la convocatoria o el ejército que encabeza.
fn puede_dar(puesto: Puesto, tipo: TipoOrden, objetivo: &Objetivo, s: &Situacion, ordenante: u64) -> bool {
    let de_la_plaza = |p: u64| s.plaza == Some(p);
    match (puesto, tipo) {
        (Puesto::Rey | Puesto::Embajador, _) => true,
        (Puesto::General(p) | Puesto::Gobernador(p), TipoOrden::Guardar) => de_la_plaza(p),
        (Puesto::MaestroCaravanas(p), TipoOrden::Guardar) => matches!(objetivo, Objetivo::Caravana(_)) && de_la_plaza(p),
        (Puesto::General(_) | Puesto::Gobernador(_), TipoOrden::Atacar) => true,
        (Puesto::General(_), TipoOrden::Unirse) => s.cabeza == Some(ordenante),
        (Puesto::Gobernador(_), TipoOrden::Unirse) | (Puesto::MaestroCaravanas(_), TipoOrden::Atacar | TipoOrden::Unirse) => false,
    }
}

/// El puesto de más rango de `puestos` que alcanza a este mercenario y puede dar esta orden (§6.5); con el mismo rango, el General antes que el Gobernador y, si no, el primero de la lista. Antes mira que el objetivo valga para la orden (§6.1).
/// `ordenante`: quien da la orden y tiene esos `puestos`.
pub fn puesto_para_ordenar(c: &Contrato, puestos: &[Puesto], tipo: TipoOrden, objetivo: &Objetivo, s: &Situacion, ordenante: u64) -> Result<Puesto, ErrorOrden> {
    // Ningún cargo alcanza a un integrante de un Séquito, ni siquiera al cedido (Mercenarios_Por_Contrato §3.4): solo le ordena su comandante.
    let faccion = c.faccion().filter(|_| c.comandante().is_none()).ok_or(ErrorOrden::SinAlcance)?;
    if !objetivo_valido(faccion, tipo, objetivo, s) {
        return Err(ErrorOrden::ObjetivoInvalido);
    }
    puestos.iter().copied().filter(|&p| alcanza(p, c) && puede_dar(p, tipo, objetivo, s, ordenante)).min_by_key(|p| Reverse(p.prioridad())).ok_or(ErrorOrden::SinAlcance)
}

/// ¿Admite el trabajo del contrato esta orden? (§6.4, tabla TRABAJOS_MERCENARIOS).
pub fn admite(d: &Datos, c: &Contrato, tipo: TipoOrden) -> Result<(), ErrorOrden> {
    // Un cedido solo ataca yendo en la columna de su comandante, como un personal (Mercenarios_Por_Contrato §3.4 y §6.7), aunque su trabajo, el permanente, admita `atacar`.
    if c.cedido_a.is_some() && tipo == TipoOrden::Atacar {
        return Err(ErrorOrden::FueraDeContrato);
    }
    if d.trabajo(c.trabajo).admite.contains(&tipo) {
        Ok(())
    } else {
        Err(ErrorOrden::FueraDeContrato)
    }
}

/// Una orden nueva sustituye a la vigente si su puesto tiene igual o más rango que el de quien dio la vigente (§6.5). Sin orden vigente, siempre, y la inicial del contrato (sin puesto)
/// no tiene rango: la sustituye cualquier cargo que alcance al mercenario. General y Gobernador tienen el mismo rango: manda la última.
/// Si no la sustituye, el núcleo rechaza con `mercenario.orden_de_mas_rango`.
pub fn sustituye(vigente: Option<&Orden>, puesto: Puesto) -> bool {
    vigente.and_then(|o| o.puesto).is_none_or(|dada| puesto.rango() >= dada.rango())
}

#[cfg(test)]
mod pruebas {
    //! Una prueba por fila de las tablas de §6.4 y §6.5, en positivo y en negativo, y las clases de objetivo de §6.1.
    use super::*;
    use crate::tipos::{Contratante, Trabajo};

    /// La Facción de los contratos y de quien ordena.
    const NUESTRA: u32 = 1;
    const AJENA: u32 = 2;
    /// Dos plazas de la Facción.
    const P: u64 = 3;
    const Q: u64 = 4;
    /// Quien ordena.
    const YO: u64 = 10;
    const OTRO: u64 = 11;

    fn contrato(trabajo: Trabajo, objetivo: Objetivo, ambito: Ambito) -> Contrato {
        Contrato {
            mercenario: 50,
            contratante: Contratante::Faccion(NUESTRA),
            ambito,
            trabajo,
            objetivo,
            plazo: Some(3),
            firmado_por: YO,
            puesto_firma: Some(Puesto::Rey),
            firmado_en: 0,
            vence: Some(1_000),
            campamento_base: 7,
            orden: None,
            fin_aplazado: None,
            renombre: 0,
            cedido_a: None,
            devolucion_aplazada: false,
            retenido_hasta: None,
            juramentado: false,
        }
    }

    /// Un temporal de la plaza `p`.
    fn temporal(p: u64) -> Contrato {
        contrato(Trabajo::Temporal, Objetivo::Faccion(NUESTRA), Ambito::Plaza(p))
    }

    /// Un permanente que cuelga de la plaza `p`.
    fn permanente(p: u64) -> Contrato {
        contrato(Trabajo::Permanente, Objetivo::Faccion(NUESTRA), Ambito::Plaza(p))
    }

    /// Un objetivo de la propia Facción que cuelga de la plaza `plaza`.
    fn propio(plaza: u64) -> Situacion {
        Situacion { duena: Some(NUESTRA), plaza: Some(plaza), ..Situacion::default() }
    }

    /// Un objetivo de otra Facción.
    fn enemigo() -> Situacion {
        Situacion { duena: Some(AJENA), plaza: Some(80), ..Situacion::default() }
    }

    /// Una convocatoria o un ejército de la propia Facción, encabezado por `cabeza`.
    fn encabezado_por(cabeza: u64) -> Situacion {
        Situacion { duena: Some(NUESTRA), cabeza: Some(cabeza), ..Situacion::default() }
    }

    /// Ordena `YO` con estos `puestos`.
    fn ordenar(c: &Contrato, puestos: &[Puesto], tipo: TipoOrden, objetivo: Objetivo, s: &Situacion) -> Result<Puesto, ErrorOrden> {
        puesto_para_ordenar(c, puestos, tipo, &objetivo, s, YO)
    }

    fn orden_de(puesto: Puesto) -> Orden {
        Orden { tipo: TipoOrden::Guardar, objetivo: Objetivo::Plaza(P), dada_por: YO, puesto: Some(puesto), dada_en: 0, vence: None, unido: false }
    }

    /// La orden inicial de un contrato: la firmó `YO`, pero no lleva puesto.
    fn inicial() -> Orden {
        Orden { puesto: None, ..orden_de(Puesto::Rey) }
    }

    #[test]
    fn guardar_pide_plaza_pueblo_avanzada_o_caravana_de_la_propia_faccion() {
        let c = temporal(P);
        for objetivo in [Objetivo::Plaza(1), Objetivo::Pueblo(2), Objetivo::Avanzada(3), Objetivo::Caravana(4)] {
            assert_eq!(ordenar(&c, &[Puesto::Rey], TipoOrden::Guardar, objetivo, &propio(P)), Ok(Puesto::Rey), "{objetivo:?} propio");
            assert_eq!(ordenar(&c, &[Puesto::Rey], TipoOrden::Guardar, objetivo, &enemigo()), Err(ErrorOrden::ObjetivoInvalido), "{objetivo:?} ajeno");
        }
        for objetivo in [Objetivo::Bandidos(1), Objetivo::Ejercito(2), Objetivo::Convocatoria(3), Objetivo::Faccion(NUESTRA)] {
            assert_eq!(ordenar(&c, &[Puesto::Rey], TipoOrden::Guardar, objetivo, &propio(P)), Err(ErrorOrden::ObjetivoInvalido), "{objetivo:?}");
        }
    }

    #[test]
    fn atacar_pide_unos_bandidos_y_nada_mas_ni_siquiera_de_una_faccion_en_guerra() {
        let c = temporal(P);
        let rey = |objetivo: Objetivo, s: &Situacion| ordenar(&c, &[Puesto::Rey], TipoOrden::Atacar, objetivo, s);
        assert_eq!(rey(Objetivo::Bandidos(1), &Situacion::default()), Ok(Puesto::Rey));
        for objetivo in [Objetivo::Ejercito(2), Objetivo::Caravana(3), Objetivo::Plaza(4), Objetivo::Pueblo(5), Objetivo::Avanzada(6), Objetivo::Convocatoria(7), Objetivo::Faccion(AJENA)] {
            assert_eq!(rey(objetivo, &enemigo()), Err(ErrorOrden::ObjetivoInvalido), "{objetivo:?} ajeno");
            assert_eq!(rey(objetivo, &propio(P)), Err(ErrorOrden::ObjetivoInvalido), "{objetivo:?} propio");
        }
    }

    #[test]
    fn unirse_pide_convocatoria_o_ejercito_de_la_propia_faccion() {
        let c = temporal(P);
        for objetivo in [Objetivo::Convocatoria(1), Objetivo::Ejercito(2)] {
            assert_eq!(ordenar(&c, &[Puesto::Rey], TipoOrden::Unirse, objetivo, &encabezado_por(OTRO)), Ok(Puesto::Rey), "{objetivo:?} propio");
            assert_eq!(ordenar(&c, &[Puesto::Rey], TipoOrden::Unirse, objetivo, &enemigo()), Err(ErrorOrden::ObjetivoInvalido), "{objetivo:?} ajeno");
        }
        for objetivo in [Objetivo::Plaza(1), Objetivo::Caravana(2), Objetivo::Bandidos(3), Objetivo::Faccion(NUESTRA)] {
            assert_eq!(ordenar(&c, &[Puesto::Rey], TipoOrden::Unirse, objetivo, &propio(P)), Err(ErrorOrden::ObjetivoInvalido), "{objetivo:?}");
        }
    }

    #[test]
    fn un_objetivo_invalido_se_rechaza_antes_que_el_alcance() {
        let c = temporal(P);
        let ajena = Situacion { duena: Some(AJENA), ..encabezado_por(YO) };
        assert_eq!(ordenar(&c, &[Puesto::Gobernador(P)], TipoOrden::Unirse, Objetivo::Convocatoria(1), &ajena), Err(ErrorOrden::ObjetivoInvalido));
        assert_eq!(ordenar(&c, &[Puesto::Gobernador(P)], TipoOrden::Unirse, Objetivo::Convocatoria(1), &encabezado_por(YO)), Err(ErrorOrden::SinAlcance));
    }

    #[test]
    fn el_rey_y_el_embajador_mandan_a_todos_con_todas_las_ordenes() {
        let contratos = [temporal(Q), permanente(Q)];
        for puesto in [Puesto::Rey, Puesto::Embajador] {
            for c in &contratos {
                assert_eq!(puesto_para_ordenar(c, &[puesto], TipoOrden::Guardar, &Objetivo::Plaza(P), &propio(P), YO), Ok(puesto), "{puesto:?} guardar {:?}", c.trabajo);
                assert_eq!(puesto_para_ordenar(c, &[puesto], TipoOrden::Atacar, &Objetivo::Bandidos(80), &Situacion::default(), YO), Ok(puesto), "{puesto:?} atacar {:?}", c.trabajo);
                assert_eq!(
                    puesto_para_ordenar(c, &[puesto], TipoOrden::Unirse, &Objetivo::Convocatoria(1), &encabezado_por(OTRO), YO),
                    Ok(puesto),
                    "{puesto:?} unirse {:?}",
                    c.trabajo
                );
            }
        }
    }

    #[test]
    fn los_cargos_locales_alcanzan_los_contratos_de_su_plaza_permanentes_incluidos_y_ningun_otro() {
        for puesto in [Puesto::General(P), Puesto::Gobernador(P), Puesto::MaestroCaravanas(P)] {
            let da = |c: &Contrato| puesto_para_ordenar(c, &[puesto], TipoOrden::Guardar, &Objetivo::Caravana(90), &propio(P), YO);
            assert_eq!(da(&temporal(P)), Ok(puesto), "contrato de su plaza");
            assert_eq!(da(&temporal(Q)), Err(ErrorOrden::SinAlcance), "contrato de otra plaza");
            assert_eq!(da(&permanente(P)), Ok(puesto), "permanente de su plaza");
            assert_eq!(da(&permanente(Q)), Err(ErrorOrden::SinAlcance), "permanente de otra plaza");
        }
    }

    #[test]
    fn el_general_guarda_objetivos_de_su_plaza_ataca_bandidos_y_se_une_a_lo_que_encabeza() {
        let general = [Puesto::General(P)];
        let c = temporal(P);
        let ok = Ok(Puesto::General(P));
        assert_eq!(ordenar(&c, &general, TipoOrden::Guardar, Objetivo::Pueblo(5), &propio(P)), ok);
        assert_eq!(ordenar(&c, &general, TipoOrden::Guardar, Objetivo::Pueblo(6), &propio(Q)), Err(ErrorOrden::SinAlcance), "objetivo de otra plaza");
        assert_eq!(ordenar(&c, &general, TipoOrden::Atacar, Objetivo::Bandidos(7), &Situacion::default()), ok, "bandidos");
        assert_eq!(ordenar(&c, &general, TipoOrden::Atacar, Objetivo::Plaza(80), &enemigo()), Err(ErrorOrden::ObjetivoInvalido), "un enemigo ya no se ataca");
        assert_eq!(ordenar(&c, &general, TipoOrden::Unirse, Objetivo::Convocatoria(8), &encabezado_por(YO)), ok, "su convocatoria");
        assert_eq!(ordenar(&c, &general, TipoOrden::Unirse, Objetivo::Ejercito(9), &encabezado_por(YO)), ok, "su ejército");
        assert_eq!(ordenar(&c, &general, TipoOrden::Unirse, Objetivo::Convocatoria(8), &encabezado_por(OTRO)), Err(ErrorOrden::SinAlcance), "la de otro");
        assert_eq!(ordenar(&c, &general, TipoOrden::Unirse, Objetivo::Convocatoria(8), &propio(P)), Err(ErrorOrden::SinAlcance), "sin cabeza");
    }

    #[test]
    fn el_gobernador_guarda_objetivos_de_su_plaza_ataca_bandidos_y_no_se_une() {
        let gobernador = [Puesto::Gobernador(P)];
        let c = temporal(P);
        let ok = Ok(Puesto::Gobernador(P));
        assert_eq!(ordenar(&c, &gobernador, TipoOrden::Guardar, Objetivo::Avanzada(5), &propio(P)), ok);
        assert_eq!(ordenar(&c, &gobernador, TipoOrden::Guardar, Objetivo::Avanzada(6), &propio(Q)), Err(ErrorOrden::SinAlcance), "objetivo de otra plaza");
        assert_eq!(ordenar(&c, &gobernador, TipoOrden::Atacar, Objetivo::Bandidos(7), &Situacion::default()), ok, "bandidos");
        assert_eq!(ordenar(&c, &gobernador, TipoOrden::Unirse, Objetivo::Convocatoria(8), &encabezado_por(YO)), Err(ErrorOrden::SinAlcance), "ni a la suya");
    }

    #[test]
    fn el_maestro_de_caravanas_guarda_caravanas_de_su_plaza_y_nada_mas() {
        let maestro = [Puesto::MaestroCaravanas(P)];
        let c = temporal(P);
        let ok = Ok(Puesto::MaestroCaravanas(P));
        assert_eq!(ordenar(&c, &maestro, TipoOrden::Guardar, Objetivo::Caravana(90), &propio(P)), ok);
        assert_eq!(ordenar(&c, &maestro, TipoOrden::Guardar, Objetivo::Caravana(91), &propio(Q)), Err(ErrorOrden::SinAlcance), "caravana de otra plaza");
        assert_eq!(ordenar(&c, &maestro, TipoOrden::Guardar, Objetivo::Plaza(P), &propio(P)), Err(ErrorOrden::SinAlcance), "no es una caravana");
        assert_eq!(ordenar(&c, &maestro, TipoOrden::Atacar, Objetivo::Bandidos(7), &Situacion::default()), Err(ErrorOrden::SinAlcance));
        assert_eq!(ordenar(&c, &maestro, TipoOrden::Unirse, Objetivo::Convocatoria(8), &encabezado_por(YO)), Err(ErrorOrden::SinAlcance));
    }

    #[test]
    fn con_varios_cargos_se_usa_el_de_mas_rango_que_alcanza_y_puede() {
        let c = temporal(P);
        let guardar = |puestos: &[Puesto]| ordenar(&c, puestos, TipoOrden::Guardar, Objetivo::Caravana(90), &propio(P));
        assert_eq!(guardar(&[Puesto::MaestroCaravanas(P), Puesto::Gobernador(P), Puesto::Rey]), Ok(Puesto::Rey));
        assert_eq!(guardar(&[Puesto::Rey, Puesto::Embajador]), Ok(Puesto::Rey));
        assert_eq!(guardar(&[Puesto::Embajador, Puesto::Rey]), Ok(Puesto::Rey));
        assert_eq!(guardar(&[Puesto::MaestroCaravanas(P), Puesto::Gobernador(P)]), Ok(Puesto::Gobernador(P)));
        assert_eq!(guardar(&[Puesto::MaestroCaravanas(P), Puesto::General(Q)]), Ok(Puesto::MaestroCaravanas(P)), "el General de otra plaza no cuenta");
        assert_eq!(guardar(&[Puesto::General(Q), Puesto::Gobernador(Q)]), Err(ErrorOrden::SinAlcance));
        assert_eq!(guardar(&[]), Err(ErrorOrden::SinAlcance), "sin cargos");
        let ataque = ordenar(&c, &[Puesto::MaestroCaravanas(P), Puesto::Gobernador(P)], TipoOrden::Atacar, Objetivo::Bandidos(7), &Situacion::default());
        assert_eq!(ataque, Ok(Puesto::Gobernador(P)), "el Maestro no puede atacar, el Gobernador sí");
    }

    /// Qué admite el trabajo de `c`, por este orden: guardar, atacar y unirse.
    fn admitidas(c: &Contrato) -> [bool; 3] {
        let d = Datos::cargar();
        [TipoOrden::Guardar, TipoOrden::Atacar, TipoOrden::Unirse].map(|tipo| admite(&d, c, tipo).is_ok())
    }

    #[test]
    fn el_temporal_y_el_permanente_admiten_guardar_atacar_y_unirse() {
        assert_eq!(admitidas(&temporal(P)), [true, true, true]);
        assert_eq!(admitidas(&permanente(P)), [true, true, true]);
    }

    #[test]
    fn una_orden_sustituye_a_la_vigente_de_igual_o_menos_rango() {
        assert!(sustituye(None, Puesto::MaestroCaravanas(P)), "sin orden vigente");
        let vigente = |puesto| Some(orden_de(puesto));
        assert!(sustituye(vigente(Puesto::Gobernador(P)).as_ref(), Puesto::Rey));
        assert!(sustituye(vigente(Puesto::Gobernador(P)).as_ref(), Puesto::Embajador));
        assert!(sustituye(vigente(Puesto::MaestroCaravanas(P)).as_ref(), Puesto::Gobernador(P)));
        assert!(sustituye(vigente(Puesto::Rey).as_ref(), Puesto::Rey));
        assert!(sustituye(vigente(Puesto::MaestroCaravanas(P)).as_ref(), Puesto::MaestroCaravanas(P)));
    }

    #[test]
    fn una_orden_no_sustituye_a_la_vigente_de_mas_rango() {
        let vigente = |puesto| Some(orden_de(puesto));
        assert!(!sustituye(vigente(Puesto::Rey).as_ref(), Puesto::Embajador));
        assert!(!sustituye(vigente(Puesto::Embajador).as_ref(), Puesto::General(P)));
        assert!(!sustituye(vigente(Puesto::General(P)).as_ref(), Puesto::MaestroCaravanas(P)));
        assert!(!sustituye(vigente(Puesto::Gobernador(P)).as_ref(), Puesto::MaestroCaravanas(P)));
    }

    #[test]
    fn la_orden_inicial_no_tiene_rango_y_la_sustituye_cualquier_cargo() {
        let inicial = inicial();
        for puesto in [Puesto::Rey, Puesto::Embajador, Puesto::General(P), Puesto::Gobernador(P), Puesto::MaestroCaravanas(P)] {
            assert!(sustituye(Some(&inicial), puesto), "{puesto:?}");
        }
        // El Maestro de Caravanas sustituye una inicial, y no una del Gobernador.
        assert!(!sustituye(Some(&orden_de(Puesto::Gobernador(P))), Puesto::MaestroCaravanas(P)));
    }

    #[test]
    fn general_y_gobernador_empatan_y_manda_la_ultima() {
        let del_general = orden_de(Puesto::General(P));
        let del_gobernador = orden_de(Puesto::Gobernador(P));
        assert!(sustituye(Some(&del_general), Puesto::Gobernador(P)));
        assert!(sustituye(Some(&del_gobernador), Puesto::General(P)));
        let de_otra_plaza = orden_de(Puesto::General(Q));
        assert!(sustituye(Some(&de_otra_plaza), Puesto::Gobernador(P)), "el rango no mira la plaza");
    }

    /// Un integrante del Séquito del héroe `YO`.
    fn del_sequito() -> Contrato {
        Contrato { contratante: Contratante::Heroe(YO), puesto_firma: None, ..contrato(Trabajo::ServicioPersonal, Objetivo::Heroe(YO), Ambito::Personal) }
    }

    /// Un permanente de la Facción cedido al Séquito del héroe `YO`.
    fn cedido() -> Contrato {
        Contrato { cedido_a: Some(YO), ..permanente(P) }
    }

    #[test]
    fn ningun_cargo_alcanza_a_un_cedido_ni_siquiera_el_rey_y_si_a_un_permanente_del_pool() {
        let guardar = |c: &Contrato, puesto| puesto_para_ordenar(c, &[puesto], TipoOrden::Guardar, &Objetivo::Plaza(P), &propio(P), OTRO);
        for puesto in [Puesto::Rey, Puesto::Embajador, Puesto::General(P), Puesto::Gobernador(P), Puesto::MaestroCaravanas(P)] {
            assert_eq!(guardar(&cedido(), puesto), Err(ErrorOrden::SinAlcance), "{puesto:?}");
        }
        assert_eq!(guardar(&permanente(P), Puesto::Rey), Ok(Puesto::Rey), "en el pool, como siempre");
    }

    #[test]
    fn el_comandante_es_quien_paga_al_personal_o_aquel_a_quien_se_cedio_al_cedido() {
        let (personal, cedido, del_pool) = (del_sequito(), cedido(), permanente(P));
        assert_eq!((personal.comandante(), cedido.comandante(), del_pool.comandante()), (Some(YO), Some(YO), None));
        assert_eq!((personal.es_personal(), cedido.es_personal(), del_pool.es_personal()), (true, false, false));
        assert_eq!((personal.faccion(), cedido.faccion(), del_pool.faccion()), (None, Some(NUESTRA), Some(NUESTRA)), "el cedido sigue siendo de la Facción");
        assert!(cedido.lo_paga(OTRO, Some(NUESTRA)) && !cedido.lo_paga(OTRO, Some(AJENA)), "lo paga la Facción, no el comandante");
    }

    #[test]
    fn un_cedido_admite_lo_de_un_personal_y_nunca_atacar_aunque_su_trabajo_lo_admita() {
        let d = Datos::cargar();
        assert_eq!(admite(&d, &permanente(P), TipoOrden::Atacar), Ok(()), "el del pool ataca");
        assert_eq!(admite(&d, &cedido(), TipoOrden::Atacar), Err(ErrorOrden::FueraDeContrato));
        for tipo in [TipoOrden::Guardar, TipoOrden::Unirse] {
            assert_eq!(admite(&d, &cedido(), tipo), Ok(()), "{tipo:?}");
        }
        // Y el comandante le da las mismas órdenes que a un personal.
        assert_eq!(comandante_ordena(Some(NUESTRA), YO, TipoOrden::Unirse, &Objetivo::Heroe(YO), &Situacion::default()), Ok(()));
    }

    #[test]
    fn ningun_cargo_alcanza_a_un_integrante_de_un_sequito() {
        let c = del_sequito();
        for puesto in [Puesto::Rey, Puesto::Embajador, Puesto::General(P), Puesto::Gobernador(P), Puesto::MaestroCaravanas(P)] {
            assert_eq!(ordenar(&c, &[puesto], TipoOrden::Guardar, Objetivo::Plaza(P), &propio(P)), Err(ErrorOrden::SinAlcance), "{puesto:?}");
        }
    }

    #[test]
    fn el_comandante_da_guardar_de_lo_suyo_y_unirse_a_su_columna_pero_no_atacar() {
        let ordena = |faccion: Option<u32>, tipo, objetivo: Objetivo, s: &Situacion| comandante_ordena(faccion, YO, tipo, &objetivo, s);
        for objetivo in [Objetivo::Plaza(1), Objetivo::Pueblo(2), Objetivo::Avanzada(3), Objetivo::Caravana(4)] {
            assert_eq!(ordena(Some(NUESTRA), TipoOrden::Guardar, objetivo, &propio(P)), Ok(()), "{objetivo:?} de su Facción");
            assert_eq!(ordena(Some(NUESTRA), TipoOrden::Guardar, objetivo, &enemigo()), Err(ErrorOrden::ObjetivoInvalido), "{objetivo:?} ajeno");
            assert_eq!(ordena(None, TipoOrden::Guardar, objetivo, &Situacion::default()), Err(ErrorOrden::ObjetivoInvalido), "{objetivo:?}: sin Facción no hay nada que guardar");
        }
        assert_eq!(ordena(None, TipoOrden::Unirse, Objetivo::Heroe(YO), &Situacion::default()), Ok(()), "su propia columna");
        assert_eq!(ordena(None, TipoOrden::Unirse, Objetivo::Heroe(OTRO), &Situacion::default()), Err(ErrorOrden::ObjetivoInvalido), "no la de otro");
        assert_eq!(ordena(Some(NUESTRA), TipoOrden::Unirse, Objetivo::Ejercito(5), &encabezado_por(YO)), Err(ErrorOrden::ObjetivoInvalido), "unirse es a su columna, no a un ejército cualquiera");
        // `atacar` lo rechaza el trabajo, no la forma del objetivo.
        let d = Datos::cargar();
        assert_eq!(admite(&d, &del_sequito(), TipoOrden::Atacar), Err(ErrorOrden::FueraDeContrato));
        for tipo in [TipoOrden::Guardar, TipoOrden::Unirse] {
            assert_eq!(admite(&d, &del_sequito(), tipo), Ok(()), "{tipo:?}");
        }
    }

    #[test]
    fn disponible_es_el_de_plaza_sin_orden_ni_cesion_ni_fin_aplazado() {
        let mut c = temporal(P);
        assert_eq!(c.disponible_en(), Some(P));
        c.orden = Some(inicial());
        assert_eq!(c.disponible_en(), None, "con orden");
        c.orden = None;
        c.fin_aplazado = Some(crate::tipos::Fin::Plazo);
        assert_eq!(c.disponible_en(), None, "con el fin aplazado");
        assert_eq!(Contrato { fin_aplazado: None, ..cedido() }.disponible_en(), None, "cedido");
        assert_eq!(del_sequito().disponible_en(), None, "del Séquito");
    }
}
