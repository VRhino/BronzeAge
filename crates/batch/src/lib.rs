mod armar;
mod armarcom;
mod armarmil;
mod armarpob;
mod armarpol;
mod armartec;
mod auditmil;
mod auditoria;
mod comida;
mod economia;
mod fondo;
mod geo;
mod medidas;
mod sim;
mod simcom;
mod simmil;
mod simpob;
mod svgciudad;
mod vigia;

pub use geo::{artefacto_en, cargar, carpeta_por_defecto, Cargado};
pub use informe::{semaforo, Informe, Semaforo};

use std::path::Path;
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct Escenario {
    pub facciones: u32,
    pub dias: u32,
    pub semilla: u64,
    pub verificar_determinismo: bool,
    pub estres_fronteras: bool,
}

impl Default for Escenario {
    fn default() -> Self {
        Self { facciones: 400, dias: 30, semilla: 42, verificar_determinismo: true, estres_fronteras: false }
    }
}

pub fn territorio(c: &Cargado, e: &Escenario) -> Informe {
    let t0 = Instant::now();
    let geo = geo::Geo::de(&c.mundo);
    let malla = medidas::sondear_malla(c, &geo, e.semilla);
    let corrida = sim::simular(c, &geo, e.facciones, e.dias, e.semilla, e.estres_fronteras);
    let determinismo = e.verificar_determinismo.then(|| es_determinista(c, &geo, e.semilla, e.estres_fronteras));
    armar::armar(&armar::Entrada { c, geo: &geo, e, corrida: &corrida, malla: &malla, determinismo, pared_total: t0.elapsed() })
}

#[derive(Clone, Debug)]
pub struct EscenarioPoblacion {
    pub plazas: u32,
    pub dias: u32,
    pub semilla: u64,
    pub verificar_determinismo: bool,
    pub murallas: bool,
}

impl Default for EscenarioPoblacion {
    fn default() -> Self {
        Self { plazas: 300, dias: 30, semilla: 42, verificar_determinismo: true, murallas: true }
    }
}

pub fn poblacion(c: &Cargado, e: &EscenarioPoblacion) -> Informe {
    poblacion_y_ciudad(c, e).0
}

pub fn poblacion_y_ciudad(c: &Cargado, e: &EscenarioPoblacion) -> (Informe, Vec<(&'static str, String)>) {
    let t0 = Instant::now();
    let mapa = economia::Mapa::de(&c.mundo);
    let corrida = simpob::simular(&c.mundo, &mapa, e.plazas, e.dias, e.semilla, e.murallas);
    let determinismo = e.verificar_determinismo.then(|| {
        let (a, b) = (simpob::simular(&c.mundo, &mapa, 20, 3, e.semilla, e.murallas), simpob::simular(&c.mundo, &mapa, 20, 3, e.semilla, e.murallas));
        simpob::hash_estado(&a) == simpob::hash_estado(&b)
    });
    let re = nucleo::ReglasEconomia::default();
    let svg: Vec<(&'static str, String)> = [("ciudad_ejemplo.svg", svgciudad::ciudad_ejemplo(&corrida, &re.datos)), ("ciudad_bloqueada.svg", svgciudad::ciudad_bloqueada(&corrida, &re.datos))].into_iter().filter_map(|(n, s)| Some((n, s?))).collect();
    (armarpob::armar(&armarpob::Entrada { c, mapa: &mapa, e, corrida: &corrida, reglas: &re.datos, urb: &re.urbanismo, determinismo, pared_total: t0.elapsed() }), svg)
}

#[derive(Clone, Debug)]
pub struct EscenarioComercio {
    pub plazas: u32,
    pub dias: u32,
    pub semilla: u64,
    pub verificar_determinismo: bool,
    pub medir_coste: bool,
}

impl Default for EscenarioComercio {
    fn default() -> Self {
        Self { plazas: 160, dias: 30, semilla: 42, verificar_determinismo: true, medir_coste: true }
    }
}

pub fn comercio(c: &Cargado, e: &EscenarioComercio) -> Informe {
    let t0 = Instant::now();
    let geo = geo::Geo::de(&c.mundo);
    let corrida = simcom::simular(c, &geo, e.plazas, e.dias, e.semilla, false, false);
    let control = e.medir_coste.then(|| simcom::simular(c, &geo, e.plazas, e.dias, e.semilla, true, false));
    let determinismo = e.verificar_determinismo.then(|| {
        let reducida = |paso_normal| simcom::huella(&simcom::simular(c, &geo, 20, 4, e.semilla, false, paso_normal));
        let (a, b, normal) = (reducida(false), reducida(false), reducida(true));
        (a == b, a == normal)
    });
    armarcom::armar(&armarcom::Entrada { c, geo: &geo, e, corrida: &corrida, control: control.as_ref(), determinismo, pared_total: t0.elapsed() })
}

#[derive(Clone, Debug)]
pub struct EscenarioMilitar {
    pub plazas: u32,
    pub dias: u32,
    pub semilla: u64,
    pub verificar_determinismo: bool,
}

impl Default for EscenarioMilitar {
    fn default() -> Self {
        Self { plazas: 60, dias: 30, semilla: 42, verificar_determinismo: true }
    }
}

pub fn militar(c: &Cargado, e: &EscenarioMilitar) -> Informe {
    let t0 = Instant::now();
    let geo = geo::Geo::de(&c.mundo);
    let corrida = simmil::simular(c, &geo, e.plazas, e.dias, e.semilla, true);
    let determinismo = e.verificar_determinismo.then(|| {
        let reducida = |foto| simmil::huella(&simmil::simular(c, &geo, e.plazas.min(9), e.dias.min(2), e.semilla, foto));
        let (a, b, foto) = (reducida(false), reducida(false), reducida(true));
        (a == b, a == foto)
    });
    armarmil::armar(&armarmil::Entrada { c, geo: &geo, e, corrida: &corrida, determinismo, pared_total: t0.elapsed() })
}

#[derive(Clone, Debug)]
pub struct EscenarioPolitica {
    pub plazas: u32,
    pub dias: u32,
    pub semilla: u64,
    pub verificar_determinismo: bool,
    pub nobleza: bool,
}

impl Default for EscenarioPolitica {
    fn default() -> Self {
        Self { plazas: 60, dias: 30, semilla: 42, verificar_determinismo: true, nobleza: true }
    }
}

pub fn politica(c: &Cargado, e: &EscenarioPolitica) -> Informe {
    let t0 = Instant::now();
    let geo = geo::Geo::de(&c.mundo);
    let ajustes = simmil::pol::Ajustes { nobleza: e.nobleza };
    let corrida = simmil::simular_politica(c, &geo, e.plazas, e.dias, e.semilla, true, ajustes);
    let determinismo = e.verificar_determinismo.then(|| {
        let reducida = |foto| simmil::huella(&simmil::simular_politica(c, &geo, e.plazas.min(9), e.dias.min(2), e.semilla, foto, ajustes));
        let (a, b, foto) = (reducida(false), reducida(false), reducida(true));
        (a == b, a == foto)
    });
    armarpol::armar(&armarpol::Entrada { c, geo: &geo, e, corrida: &corrida, determinismo, pared_total: t0.elapsed() })
}

#[derive(Clone, Debug)]
pub struct EscenarioTecnologia {
    pub plazas: u32,
    pub dias: u32,
    pub semilla: u64,
    pub verificar_determinismo: bool,
    pub escala_logros: u64,
}

impl Default for EscenarioTecnologia {
    fn default() -> Self {
        Self { plazas: 60, dias: 42, semilla: 42, verificar_determinismo: true, escala_logros: 1 }
    }
}

pub fn tecnologia(c: &Cargado, e: &EscenarioTecnologia) -> Informe {
    let t0 = Instant::now();
    let geo = geo::Geo::de(&c.mundo);
    let ajustes = simmil::tec::Ajustes { escala_logros: e.escala_logros.max(1) };
    let corrida = simmil::simular_tecnologia(c, &geo, e.plazas, e.dias, e.semilla, true, ajustes);
    let determinismo = e.verificar_determinismo.then(|| {
        let reducida = |foto| simmil::huella(&simmil::simular_tecnologia(c, &geo, e.plazas.min(9), e.dias.min(2), e.semilla, foto, ajustes));
        let (a, b, foto) = (reducida(false), reducida(false), reducida(true));
        (a == b, a == foto)
    });
    armartec::armar(&armartec::Entrada { c, geo: &geo, e, corrida: &corrida, determinismo, pared_total: t0.elapsed() })
}

fn es_determinista(c: &Cargado, geo: &geo::Geo, semilla: u64, estres: bool) -> bool {
    let a = sim::simular(c, geo, 25, 2, semilla, estres);
    let b = sim::simular(c, geo, 25, 2, semilla, estres);
    a.nucleo.hash_estado() == b.nucleo.hash_estado()
}

pub fn escribir(i: &Informe, dir: &Path, extra: Vec<(String, String)>) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("no se puede crear {}: {e}", dir.display()))?;
    let json = serde_json::to_string_pretty(i).map_err(|e| e.to_string())?;
    let mut archivos = vec![("informe.json".to_string(), json), ("informe.html".to_string(), informe::renderizar(i))];
    archivos.extend(extra);
    if let Some((nombre, _)) = archivos.iter().find(|(n, _)| dir.join(n).is_dir()) {
        return Err(format!("{} es un directorio", dir.join(nombre).display()));
    }
    let provisional = |nombre: &str| dir.join(format!(".{nombre}.tmp"));
    for (nombre, contenido) in &archivos {
        if let Err(e) = std::fs::write(provisional(nombre), contenido) {
            archivos.iter().for_each(|(n, _)| drop(std::fs::remove_file(provisional(n))));
            return Err(format!("no se puede escribir {nombre}: {e}"));
        }
    }
    // shortcut: un fallo al renombrar a mitad puede dejar una entrega mezclada, publicar por carpeta cuando haya más consumidores del directorio.
    for (nombre, _) in &archivos {
        std::fs::rename(provisional(nombre), dir.join(nombre)).map_err(|e| format!("no se puede publicar {nombre}: {e}"))?;
    }
    Ok(())
}

pub fn resumen_en_texto(i: &Informe) -> String {
    let marca = |s| match s {
        Semaforo::Verde => "VERDE   ",
        Semaforo::Ambar => "AMBAR   ",
        Semaforo::Rojo => "ROJO    ",
        Semaforo::Informativa => "info    ",
        Semaforo::SinDato => "sin dato",
    };
    i.metricas
        .iter()
        .map(|m| format!("[{}] {}: {} {}", marca(semaforo(m)), m.nombre, m.medido.map_or("—".into(), |v| v.to_string()), m.unidad))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod pruebas_auditoria;
