mod comun;

use asentamiento::catalogo::Tipo;
use asentamiento::{Cargo, Recurso};
use base::{Instante, Punto, MS_POR_MINUTO};
use combate::ciclo::{Asignacion, Instancia, Token};
use combate::resolucion::Lado;
use combate::resultado::{Razon, Resultado as ResultadoDeBatalla, ResultadoEscuadra, ResultadoHeroe};
use comercio::caravana::{Animal, EstadoCaravana, TipoCarro};
use comun::mercenarios as mc;
use comun::real::{campamento, fundar, pisable, sitio_rico, M};
use mercenarios::contrato::duracion;
use mercenarios::{Contratante, Ficha, Medalla, Objetivo, Terminado, TipoOrden, Trabajo};
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::{rechazos, Comando, Dato, EventoNucleo, Nucleo, ObjetivoAtaque, Peticion, Relacion, Respuesta};
use std::sync::Arc;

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

const MIN: Instante = MS_POR_MINUTO;
const HORA: Instante = 60 * MIN;

struct E {
    n: Nucleo,
    rey: u64,
    plaza: u64,
    ajena: u64,
}

impl E {
    fn nuevo(m: &M) -> Self {
        Self::sobre(m, mc::nucleo(m))
    }

    fn sobre(m: &M, mut n: Nucleo) -> Self {
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let (sa, sb) = (sitio_rico(&n, &m.0, 3, 1), sitio_rico(&n, &m.0, 0, 2));
        let plaza = fundar(&mut n, "fundador", 1, sa);
        mc::residir_en(&mut n, rey, plaza);
        let ajena = fundar(&mut n, "gus", 2, sb);
        E { n, rey, plaza, ajena }
    }

    fn bot(&mut self, cuenta: &str) -> u64 {
        mc::mercenario_ofrecido(&mut self.n, cuenta, 0)
    }

    fn ciudadano(&mut self, cuenta: &str) -> u64 {
        mc::firmante(&mut self.n, cuenta, 1, 0, mc::ORO, Controlador::Humano)
    }

    fn gobernador(&mut self, cuenta: &str) -> u64 {
        let g = self.ciudadano(cuenta);
        let (rey, plaza) = (self.rey, self.plaza);
        mc::con_cargo(&mut self.n, "rey", rey, plaza, Cargo::Gobernador, g);
        g
    }

    fn contratar(&mut self, firmante: u64, mercenario: u64, trabajo: Trabajo, plazo: u8) -> Respuesta {
        mc::contratar(&mut self.n, firmante, mercenario, trabajo, Some(plazo), None)
    }

    fn contrata(&mut self, firmante: u64, mercenario: u64, trabajo: Trabajo, plazo: u8) {
        let r = self.contratar(firmante, mercenario, trabajo, plazo);
        assert!(r.aceptada(), "{trabajo:?}: {r:?}");
    }

    fn ordena(&mut self, heroe: u64, mercenario: u64, tipo: TipoOrden, objetivo: Objetivo) {
        mc::ok(&mut self.n, "rey", Comando::OrdenarMercenario { heroe, mercenarios: vec![mercenario], tipo, objetivo });
        mc::recoger(&mut self.n, mercenario);
    }

    fn permanente(&mut self, mercenario: u64) {
        let (rey, plaza) = (self.rey, self.plaza);
        let r = mc::contratar(&mut self.n, rey, mercenario, Trabajo::Permanente, None, Some(plaza));
        assert!(r.aceptada(), "{r:?}");
    }

    fn despide(&mut self, heroe: u64, mercenario: u64) {
        let cuenta = self.n.heroe(heroe).expect("quien despide existe").cuenta.clone();
        mc::ok(&mut self.n, &cuenta, Comando::DespedirMercenario { heroe, mercenario });
    }

    fn valorar(&mut self, heroe: u64, mercenario: u64, buena: bool) -> Respuesta {
        let cuenta = self.n.heroe(heroe).expect("quien valora existe").cuenta.clone();
        mc::dar(&mut self.n, &cuenta, Comando::ValorarMercenario { heroe, mercenario, buena })
    }

    fn valora(&mut self, heroe: u64, mercenario: u64, buena: bool) {
        let r = self.valorar(heroe, mercenario, buena);
        assert!(r.aceptada(), "{r:?}");
    }

    fn valoracion_rechazada(&mut self, heroe: u64, mercenario: u64, buena: bool) -> &'static str {
        let cuenta = self.n.heroe(heroe).expect("quien valora existe").cuenta.clone();
        mc::rechazo(&mut self.n, &cuenta, Comando::ValorarMercenario { heroe, mercenario, buena })
    }

    fn ficha(&self, mercenario: u64) -> Ficha {
        self.n.estado().contratos.fichas[&mercenario].clone()
    }

    fn terminado(&self, mercenario: u64) -> Terminado {
        self.n.estado().contratos.terminados[&(mercenario, Contratante::Faccion(1))]
    }

    fn datos(&self) -> Arc<mercenarios::Datos> {
        self.n.estado().reglas.economia.contratos.clone()
    }

    fn del_contrato(&self, mercenario: u64) -> u32 {
        mc::contrato(&self.n, mercenario).expect("tiene contrato").renombre
    }

    fn hasta_el_fin(&mut self, mercenario: u64) -> Instante {
        let vence = mc::contrato(&self.n, mercenario).and_then(|c| c.vence).expect("un temporal vence");
        self.n.avanzar_hasta(vence);
        vence
    }
}

fn texto<'a>(h: &'a EventoNucleo, clave: &str) -> Option<&'a str> {
    h.valores.iter().find_map(|(k, v)| match v {
        Dato::Texto(t) if *k == clave => Some(t.as_str()),
        _ => None,
    })
}

fn medalla(f: &Ficha, m: Medalla) -> (u32, u8) {
    (f.contadores.get(&m).copied().unwrap_or(0), f.grados.get(&m).copied().unwrap_or(0))
}

fn medallas_dadas(n: &Nucleo) -> Vec<(u64, String, i64)> {
    mc::hechos(n, "mercenarios.medalla")
        .iter()
        .map(|h| {
            assert_eq!((h.facciones.clone(), h.asentamientos.clone(), h.ejercitos.clone()), (vec![], vec![], vec![]), "lo oye solo el mercenario: {h:?}");
            (h.heroes[0], texto(h, "medalla").expect("lleva su medalla").to_owned(), h.dato("grado").expect("lleva su grado"))
        })
        .collect()
}

fn asediar_la_plaza(e: &mut E, tropas: &[Tropa]) -> Instante {
    let pos = e.n.estado().asentamientos[&e.plaza].posicion;
    let atacante = e.n.crear_ejercito(e.n.ahora(), "otro", 2, Punto::new(pos.x + 1_000, pos.y), 500, 350_000).unwrap();
    let lider = e.n.ejercito(atacante).unwrap().columna.lider;
    for &tropa in tropas {
        mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: lider, tropa, cantidad: completa(tropa) });
    }
    let plaza = e.plaza;
    mc::ok(&mut e.n, "otro", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Asentamiento(plaza), declara_guerra: true });
    let convocatoria = e.n.batallas_activas().filter_map(|b| b.convocatoria_hasta).max().expect("un asedio convoca");
    e.n.avanzar_hasta(convocatoria);
    convocatoria
}

fn completa(tropa: Tropa) -> i64 {
    militar::Reglas::cargar().tropas.tropa(tropa).unidades
}

#[test]
fn el_temporal_que_vence_apunta_el_renombre_de_su_contrato_y_cuenta_palabra_cumplida() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (bot, rey) = (e.bot("bot-1"), e.rey);
    e.contrata(rey, bot, Trabajo::Temporal, 3);
    let (d, c) = (e.datos(), mc::contrato(&e.n, bot).unwrap());
    let del_plazo = d.plazo(3).unwrap().renombre;
    assert_eq!(c.renombre, del_plazo, "el contrato nace con el renombre de su plazo");

    let vence = c.vence.unwrap();
    e.n.avanzar_hasta(vence - 1);
    assert_eq!((e.ficha(bot).renombre, e.del_contrato(bot)), (0, del_plazo));
    assert!(mc::hechos(&e.n, "mercenarios.medalla").is_empty());

    e.n.avanzar_hasta(vence);
    let f = e.ficha(bot);
    let bronce = d.renombre.grado_medalla[0];
    assert_eq!((f.renombre, medalla(&f, Medalla::PalabraCumplida)), (del_plazo + bronce, (1, 1)));
    assert_eq!(e.terminado(bot), Terminado { firmado_por: rey, renombre: del_plazo, palabra: true, valorable_hasta: vence + d.valoracion, valorado: false });
    assert_eq!(medallas_dadas(&e.n), vec![(bot, "palabra_cumplida".to_owned(), 1)]);
    assert_eq!(f.historial.terminados, 1);
}

#[test]
fn un_despido_no_apunta_nada_ni_cuenta_palabra_cumplida() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (bot, rey) = (e.bot("bot-1"), e.rey);
    e.contrata(rey, bot, Trabajo::Temporal, 7);
    assert!(e.del_contrato(bot) > 0, "tenía renombre guardado en el contrato");

    e.despide(rey, bot);
    let f = e.ficha(bot);
    assert_eq!((f.renombre, f.contadores.is_empty(), f.historial.despidos), (0, true, 1));
    let hasta = e.n.ahora() + e.datos().valoracion;
    assert_eq!(e.terminado(bot), Terminado { firmado_por: rey, renombre: 0, palabra: false, valorable_hasta: hasta, valorado: false });
    assert!(mc::hechos(&e.n, "mercenarios.medalla").is_empty());

    e.valora(rey, bot, true);
    let f = e.ficha(bot);
    assert_eq!((f.renombre, f.historial.buenas, medalla(&f, Medalla::BienValorado)), (0, 1, (1, 0)));
}

#[test]
fn el_fin_por_plaza_perdida_apunta_el_renombre_sin_palabra_cumplida() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let plaza = e.plaza;
    e.n.avanzar_hasta(e.n.protegida_hasta(plaza).expect("la fundación la protege"));
    let (bot, gob) = (e.bot("bot-1"), e.gobernador("gob"));
    e.contrata(gob, bot, Trabajo::Temporal, 7);
    let del_plazo = e.del_contrato(bot);

    let convocatoria = asediar_la_plaza(&mut e, &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, 2);

    assert!(mc::contrato(&e.n, bot).is_none());
    let f = e.ficha(bot);
    assert_eq!((f.renombre, f.contadores.is_empty()), (del_plazo, true));
    assert_eq!(e.terminado(bot), Terminado { firmado_por: gob, renombre: del_plazo, palabra: false, valorable_hasta: convocatoria + e.datos().valoracion, valorado: false });
    assert!(mc::hechos(&e.n, "mercenarios.medalla").is_empty());
    assert_eq!(mc::hechos(&e.n, "mercenarios.terminado")[0].heroes, vec![bot]);
}

fn valoraciones(n: &Nucleo) -> Vec<EventoNucleo> {
    let hechos = mc::hechos(n, "mercenarios.valorado");
    for h in &hechos {
        assert_eq!((h.facciones.clone(), h.asentamientos.clone(), h.ejercitos.clone()), (vec![1], vec![], vec![]), "{h:?}");
        assert_eq!(h.heroes, vec![h.dato("mercenario").expect("nombra al mercenario") as u64], "lo oye el mercenario: {h:?}");
    }
    hechos
}

#[test]
fn una_buena_valoracion_suma_lo_que_anade_buena_pct_a_lo_apuntado_y_cuenta_bien_valorado() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (bot, rey) = (e.bot("bot-1"), e.rey);
    e.contrata(rey, bot, Trabajo::Temporal, 3);
    e.hasta_el_fin(bot);
    let (d, antes) = (e.datos(), e.ficha(bot));
    let apuntado = e.terminado(bot).renombre;
    let extra = apuntado * (d.buena_pct - 100) / 100;
    assert!(extra > 0);

    e.valora(rey, bot, true);
    let f = e.ficha(bot);
    assert_eq!((f.renombre, f.historial.buenas, f.historial.malas, medalla(&f, Medalla::BienValorado)), (antes.renombre + extra, 1, 0, (1, 0)));
    assert!(e.terminado(bot).valorado);
    assert_eq!(f.contadores[&Medalla::PalabraCumplida], 1, "una buena no toca la Palabra cumplida");
    let h = valoraciones(&e.n);
    assert_eq!(h.len(), 1);
    assert_eq!((h[0].dato("faccion"), h[0].dato("valorador"), h[0].dato("buena"), h[0].dato("renombre")), (Some(1), Some(rey as i64), Some(1), Some(i64::from(extra))));
}

#[test]
fn una_mala_valoracion_quita_lo_que_el_contrato_deja_de_valer_y_la_palabra_cumplida_que_contaba() {
    let m = con_mundo!();
    for mala_pct in [0, 40] {
        let mut e = E::sobre(m, mc::nucleo_con(m, |r| Arc::make_mut(&mut r.economia.contratos).mala_pct = mala_pct));
        let (bot, gob) = (e.bot("bot-1"), e.gobernador("gob"));
        e.contrata(gob, bot, Trabajo::Temporal, 3);
        e.hasta_el_fin(bot);
        let (antes, apuntado) = (e.ficha(bot), e.terminado(bot).renombre);
        let quita = apuntado * (100 - mala_pct) / 100;
        assert_eq!((medalla(&antes, Medalla::PalabraCumplida), quita > 0), ((1, 1), true));

        e.valora(gob, bot, false);
        let f = e.ficha(bot);
        assert_eq!(f.renombre, antes.renombre - quita, "malaPct {mala_pct}");
        assert_eq!((f.historial.malas, f.historial.buenas, medalla(&f, Medalla::PalabraCumplida)), (1, 0, (0, 1)));
        let h = valoraciones(&e.n);
        assert_eq!((h.len(), h[0].dato("buena"), h[0].dato("renombre"), h[0].dato("valorador")), (1, Some(0), Some(i64::from(quita)), Some(gob as i64)));
    }
}

#[test]
fn una_mala_valoracion_de_un_contrato_sin_palabra_cumplida_no_toca_esa_medalla() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (bot, rey) = (e.bot("bot-1"), e.rey);
    e.contrata(rey, bot, Trabajo::Temporal, 1);
    e.hasta_el_fin(bot);
    mc::espera_a_que_se_ofrezca(&mut e.n, bot);
    e.contrata(rey, bot, Trabajo::Temporal, 1);
    e.despide(rey, bot);
    assert_eq!((medalla(&e.ficha(bot), Medalla::PalabraCumplida), e.terminado(bot).palabra), ((1, 1), false));

    e.valora(rey, bot, false);
    assert_eq!(medalla(&e.ficha(bot), Medalla::PalabraCumplida), (1, 1));
}

#[test]
fn solo_valora_quien_firmo_o_el_rey_una_vez_y_mientras_esta_abierto() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (bot, otro, rey) = (e.bot("bot-1"), e.bot("bot-2"), e.rey);
    let (gob, sin_cargo) = (e.gobernador("gob"), e.ciudadano("ana"));
    let rey_de_la_2 = e.n.faccion(2).and_then(|f| f.rey).expect("la Facción 2 tiene Rey");
    e.contrata(gob, bot, Trabajo::Temporal, 1);
    e.contrata(rey, otro, Trabajo::Temporal, 1);
    let (sin_valoracion, sin_alcance) = (rechazos::MERCENARIO_SIN_VALORACION, rechazos::MERCENARIO_SIN_ALCANCE);

    assert_eq!(e.valoracion_rechazada(gob, bot, true), sin_valoracion);
    let fin = e.hasta_el_fin(bot);
    let hasta = fin + e.datos().valoracion;

    assert_eq!(e.valoracion_rechazada(sin_cargo, bot, true), sin_alcance);
    assert_eq!(e.valoracion_rechazada(gob, otro, true), sin_alcance);
    assert_eq!(e.valoracion_rechazada(rey_de_la_2, bot, true), sin_valoracion);
    assert!(valoraciones(&e.n).is_empty());

    e.valora(rey, bot, true);
    assert_eq!(e.valoracion_rechazada(rey, bot, false), sin_valoracion);
    assert_eq!(e.valoracion_rechazada(gob, bot, false), sin_valoracion);
    assert_eq!((valoraciones(&e.n).len(), e.ficha(bot).historial.malas), (1, 0));

    e.n.avanzar_hasta(hasta - 1);
    assert_eq!(e.valoracion_rechazada(sin_cargo, otro, true), sin_alcance);
    e.n.avanzar_hasta(hasta);
    assert_eq!(e.valoracion_rechazada(rey, otro, true), sin_valoracion);
    assert_eq!(e.valoracion_rechazada(sin_cargo, otro, true), sin_valoracion);
    assert_eq!(valoraciones(&e.n).len(), 1);
}

fn claro(e: &E, m: &M) -> Punto {
    pisable(&m.0, campamento(&m.0, 0), e.n.estado().reglas.economia.militar.mercenarios.radio_proteccion + 8_000, 0)
}

fn bandidos(e: &mut E, m: &M, centro: Punto, nivel: u8) -> u64 {
    for radio in (0..40).map(|k| 4_000 + 2_000 * k) {
        for grado in (0..360).step_by(45) {
            let p = pisable(&m.0, comun::real::hacia(centro, radio as i64, grado), 0, 0);
            let r = mc::dar(&mut e.n, "admin", Comando::ColocarBandidos { posicion: p, nivel });
            if r.aceptada() {
                return r.creadas[0];
            }
        }
    }
    panic!("sin sitio para unos bandidos cerca de {centro:?}");
}

fn enviar_a_atacar(e: &mut E, m: &M, objetivo: Objetivo, tropas: &[Tropa], destino: Punto, sin_orden: bool) -> (u64, u32) {
    let (rey, bot) = (e.rey, e.bot("bot-1"));
    e.contrata(rey, bot, Trabajo::Temporal, 7);
    e.ordena(rey, bot, TipoOrden::Atacar, objetivo);
    let antes = e.del_contrato(bot);
    let escuadras: Vec<u64> = tropas.iter().map(|&t| mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: t, cantidad: completa(t) }).creadas[0]).collect();
    mc::ok(&mut e.n, "admin", Comando::ConvocarEjercito { heroe: bot, escuadras, carga: vec![], politica: Politica::Aceptar });
    let columna = mc::ok(&mut e.n, "admin", Comando::PartirConvocatoria { heroe: bot, caravana_fundacion: None, caravanas: vec![] }).creadas[0];
    mc::ok(&mut e.n, "admin", Comando::MarcharA { ejercito: columna, destino: pisable(&m.0, destino, 1_000, 0) });
    let llegada = e.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    let mut _registro = None;
    if sin_orden {
        let (n, dir) = mc::retocado(m, &e.n, |s| s.contratos.contratos.get_mut(&bot).unwrap().orden = None);
        (e.n, _registro) = (n, Some(dir));
    }
    e.n.avanzar_hasta(llegada);
    if let (true, Objetivo::Bandidos(campamento)) = (sin_orden, objetivo) {
        mc::ok(&mut e.n, "admin", Comando::Atacar { heroe: bot, objetivo: ObjetivoAtaque::Campamento(campamento), declara_guerra: false });
    }
    (bot, antes)
}

#[test]
fn destruir_unos_bandidos_da_en_el_momento_el_renombre_de_su_nivel_con_orden_o_sin_ella_y_perder_no_da_nada() {
    let m = con_mundo!();
    let fuertes = [Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto, Tropa::MiliciaLanceros];
    for (nivel, tropas, destruye, sin_orden) in [(1, &[Tropa::MiliciaLanceros][..], true, false), (2, &fuertes[..], true, true), (3, &[Tropa::MiliciaLanceros][..], false, false)] {
        let mut e = E::nuevo(m);
        let donde = claro(&e, m);
        let campamento = bandidos(&mut e, m, donde, nivel);
        let sitio = e.n.campamento_de_bandidos(campamento).unwrap().posicion;
        let (bot, antes) = enviar_a_atacar(&mut e, m, Objetivo::Bandidos(campamento), tropas, sitio, sin_orden);
        let d = e.datos();
        assert_eq!(e.n.campamento_de_bandidos(campamento).is_none(), destruye, "nivel {nivel}");
        let f = e.ficha(bot);
        if destruye {
            let ganado = d.renombre.victoria_bandidos_por_nivel * u32::from(nivel);
            assert_eq!((f.renombre, e.del_contrato(bot), medalla(&f, Medalla::CazadorDeBandidos)), (ganado, antes, (1, 0)), "nivel {nivel}");
            let rey = e.rey;
            e.despide(rey, bot);
            assert_eq!(e.ficha(bot).renombre, ganado, "el despido no lo quita");
        } else {
            assert_eq!((e.del_contrato(bot), f.renombre, f.contadores.is_empty()), (antes, 0, true), "nivel {nivel}");
        }
        assert_eq!(mc::hechos(&e.n, "mercenarios.orden_cumplida").len(), usize::from(!sin_orden), "la orden se cumple se gane o no");
    }
}

fn defensor_de_la_plaza(e: &mut E, cuenta: &str, tropas: &[Tropa]) -> u64 {
    let (bot, plaza) = (e.bot(cuenta), e.plaza);
    e.permanente(bot);
    mc::ok(&mut e.n, "admin", Comando::ColocarHeroe { heroe: bot, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
    let escuadras: Vec<u64> = tropas.iter().map(|&tropa| mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa, cantidad: completa(tropa) }).creadas[0]).collect();
    let loadout = e.n.heroe(bot).unwrap().heroe.loadouts[0].id;
    mc::ok(&mut e.n, "admin", Comando::GuardarLoadout { heroe: bot, loadout: Some(loadout), nombre: "Default".into(), escuadras, activo: Some(true) });
    bot
}

#[test]
fn defender_la_plaza_con_o_sin_orden_da_victoria_al_momento_y_cuenta_muralla_y_perderla_no_da_nada() {
    let m = con_mundo!();
    let fuertes = [Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto, Tropa::MiliciaLanceros];
    let casos = [(&fuertes[..], &[Tropa::MiliciaLanceros][..], true), (&[Tropa::MiliciaLanceros][..], &fuertes[..], false)];
    for (con_orden, (defensa, ataque, resiste)) in casos.into_iter().flat_map(|c| [(false, c), (true, c)]) {
        let mut e = E::nuevo(m);
        let (plaza, d) = (e.plaza, e.datos());
        e.n.avanzar_hasta(e.n.protegida_hasta(plaza).expect("la fundación la protege"));
        let bot = defensor_de_la_plaza(&mut e, "bot-1", defensa);
        mc::ok(&mut e.n, "admin", Comando::DarRecursos { asentamiento: plaza, recurso: Recurso::Trigo, cantidad: 500_000 });
        let rey = e.rey;
        if con_orden {
            mc::ok(&mut e.n, "rey", Comando::OrdenarMercenario { heroe: rey, mercenarios: vec![bot], tipo: TipoOrden::Guardar, objetivo: Objetivo::Plaza(plaza) });
        }
        assert_eq!(e.n.estado().contratos.contratos[&bot].orden.map(|o| (o.tipo, o.objetivo)), con_orden.then_some((TipoOrden::Guardar, Objetivo::Plaza(plaza))));

        asediar_la_plaza(&mut e, ataque);
        assert_eq!(e.n.estado().asentamientos[&plaza].faccion == 1, resiste);
        let f = e.ficha(bot);
        if resiste {
            assert_eq!((f.renombre, e.del_contrato(bot), medalla(&f, Medalla::Muralla)), (d.renombre.victoria, 0, (1, 0)));
            assert!(mc::hechos(&e.n, "mercenarios.medalla").is_empty());
        } else {
            assert_eq!((f.renombre, f.contadores.is_empty()), (0, true), "la plaza cayó");
        }

        if resiste {
            e.despide(rey, bot);
            assert_eq!(e.ficha(bot).renombre, d.renombre.victoria);
            assert_eq!((e.terminado(bot).renombre, e.terminado(bot).palabra), (0, false));
        }
    }
}

#[test]
fn el_renombre_que_apunta_el_contrato_sube_de_rango_y_da_el_premio_de_ese_rango() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (bot, rey) = (e.bot("bot-1"), e.rey);
    let d = e.datos();
    let (n, _dir) = mc::retocado(m, &e.n, |s| s.contratos.fichas.get_mut(&bot).unwrap().renombre = d.rangos[1].renombre - 10);
    e.n = n;
    e.contrata(rey, bot, Trabajo::Temporal, 3);
    let antes = e.ficha(bot);
    assert_eq!((antes.rango, antes.premios, antes.renombre), (1, 0, d.rangos[1].renombre - 10));

    e.hasta_el_fin(bot);
    let f = e.ficha(bot);
    let del_plazo = d.plazo(3).unwrap().renombre;
    assert_eq!(f.renombre, d.rangos[1].renombre - 10 + del_plazo + d.renombre.grado_medalla[0]);
    assert_eq!((f.rango, f.premios), (2, 2), "cruzó el rango 2 con el renombre del contrato (un premio) y la Palabra cumplida de bronce le dio otro");
    let h = mc::hechos(&e.n, "mercenarios.rango_subido");
    assert_eq!((h.len(), h[0].dato("rango"), h[0].heroes.clone()), (1, Some(2), vec![bot]));
}

#[test]
fn el_rango_cuatro_no_da_objetos() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (bot, rey) = (e.bot("bot-1"), e.rey);
    let d = e.datos();
    let (n, _dir) = mc::retocado(m, &e.n, |s| s.contratos.fichas.get_mut(&bot).unwrap().renombre = d.rangos[3].renombre - 10);
    e.n = n;
    e.contrata(rey, bot, Trabajo::Temporal, 3);
    e.hasta_el_fin(bot);
    assert_eq!(e.ficha(bot).rango, 4);
    assert!(comun::botines(&e.n).is_empty() && e.n.heroe(bot).unwrap().heroe.mochila.casillas.is_empty(), "ni hecho ni objetos");
}

fn firmado_en(e: &E, mercenario: u64) -> Instante {
    mc::contrato(&e.n, mercenario).expect("tiene contrato").firmado_en
}

#[test]
fn un_permanente_cuenta_leal_a_los_siete_dias_y_a_los_treinta() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (bot, d) = (e.bot("bot-1"), e.datos());
    e.permanente(bot);
    let t0 = firmado_en(&e, bot);
    let [bronce, plata, _] = d.umbrales(Medalla::Leal);

    e.n.avanzar_hasta(t0 + duracion(bronce as u8) - 1);
    assert!(medalla(&e.ficha(bot), Medalla::Leal) == (0, 0) && mc::hechos(&e.n, "mercenarios.medalla").is_empty());
    e.n.avanzar_hasta(t0 + duracion(bronce as u8));
    let f = e.ficha(bot);
    assert_eq!((medalla(&f, Medalla::Leal), f.renombre), ((bronce, 1), d.renombre.grado_medalla[0]));
    assert_eq!(medallas_dadas(&e.n), vec![(bot, "leal".to_owned(), 1)]);

    e.n.avanzar_hasta(t0 + Instante::from(plata) * duracion(1));
    let f = e.ficha(bot);
    assert_eq!((medalla(&f, Medalla::Leal), f.renombre), ((plata, 2), d.renombre.grado_medalla[0] + d.renombre.grado_medalla[1]));
    assert_eq!(medallas_dadas(&e.n), vec![(bot, "leal".to_owned(), 1), (bot, "leal".to_owned(), 2)]);
}

#[test]
fn un_permanente_despedido_y_vuelto_a_firmar_no_cuenta_los_dias_del_contrato_anterior() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (bot, rey) = (e.bot("bot-1"), e.rey);
    e.permanente(bot);
    let primero = firmado_en(&e, bot);
    let siete = duracion(7);
    e.n.avanzar_hasta(primero + duracion(2));
    e.despide(rey, bot);
    e.n.avanzar_hasta(primero + duracion(2) + e.datos().espera_recontrato);
    mc::espera_a_que_se_ofrezca(&mut e.n, bot);
    e.permanente(bot);
    let segundo = firmado_en(&e, bot);
    e.n.avanzar_hasta(primero + siete + 1);
    assert_eq!(medalla(&e.ficha(bot), Medalla::Leal), (0, 0));
    e.n.avanzar_hasta(segundo + siete);
    assert_eq!(medalla(&e.ficha(bot), Medalla::Leal), (7, 1));
    assert_eq!(medallas_dadas(&e.n), vec![(bot, "leal".to_owned(), 1)]);
}

fn hermana(e: &mut E, m: &M) -> u64 {
    mc::ok(&mut e.n, "admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
    let sitio = sitio_rico(&e.n, &m.0, 0, 1);
    fundar(&mut e.n, "fundador-2", 1, sitio)
}

fn caravana_para_comerciar(e: &mut E) -> u64 {
    let (plaza, ajena) = (e.plaza, e.ajena);
    for p in [plaza, ajena] {
        mc::ok(&mut e.n, "admin", Comando::DarRecursos { asentamiento: p, recurso: Recurso::Madera, cantidad: 350_000 });
        mc::ok(&mut e.n, "admin", Comando::AnadirEdificio { asentamiento: p, tipo: Tipo::Mercado });
    }
    e.n.avanzar_hasta(e.n.ahora() + 9 * HORA);
    for recurso in [Recurso::Cobre, Recurso::Madera] {
        let _ = mc::dar(&mut e.n, "admin", Comando::DarRecursos { asentamiento: plaza, recurso, cantidad: 100_000 });
    }
    let k = mc::ok(&mut e.n, "admin", Comando::CrearCaravana { asentamiento: plaza }).creadas[0];
    mc::ok(&mut e.n, "admin", Comando::ReservarCaravana { caravana: k, reservada: true });
    mc::ok(&mut e.n, "admin", Comando::AnadirCarro { caravana: k, tipo: TipoCarro::Basico });
    mc::ok(&mut e.n, "admin", Comando::AnadirAnimal { caravana: k, carro: 0, animal: Animal::Buey });
    mc::ok(&mut e.n, "admin", Comando::TerminarCaravana { caravana: k });
    k
}

#[test]
fn una_caravana_que_llega_sin_batalla_no_da_renombre_y_cuenta_buen_camino_a_quien_la_guarda_con_su_orden() {
    let m = con_mundo!();
    for cambia_de_orden in [false, true] {
        let mut e = E::nuevo(m);
        let (rey, plaza) = (e.rey, e.plaza);
        let hermana = hermana(&mut e, m);
        let k = caravana_para_comerciar(&mut e);
        let bot = e.bot("bot-1");
        e.contrata(rey, bot, Trabajo::Temporal, 7); e.ordena(rey, bot, TipoOrden::Guardar, Objetivo::Caravana(k));
        mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: bot, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
        mc::ok(&mut e.n, "admin", Comando::ColocarHeroe { heroe: bot, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
        let milicia = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 20 }).creadas[0];
        mc::ok(&mut e.n, "admin", Comando::LlevarCaravanaAlTaller { caravana: k });
        mc::ok(&mut e.n, "admin", Comando::AsignarEscolta { caravana: k, heroe: bot, escuadras: vec![milicia] });
        mc::ok(&mut e.n, "admin", Comando::TerminarCaravana { caravana: k });
        if cambia_de_orden {
            e.ordena(rey, bot, TipoOrden::Guardar, Objetivo::Plaza(plaza));
        }
        let (d, antes) = (e.datos(), e.del_contrato(bot));
        assert_eq!(antes, d.plazo(7).unwrap().renombre);

        mc::ok(&mut e.n, "admin", Comando::PrepararCaravana { caravana: k, destino: hermana, carga: vec![(Recurso::Cobre, 10_000)], salir_en: None, escolta: None });
        let sale = e.n.ahora() + 2 * MIN;
        e.n.avanzar_hasta(sale);
        let llegada = e.n.caravana(k).and_then(|c| c.plan.as_ref()?.fin()).expect("sale y viaja");
        e.n.avanzar_hasta(llegada - 1);
        assert_eq!(e.del_contrato(bot), antes, "mientras viaja no ha ganado nada");
        e.n.avanzar_hasta(llegada);
        assert_ne!(e.n.caravana(k).map(|c| c.estado), Some(EstadoCaravana::EnTransito), "la caravana llegó");

        let f = e.ficha(bot);
        if cambia_de_orden {
            assert_eq!((e.del_contrato(bot), f.contadores.is_empty(), f.renombre), (antes, true, 0), "ya no la guardaba");
        } else {
            assert_eq!((e.del_contrato(bot), medalla(&f, Medalla::BuenCamino), f.renombre), (antes, (1, 0), 0));
        }
    }
}

fn convocatoria_de_capi(e: &mut E) -> (u64, u64) {
    let lider = mc::heroe_en(&mut e.n, "capi", 0, Controlador::Humano);
    mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: lider, faccion: Some(1) });
    let escuadra = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: lider, tropa: Tropa::MiliciaLanceros, cantidad: 10 }).creadas[0];
    let convocatoria = mc::ok(&mut e.n, "capi", Comando::ConvocarEjercito { heroe: lider, escuadras: vec![escuadra], carga: vec![], politica: Politica::Aceptar }).creadas[0];
    (lider, convocatoria)
}


#[test]
fn cancelar_una_convocatoria_cuenta_campana_a_quien_la_acompanaba_desde_dentro_y_a_nadie_mas() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let rey = e.rey;
    let (lider, convocatoria) = convocatoria_de_capi(&mut e);
    let (dentro, fuera, salio) = (e.bot("bot-1"), e.bot("bot-2"), e.bot("bot-3"));
    for b in [dentro, fuera, salio] {
        e.contrata(rey, b, Trabajo::Temporal, 7); e.ordena(rey, b, TipoOrden::Unirse, Objetivo::Convocatoria(convocatoria));
    }
    let plaza = e.plaza;
    for b in [salio, fuera] {
        e.ordena(rey, b, TipoOrden::Guardar, Objetivo::Plaza(plaza));
    }
    for b in [salio, fuera] {
        mc::ok(&mut e.n, "admin", Comando::SepararseDeConvocatoria { heroe: b });
    }
    assert!(medallas_dadas(&e.n).is_empty());

    mc::ok(&mut e.n, "capi", Comando::CancelarConvocatoria { heroe: lider });
    assert!(e.n.convocatoria(convocatoria).is_none());
    let d = e.datos();
    let (f, otros) = (e.ficha(dentro), [e.ficha(fuera), e.ficha(salio)]);
    assert_eq!((medalla(&f, Medalla::Campana), f.renombre), ((1, 1), d.renombre.grado_medalla[0]));
    assert!(otros.iter().all(|f| medalla(f, Medalla::Campana) == (0, 0) && f.renombre == 0), "{otros:?}");
    assert_eq!(medallas_dadas(&e.n), vec![(dentro, "campana".to_owned(), 1)]);
}

#[test]
fn disolverse_un_ejercito_cuenta_campana_al_mercenario_que_lo_acompano_hasta_el_final() {
    const SALE_A_LOS: i64 = 150_000;
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let rey = e.rey;
    let (lider, convocatoria) = convocatoria_de_capi(&mut e);
    let bot = e.bot("bot-1");
    e.contrata(rey, bot, Trabajo::Temporal, 7); e.ordena(rey, bot, TipoOrden::Unirse, Objetivo::Convocatoria(convocatoria));
    let ejercito = mc::ok(&mut e.n, "capi", Comando::PartirConvocatoria { heroe: lider, caravana_fundacion: None, caravanas: vec![] }).creadas[0];
    assert_eq!(mc::contrato(&e.n, bot).and_then(|c| c.orden).map(|o| o.objetivo), Some(Objetivo::Ejercito(ejercito)));

    let t = e.n.ahora();
    mc::ok(&mut e.n, "capi", Comando::Desconectarse { heroe: lider });
    e.n.avanzar_hasta(t + SALE_A_LOS);
    assert!(e.n.ejercito(ejercito).is_some_and(|x| x.columna.participa(bot) && !x.columna.participa(lider)));
    assert_eq!(medalla(&e.ficha(bot), Medalla::Campana), (0, 0));

    mc::ok(&mut e.n, "admin", Comando::Desconectarse { heroe: bot });
    e.n.avanzar_hasta(t + 2 * SALE_A_LOS);
    assert!(e.n.ejercito(ejercito).is_none(), "se disolvió");
    assert_eq!(mc::contrato(&e.n, bot).unwrap().orden, None, "al disolverse el ejército, la orden de unirse se acaba");
    assert_eq!(medalla(&e.ficha(bot), Medalla::Campana), (1, 1));
    assert_eq!(medallas_dadas(&e.n), vec![(bot, "campana".to_owned(), 1)]);
}

#[test]
fn desarmar_un_ejercito_a_la_puerta_de_un_lugar_cuenta_campana_a_quien_lo_acompano_y_no_a_quien_salio_antes() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let rey = e.rey;
    let (lider, convocatoria) = convocatoria_de_capi(&mut e);
    let (bot, otro) = (e.bot("bot-1"), e.bot("bot-2"));
    for b in [bot, otro] {
        e.contrata(rey, b, Trabajo::Temporal, 7); e.ordena(rey, b, TipoOrden::Unirse, Objetivo::Convocatoria(convocatoria));
    }
    let ejercito = mc::ok(&mut e.n, "capi", Comando::PartirConvocatoria { heroe: lider, caravana_fundacion: None, caravanas: vec![] }).creadas[0];
    let plaza = e.plaza;
    e.ordena(rey, otro, TipoOrden::Guardar, Objetivo::Plaza(plaza));

    mc::ok(&mut e.n, "capi", Comando::EntrarEnCampamento { campamento: 0, heroe: lider });
    assert_eq!(medalla(&e.ficha(bot), Medalla::Campana), (1, 1));
    assert_eq!(medalla(&e.ficha(otro), Medalla::Campana), (0, 0));
    assert_eq!(medallas_dadas(&e.n), vec![(bot, "campana".to_owned(), 1)]);
    assert!(e.n.ejercito(ejercito).is_none_or(|x| !x.columna.participa(bot)), "se desarmó");
}

fn convoca_para_atacar(e: &mut E, plazo: u8) -> (u64, u64) {
    let rey = e.rey;
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
    let bot = e.bot("bot-1");
    e.contrata(rey, bot, Trabajo::Temporal, plazo);
    let escuadra = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: completa(Tropa::MiliciaLanceros) }).creadas[0];
    let convocatoria = mc::ok(&mut e.n, "admin", Comando::ConvocarEjercito { heroe: bot, escuadras: vec![escuadra], carga: vec![], politica: Politica::Aceptar }).creadas[0];
    assert!(e.n.convocatoria(convocatoria).is_some_and(|c| c.lider == bot));
    (bot, convocatoria)
}

#[test]
fn si_acaba_el_contrato_de_quien_lidera_una_convocatoria_esta_se_cancela_y_quien_iba_en_ella_cuenta_campana() {
    let m = con_mundo!();
    for despido in [true, false] {
        let mut e = E::nuevo(m);
        let rey = e.rey;
        let (lider, convocatoria) = convoca_para_atacar(&mut e, 3);
        let acompanante = e.bot("bot-2");
        e.contrata(rey, acompanante, Trabajo::Temporal, 7); e.ordena(rey, acompanante, TipoOrden::Unirse, Objetivo::Convocatoria(convocatoria));
        assert_eq!(e.n.convocatoria(convocatoria).map(|c| c.integrantes.len()), Some(2));

        if despido {
            e.despide(rey, lider);
        } else {
            e.hasta_el_fin(lider);
        }
        assert!(mc::contrato(&e.n, lider).is_none());
        assert!(e.n.convocatoria(convocatoria).is_none(), "despido {despido}: la convocatoria se cancela con su Líder");
        let h = mc::hechos(&e.n, "convocatoria.cancelada");
        assert_eq!((h.len(), h[0].dato("convocatoria"), h[0].dato("lider")), (1, Some(convocatoria as i64), Some(lider as i64)));
        assert!(mc::contrato(&e.n, acompanante).is_some());
        assert_eq!(medalla(&e.ficha(acompanante), Medalla::Campana), (1, 1), "despido {despido}");
        assert_eq!(medalla(&e.ficha(lider), Medalla::Campana), (0, 0));
    }
}

#[test]
fn si_acaba_el_contrato_de_quien_iba_en_una_convocatoria_solo_se_separa_de_ella() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let rey = e.rey;
    let (lider, convocatoria) = convocatoria_de_capi(&mut e);
    let bot = e.bot("bot-1");
    e.contrata(rey, bot, Trabajo::Temporal, 7); e.ordena(rey, bot, TipoOrden::Unirse, Objetivo::Convocatoria(convocatoria));
    e.despide(rey, bot);
    assert!(e.n.convocatoria(convocatoria).is_some_and(|c| c.lider == lider && c.integrantes.iter().all(|i| i.heroe != bot)));
    assert!(mc::hechos(&e.n, "convocatoria.cancelada").is_empty());
    assert_eq!(medalla(&e.ficha(bot), Medalla::Campana), (0, 0));
}

fn msg(n: &mut Nucleo, t: Instante, id: &str, comando: Comando) -> Respuesta {
    n.aplicar_en(t, Peticion::de_servidor_de_batalla("srv", id, comando))
}

fn asignacion(revision: u32, humanos: &[u64]) -> Asignacion {
    Asignacion {
        intento: "a1".into(),
        servidor: "ignorado: lo pone el actor".into(),
        revision,
        instancia: Instancia { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() },
        tokens: humanos.iter().map(|&heroe| Token { heroe, token: format!("t{heroe}"), expira_en: 9_999_999 }).collect(),
    }
}

fn resultado(n: &Nucleo, id: u64, ganador: Lado) -> ResultadoDeBatalla {
    let b = n.batalla(id).unwrap();
    ResultadoDeBatalla {
        resultado_id: format!("res-{id}"),
        revision: b.ticket.revision,
        intento: "a1".into(),
        inicio: 1_000,
        fin: 61_000,
        ganador,
        razon: Razon::ObjetivosCapturados,
        objetivos: comun::objetivos_de_batalla(b, ganador),
        por_escuadra: b
            .escuadras_de()
            .map(|e| {
                let m = 2.min(e.efectivos);
                ResultadoEscuadra { escuadra: e.id, desplegados: e.efectivos, supervivientes_al_cierre: e.efectivos - m, muertos: m }
            })
            .collect(),
        por_heroe: b.heroes_que_combaten().map(|h| ResultadoHeroe { heroe: h, participo: true, sobrevivio_al_cierre: true, derrotado: None }).collect(),
        version_servidor: "v1".into(),
        carros_perdidos: vec![],
        empate: false,
    }
}

#[test]
fn quien_guarda_una_caravana_adjunta_al_ejercito_en_que_va_y_gana_cuando_le_atacan_cobra_la_victoria_si_entra_sano_aunque_caiga() {
    let m = con_mundo!();
    for (unity, herido, cae) in [(false, false, false), (true, false, false), (false, true, false), (true, false, true)] {
        let mut _registro = None;
        let mut e = E::sobre(m, mc::nucleo_con(m, |r| r.batallas_en_unity = unity));
        mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
        let rey = e.rey;
        let k = caravana_para_comerciar(&mut e);
        let (lider, convocatoria) = convocatoria_de_capi(&mut e);
        let bot = e.bot("bot-1");
        let fuertes = [Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto, Tropa::MiliciaLanceros];
        for &t in &fuertes {
            mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: t, cantidad: completa(t) });
        }
        e.contrata(rey, bot, Trabajo::Temporal, 3); e.ordena(rey, bot, TipoOrden::Unirse, Objetivo::Convocatoria(convocatoria));
        let columna = mc::ok(&mut e.n, "capi", Comando::PartirConvocatoria { heroe: lider, caravana_fundacion: None, caravanas: vec![] }).creadas[0];
        mc::ok(&mut e.n, "rey", Comando::OrdenarMercenario { heroe: rey, mercenarios: vec![bot], tipo: TipoOrden::Guardar, objetivo: Objetivo::Caravana(k) });
        mc::ok(&mut e.n, "admin", Comando::AdjuntarCaravana { caravana: k, ejercito: columna });
        let donde = claro(&e, m);
        mc::ok(&mut e.n, "capi", Comando::MarcharA { ejercito: columna, destino: donde });
        let llegada = e.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
        e.n.avanzar_hasta(llegada);
        let donde = e.n.ejercito(columna).unwrap().posicion_en(llegada);
        let ejercito = e.n.crear_ejercito(e.n.ahora(), "beto", 2, Punto::new(donde.x + 1_000, donde.y), 500, 100_000).unwrap();
        let rival = e.n.ejercito(ejercito).unwrap().columna.lider;
        mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: rival, tropa: Tropa::MiliciaLanceros, cantidad: 10 });
        mc::ok(&mut e.n, "admin", Comando::FijarControlador { heroe: rival, controlador: Controlador::Humano });
        if herido {
            let (n, dir) = mc::retocado(m, &e.n, |s| s.militar.heroes.get_mut(&bot).unwrap().heroe.herido_hasta = Some(Instante::MAX));
            (e.n, _registro) = (n, Some(dir));
        }
        let (d, antes) = (e.datos(), e.del_contrato(bot));
        assert_eq!(mc::contrato(&e.n, bot).and_then(|c| c.orden).map(|o| (o.tipo, o.objetivo)), Some((TipoOrden::Guardar, Objetivo::Caravana(k))));
        mc::ok(&mut e.n, "beto", Comando::Atacar { heroe: rival, objetivo: ObjetivoAtaque::Ejercito(columna), declara_guerra: false });
        if unity {
            let id = e.n.batallas().next().expect("se abrió una batalla").id;
            let t = e.n.ahora() + MIN;
            let revision = e.n.batalla(id).unwrap().ticket.revision;
            assert!(msg(&mut e.n, t, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion(revision, &[rival]) }).aceptada());
            assert!(msg(&mut e.n, t, "in", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }).aceptada());
            let base = resultado(&e.n, id, Lado::Defensor);
            let por_heroe = base.por_heroe.iter().map(|h| ResultadoHeroe { derrotado: (cae && h.heroe == bot).then_some(true), ..h.clone() }).collect();
            let res = ResultadoDeBatalla { por_heroe, ..base };
            assert!(msg(&mut e.n, t + MIN, "res", Comando::AplicarResultado { batalla: id, resultado: res }).aceptada());
        }
        assert!(e.n.heroe_herido(rival), "con Unity: {unity}; ganó el ejército que escolta");
        assert_eq!(e.n.heroe_herido(bot), herido || cae);
        let ganado = if herido { 0 } else { d.renombre.victoria };
        assert_eq!((e.ficha(bot).renombre, e.del_contrato(bot), medalla(&e.ficha(bot), Medalla::Muralla)), (ganado, antes, (1, 0)), "con Unity: {unity}, herido: {herido}");
    }
}

#[test]
fn con_unity_la_escolta_cedida_que_defiende_su_caravana_cobra_la_victoria_y_un_empate_no_da_nada() {
    let m = con_mundo!();
    for empate in [false, true] {
        let mut e = E::sobre(m, mc::nucleo_con(m, |r| r.batallas_en_unity = true));
        mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
        let (rey, plaza) = (e.rey, e.plaza);
        let hermana = hermana(&mut e, m);
        let k = caravana_para_comerciar(&mut e);
        let bot = e.bot("bot-1");
        e.contrata(rey, bot, Trabajo::Temporal, 7); e.ordena(rey, bot, TipoOrden::Guardar, Objetivo::Caravana(k));
        mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: bot, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
        mc::ok(&mut e.n, "admin", Comando::ColocarHeroe { heroe: bot, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
        let milicia = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 20 }).creadas[0];
        mc::ok(&mut e.n, "admin", Comando::LlevarCaravanaAlTaller { caravana: k });
        mc::ok(&mut e.n, "admin", Comando::AsignarEscolta { caravana: k, heroe: bot, escuadras: vec![milicia] });
        mc::ok(&mut e.n, "admin", Comando::TerminarCaravana { caravana: k });
        mc::ok(&mut e.n, "admin", Comando::PrepararCaravana { caravana: k, destino: hermana, carga: vec![(Recurso::Cobre, 10_000)], salir_en: None, escolta: None });
        let sale = e.n.ahora() + 2 * MIN;
        e.n.avanzar_hasta(sale + 30 * MIN);
        let donde = e.n.caravana(k).and_then(|c| c.plan.as_ref()?.posicion_en(e.n.ahora())).expect("viaja");
        let ejercito = e.n.crear_ejercito(e.n.ahora(), "beto", 2, donde, 500, 100_000).unwrap();
        let rival = e.n.ejercito(ejercito).unwrap().columna.lider;
        mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: rival, tropa: Tropa::MiliciaLanceros, cantidad: 10 });
        mc::ok(&mut e.n, "admin", Comando::FijarControlador { heroe: rival, controlador: Controlador::Humano });
        let (d, antes) = (e.datos(), e.del_contrato(bot));
        mc::ok(&mut e.n, "beto", Comando::Atacar { heroe: rival, objetivo: ObjetivoAtaque::Caravana(k), declara_guerra: false });
        let id = e.n.batallas().next().expect("se abrió una batalla").id;
        let t = e.n.ahora() + MIN;
        let revision = e.n.batalla(id).unwrap().ticket.revision;
        assert!(msg(&mut e.n, t, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion(revision, &[rival]) }).aceptada());
        assert!(msg(&mut e.n, t, "in", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }).aceptada());
        let base = resultado(&e.n, id, Lado::Defensor);
        let res = ResultadoDeBatalla { empate, razon: if empate { Razon::TiempoAgotado } else { base.razon }, ..base };
        assert!(msg(&mut e.n, t + MIN, "res", Comando::AplicarResultado { batalla: id, resultado: res }).aceptada());
        let ganado = if empate { 0 } else { d.renombre.victoria };
        assert_eq!((e.ficha(bot).renombre, e.del_contrato(bot), medalla(&e.ficha(bot), Medalla::Muralla)), (ganado, antes, (1, 0)), "empate: {empate}");
    }
}

fn guarnicion_ausente(e: &mut E, m: &M, tropas: [Tropa; 2]) -> (u64, tempfile::TempDir) {
    let (bot, plaza) = (e.bot("bot-1"), e.plaza);
    e.permanente(bot);
    for tropa in tropas {
        mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa, cantidad: completa(tropa) });
    }
    let (n, dir) = mc::retocado(m, &e.n, |s| s.militar.heroes.get_mut(&bot).unwrap().heroe.escuadras.iter_mut().for_each(|x| x.en_guarnicion = true));
    e.n = n;
    assert_eq!(e.n.heroe(bot).unwrap().heroe.escuadras.iter().filter(|x| x.en_guarnicion).count(), 2);
    assert_ne!(e.n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Asentamiento(plaza as u32), "no está allí");
    (bot, dir)
}

#[test]
fn la_guarnicion_de_un_mercenario_ausente_que_gana_le_cobra_la_victoria_una_vez_y_solo_renombre() {
    let m = con_mundo!();
    let fuertes = [Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto, Tropa::MiliciaLanceros];
    for (unity, resiste) in [(false, true), (true, true), (false, false), (true, false)] {
        let mut e = E::sobre(m, mc::nucleo_con(m, |r| r.batallas_en_unity = unity));
        let (plaza, d) = (e.plaza, e.datos());
        e.n.avanzar_hasta(e.n.protegida_hasta(plaza).expect("la fundación la protege"));
        let (bot, _registro) = guarnicion_ausente(&mut e, m, [Tropa::MiliciaLanceros; 2]);
        mc::ok(&mut e.n, "admin", Comando::DarRecursos { asentamiento: plaza, recurso: Recurso::Trigo, cantidad: 500_000 });
        let antes = e.n.heroe(bot).unwrap().heroe.clone();
        let ataque: &[Tropa] = if resiste { &[Tropa::MiliciaLanceros] } else { &fuertes };
        if unity {
            let pos = e.n.estado().asentamientos[&plaza].posicion;
            let atacante = e.n.crear_ejercito(e.n.ahora(), "otro", 2, Punto::new(pos.x + 1_000, pos.y), 500, 350_000).unwrap();
            let lider = e.n.ejercito(atacante).unwrap().columna.lider;
            for &tropa in ataque {
                mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: lider, tropa, cantidad: completa(tropa) });
            }
            mc::ok(&mut e.n, "admin", Comando::FijarControlador { heroe: lider, controlador: Controlador::Humano });
            mc::ok(&mut e.n, "otro", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Asentamiento(plaza), declara_guerra: true });
            let id = e.n.batallas().next().expect("un asedio convoca").id;
            let empieza = e.n.batalla(id).unwrap().convocatoria_hasta.unwrap();
            e.n.avanzar_hasta(empieza);
            let t = empieza + MIN;
            let revision = e.n.batalla(id).unwrap().ticket.revision;
            assert!(msg(&mut e.n, t, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion(revision, &[lider]) }).aceptada());
            assert!(msg(&mut e.n, t, "in", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }).aceptada());
            let res = resultado(&e.n, id, if resiste { Lado::Defensor } else { Lado::Atacante });
            assert!(msg(&mut e.n, t + MIN, "res", Comando::AplicarResultado { batalla: id, resultado: res }).aceptada());
        } else {
            asediar_la_plaza(&mut e, ataque);
            assert_eq!(e.n.estado().asentamientos[&plaza].faccion == 1, resiste);
        }
        let f = e.ficha(bot);
        let ganado = if resiste { d.renombre.victoria } else { 0 };
        assert_eq!((f.renombre, f.contadores.is_empty()), (ganado, true), "con Unity: {unity}, resiste: {resiste}");
        let h = &e.n.heroe(bot).unwrap().heroe;
        assert_eq!((h.herido_hasta, h.experiencia), (antes.herido_hasta, antes.experiencia));
    }
}

#[test]
fn un_levantamiento_sofocado_solo_por_la_guarnicion_cobra_la_victoria_al_mercenario_ausente() {
    let m = con_mundo!();
    for unity in [false, true] {
        let mut e = E::sobre(m, mc::nucleo_con(m, |r| r.batallas_en_unity = unity));
        let (plaza, d) = (e.plaza, e.datos());
        let (bot, _registro) = guarnicion_ausente(&mut e, m, [Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
        let (n, _plaza_llena) = mc::retocado(m, &e.n, |s| s.asentamientos.get_mut(&plaza).unwrap().economia.poblacion.pesants = 400);
        e.n = n;
        for recurso in asentamiento::recurso::TODOS {
            mc::dar(&mut e.n, "admin", Comando::PausarConsumo { asentamiento: plaza, recurso, pausado: true });
        }
        while e.n.estado().combate.levantamientos.get(&plaza).is_none_or(|l| l.batalla_en.is_none()) {
            e.n.avanzar_hasta(e.n.ahora() + HORA);
            assert!(e.n.ahora() < 72 * HORA, "no se convoca: {:?}", e.n.economia(plaza).unwrap().orden);
        }
        for recurso in asentamiento::recurso::TODOS {
            mc::dar(&mut e.n, "admin", Comando::PausarConsumo { asentamiento: plaza, recurso, pausado: false });
        }
        mc::ok(&mut e.n, "admin", Comando::DarRecursos { asentamiento: plaza, recurso: Recurso::Trigo, cantidad: 500_000 });
        let (n, _guarnicion_completa) = mc::retocado(m, &e.n, |s| s.militar.heroes.get_mut(&bot).unwrap().heroe.escuadras.iter_mut().for_each(|x| x.cantidad = completa(x.tropa)));
        e.n = n;
        let en = e.n.estado().combate.levantamientos[&plaza].batalla_en.unwrap();
        assert_eq!(e.ficha(bot).renombre, 0);
        e.n.avanzar_hasta(en + HORA);
        assert_eq!(mc::hechos(&e.n, "orden.levantamiento_sofocado").len(), 1, "con Unity: {unity}");
        assert_eq!(e.ficha(bot).renombre, d.renombre.victoria, "con Unity: {unity}");
    }
}
