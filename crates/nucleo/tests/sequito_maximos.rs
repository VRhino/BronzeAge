//! Máximo de miembros por nivel de Facción y tope de permanentes (entrada 82; Diplomacia_Facciones §3.5): con la Facción llena no se acepta otro ingreso (y sí al subir de nivel), los mercenarios no
//! ocupan plaza de jugador, nadie sale por estar por encima, el permanente que pasa del tope se rechaza (el temporal no), y la Facción propia y el directorio dicen los máximos. Sobre el artefacto
//! de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use mercenarios::{Objetivo, Trabajo};
use militar::heroe::Controlador;
use nucleo::proyeccion::propios;
use nucleo::{rechazos, Comando, Nucleo, PagarCon};

macro_rules! con_mundo {
    () => {
        match comun::real::mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

/// La Facción 1 (humana, nivel 1) con su Rey «rey», que espera con 500 de oro en el carro a la puerta del campamento 0, y su plaza (fundada por «fundador»).
struct E {
    n: Nucleo,
    rey: u64,
    plaza: u64,
}

impl E {
    fn nuevo(m: &M) -> Self {
        let mut n = mc::nucleo(m);
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        // La tarifa cuenta la tropa y el equipo propio completos: 15 permanentes piden más que el carro, y los contratos se pagan con monedas.
        mc::ok(&mut n, "admin", Comando::DarMonedas { heroe: rey, cantidad: 1_000_000 });
        let sitio = sitio_rico(&n, &m.0, 3, 1);
        let plaza = fundar(&mut n, "fundador", 1, sitio);
        mc::residir_en(&mut n, rey, plaza);
        E { n, rey, plaza }
    }

    /// Ciudadanos sin marca de la Facción 1.
    fn miembros(&self) -> usize {
        self.n.faccion(1).unwrap().sin_marca().count()
    }

    /// Mete por la administración (que no mira el máximo) hasta que la Facción 1 tenga `hasta` ciudadanos sin marca.
    fn llenar(&mut self, hasta: usize) {
        self.llenar_la(1, hasta);
    }

    fn llenar_la(&mut self, faccion: u32, hasta: usize) {
        while self.n.faccion(faccion).unwrap().sin_marca().count() < hasta {
            let cuenta = format!("j{faccion}-{}", self.n.faccion(faccion).unwrap().ciudadanos.len());
            let h = mc::heroe_en(&mut self.n, &cuenta, 0, Controlador::Humano);
            mc::ok(&mut self.n, "admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(faccion) });
        }
    }

    /// La Facción 2 (nivel 1) con su Rey «rey2» y `miembros` ciudadanos sin marca en total; devuelve su Rey.
    fn otra_faccion(&mut self, miembros: usize) -> u64 {
        let rey2 = mc::firmante(&mut self.n, "rey2", 2, 0, mc::ORO, Controlador::Humano);
        self.llenar_la(2, miembros);
        rey2
    }

    /// Un héroe que pide entrar en la Facción 1; devuelve su id.
    fn solicita(&mut self, cuenta: &str) -> u64 {
        let h = mc::heroe_en(&mut self.n, cuenta, 0, Controlador::Humano);
        mc::ok(&mut self.n, cuenta, Comando::SolicitarIngreso { heroe: h, faccion: 1 });
        h
    }

    fn acepta(&self, solicitante: u64) -> Comando {
        Comando::ResponderSolicitud { heroe: self.rey, faccion: 1, solicitante, aceptar: true }
    }

    fn nivel(&mut self, nivel: u32) {
        mc::ok(&mut self.n, "admin", Comando::FijarNivelFaccion { faccion: 1, nivel });
    }

    /// El Rey contrata un permanente nuevo (un bot en el tablón).
    fn permanente(&mut self, cuenta: &str) -> nucleo::Respuesta {
        let bot = mc::mercenario_ofrecido(&mut self.n, cuenta, 0);
        let comando = Comando::ContratarMercenario { heroe: self.rey, mercenario: bot, trabajo: Trabajo::Permanente, objetivo: Objetivo::Faccion(1), plazo: None, residencia: Some(self.plaza), pagar_con: Some(PagarCon::Monedas) };
        mc::dar(&mut self.n, "rey", comando)
    }

    fn permanentes(&self) -> usize {
        self.n.faccion(1).unwrap().permanentes()
    }
}

#[test]
fn con_la_faccion_llena_no_se_acepta_otro_ingreso_y_si_al_subir_de_nivel() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    e.llenar(29);
    let ana = e.solicita("ana");
    e.llenar(30);

    let propia = propios::faccion(&e.n, 1).capacidad.expect("la propia lleva su capacidad");
    assert_eq!((propia.miembros, propia.miembros_maximo, propia.permanentes, propia.permanentes_maximo), (30, 30, 0, 15));
    assert!(propios::faccion_publica(&e.n, 1).capacidad.is_none(), "la forma pública no la lleva");

    let r = e.acepta(ana);
    assert_eq!(mc::rechazo(&mut e.n, "rey", r), rechazos::FACCION_LLENA);
    assert_eq!((e.miembros(), e.n.heroe(ana).unwrap().faccion), (30, None));
    assert!(e.n.faccion(1).unwrap().solicitudes.contains(&ana), "la solicitud sigue en la lista");
    // Con la Facción llena ya ni se pide el ingreso.
    let eva = mc::heroe_en(&mut e.n, "eva", 0, Controlador::Humano);
    assert_eq!(mc::rechazo(&mut e.n, "eva", Comando::SolicitarIngreso { heroe: eva, faccion: 1 }), rechazos::FACCION_LLENA);

    // Nivel 2: el mismo máximo. Nivel 3: 45.
    e.nivel(2);
    let r = e.acepta(ana);
    assert_eq!(mc::rechazo(&mut e.n, "rey", r), rechazos::FACCION_LLENA);
    e.nivel(3);
    let propia = propios::faccion(&e.n, 1).capacidad.unwrap();
    assert_eq!((propia.miembros, propia.miembros_maximo, propia.permanentes_maximo), (30, 45, 22), "subir de nivel toca la Facción");
    let r = e.acepta(ana);
    mc::ok(&mut e.n, "rey", r);
    assert_eq!((e.miembros(), e.n.heroe(ana).unwrap().faccion), (31, Some(1)));
    assert_eq!(propios::faccion(&e.n, 1).capacidad.unwrap().miembros, 31);
}

#[test]
fn los_mercenarios_no_ocupan_plaza_de_jugador() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    e.llenar(29);
    let (temporal, permanente) = (mc::mercenario_ofrecido(&mut e.n, "bot-t", 0), mc::mercenario_ofrecido(&mut e.n, "bot-p", 0));
    let (rey, plaza) = (e.rey, e.plaza);
    mc::ok(&mut e.n, "rey", Comando::ContratarMercenario { heroe: rey, mercenario: temporal, trabajo: Trabajo::Defender, objetivo: Objetivo::Plaza(plaza), plazo: Some(1), residencia: None, pagar_con: None });
    mc::ok(&mut e.n, "rey", Comando::ContratarMercenario { heroe: rey, mercenario: permanente, trabajo: Trabajo::Permanente, objetivo: Objetivo::Faccion(1), plazo: None, residencia: Some(plaza), pagar_con: None });
    assert_eq!((e.n.faccion(1).unwrap().ciudadanos.len(), e.miembros()), (31, 29), "dos marcados y 29 jugadores");

    // Caben 30: el trigésimo entra y el siguiente ya no (los dos pidieron con sitio).
    let (a, b) = (e.solicita("ana"), e.solicita("eva"));
    let r = e.acepta(a);
    mc::ok(&mut e.n, "rey", r);
    let r = e.acepta(b);
    assert_eq!(mc::rechazo(&mut e.n, "rey", r), rechazos::FACCION_LLENA);
    let propia = propios::faccion(&e.n, 1).capacidad.unwrap();
    assert_eq!((propia.miembros, propia.permanentes), (30, 1));
}

#[test]
fn por_encima_del_maximo_nadie_sale_y_nadie_mas_entra() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    e.nivel(3);
    e.llenar(44);
    let ana = e.solicita("ana");
    e.llenar(45);
    let antes = e.n.faccion(1).unwrap().ciudadanos.clone();
    // Baja el nivel: el máximo pasa a 30 con 45 dentro.
    e.nivel(1);
    assert_eq!(e.n.faccion(1).unwrap().ciudadanos, antes, "nadie sale");
    assert_eq!(propios::faccion(&e.n, 1).capacidad.map(|c| (c.miembros, c.miembros_maximo)), Some((45, 30)));
    let r = e.acepta(ana);
    assert_eq!(mc::rechazo(&mut e.n, "rey", r), rechazos::FACCION_LLENA);
    // Sale uno y sigue por encima: tampoco entra.
    let uno = *antes.last().unwrap();
    let cuenta = e.n.heroe(uno).unwrap().cuenta.clone();
    mc::ok(&mut e.n, &cuenta, Comando::DejarFaccion { heroe: uno });
    let r = e.acepta(ana);
    assert_eq!((e.miembros(), mc::rechazo(&mut e.n, "rey", r)), (44, rechazos::FACCION_LLENA));
}

#[test]
fn el_permanente_que_pasa_del_tope_se_rechaza_pero_un_temporal_no() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    for i in 0..15 {
        let r = e.permanente(&format!("bot-{i}"));
        assert!(r.aceptada(), "el permanente {i}: {r:?}");
    }
    assert_eq!(e.permanentes(), 15);
    let (propia, rey, plaza) = (propios::faccion(&e.n, 1).capacidad.unwrap(), e.rey, e.plaza);
    assert_eq!((propia.permanentes, propia.permanentes_maximo), (15, 15));

    // El número 16 no cabe en el nivel 1; un temporal sí.
    let bot = mc::mercenario_ofrecido(&mut e.n, "bot-15", 0);
    let c = mc::contratar_rechazado(&mut e.n, rey, bot, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza));
    assert_eq!(c, rechazos::MERCENARIO_TOPE_PERMANENTES);
    let r = mc::contratar(&mut e.n, rey, bot, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None);
    assert!(r.aceptada(), "un temporal no cuenta para el tope: {r:?}");
    assert_eq!(e.permanentes(), 15);

    // Al nivel 3 el tope es 22: el 16 cabe.
    e.nivel(3);
    assert_eq!(propios::faccion(&e.n, 1).capacidad.map(|c| c.permanentes_maximo), Some(22));
    assert!(e.permanente("bot-16").aceptada());
    assert_eq!(e.permanentes(), 16);

    // Por encima del tope (el nivel baja) no se despide a nadie y no cabe otro.
    e.nivel(1);
    assert_eq!(e.permanentes(), 16, "nadie se despide");
    let otro = mc::mercenario_ofrecido(&mut e.n, "bot-17", 0);
    assert_eq!(mc::contratar_rechazado(&mut e.n, rey, otro, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza)), rechazos::MERCENARIO_TOPE_PERMANENTES);
}

#[test]
fn el_directorio_dice_cuantos_admite_cada_nivel() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let maximo = |n: &Nucleo| propios::directorio_facciones(n).facciones.iter().find(|f| f.id == "f-1").map(|f| (f.nivel, f.ciudadanos_maximo)).unwrap();
    assert_eq!(maximo(&e.n), (1, 30));
    e.nivel(10);
    assert_eq!(maximo(&e.n), (10, 100));
}

#[test]
fn la_anexion_y_la_fusion_que_pasan_del_maximo_se_rechazan_y_las_que_caben_justo_se_aceptan() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let rey2 = e.otra_faccion(10);
    e.llenar(20);
    let rey = e.rey;
    let anexion = |absorbente: u32, absorbida: u32, heroe: u64| Comando::ProponerAnexion { heroe, absorbente, absorbida };

    // 20 + 11 = 31 pasa del máximo del nivel 1 (30): ni se propone. Con 10 caben justo.
    e.llenar_la(2, 11);
    assert_eq!(mc::rechazo(&mut e.n, "rey", anexion(1, 2, rey)), rechazos::FACCION_LLENA);
    let sobra = *e.n.faccion(2).unwrap().ciudadanos.last().unwrap();
    mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: sobra, faccion: None });
    let propuesta = mc::ok(&mut e.n, "rey", anexion(1, 2, rey)).creadas[0];

    // Al aceptar se vuelve a mirar: si mientras tanto la absorbente se llenó, se rechaza y la propuesta sigue.
    e.llenar(21);
    let responder = Comando::ResponderAnexion { heroe: rey2, propuesta, aceptar: true };
    assert_eq!(mc::rechazo(&mut e.n, "rey2", responder.clone()), rechazos::FACCION_LLENA);
    let sobra = *e.n.faccion(1).unwrap().ciudadanos.last().unwrap();
    mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: sobra, faccion: None });
    mc::ok(&mut e.n, "rey2", responder);
    assert_eq!((e.miembros(), e.n.faccion(2).is_none()), (30, true), "30 de 30: cabe justo");
}

#[test]
fn la_fusion_toma_el_nivel_mayor_de_las_dos() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let rey2 = e.otra_faccion(16);
    e.llenar(15);
    let rey = e.rey;
    let fusion = |heroe| Comando::ProponerFusion { heroe, a: 1, b: 2, nombre: "Delta".into(), rey };

    // 15 + 16 = 31: no cabe con las dos en el nivel 1, pero sí si una es de nivel 3 (45).
    assert_eq!(mc::rechazo(&mut e.n, "rey", fusion(rey)), rechazos::FACCION_LLENA);
    mc::ok(&mut e.n, "admin", Comando::FijarNivelFaccion { faccion: 2, nivel: 3 });
    let propuesta = mc::ok(&mut e.n, "rey", fusion(rey)).creadas[0];
    mc::ok(&mut e.n, "rey2", Comando::ResponderFusion { heroe: rey2, propuesta, aceptar: true });
    let nueva = e.n.faccion(3).expect("nace la Facción 3");
    assert_eq!((nueva.sin_marca().count(), e.n.nivel_de_faccion(3)), (31, 3));
}
