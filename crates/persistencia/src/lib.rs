mod diario;
mod foto;
mod registro;

pub use diario::{Apunte, Diario, Pagina, CADA};
pub use foto::Foto;
pub use registro::{crc32, Entrada, Registro, Sincronia, Ubicacion, MAX_DATOS};

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

pub const CERROJO: &str = "cerrojo";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aviso {
    RegistroTruncado { segmento: String, desplazamiento: u64, descartados: u64 },
    RegistroCorrupto { segmento: String, desplazamiento: u64, descartados: u64 },
    Hueco { esperada: u64, hallada: u64 },
    FaltaHistorial { desde: u64, hasta: u64 },
    FotoCorrupta { archivo: String, motivo: String },
    SegmentoDescartado { archivo: String },
    DiarioPerdido { directorio: String },
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub max_segmento: u64,
    pub sincronia: Sincronia,
    pub fotos_conservadas: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config { max_segmento: 64 << 20, sincronia: Sincronia::PorLote, fotos_conservadas: 3 }
    }
}

#[derive(Debug)]
pub struct Recuperacion {
    pub foto: Option<Foto>,
    pub entradas_posteriores: std::vec::IntoIter<Entrada>,
    pub avisos: Vec<Aviso>,
}

#[derive(Clone, Debug)]
pub struct Fotos {
    solo_consulta: bool,
    dir: PathBuf,
    conservar: usize,
}

impl Fotos {
    // Quien llama garantiza que `foto.secuencia` ya está en el registro.
    pub fn guardar(&self, foto: &Foto) -> io::Result<()> {
        exigir_escritura(self.solo_consulta)?;
        foto::escribir(&self.dir, foto)?;
        foto::podar(&self.dir, self.conservar)
    }
}

fn exigir_escritura(solo_consulta: bool) -> io::Result<()> {
    if solo_consulta {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "historial incompleto: solo consulta"));
    }
    Ok(())
}

pub struct Almacen {
    dir: PathBuf,
    registro: Registro,
    conservar: usize,
    cerrojo: Option<File>,
}

fn cerrar(dir: &Path) -> io::Result<File> {
    fs::create_dir_all(dir)?;
    let f = File::options().create(true).truncate(false).write(true).open(dir.join(CERROJO))?;
    match f.try_lock() {
        Ok(()) => Ok(f),
        Err(TryLockError::WouldBlock) => Err(io::Error::new(io::ErrorKind::WouldBlock, format!("otro proceso tiene abierta la carpeta {}", dir.display()))),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

impl Almacen {
    pub fn abrir(dir: impl AsRef<Path>, config: Config) -> io::Result<Almacen> {
        let dir = dir.as_ref();
        let cerrojo = cerrar(dir)?;
        let (registro, _) = Registro::abrir(dir, config.max_segmento, config.sincronia)?;
        Self::con_registro(dir, config, registro, cerrojo)
    }

    pub fn abrir_y_recuperar(dir: &Path, config: Config) -> io::Result<(Almacen, Recuperacion)> {
        let cerrojo = cerrar(dir)?;
        let mut entradas = Vec::new();
        let (foto, esc) = registro::leer_mundo(dir, &mut |e| entradas.push(e))?;
        let (registro, avisos) = Registro::desde_escaneo(dir, config.max_segmento, config.sincronia, esc)?;
        let almacen = Self::con_registro(dir, config, registro, cerrojo)?;
        Ok((almacen, Recuperacion { foto, entradas_posteriores: entradas.into_iter(), avisos }))
    }

    fn con_registro(dir: &Path, config: Config, registro: Registro, cerrojo: File) -> io::Result<Almacen> {
        if !registro.solo_consulta {
            for e in fs::read_dir(dir)? {
                let e = e?;
                let ruta = e.path();
                if foto::temporal_propio(&ruta) && e.file_type()?.is_file() {
                    fs::remove_file(ruta)?;
                }
            }
        }
        Ok(Almacen { dir: dir.to_path_buf(), registro, conservar: config.fotos_conservadas.max(1), cerrojo: Some(cerrojo) })
    }

    pub fn soltar(&mut self) {
        self.cerrojo = None;
    }

    pub fn solo_consulta(&self) -> bool {
        self.registro.solo_consulta
    }

    pub fn registro(&mut self) -> &mut Registro {
        &mut self.registro
    }

    pub fn fotos(&self) -> Fotos {
        Fotos { dir: self.dir.clone(), conservar: self.conservar, solo_consulta: self.registro.solo_consulta }
    }

    pub fn compactar(&self) -> io::Result<usize> {
        exigir_escritura(self.solo_consulta())?;
        let mut base = None;
        for (secuencia, ruta) in foto::listar(&self.dir)? {
            if foto::leer(&ruta)?.is_ok() {
                base = Some(secuencia);
                break;
            }
        }
        let Some(base) = base else { return Ok(0) };
        let segs = registro::listar_segmentos(&self.dir)?;
        let mut borrados = 0;
        for w in segs.windows(2) {
            if w[1].inicio <= base + 1 {
                fs::remove_file(&w[0].ruta)?;
                borrados += 1;
            }
        }
        Ok(borrados)
    }
}

#[cfg(test)]
mod pruebas;
