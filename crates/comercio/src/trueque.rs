//! El trueque (Comercio_Caravanas §4): el acuerdo y su máquina de estados
//! `propuesto → activo → cumplido | expirado`, o `propuesto → rechazado`. Reglas puras; la autorización por cargo (Tesorero o
//! Gobernador, residente y dentro) la decide quien llama y llega como un booleano.

use crate::datos::{Reglas, ReglasTrueque};
use crate::reputacion::Suceso;
use crate::tipos::{AcuerdoId, AsentamientoId, Carga, FaccionId, Lado};
use asentamiento::datos::{razon, UNO};
use asentamiento::Recurso;
use base::{Instante, Mil};

/// Tope de la cantidad de una línea de trueque y de una orden de mercado (regla del autor del 2026-11-29): lo más que puede llevar de una vez
/// la flota de un asentamiento, redondeado hacia arriba. El cupo de carros es de la flota entera: 18 del Mercado de nivel 3 + 22 del Albergue
/// de caravanas de nivel 3 = 40 carros; el más grande es el reforzado (800 u.) con buey (`factorCarga` 1), y «Carga Ampliada» lo multiplica
/// por 1,5: 40 × 800 × 1,5 = 48.000 u. Se cierra en 50.000 u. Sin tope, una suma de líneas desborda el `i64` y tumba el núcleo.
pub const TOPE_CANTIDAD: Mil = 50_000 * base::UNIDAD;

/// Una línea de un lado: un recurso con lo pactado y lo ya entregado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Linea {
    pub recurso: Recurso,
    pub cantidad_total: Mil,
    pub cantidad_entregada: Mil,
}

impl Linea {
    pub fn nueva(recurso: Recurso, cantidad_total: Mil) -> Self {
        Self { recurso, cantidad_total, cantidad_entregada: 0 }
    }

    /// ¿Saldada? Entregada entera. (La regla del 2026-10-19 que daba por saldada una línea a la que faltaba menos de una unidad se retiró el
    /// 2026-10-24, EE-6: con la economía entera lo pactado y lo entregado son unidades enteras.)
    pub fn saldada(&self) -> bool {
        self.cantidad_entregada >= self.cantidad_total
    }

    /// Lo que falta por entregar (nunca negativo).
    pub fn faltante(&self) -> Mil {
        (self.cantidad_total - self.cantidad_entregada).max(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoTrueque {
    Propuesto,
    Activo,
    Cumplido,
    Expirado,
    Rechazado,
    /// Quien lo propuso lo retiró antes de que lo aceptaran (2026-12-12).
    Retirado,
}

impl EstadoTrueque {
    pub fn terminado(self) -> bool {
        matches!(self, EstadoTrueque::Cumplido | EstadoTrueque::Expirado | EstadoTrueque::Rechazado | EstadoTrueque::Retirado)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorTrueque {
    /// Los dos lados son el mismo asentamiento.
    MismoAsentamiento,
    /// Un lado sin ninguna línea.
    LadoVacio,
    /// Una cantidad ≤ 0.
    CantidadNoPositiva,
    /// Una cantidad por encima de [`TOPE_CANTIDAD`].
    CantidadExcesiva,
    /// Un lado repite recurso (se suman en una sola línea).
    RecursoRepetido,
    /// El actor no es Tesorero ni Gobernador del asentamiento que le toca (residente y dentro).
    NoAutorizado,
    /// Solo se contesta una propuesta, y una sola vez.
    NoEstaPropuesto,
    /// El plazo para contestar ya venció (la caducidad la cierra a continuación).
    PropuestaVencida,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcuerdoTrueque {
    pub id: AcuerdoId,
    pub a: AsentamientoId,
    pub b: AsentamientoId,
    pub lineas_a: Vec<Linea>,
    pub lineas_b: Vec<Linea>,
    pub creado_en: Instante,
    /// Instante de la aceptación; la urgencia del reparto se cuenta desde aquí (decidido el 2026-10-18).
    pub aceptado_en: Option<Instante>,
    /// Propuesto: plazo para contestar. Activo: plazo para cumplir, desde el sí.
    pub expira_en: Instante,
    pub estado: EstadoTrueque,
    /// El héroe que lo propuso: solo él lo retira (Víctor, 2026-12-12). `None` si lo puso el administrador.
    pub propuesto_por: Option<u64>,
}

/// Qué pasó cuando un acuerdo llegó a su `expira_en`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Vencimiento {
    /// Una propuesta sin contestar caduca sin penalizar a nadie.
    PropuestaCaducada,
    /// Un acuerdo activo venció: lo ya entregado no se devuelve; la reputación (solo entre Facciones distintas) baja en proporción a
    /// lo no entregado de cada lado.
    Incumplido { reputacion: Vec<(FaccionId, Suceso)> },
}

/// Lo que ocurre al saldarse el último abono.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cierre {
    pub entre_facciones: bool,
    /// `Σ cantidadTotal` por recurso, de los dos lados (lo que lee el mercado de mercenarios).
    pub intercambiado: Carga,
    /// `bonusTruequeCumplido` a cada Facción (solo entre Facciones distintas).
    pub reputacion: Vec<(FaccionId, Suceso)>,
    /// Facciones que ganan `NIVEL_FACCION.xp.truequeCumplido` (solo entre Facciones distintas).
    pub experiencia: Vec<FaccionId>,
    /// El acuerdo ya estaba `expirado` y un abono tardío lo saldó (rareza (a) de §15: se deja así).
    pub tras_vencer: bool,
}

fn validar(lineas: &[(Recurso, Mil)]) -> Result<Vec<Linea>, ErrorTrueque> {
    if lineas.is_empty() {
        return Err(ErrorTrueque::LadoVacio);
    }
    let mut vistos = Vec::new();
    for &(r, n) in lineas {
        if base::entero(n) <= 0 {
            return Err(ErrorTrueque::CantidadNoPositiva);
        }
        if n > TOPE_CANTIDAD {
            return Err(ErrorTrueque::CantidadExcesiva);
        }
        if vistos.contains(&r) {
            return Err(ErrorTrueque::RecursoRepetido);
        }
        vistos.push(r);
    }
    Ok(lineas.iter().map(|&(r, n)| Linea::nueva(r, base::entero(n))).collect())
}

impl AcuerdoTrueque {
    /// `proponerTrueque` (§4.1): A ≠ B y líneas válidas. No se mira Mercado, stock ni relación entre las Facciones. `puede_proponer` es
    /// la autorización del actor sobre A. Nace `propuesto` con `expira_en = ahora + plazo`.
    #[allow(clippy::too_many_arguments)]
    pub fn proponer(
        r: &ReglasTrueque,
        id: AcuerdoId,
        a: AsentamientoId,
        b: AsentamientoId,
        lineas_a: &[(Recurso, Mil)],
        lineas_b: &[(Recurso, Mil)],
        ahora: Instante,
        puede_proponer: bool,
    ) -> Result<Self, ErrorTrueque> {
        if a == b {
            return Err(ErrorTrueque::MismoAsentamiento);
        }
        let (la, lb) = (validar(lineas_a)?, validar(lineas_b)?);
        if !puede_proponer {
            return Err(ErrorTrueque::NoAutorizado);
        }
        Ok(Self { id, a, b, lineas_a: la, lineas_b: lb, creado_en: ahora, aceptado_en: None, expira_en: ahora + r.plazo, estado: EstadoTrueque::Propuesto, propuesto_por: None })
    }

    /// `aceptarTrueque` (§4.2): `activo`, y el plazo se **cuenta desde el sí**. Devuelve el nuevo `expira_en` (para agendar el evento).
    pub fn aceptar(&mut self, r: &ReglasTrueque, ahora: Instante, puede_contestar: bool) -> Result<Instante, ErrorTrueque> {
        self.comprobar_contestable(ahora, puede_contestar)?;
        self.estado = EstadoTrueque::Activo;
        self.aceptado_en = Some(ahora);
        self.expira_en = ahora + r.plazo;
        Ok(self.expira_en)
    }

    /// `rechazarTrueque`: queda `rechazado` (no se borra).
    pub fn rechazar(&mut self, ahora: Instante, puede_contestar: bool) -> Result<(), ErrorTrueque> {
        self.comprobar_contestable(ahora, puede_contestar)?;
        self.estado = EstadoTrueque::Rechazado;
        Ok(())
    }

    /// `retirarTrueque` (2026-12-12): la plaza que lo propuso lo retira mientras sigue propuesto; queda `retirado` (no se borra). `puede_retirar`
    /// es la autorización del actor sobre A, la misma que para proponer.
    pub fn retirar(&mut self, ahora: Instante, puede_retirar: bool) -> Result<(), ErrorTrueque> {
        self.comprobar_contestable(ahora, puede_retirar)?;
        self.estado = EstadoTrueque::Retirado;
        Ok(())
    }

    fn comprobar_contestable(&self, ahora: Instante, puede_contestar: bool) -> Result<(), ErrorTrueque> {
        if self.estado != EstadoTrueque::Propuesto {
            return Err(ErrorTrueque::NoEstaPropuesto);
        }
        if !puede_contestar {
            return Err(ErrorTrueque::NoAutorizado);
        }
        // Lo que ya venció (`ahora >= expira_en`) no se acepta, aunque aún no se haya cerrado (el TypeScript lo cerraba en el paso del reparto; §4.2).
        if ahora >= self.expira_en {
            return Err(ErrorTrueque::PropuestaVencida);
        }
        Ok(())
    }

    pub fn lineas(&self, lado: Lado) -> &[Linea] {
        match lado {
            Lado::A => &self.lineas_a,
            Lado::B => &self.lineas_b,
        }
    }

    fn lineas_mut(&mut self, lado: Lado) -> &mut Vec<Linea> {
        match lado {
            Lado::A => &mut self.lineas_a,
            Lado::B => &mut self.lineas_b,
        }
    }

    /// Asentamiento del que sale el cargamento de `lado` (A sale de A hacia B; B al revés).
    pub fn origen_de(&self, lado: Lado) -> AsentamientoId {
        match lado {
            Lado::A => self.a,
            Lado::B => self.b,
        }
    }

    pub fn destino_de(&self, lado: Lado) -> AsentamientoId {
        self.origen_de(lado.otro())
    }

    /// Las líneas de `lado` a las que aún les falta algo, en el orden del acuerdo, con su faltante.
    pub fn pendiente(&self, lado: Lado) -> Vec<(Recurso, Mil)> {
        self.lineas(lado).iter().filter(|l| l.faltante() > 0).map(|l| (l.recurso, l.faltante())).collect()
    }

    /// ¿Todas las líneas de los dos lados saldadas?
    pub fn saldado(&self) -> bool {
        self.lineas_a.iter().chain(&self.lineas_b).all(Linea::saldada)
    }

    /// Fracción (ppm) de lo pactado en `lado` que no se entregó: `1 − Σ (total − faltante) / Σ total`, sumando cantidades de recursos
    /// distintos sin ponderar por precio. Línea a línea: lo que sobra en una no tapa lo que falta en otra (Comercio_Caravanas §4.3).
    pub fn fraccion_incumplida(&self, lado: Lado) -> i64 {
        let (total, cumplido) = self.lineas(lado).iter().fold((0, 0), |(t, c), l| (t + l.cantidad_total, c + l.cantidad_total - l.faltante()));
        if total <= 0 {
            return 0;
        }
        UNO - razon(cumplido, total)
    }

    /// Lo que se puede entregar a mano con una caravana adjunta (§4.5): por línea `min(lo que lleva, lo que falta)`. Vacío = error de
    /// entrega para quien llama.
    pub fn entregable(&self, lado: Lado, lleva: &Carga) -> Carga {
        let mut c = Carga::new();
        for l in self.lineas(lado) {
            let n = lleva.get(&l.recurso).copied().unwrap_or(0).min(l.faltante());
            if n > 0 {
                c.insert(l.recurso, n);
            }
        }
        c
    }

    /// El primer lado (A antes que B) que debe la Facción del ejército con líneas pendientes (`ladoPendienteParaEjercito`); solo con el
    /// trueque `activo`.
    pub fn lado_que_debe(&self, faccion: FaccionId, faccion_a: FaccionId, faccion_b: FaccionId) -> Option<Lado> {
        if self.estado != EstadoTrueque::Activo {
            return None;
        }
        [(Lado::A, faccion_a), (Lado::B, faccion_b)].into_iter().find(|&(l, f)| f == faccion && !self.pendiente(l).is_empty()).map(|(l, _)| l)
    }

    /// El instante en que hay que mirar este acuerdo (propuesto o activo); los terminados no caducan.
    pub fn proxima_caducidad(&self) -> Option<Instante> {
        matches!(self.estado, EstadoTrueque::Propuesto | EstadoTrueque::Activo).then_some(self.expira_en)
    }

    /// Al llegar a `expira_en` (§4.3 pasos 1 y 3): la propuesta caduca sin penalizar; el acuerdo activo vence y cada lado con
    /// `fraccionIncumplida > 0` recibe `penalizacionTruequeIncumplido × fracción` **si las Facciones son distintas**. `None` si aún no vence.
    pub fn vencer(&mut self, ahora: Instante, facciones: (FaccionId, FaccionId)) -> Option<Vencimiento> {
        if ahora < self.expira_en {
            return None;
        }
        match self.estado {
            EstadoTrueque::Propuesto => {
                self.estado = EstadoTrueque::Expirado;
                Some(Vencimiento::PropuestaCaducada)
            }
            EstadoTrueque::Activo => {
                self.estado = EstadoTrueque::Expirado;
                let mut reputacion = Vec::new();
                if facciones.0 != facciones.1 {
                    for (lado, f) in [(Lado::A, facciones.0), (Lado::B, facciones.1)] {
                        let fraccion = self.fraccion_incumplida(lado);
                        if fraccion > 0 {
                            reputacion.push((f, Suceso::TruequeIncumplido { fraccion }));
                        }
                    }
                }
                Some(Vencimiento::Incumplido { reputacion })
            }
            _ => None,
        }
    }

    /// Cancela el acuerdo por la ruina de una de las dos plazas o por la conquista de una (§10): `expirado` **sin penalizar a nadie**.
    /// Devuelve `true` si estaba vivo (`propuesto` o `activo`).
    pub fn cancelar_por_plaza(&mut self) -> bool {
        let vivo = matches!(self.estado, EstadoTrueque::Propuesto | EstadoTrueque::Activo);
        if vivo {
            self.estado = EstadoTrueque::Expirado;
        }
        vivo
    }

    /// `aplicarEntregaATrueque` (§4.4): abona lo que la caravana **llevaba al llegar** (tras los peajes) a las líneas del `lado` de su
    /// recurso; lo que ninguna línea pide no suma. No mira el estado salvo para no reabrir lo cerrado: un `activo` o un `expirado` que se
    /// salda pasa a `cumplido` (rareza (a) de §15, decisión del 2026-10-11) y reparte la recompensa aunque ya se hubiera penalizado.
    pub fn abonar(&mut self, lado: Lado, carga: &Carga, facciones: (FaccionId, FaccionId)) -> Option<Cierre> {
        // Lo cumplido no se reabre ni vuelve a anunciar su cierre (el TypeScript lo reemitía; Comercio_Caravanas §15).
        if !matches!(self.estado, EstadoTrueque::Activo | EstadoTrueque::Expirado) {
            return None;
        }
        for l in self.lineas_mut(lado) {
            if let Some(&n) = carga.get(&l.recurso) {
                l.cantidad_entregada += n.max(0);
            }
        }
        if !self.saldado() {
            return None;
        }
        let tras_vencer = self.estado == EstadoTrueque::Expirado;
        self.estado = EstadoTrueque::Cumplido;
        let mut intercambiado = Carga::new();
        for l in self.lineas_a.iter().chain(&self.lineas_b) {
            *intercambiado.entry(l.recurso).or_insert(0) += l.cantidad_total;
        }
        let entre_facciones = facciones.0 != facciones.1;
        let (reputacion, experiencia) = if entre_facciones {
            (vec![(facciones.0, Suceso::TruequeCumplido), (facciones.1, Suceso::TruequeCumplido)], vec![facciones.0, facciones.1])
        } else {
            (vec![], vec![])
        };
        Some(Cierre { entre_facciones, intercambiado, reputacion, experiencia, tras_vencer })
    }
}

/// `podarAcuerdosTerminados` (§4.7): quita el `cumplido`, `expirado` o `rechazado` con `ahora > expira_en + retención` que ninguna
/// caravana cite. Devuelve cuántos quitó (0 = el vector queda intacto).
pub fn podar(acuerdos: &mut Vec<AcuerdoTrueque>, r: &Reglas, ahora: Instante, citado: impl Fn(AcuerdoId) -> bool) -> usize {
    let antes = acuerdos.len();
    acuerdos.retain(|a| !(a.estado.terminado() && ahora > a.expira_en + r.trueque.retencion_terminados && !citado(a.id)));
    antes - acuerdos.len()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::PUNTO;
    use Recurso::*;

    const MIN: i64 = 60_000;

    fn reglas() -> Reglas {
        Reglas::cargar()
    }

    fn acuerdo(r: &Reglas) -> AcuerdoTrueque {
        AcuerdoTrueque::proponer(&r.trueque, 1, 10, 20, &[(Madera, 100_000), (Piedra, 50_000)], &[(Cobre, 30_000)], 1_000, true).unwrap()
    }

    #[test]
    fn proponer_valida_lados_cantidades_y_autorizacion() {
        let r = reglas();
        let p = |a, b, la: &[(Recurso, Mil)], lb: &[(Recurso, Mil)], aut| AcuerdoTrueque::proponer(&r.trueque, 1, a, b, la, lb, 0, aut);
        assert_eq!(p(1, 1, &[(Madera, 1_000)], &[(Piedra, 1_000)], true).unwrap_err(), ErrorTrueque::MismoAsentamiento);
        assert_eq!(p(1, 2, &[], &[(Piedra, 1_000)], true).unwrap_err(), ErrorTrueque::LadoVacio);
        assert_eq!(p(1, 2, &[(Madera, 1_000)], &[], true).unwrap_err(), ErrorTrueque::LadoVacio);
        assert_eq!(p(1, 2, &[(Madera, 0)], &[(Piedra, 1_000)], true).unwrap_err(), ErrorTrueque::CantidadNoPositiva);
        assert_eq!(p(1, 2, &[(Madera, 999)], &[(Piedra, 1_000)], true).unwrap_err(), ErrorTrueque::CantidadNoPositiva, "menos de una unidad entera es nada (C3b)");
        assert!(p(1, 2, &[(Madera, TOPE_CANTIDAD)], &[(Piedra, 1_000)], true).is_ok(), "el tope entra");
        assert_eq!(p(1, 2, &[(Madera, TOPE_CANTIDAD + 1_000)], &[(Piedra, 1_000)], true).unwrap_err(), ErrorTrueque::CantidadExcesiva);
        assert_eq!(p(1, 2, &[(Madera, 1_000)], &[(Piedra, 9_000_000_000_000_000_000), (Cobre, 9_000_000_000_000_000_000)], true).unwrap_err(), ErrorTrueque::CantidadExcesiva, "lo que desbordaba la suma");
        assert_eq!(p(1, 2, &[(Madera, 5_000), (Madera, 5_000)], &[(Piedra, 1_000)], true).unwrap_err(), ErrorTrueque::RecursoRepetido);
        assert_eq!(p(1, 2, &[(Madera, 5_000)], &[(Piedra, 1_000)], false).unwrap_err(), ErrorTrueque::NoAutorizado);
        assert!(p(1, 2, &[(Madera, 5_000)], &[(Madera, 5_000)], true).is_ok(), "el mismo recurso en lados distintos vale; el oro también");
        assert_eq!(p(1, 2, &[(Madera, 5_700)], &[(Piedra, 1_000)], true).unwrap().lineas_a[0].cantidad_total, 5_000, "lo pactado va en unidades enteras, hacia abajo");
        assert!(p(1, 2, &[(Oro, 5_000)], &[(Madera, 5_000)], true).is_ok());
    }

    #[test]
    fn nace_propuesto_con_plazo_de_un_dia() {
        let r = reglas();
        let a = acuerdo(&r);
        assert_eq!((a.estado, a.creado_en, a.aceptado_en), (EstadoTrueque::Propuesto, 1_000, None));
        assert_eq!(a.expira_en, 1_000 + 1440 * MIN);
        assert_eq!(a.proxima_caducidad(), Some(a.expira_en));
    }

    #[test]
    fn aceptar_cuenta_el_plazo_desde_el_si_y_guarda_aceptado_en() {
        let r = reglas();
        let mut a = acuerdo(&r);
        assert_eq!(a.aceptar(&r.trueque, 5_000, false), Err(ErrorTrueque::NoAutorizado));
        let al_filo = a.expira_en - MIN;
        assert_eq!(a.aceptar(&r.trueque, al_filo, true), Ok(al_filo + 1440 * MIN), "una propuesta contestada al filo nace con un día entero");
        assert_eq!((a.estado, a.aceptado_en), (EstadoTrueque::Activo, Some(al_filo)));
        assert_eq!(a.aceptar(&r.trueque, al_filo, true), Err(ErrorTrueque::NoEstaPropuesto), "se contesta una sola vez");
        assert_eq!(a.rechazar(al_filo, true), Err(ErrorTrueque::NoEstaPropuesto), "un activo no se retira");
    }

    #[test]
    fn rechazar_deja_el_acuerdo_y_una_propuesta_vencida_no_se_acepta() {
        let r = reglas();
        let mut a = acuerdo(&r);
        a.rechazar(2_000, true).unwrap();
        assert_eq!(a.estado, EstadoTrueque::Rechazado);
        assert_eq!(a.proxima_caducidad(), None);
        let mut b = acuerdo(&r);
        assert_eq!(b.aceptar(&r.trueque, b.expira_en, true), Err(ErrorTrueque::PropuestaVencida));
    }

    #[test]
    fn una_propuesta_sin_contestar_caduca_sin_penalizar() {
        let r = reglas();
        let mut a = acuerdo(&r);
        assert_eq!(a.vencer(a.expira_en - 1, (1, 2)), None);
        assert_eq!(a.vencer(a.expira_en, (1, 2)), Some(Vencimiento::PropuestaCaducada));
        assert_eq!(a.estado, EstadoTrueque::Expirado);
        assert_eq!(a.vencer(a.expira_en + 1, (1, 2)), None, "ya no vence otra vez");
    }

    #[test]
    fn vencer_penaliza_en_proporcion_a_lo_no_entregado_solo_entre_facciones() {
        let r = reglas();
        let mut a = acuerdo(&r);
        a.aceptar(&r.trueque, 2_000, true).unwrap();
        // Lado A: 100 de madera + 50 de piedra; entrega 100 de madera y 0 de piedra → falta 50/150 = 1/3. Lado B: nada → 100 %.
        let mut c = Carga::new();
        c.insert(Madera, 100_000);
        assert!(a.abonar(Lado::A, &c, (1, 2)).is_none());
        assert_eq!(a.fraccion_incumplida(Lado::A), 333_333);
        assert_eq!(a.fraccion_incumplida(Lado::B), UNO);
        let mut entre = a.clone();
        match entre.vencer(entre.expira_en, (1, 2)).unwrap() {
            Vencimiento::Incumplido { reputacion } => {
                let rr = &r.reputacion;
                assert_eq!(reputacion.len(), 2);
                assert_eq!(reputacion[0], (1, Suceso::TruequeIncumplido { fraccion: 333_333 }));
                assert_eq!(reputacion[0].1.delta(rr), -2_666_664);
                assert_eq!(reputacion[1].1.delta(rr), -8 * PUNTO);
            }
            v => panic!("{v:?}"),
        }
        assert_eq!(entre.estado, EstadoTrueque::Expirado);
        // Misma Facción: vence igual pero sin tocar la reputación.
        assert_eq!(a.vencer(a.expira_en, (3, 3)), Some(Vencimiento::Incumplido { reputacion: vec![] }));
    }

    #[test]
    fn un_lado_cumplido_del_todo_no_se_penaliza() {
        let r = reglas();
        let mut a = acuerdo(&r);
        a.aceptar(&r.trueque, 0, true).unwrap();
        let mut c = Carga::new();
        c.insert(Cobre, 30_000);
        a.abonar(Lado::B, &c, (1, 2));
        match a.vencer(a.expira_en, (1, 2)).unwrap() {
            Vencimiento::Incumplido { reputacion } => assert_eq!(reputacion.len(), 1, "solo el lado A debe"),
            v => panic!("{v:?}"),
        }
    }

    #[test]
    fn abonos_y_cierre_con_recompensa_entre_facciones() {
        let r = reglas();
        let mut a = acuerdo(&r);
        a.aceptar(&r.trueque, 0, true).unwrap();
        let mut ca = Carga::new();
        ca.insert(Madera, 100_000);
        ca.insert(Piedra, 50_000);
        ca.insert(Hierro, 9_999); // ninguna línea lo pide: no suma
        assert!(a.abonar(Lado::A, &ca, (1, 2)).is_none());
        assert!(!a.saldado());
        assert_eq!(a.pendiente(Lado::A), vec![]);
        assert_eq!(a.pendiente(Lado::B), vec![(Cobre, 30_000)]);
        let mut cb = Carga::new();
        cb.insert(Cobre, 30_000);
        let cierre = a.abonar(Lado::B, &cb, (1, 2)).expect("se salda");
        assert_eq!(a.estado, EstadoTrueque::Cumplido);
        assert!(cierre.entre_facciones && !cierre.tras_vencer);
        assert_eq!(cierre.intercambiado[&Madera], 100_000);
        assert_eq!(cierre.intercambiado.len(), 3, "solo los recursos pactados");
        assert_eq!(cierre.reputacion, vec![(1, Suceso::TruequeCumplido), (2, Suceso::TruequeCumplido)]);
        assert_eq!(cierre.experiencia, vec![1, 2]);
    }

    #[test]
    fn entre_plazas_de_la_misma_faccion_cumplir_no_da_reputacion_ni_experiencia() {
        let r = reglas();
        let mut a = acuerdo(&r);
        a.aceptar(&r.trueque, 0, true).unwrap();
        let mut todo = Carga::new();
        todo.insert(Madera, 100_000);
        todo.insert(Piedra, 50_000);
        a.abonar(Lado::A, &todo, (7, 7));
        let mut cb = Carga::new();
        cb.insert(Cobre, 30_000);
        let c = a.abonar(Lado::B, &cb, (7, 7)).unwrap();
        assert!(!c.entre_facciones);
        assert!(c.reputacion.is_empty() && c.experiencia.is_empty());
        assert_eq!(c.intercambiado.len(), 3, "el evento sale igual (con entreFacciones falso)");
    }

    #[test]
    fn rareza_un_expirado_que_se_salda_pasa_a_cumplido() {
        let r = reglas();
        let mut a = acuerdo(&r);
        a.aceptar(&r.trueque, 0, true).unwrap();
        a.vencer(a.expira_en, (1, 2));
        assert_eq!(a.estado, EstadoTrueque::Expirado);
        let mut ca = Carga::new();
        ca.insert(Madera, 100_000);
        ca.insert(Piedra, 50_000);
        a.abonar(Lado::A, &ca, (1, 2));
        let mut cb = Carga::new();
        cb.insert(Cobre, 30_000);
        let c = a.abonar(Lado::B, &cb, (1, 2)).unwrap();
        assert_eq!(a.estado, EstadoTrueque::Cumplido);
        assert!(c.tras_vencer, "reparte la recompensa aunque ya se hubiera penalizado");
        assert_eq!(c.reputacion.len(), 2);
        // Y no se reabre: otro abono sobre lo cumplido no reemite el cierre.
        assert!(a.abonar(Lado::B, &cb, (1, 2)).is_none());
    }

    #[test]
    fn un_abono_sobre_un_rechazado_o_propuesto_no_hace_nada() {
        let r = reglas();
        let mut a = acuerdo(&r);
        let mut c = Carga::new();
        c.insert(Madera, 100_000);
        assert!(a.abonar(Lado::A, &c, (1, 2)).is_none());
        assert_eq!(a.lineas_a[0].cantidad_entregada, 0);
    }

    #[test]
    fn la_fraccion_incumplida_no_se_deja_tapar_por_un_exceso() {
        let r = reglas();
        let mut a = acuerdo(&r);
        a.aceptar(&r.trueque, 0, true).unwrap();
        let mut c = Carga::new();
        c.insert(Madera, 500_000); // sobra mucho en una línea…
        a.abonar(Lado::A, &c, (1, 2));
        assert_eq!(a.fraccion_incumplida(Lado::A), 333_333, "…pero la piedra sigue sin llegar");
    }

    #[test]
    fn entrega_manual_por_linea_min_de_lo_que_lleva_y_lo_que_falta() {
        let r = reglas();
        let mut a = acuerdo(&r);
        a.aceptar(&r.trueque, 0, true).unwrap();
        let mut lleva = Carga::new();
        lleva.insert(Madera, 300_000);
        lleva.insert(Piedra, 20_000);
        lleva.insert(Cobre, 99_000);
        let e = a.entregable(Lado::A, &lleva);
        assert_eq!((e[&Madera], e[&Piedra], e.len()), (100_000, 20_000, 2));
        assert!(a.entregable(Lado::A, &Carga::new()).is_empty());
        // Qué lado debe una Facción: el primero (A antes que B) con pendientes.
        assert_eq!(a.lado_que_debe(1, 1, 2), Some(Lado::A));
        assert_eq!(a.lado_que_debe(2, 1, 2), Some(Lado::B));
        assert_eq!(a.lado_que_debe(1, 1, 1), Some(Lado::A), "misma Facción en los dos lados: A primero");
        assert_eq!(a.lado_que_debe(9, 1, 2), None);
        a.estado = EstadoTrueque::Propuesto;
        assert_eq!(a.lado_que_debe(1, 1, 2), None, "solo con el trueque activo");
    }

    #[test]
    fn cancelar_por_plaza_no_penaliza_y_solo_afecta_a_lo_vivo() {
        let r = reglas();
        let mut a = acuerdo(&r);
        assert!(a.cancelar_por_plaza());
        assert_eq!(a.estado, EstadoTrueque::Expirado);
        assert!(!a.cancelar_por_plaza());
        let mut c = acuerdo(&r);
        c.estado = EstadoTrueque::Cumplido;
        assert!(!c.cancelar_por_plaza());
        assert_eq!(c.estado, EstadoTrueque::Cumplido);
    }

    #[test]
    fn poda_con_retencion_y_respeta_lo_citado() {
        let r = reglas();
        let mut v: Vec<AcuerdoTrueque> = (1..=4).map(|i| AcuerdoTrueque { id: i, ..acuerdo(&r) }).collect();
        v[0].estado = EstadoTrueque::Cumplido;
        v[1].estado = EstadoTrueque::Expirado;
        v[2].estado = EstadoTrueque::Rechazado;
        v[3].estado = EstadoTrueque::Activo;
        let ret = r.trueque.retencion_terminados;
        let exp = v[0].expira_en;
        assert_eq!(podar(&mut v, &r, exp + ret, |_| false), 0, "justo en el límite aún se conserva (es `>`)");
        assert_eq!(podar(&mut v, &r, exp + ret + 1, |id| id == 2), 2, "el citado se queda; el activo nunca se poda");
        assert_eq!(v.iter().map(|a| a.id).collect::<Vec<_>>(), vec![2, 4]);
    }

    /// Un trueque de `a` de madera por 1 de cobre, ya aceptado.
    fn activo(madera: Mil) -> AcuerdoTrueque {
        let r = reglas();
        let mut a = AcuerdoTrueque::proponer(&r.trueque, 1, 10, 20, &[(Madera, madera)], &[(Cobre, 1_000)], 0, true).unwrap();
        a.aceptar(&r.trueque, 0, true).unwrap();
        a
    }

    #[test]
    fn una_linea_solo_se_salda_entregada_entera_y_lo_que_falta_se_repesca() {
        // EE-6 (2026-10-24): se retira la regla de «menos de una unidad salda la línea». 1000 u con un 2 % de peaje: llegan 980 y faltan 20, que se repescan.
        let mut a = activo(1_000_000);
        a.abonar(Lado::A, &[(Madera, 980_000)].into_iter().collect(), (1, 2));
        assert_eq!(a.pendiente(Lado::A), vec![(Madera, 20_000)]);
        assert!(a.fraccion_incumplida(Lado::A) > 0);
        a.abonar(Lado::A, &[(Madera, 20_000)].into_iter().collect(), (1, 2));
        assert!(a.pendiente(Lado::A).is_empty());
        assert_eq!(a.fraccion_incumplida(Lado::A), 0);
        // Una sola unidad que falte aún pide repesca, y una línea sin tocar también.
        let mut b = activo(10_000);
        b.abonar(Lado::A, &[(Madera, 9_000)].into_iter().collect(), (1, 2));
        assert_eq!(b.pendiente(Lado::A), vec![(Madera, 1_000)]);
        assert_eq!(activo(1_000).pendiente(Lado::A), vec![(Madera, 1_000)]);
        let cierre = {
            b.abonar(Lado::A, &[(Madera, 1_000)].into_iter().collect(), (1, 2));
            b.abonar(Lado::B, &[(Cobre, 1_000)].into_iter().collect(), (1, 2)).expect("los dos lados saldados")
        };
        assert_eq!((b.estado, cierre.intercambiado[&Madera]), (EstadoTrueque::Cumplido, 10_000));
    }
}
