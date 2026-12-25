use super::pruebas::{montar, mundo, Esc, ATACANTE, DEFENSOR};
use super::*;
use crate::estado_cercos::Cita;
use crate::Resultado;
use asentamiento::Recurso;
use militar::catalogo::Tropa;

const HORA: Instante = 60 * base::MS_POR_MINUTO;

fn columna_de(e: &Esc, heroe: u64) -> u64 {
    e.n.heroe(heroe).unwrap().columna.unwrap()
}

fn meter_en_carro(e: &mut Esc, recurso: Recurso, cantidad: Mil) {
    let c = columna_de(e, e.lider);
    e.n.estado.ejercitos.get_mut(&c).unwrap().columna.carga.insert(recurso, cantidad);
}

fn carga(e: &Esc, recurso: Recurso) -> Mil {
    e.n.ejercito(columna_de(e, e.lider)).unwrap().columna.carga.get(&recurso).copied().unwrap_or(0)
}

fn escuadra(e: &mut Esc, cantidad: i64) -> u64 {
    let lider = e.lider;
    let columna = columna_de(e, lider);
    let id = e.ok("admin", Comando::DarEscuadra { heroe: lider, tropa: Tropa::MiliciaLanceros, cantidad }).creadas[0];
    e.n.estado.militar.heroes.get_mut(&lider).unwrap().heroe.escuadra_mut(id).unwrap().contenedor = Contenedor::Ejercito(columna);
    e.n.estado.ejercitos.get_mut(&columna).unwrap().columna.escuadras.push(id);
    id
}

fn general(e: &mut Esc, si: bool) {
    let lider = e.lider;
    let casa = e.n.plazas_de(ATACANTE).next().unwrap().id;
    e.n.estado.asentamientos.get_mut(&casa).unwrap().cargos.fijar(politica::Cargo::General, si.then_some(lider));
}

fn listo(m: &super::pruebas::M) -> Esc {
    let mut e = montar(m);
    let plaza = e.plaza;
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().protegida_hasta = None;
    general(&mut e, true);
    meter_en_carro(&mut e, Recurso::Madera, 5_000_000);
    meter_en_carro(&mut e, Recurso::Oro, 2_000_000);
    e
}

fn plantar(e: &Esc, declara_guerra: bool) -> Comando {
    Comando::PlantarCerco { heroe: e.lider, asentamiento: e.plaza, declara_guerra }
}

pub(super) fn codigo(r: &crate::Respuesta) -> &str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        _ => "aceptada",
    }
}

fn rechaza(e: &mut Esc, c: Comando, esperado: &str) {
    let r = e.pedir("leo", c);
    assert_eq!(codigo(&r), esperado, "{r:?}");
}

#[test]
fn plantar_cobra_declara_la_guerra_mete_al_ejercito_y_guarda_la_dotacion() {
    let m = con_mundo!();
    let mut e = listo(m);
    escuadra(&mut e, 20);
    let (plaza, lider) = (e.plaza, e.lider);
    let nivel = i64::from(e.n.estado().asentamientos[&plaza].economia.nivel_actual());
    let c = plantar(&e, false);
    rechaza(&mut e, c, rechazos::GUERRA_CONFIRMAR);
    let t = e.n.ahora();
    let c = plantar(&e, true);
    let id = e.ok("leo", c).creadas[0];
    let cerco = e.n.cerco(id).unwrap();
    assert_eq!((cerco.atacante, cerco.defensor, cerco.lider, cerco.dotacion, cerco.hora), (ATACANTE, DEFENSOR, lider, (20, 1), 21));
    assert_eq!(cerco.pagado, vec![(Recurso::Madera, 750_000 * nivel), (Recurso::Oro, 300_000 * nivel)]);
    let desfase = e.n.estado().desfase_local;
    assert_eq!(combate::cerco::hora_local(cerco.primera_hora, desfase), 21);
    assert!((t + 48 * HORA..=t + 72 * HORA).contains(&cerco.primera_hora));
    assert_eq!(e.n.estado().relacion(ATACANTE, DEFENSOR), Some(crate::estado_militar::Relacion::Guerra));
    assert_eq!(e.n.heroe(lider).unwrap().heroe.presencia.ubicacion, Ubicacion::Cerco(id));
    assert_eq!(carga(&e, Recurso::Madera), 5_000_000 - 750_000 * nivel);
    assert_eq!(e.hechos("cerco.plantado").len(), 1);
}

#[test]
fn plantar_rechaza_cada_condicion_que_no_se_cumple() {
    let m = con_mundo!();
    let mut e = listo(m);
    let (plaza, lider) = (e.plaza, e.lider);
    let t = e.n.ahora();
    for (tipo, a, b) in [(politica::relaciones::TipoRelacion::Alianza, ATACANTE, DEFENSOR), (politica::relaciones::TipoRelacion::Vasallaje, ATACANTE, DEFENSOR), (politica::relaciones::TipoRelacion::Vasallaje, DEFENSOR, ATACANTE)] {
        let antes = e.n.estado.politica.relaciones.clone();
        let politica = &mut e.n.estado.politica;
        politica.relaciones.crear(&politica.facciones, 900_000, tipo, a, b, None, t).unwrap();
        let c = plantar(&e, true);
        rechaza(&mut e, c, rechazos::CERCO_AMIGOS);
        e.n.estado.politica.relaciones = antes;
    }
    let antes = e.n.estado.politica.facciones.clone();
    e.n.estado.politica.facciones = Default::default();
    let c = plantar(&e, true);
    rechaza(&mut e, c, rechazos::CERCO_SIN_PRESTIGIO);
    e.n.estado.politica.facciones = antes;
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().protegida_hasta = Some(t + HORA);
    let c = plantar(&e, true);
    rechaza(&mut e, c, rechazos::COMBATE_PLAZA_PROTEGIDA);
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().protegida_hasta = None;
    let puesto = e.con_cerco(|_| {});
    let c = plantar(&e, true);
    rechaza(&mut e, c, rechazos::CERCO_YA_LA_CERCAS);
    e.n.desmontar_cerco(t, puesto, 0);
    e.n.estado.cercos.vetos.insert((ATACANTE, plaza), t + HORA);
    let c = plantar(&e, true);
    rechaza(&mut e, c, rechazos::CERCO_DERROTA_RECIENTE);
    e.n.estado.cercos.vetos.clear();
    general(&mut e, false);
    let c = plantar(&e, true);
    rechaza(&mut e, c, rechazos::CERCO_SOLO_REY_O_GENERAL);
    general(&mut e, true);
    meter_en_carro(&mut e, Recurso::Oro, 299_000);
    let c = plantar(&e, true);
    rechaza(&mut e, c, rechazos::CERCO_SIN_MATERIALES);
    assert!(e.n.cercos_de(plaza).next().is_none());
    assert!(matches!(e.n.heroe(lider).unwrap().heroe.presencia.ubicacion, Ubicacion::Columna(_)));
}

fn comido_en_un_minuto(e: &mut Esc, cerco: u64) -> Mil {
    let trigo = |e: &Esc| e.n.cerco(cerco).unwrap().almacen[&Recurso::Trigo];
    let antes = trigo(e);
    let (plaza, t) = (e.plaza, e.n.ahora());
    e.n.alimentar_cercos(plaza, t);
    antes - trigo(e)
}

#[test]
fn el_campamento_come_cuatro_veces_una_columna_acampada_y_no_baja_de_su_dotacion() {
    let m = con_mundo!();
    let mut e = listo(m);
    let id = e.con_cerco(|c| {
        c.dotacion = (85, 1);
        c.almacen.insert(Recurso::Trigo, 100_000_000);
    });
    assert_eq!(comido_en_un_minuto(&mut e, id) * 1_440, 190_080, "unos 190 al día con un héroe y 85 soldados");
    e.n.cerco_mut(id).unwrap().dotacion = (1_275, 15);
    let al_dia = comido_en_un_minuto(&mut e, id) * 1_440;
    assert!((2_850_000..=2_870_000).contains(&al_dia), "unos 2.860 con quince: {al_dia}");
    e.n.cerco_mut(id).unwrap().dotacion = (85, 1);
    let escuadra = escuadra(&mut e, 10);
    let lider = e.lider;
    e.ok("leo", Comando::EntrarEnCerco { cerco: id, heroe: lider });
    assert_eq!(comido_en_un_minuto(&mut e, id) * 1_440, 190_080, "con poca gente dentro sigue comiendo lo de la dotación");
    e.n.estado.militar.heroes.get_mut(&lider).unwrap().heroe.escuadra_mut(escuadra).unwrap().cantidad = 200;
    assert!(comido_en_un_minuto(&mut e, id) * 1_440 > 190_080, "con más gente come más");
}

#[test]
fn los_de_dentro_no_gastan_sus_viveres_y_el_campamento_tira_de_ellos_al_quedarse_sin() {
    let m = con_mundo!();
    let mut e = listo(m);
    let id = e.con_cerco(|c| c.dotacion = (85, 1));
    let lider = e.lider;
    let columna = columna_de(&e, lider);
    e.ok("leo", Comando::EntrarEnCerco { cerco: id, heroe: lider });
    assert_eq!(e.n.ejercito(columna).unwrap().columna.viveres.por_minuto, 0);
    let antes = e.n.ejercito(columna).unwrap().columna.viveres.valor_en(e.n.ahora());
    let (plaza, t) = (e.plaza, e.n.ahora());
    e.n.alimentar_cercos(plaza, t);
    assert_eq!(antes - e.n.ejercito(columna).unwrap().columna.viveres.valor_en(t), 132);
    assert_eq!(e.n.cerco(id).unwrap().sin_viveres_desde, None);
    e.ok("leo", Comando::SalirDeCerco { cerco: id, heroe: lider });
    assert!(e.n.ejercito(columna).unwrap().columna.viveres.por_minuto < 0, "fuera vuelve a comer de lo suyo");
}

#[test]
fn sin_viveres_la_guarnicion_deserta_y_el_cerco_que_espera_turno_se_levanta_a_las_24_horas() {
    let m = con_mundo!();
    let mut e = listo(m);
    let id = e.con_cerco(|c| c.dotacion = (85, 1));
    let lider = e.lider;
    let escuadra = escuadra(&mut e, 20);
    e.ok("leo", Comando::GuarnecerCerco { heroe: lider, cerco: id, escuadras: vec![escuadra] });
    let plaza = e.plaza;
    let t = e.n.ahora();
    for minuto in 0..20 {
        e.n.alimentar_cercos(plaza, t + minuto * base::MS_POR_MINUTO);
    }
    assert_eq!(e.n.cerco(id).unwrap().sin_viveres_desde, Some(t));
    assert!(e.n.heroe(lider).unwrap().heroe.escuadra(escuadra).unwrap().cantidad < 20);
    e.n.cerrar_version(t, false);
    assert_eq!(e.hechos("cerco.sin_viveres").len(), 1);

    let fin = t + 24 * HORA;
    e.n.cerco_mut(id).unwrap().primera_hora = t;
    e.n.alimentar_cercos(plaza, fin - 1);
    assert!(e.n.cerco(id).is_some(), "antes de las 24 h sigue");
    e.n.cerco_mut(id).unwrap().cita = Some(Cita { en: fin + HORA, fase: 0, fases: 1, peso: 1 });
    e.n.alimentar_cercos(plaza, fin);
    assert!(e.n.cerco(id).is_some(), "con el turno cerrado no se levanta");
    e.n.cerco_mut(id).unwrap().cita = None;
    e.n.cerco_mut(id).unwrap().primera_hora = fin + 1;
    e.n.alimentar_cercos(plaza, fin);
    assert!(e.n.cerco(id).is_some(), "antes de su primera hora tampoco");
    e.n.cerco_mut(id).unwrap().primera_hora = t;
    e.n.alimentar_cercos(plaza, fin);
    assert!(e.n.cerco(id).is_none());
    assert_eq!(e.n.heroe(lider).unwrap().heroe.escuadra(escuadra).unwrap().contenedor, Contenedor::Campamento);
}

#[test]
fn guarnecer_retirar_depositar_y_repostar_en_el_campamento() {
    let m = con_mundo!();
    let mut e = listo(m);
    let id = e.con_cerco(|_| {});
    let lider = e.lider;
    let columna = columna_de(&e, lider);
    let tropa = escuadra(&mut e, 20);
    let guarnecer = Comando::GuarnecerCerco { heroe: lider, cerco: id, escuadras: vec![tropa] };
    let retirar = Comando::RetirarDeCerco { heroe: lider, cerco: id, escuadras: vec![tropa] };
    let depositar = |cantidad| Comando::DepositarEnCerco { ejercito: columna, cerco: id, recurso: Recurso::Trigo, cantidad };
    let repostar = Comando::RepostarEnCerco { heroe: lider, cerco: id };

    rechaza(&mut e, retirar.clone(), rechazos::CERCO_NO_ESTAS_DENTRO);
    e.ok("leo", guarnecer.clone());
    rechaza(&mut e, guarnecer, rechazos::ESCUADRA_FUERA_DE_TU_COLUMNA);
    assert_eq!(e.n.heroe(lider).unwrap().heroe.escuadra(tropa).unwrap().contenedor, Contenedor::Cerco(id));
    e.ok("leo", retirar);
    assert!(e.n.ejercito(columna).unwrap().columna.escuadras.contains(&tropa));

    rechaza(&mut e, depositar(1_000), rechazos::CERCO_NADA_QUE_DEPOSITAR);
    meter_en_carro(&mut e, Recurso::Trigo, 80_000);
    rechaza(&mut e, depositar(0), rechazos::CANTIDAD_NO_POSITIVA);
    e.ok("leo", depositar(200_000));
    assert_eq!((e.n.cerco(id).unwrap().almacen[&Recurso::Trigo], carga(&e, Recurso::Trigo)), (80_000, 0));

    let t = e.n.ahora();
    e.n.estado.ejercitos.get_mut(&columna).unwrap().columna.viveres.valor_en_t0 = 0;
    e.n.estado.ejercitos.get_mut(&columna).unwrap().columna.viveres.t0 = t;
    e.ok("leo", repostar.clone());
    let viveres = e.n.ejercito(columna).unwrap().columna.viveres.valor_en(t);
    assert_eq!(e.n.cerco(id).unwrap().almacen.get(&Recurso::Trigo).copied().unwrap_or(0), 80_000 - viveres);
    rechaza(&mut e, repostar, rechazos::COLUMNA_VIVERES_LLENOS);
}

#[test]
fn el_almacen_del_campamento_tiene_tope_y_se_amplia_con_la_madera_y_la_piedra_que_guarda() {
    let m = con_mundo!();
    let mut e = listo(m);
    let id = e.con_cerco(|_| {});
    let lider = e.lider;
    let columna = columna_de(&e, lider);
    let almacen = |e: &Esc, r| e.n.cerco(id).unwrap().almacen.get(&r).copied().unwrap_or(0);
    let depositar = Comando::DepositarEnCerco { ejercito: columna, cerco: id, recurso: Recurso::Trigo, cantidad: 9_000_000 };
    let ampliar = Comando::AmpliarAlmacenDeCerco { heroe: lider, cerco: id };

    e.n.guardar_en_campamento(id, &[(Recurso::ChatarraBronce, 1_600_000)].into());
    assert_eq!(almacen(&e, Recurso::ChatarraBronce), 1_500_000, "la chatarra que no cabe se pierde");
    meter_en_carro(&mut e, Recurso::Trigo, 9_000_000);
    e.ok("leo", depositar.clone());
    assert_eq!((almacen(&e, Recurso::Trigo), carga(&e, Recurso::Trigo)), (1_500_000, 7_500_000), "lo que no cabe se queda en el carro");
    rechaza(&mut e, depositar.clone(), rechazos::CERCO_ALMACEN_LLENO);
    e.n.cerco_mut(id).unwrap().almacen.insert(Recurso::Trigo, 1_499_001);
    rechaza(&mut e, depositar.clone(), rechazos::CERCO_ALMACEN_LLENO);

    for (madera, piedra, tope) in [(300_000, 150_000, 3_000_000), (600_000, 300_000, 4_500_000), (900_000, 450_000, 6_000_000)] {
        e.n.cerco_mut(id).unwrap().almacen.extend([(Recurso::Madera, madera), (Recurso::Piedra, piedra - 1_000)]);
        rechaza(&mut e, ampliar.clone(), rechazos::CERCO_SIN_MATERIALES);
        e.n.cerco_mut(id).unwrap().almacen.insert(Recurso::Piedra, piedra);
        e.ok("leo", ampliar.clone());
        assert_eq!((almacen(&e, Recurso::Madera), almacen(&e, Recurso::Piedra)), (0, 0));
        e.n.cerco_mut(id).unwrap().almacen.insert(Recurso::Trigo, 0);
        e.ok("leo", depositar.clone());
        assert_eq!(almacen(&e, Recurso::Trigo), tope.min(almacen(&e, Recurso::Trigo) + carga(&e, Recurso::Trigo)));
        meter_en_carro(&mut e, Recurso::Trigo, 9_000_000);
    }
    assert_eq!(almacen(&e, Recurso::Trigo), 6_000_000);
    rechaza(&mut e, ampliar, rechazos::CERCO_ALMACEN_AL_MAXIMO);
}

#[test]
fn en_el_campamento_no_opera_quien_no_entra_ni_desde_lejos() {
    let m = con_mundo!();
    let mut e = listo(m);
    let id = e.con_cerco(|_| {});
    let posicion = e.n.cerco(id).unwrap().posicion;
    let t = e.n.ahora();
    let col = e.n.crear_ejercito(t, "eva", DEFENSOR, posicion, 500, 100_000).unwrap();
    let ajeno = e.n.ejercito(col).unwrap().columna.lider;
    let r = e.pedir("eva", Comando::RepostarEnCerco { heroe: ajeno, cerco: id });
    assert_eq!(codigo(&r), rechazos::CERCO_FACCION_AJENA);
    e.n.cerco_mut(id).unwrap().posicion = Punto::new(posicion.x + 2_000_000, posicion.y);
    let c = Comando::RepostarEnCerco { heroe: e.lider, cerco: id };
    rechaza(&mut e, c, rechazos::CERCO_FUERA_DE_LA_PUERTA);
}

#[test]
fn levantar_antes_del_cierre_devuelve_la_mitad_y_el_almacen_y_despues_cuenta_como_no_presentarse() {
    let m = con_mundo!();
    let mut e = listo(m);
    let lider = e.lider;
    let pagado = vec![(Recurso::Madera, 400_000), (Recurso::Oro, 200_000)];
    let puesto = |e: &mut Esc| {
        let pagado = pagado.clone();
        e.con_cerco(|c| {
            c.pagado = pagado;
            c.almacen.insert(Recurso::Trigo, 20_000);
        })
    };
    let id = puesto(&mut e);
    let levantar = Comando::LevantarCerco { heroe: lider, cerco: id };
    e.n.cerco_mut(id).unwrap().batalla = Some(3);
    let r = e.pedir("leo", levantar.clone());
    assert!(!r.aceptada(), "{r:?}");
    e.n.cerco_mut(id).unwrap().batalla = None;
    let columna = columna_de(&e, lider);
    e.n.estado.ejercitos.get_mut(&columna).unwrap().columna.carga.clear();
    e.ok("leo", levantar);
    assert!(e.n.cerco(id).is_none());
    assert_eq!((carga(&e, Recurso::Madera), carga(&e, Recurso::Oro), carga(&e, Recurso::Trigo)), (200_000, 100_000, 20_000));

    let id = puesto(&mut e);
    let t = e.n.ahora();
    e.n.cerco_mut(id).unwrap().cita = Some(Cita { en: t + HORA, fase: 0, fases: 1, peso: 1 });
    let madera = carga(&e, Recurso::Madera);
    e.ok("leo", Comando::LevantarCerco { heroe: lider, cerco: id });
    assert!(e.n.cerco(id).is_none());
    assert_eq!(carga(&e, Recurso::Madera), madera, "después del cierre no se recupera nada");
}

#[test]
fn levantar_y_ampliar_son_del_rey_un_general_o_quien_lo_planto() {
    let m = con_mundo!();
    let mut e = listo(m);
    general(&mut e, false);
    let lider = e.lider;
    let id = e.con_cerco(|c| c.lider = 999_999);
    let c = Comando::LevantarCerco { heroe: lider, cerco: id };
    rechaza(&mut e, c.clone(), rechazos::CERCO_SOLO_REY_O_GENERAL);
    rechaza(&mut e, Comando::AmpliarAlmacenDeCerco { heroe: lider, cerco: id }, rechazos::CERCO_SOLO_REY_O_GENERAL);
    e.n.cerco_mut(id).unwrap().lider = lider;
    e.ok("leo", c);
}

#[test]
fn quien_cambia_de_faccion_recupera_su_guarnicion_del_campamento() {
    let m = con_mundo!();
    let mut e = listo(m);
    let id = e.con_cerco(|_| {});
    let lider = e.lider;
    let tropa = escuadra(&mut e, 20);
    e.ok("leo", Comando::GuarnecerCerco { heroe: lider, cerco: id, escuadras: vec![tropa] });
    e.ok("leo", Comando::EntrarEnCerco { cerco: id, heroe: lider });
    e.ok("leo", Comando::DejarFaccion { heroe: lider });
    assert_eq!(e.n.heroe(lider).unwrap().heroe.escuadra(tropa).unwrap().contenedor, Contenedor::Campamento);
}

#[test]
fn planta_el_lider_del_ejercito_y_no_otro_general_que_va_en_el() {
    let m = con_mundo!();
    let mut e = listo(m);
    let (plaza, lider) = (e.plaza, e.lider);
    let ejercito = columna_de(&e, lider);
    let posicion = e.n.ejercito(ejercito).unwrap().posicion_en(e.n.ahora());
    let col = e.n.crear_ejercito(e.n.ahora(), "eli", ATACANTE, posicion, 500, 100_000).unwrap();
    let eli = e.n.ejercito(col).unwrap().columna.lider;
    e.n.estado.ejercitos.get_mut(&ejercito).unwrap().columna.politica = militar::columna::Politica::Aceptar;
    e.ok("eli", Comando::UnirseEnCampo { heroe: eli, ejercito });
    let casa = e.n.plazas_de(ATACANTE).next().unwrap().id;
    e.n.estado.asentamientos.get_mut(&casa).unwrap().cargos.fijar(politica::Cargo::General, Some(eli));
    let r = e.pedir("eli", Comando::PlantarCerco { heroe: eli, asentamiento: plaza, declara_guerra: true });
    assert_eq!(codigo(&r), rechazos::COLUMNA_SOLO_EL_LIDER, "{r:?}");
    assert!(e.n.cercos_de(plaza).next().is_none());
    general(&mut e, true);
    let c = plantar(&e, true);
    e.ok("leo", c);
}

#[test]
fn dos_vasallas_de_la_misma_senyora_no_se_cercan() {
    let m = con_mundo!();
    let mut e = listo(m);
    e.ok("admin", Comando::FijarNivelFaccion { faccion: 3, nivel: 2 });
    let t = e.n.ahora();
    for (id, vasalla) in [(900_001, ATACANTE), (900_002, DEFENSOR)] {
        let politica = &mut e.n.estado.politica;
        politica.relaciones.crear(&politica.facciones, id, politica::relaciones::TipoRelacion::Vasallaje, 3, vasalla, None, t).unwrap();
    }
    let rs = &e.n.estado.politica.relaciones;
    assert_eq!((rs.senora_de(ATACANTE), rs.senora_de(DEFENSOR), e.n.estado().relacion(ATACANTE, DEFENSOR)), (Some(3), Some(3), None));
    let c = plantar(&e, true);
    rechaza(&mut e, c, rechazos::CERCO_AMIGOS);
}

#[test]
fn un_tercero_entra_en_el_campamento_si_el_rey_admite_otras_y_no_es_amigo_del_defensor() {
    let m = con_mundo!();
    let mut e = listo(m);
    for f in [3, 4] {
        e.ok("admin", Comando::FijarNivelFaccion { faccion: f, nivel: 2 });
    }
    let id = e.con_cerco(|_| {});
    let posicion = e.n.cerco(id).unwrap().posicion;
    let tercero = |e: &mut Esc, cuenta: &str, f| {
        let col = e.n.crear_ejercito(e.n.ahora(), cuenta, f, posicion, 500, 100_000).unwrap();
        e.n.ejercito(col).unwrap().columna.lider
    };
    let neutral = tercero(&mut e, "tia", 3);
    let amigo = tercero(&mut e, "ugo", 4);
    e.ok("admin", Comando::FijarRelacion { a: 4, b: DEFENSOR, relacion: Some(crate::Relacion::Alianza) });
    let r = e.pedir("tia", Comando::EntrarEnCerco { cerco: id, heroe: neutral });
    assert_eq!(codigo(&r), rechazos::CERCO_FACCION_AJENA, "sin el Rey no: {r:?}");
    let rey = e.n.faccion(ATACANTE).unwrap().rey.unwrap();
    e.ok("ana", Comando::AdmitirOtrasFacciones { heroe: rey, faccion: ATACANTE, admitir: true });
    e.ok("tia", Comando::EntrarEnCerco { cerco: id, heroe: neutral });
    let r = e.pedir("ugo", Comando::EntrarEnCerco { cerco: id, heroe: amigo });
    assert_eq!(codigo(&r), rechazos::CERCO_FACCION_AJENA, "amigo del defensor: {r:?}");
}

#[test]
fn con_el_carro_y_los_viveres_llenos_el_campamento_aguanta_casi_tres_dias() {
    let m = con_mundo!();
    let mut e = listo(m);
    let id = e.con_cerco(|c| c.dotacion = (85, 1));
    let (plaza, lider) = (e.plaza, e.lider);
    let columna = columna_de(&e, lider);
    let lg = e.n.estado().reglas.economia.militar.logistica.clone();
    e.n.estado.ejercitos.get_mut(&columna).unwrap().columna.carga.clear();
    meter_en_carro(&mut e, Recurso::Trigo, lg.capacidad_carro);
    let t = e.n.ahora();
    let viveres = &mut e.n.estado.ejercitos.get_mut(&columna).unwrap().columna.viveres;
    assert_eq!(viveres.maximo, Some(lg.capacidad_viveres));
    (viveres.valor_en_t0, viveres.t0) = (lg.capacidad_viveres, t);
    e.ok("leo", Comando::DepositarEnCerco { ejercito: columna, cerco: id, recurso: Recurso::Trigo, cantidad: lg.capacidad_carro });
    e.ok("leo", Comando::EntrarEnCerco { cerco: id, heroe: lider });
    let minutos = (0..6 * 1_440)
        .find(|&k| {
            e.n.alimentar_cercos(plaza, t + k * base::MS_POR_MINUTO);
            e.n.cerco(id).unwrap().sin_viveres_desde.is_some()
        })
        .expect("se le acaba la comida");
    assert!((5 * 720..3 * 1_440).contains(&minutos), "entre dos días y medio y tres: {minutos} min");
}

#[test]
fn con_la_ciudad_cercada_su_dueno_se_muda_a_ella_y_vuelve_a_la_base() {
    let m = con_mundo!();
    let mut e = listo(m);
    let plaza = e.plaza;
    e.ok("admin", Comando::FijarRelacion { a: ATACANTE, b: DEFENSOR, relacion: Some(crate::Relacion::Guerra) });
    e.con_cerco(|_| {});
    let lejos = e.n.plazas_de(ATACANTE).next().unwrap().posicion;
    let col = e.n.crear_ejercito(e.n.ahora(), "eva", DEFENSOR, lejos, 500, 100_000).unwrap();
    let eva = e.n.ejercito(col).unwrap().columna.lider;
    e.ok("eva", Comando::CambiarResidencia { heroe: eva, asentamiento: plaza });
    assert_eq!(e.n.heroe(eva).unwrap().heroe.residencia, Some(militar::heroe::Residencia::Asentamiento(u32::try_from(plaza).unwrap())));
    e.n.estado.ejercitos.get_mut(&col).unwrap().columna.tipo = militar::columna::TipoColumna::Personal;
    e.ok("eva", Comando::VolverABase { heroe: eva });
    assert_eq!(e.n.heroe(eva).unwrap().heroe.presencia.ubicacion, Ubicacion::Asentamiento(u32::try_from(plaza).unwrap()));
}
