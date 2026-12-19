//! `batch territorio [--mundo <.bin>] [--facciones 400] [--dias 30] [--semilla 42] [--salida batch/salida/territorio] [--decisiones <.json>] [--estres-fronteras 1]`
//! `batch comercio   [--mundo <.bin>] [--plazas 160]    [--dias 30] [--semilla 42] [--salida batch/salida/comercio]   [--decisiones <.json>]`
//! `batch poblacion  [--mundo <.bin>] [--plazas 300]    [--dias 30] [--semilla 42] [--salida batch/salida/poblacion]  [--decisiones <.json>] [--murallas 1]`
//! `batch militar    [--mundo <.bin>] [--plazas 60]     [--dias 30] [--semilla 42] [--salida batch/salida/militar]    [--decisiones <.json>]
//! `batch politica   [--mundo <.bin>] [--plazas 60]     [--dias 30] [--semilla 42] [--salida batch/salida/politica]   [--decisiones <.json>] [--nobleza 1]`
//! `batch tecnologia [--mundo <.bin>] [--plazas 60]     [--dias 42] [--semilla 42] [--salida batch/salida/tecnologia] [--decisiones <.json>] [--escala-logros 1]`

use batch::{artefacto_en, cargar, carpeta_por_defecto, comercio, escribir, fundir_decisiones, militar, poblacion_y_ciudad, politica, resumen_en_texto, tecnologia, territorio, Escenario, EscenarioComercio, EscenarioMilitar, EscenarioPoblacion, EscenarioPolitica, EscenarioTecnologia, Informe};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq)]
enum Sistema {
    Territorio,
    Poblacion,
    Comercio,
    Militar,
    Politica,
    Tecnologia,
}

struct Opciones {
    mundo: Option<PathBuf>,
    /// Facciones (territorio) o plazas (población).
    cantidad: u32,
    dias: u32,
    semilla: u64,
    salida: PathBuf,
    decisiones: Option<PathBuf>,
    /// Solo población: 0 = el jugador no compromete murallas.
    murallas: bool,
    /// Solo política: 0 = experimento sin nobleza (riesgo R1).
    nobleza: bool,
    /// Solo tecnología: los umbrales de los logros divididos por esto (1 = los del TypeScript).
    escala_logros: u64,
    /// Solo territorio: 1 = modo de estrés de fronteras (nivel 3 al fundar).
    estres_fronteras: bool,
}

fn opciones(sistema: Sistema, args: &[String]) -> Result<Opciones, String> {
    let (cantidad, salida) = match sistema {
        Sistema::Territorio => (Escenario::default().facciones, "batch/salida/territorio"),
        Sistema::Poblacion => (EscenarioPoblacion::default().plazas, "batch/salida/poblacion"),
        Sistema::Comercio => (EscenarioComercio::default().plazas, "batch/salida/comercio"),
        Sistema::Militar => (EscenarioMilitar::default().plazas, "batch/salida/militar"),
        Sistema::Politica => (EscenarioPolitica::default().plazas, "batch/salida/politica"),
        Sistema::Tecnologia => (EscenarioTecnologia::default().plazas, "batch/salida/tecnologia"),
    };
    let nombre_cantidad = if sistema == Sistema::Territorio { "--facciones" } else { "--plazas" };
    let dias = if sistema == Sistema::Tecnologia { EscenarioTecnologia::default().dias } else { 30 };
    let mut o = Opciones { mundo: None, cantidad, dias, semilla: 42, salida: PathBuf::from(salida), decisiones: None, murallas: true, nobleza: true, escala_logros: 1, estres_fronteras: false };
    let mut it = args.iter();
    while let Some(clave) = it.next() {
        let valor = it.next().ok_or(format!("falta el valor de {clave}"))?;
        let numero = |v: &String| v.parse::<u64>().map_err(|_| format!("{clave} espera un número, no «{v}»"));
        match clave.as_str() {
            "--mundo" => o.mundo = Some(valor.into()),
            c if c == nombre_cantidad => o.cantidad = numero(valor)? as u32,
            "--dias" => o.dias = numero(valor)? as u32,
            "--semilla" => o.semilla = numero(valor)?,
            "--salida" => o.salida = valor.into(),
            "--decisiones" => o.decisiones = Some(valor.into()),
            "--murallas" if sistema == Sistema::Poblacion => o.murallas = numero(valor)? != 0,
            "--nobleza" if sistema == Sistema::Politica => o.nobleza = numero(valor)? != 0,
            "--escala-logros" if sistema == Sistema::Tecnologia => o.escala_logros = numero(valor)?.max(1),
            "--estres-fronteras" if sistema == Sistema::Territorio => o.estres_fronteras = numero(valor)? != 0,
            otro => return Err(format!("opción desconocida: {otro}")),
        }
    }
    Ok(o)
}

fn ejecutar(sistema: Sistema, args: &[String]) -> Result<(), String> {
    let o = opciones(sistema, args)?;
    let ruta = match o.mundo {
        Some(r) => r,
        None => artefacto_en(&carpeta_por_defecto())?,
    };
    let t0 = Instant::now();
    println!("Mundo: {}", ruta.display());
    let mundo = cargar(&ruta)?;
    let mut ciudad_svg = vec![];
    let informe: Informe = match sistema {
        Sistema::Territorio => {
            println!("Cargado en {:.1} s; simulando {} Facciones durante {} días...", t0.elapsed().as_secs_f64(), o.cantidad, o.dias);
            territorio(&mundo, &Escenario { facciones: o.cantidad, dias: o.dias, semilla: o.semilla, estres_fronteras: o.estres_fronteras, ..Escenario::default() })
        }
        Sistema::Poblacion => {
            println!("Cargado en {:.1} s; simulando {} plazas durante {} días...", t0.elapsed().as_secs_f64(), o.cantidad, o.dias);
            let (informe, svg) = poblacion_y_ciudad(&mundo, &EscenarioPoblacion { plazas: o.cantidad, dias: o.dias, semilla: o.semilla, murallas: o.murallas, ..EscenarioPoblacion::default() });
            ciudad_svg = svg;
            informe
        }
        Sistema::Comercio => {
            println!("Cargado en {:.1} s; simulando {} plazas comerciando durante {} días...", t0.elapsed().as_secs_f64(), o.cantidad, o.dias);
            comercio(&mundo, &EscenarioComercio { plazas: o.cantidad, dias: o.dias, semilla: o.semilla, ..EscenarioComercio::default() })
        }
        Sistema::Militar => {
            println!("Cargado en {:.1} s; simulando {} plazas con sus héroes durante {} días...", t0.elapsed().as_secs_f64(), o.cantidad, o.dias);
            militar(&mundo, &EscenarioMilitar { plazas: o.cantidad, dias: o.dias, semilla: o.semilla, ..EscenarioMilitar::default() })
        }
        Sistema::Politica => {
            println!("Cargado en {:.1} s; simulando {} plazas con sus Facciones y sus héroes durante {} días...", t0.elapsed().as_secs_f64(), o.cantidad, o.dias);
            politica(&mundo, &EscenarioPolitica { plazas: o.cantidad, dias: o.dias, semilla: o.semilla, nobleza: o.nobleza, ..EscenarioPolitica::default() })
        }
        Sistema::Tecnologia => {
            println!("Cargado en {:.1} s; simulando {} plazas con su tecnología durante {} días...", t0.elapsed().as_secs_f64(), o.cantidad, o.dias);
            tecnologia(&mundo, &EscenarioTecnologia { plazas: o.cantidad, dias: o.dias, semilla: o.semilla, escala_logros: o.escala_logros, ..EscenarioTecnologia::default() })
        }
    };
    let mut informe = informe;
    if let Some(d) = o.decisiones {
        let json = std::fs::read_to_string(&d).map_err(|e| format!("no se puede leer {}: {e}", d.display()))?;
        fundir_decisiones(&mut informe, &json)?;
    }
    escribir(&informe, &o.salida)?;
    for (nombre, svg) in ciudad_svg {
        std::fs::write(o.salida.join(nombre), svg).map_err(|e| e.to_string())?;
    }
    println!("{}\n", resumen_en_texto(&informe));
    for a in &informe.anomalias {
        println!("ANOMALIA: {}", a.titulo);
    }
    println!("Informe en {} ({:.1} s en total)", o.salida.display(), t0.elapsed().as_secs_f64());
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let resultado = match args.split_first() {
        Some((cmd, resto)) if cmd == "territorio" => ejecutar(Sistema::Territorio, resto),
        Some((cmd, resto)) if cmd == "poblacion" => ejecutar(Sistema::Poblacion, resto),
        Some((cmd, resto)) if cmd == "comercio" => ejecutar(Sistema::Comercio, resto),
        Some((cmd, resto)) if cmd == "militar" => ejecutar(Sistema::Militar, resto),
        Some((cmd, resto)) if cmd == "politica" => ejecutar(Sistema::Politica, resto),
        Some((cmd, resto)) if cmd == "tecnologia" => ejecutar(Sistema::Tecnologia, resto),
        _ => Err("uso: batch territorio|poblacion|comercio|militar|politica|tecnologia [--mundo <.bin>] [--facciones|--plazas N] [--dias 30] [--semilla 42] [--salida <dir>] [--decisiones <.json>]".into()),
    };
    match resultado {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod pruebas_opciones {
    use super::*;

    #[test]
    fn bch_02_el_batch_no_importa_decisiones_historicas() {
        let leer = |args: &[String]| opciones(Sistema::Militar, args);
        assert!(leer(&["--semilla".into(), "42".into()]).is_ok());
        assert!(leer(&["--decisiones".into(), "territorio.json".into()]).is_err(),
            "el batch todavía acepta --decisiones");
    }

    #[test]
    fn bch_15_no_trunca_cantidades_ni_dias() {
        let mut truncadas = Vec::new();
        for (sistema, clave) in [(Sistema::Territorio, "--facciones"), (Sistema::Comercio, "--plazas"), (Sistema::Territorio, "--dias")] {
            let leer = |v: u64| opciones(sistema, &[clave.into(), v.to_string()]);
            let max = u64::from(u32::MAX);
            let limite = leer(max).unwrap();
            assert_eq!(if clave == "--dias" { limite.dias } else { limite.cantidad }, u32::MAX);
            if leer(max + 1).is_ok() {
                truncadas.push(clave);
            }
        }
        assert!(truncadas.is_empty(), "aceptaron 4294967296: {truncadas:?}");
    }
}
