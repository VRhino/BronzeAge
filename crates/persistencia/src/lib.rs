//! Persistencia por registro de eventos + fotos (event sourcing), genérica: guarda bytes opacos y no conoce las reglas
//! del juego (Arquitectura/13 §6).
//!
//! - **Registro** ([`Registro`]): entradas con secuencia 1, 2, 3… sin huecos, en segmentos con longitud + CRC32.
//! - **Foto** ([`Foto`]): estado serializado hasta una secuencia, zstd + sha256, escritura atómica.
//! - **Diario** ([`Diario`]): un registro aparte de salidas deterministas (la crónica) con índice por clave para leerlo por páginas; se trunca a la foto al
//!   arrancar y lo vuelve a escribir quien repite el registro.
//! - **Arranque** ([`Almacen::abrir_y_recuperar`]): última foto válida + entradas posteriores, en orden. El reloj de mundo se
//!   congela con el servidor apagado, así que no hay nada «vencido» que procesar al volver: repetir las entradas con
//!   sus instantes basta.
//!
//! Un registro de órdenes dañado bloquea la apertura sin modificarlo. Con historial incompleto
//! se puede consultar el prefijo recuperable, sin escribir órdenes, fotos ni compactar.

mod diario;
mod foto;
mod registro;

pub use diario::{Apunte, Diario, Pagina, CADA};
pub use foto::Foto;
pub use registro::{crc32, Entrada, Registro, Sincronia, Ubicacion, MAX_DATOS};

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

/// El fichero que el escritor tiene bloqueado mientras el almacén está abierto.
pub const CERROJO: &str = "cerrojo";

/// Algo anormal encontrado al abrir o recuperar. No impide recuperar: dice qué se descartó.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aviso {
    /// El último registro estaba incompleto (corte durante la escritura).
    RegistroTruncado { segmento: String, desplazamiento: u64, descartados: u64 },
    /// Un registro no pasa el CRC o su longitud es absurda. Se descarta desde ahí hasta el final del segmento.
    RegistroCorrupto { segmento: String, desplazamiento: u64, descartados: u64 },
    /// Faltan secuencias entre lo que se esperaba y lo que hay en disco; no se puede seguir reproduciendo.
    Hueco { esperada: u64, hallada: u64 },
    /// Una foto dañada anuncia entradas posteriores a la última que se pudo recuperar.
    FaltaHistorial { desde: u64, hasta: u64 },
    /// Una foto no se pudo leer o no pasó la validación; se usó una anterior (o ninguna).
    FotoCorrupta { archivo: String, motivo: String },
    /// Segmento posterior a un daño, apartado como `.descartado` al abrir.
    SegmentoDescartado { archivo: String },
    /// El diario no estaba y se esperaba historia (hay foto): lo anterior a ella no se puede recomponer sin repetir desde el principio.
    DiarioPerdido { directorio: String },
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// Tamaño a partir del cual se rota de segmento (se comprueba antes de cada entrada).
    pub max_segmento: u64,
    pub sincronia: Sincronia,
    /// Fotos que se conservan (las más recientes).
    pub fotos_conservadas: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config { max_segmento: 64 << 20, sincronia: Sincronia::PorLote, fotos_conservadas: 3 }
    }
}

/// Resultado de [`Almacen::abrir_y_recuperar`]: carga `foto` (si la hay) y reproduce `entradas_posteriores` en orden.
#[derive(Debug)]
pub struct Recuperacion {
    pub foto: Option<Foto>,
    /// Entradas con `secuencia` mayor que la de la foto (todas, si no hay foto), contiguas y en orden.
    pub entradas_posteriores: std::vec::IntoIter<Entrada>,
    pub avisos: Vec<Aviso>,
}

/// Escritor de fotos desprendible del [`Almacen`], para serializar y escribir desde otro hilo sin parar el núcleo.
#[derive(Clone, Debug)]
pub struct Fotos {
    solo_consulta: bool,
    dir: PathBuf,
    conservar: usize,
}

impl Fotos {
    /// Escribe la foto de forma atómica y poda las más antiguas. El llamante garantiza que `foto.secuencia` ya está
    /// en el registro (para que la foto no apunte a entradas inexistentes).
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

    /// Abre el escritor y recupera desde la misma foto y el mismo recorrido del registro.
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

    /// Deja la carpeta libre para otro proceso; quien lo llama ya no debe escribir en ella.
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

    /// Borra los segmentos enteramente anteriores a la foto válida más antigua de las conservadas (así cualquier
    /// foto conservada sigue pudiendo recuperar). Nunca toca el último segmento. Devuelve cuántos borró.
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
