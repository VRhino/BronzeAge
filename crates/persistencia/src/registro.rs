use crate::{foto, Aviso, Foto};
use base::Instante;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entrada {
    pub secuencia: u64,
    pub instante: Instante,
    pub tipo: u16,
    pub datos: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ubicacion {
    pub segmento: u64,
    pub desplazamiento: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sincronia {
    Nunca,
    PorLote,
    Intervalo(Duration),
}

pub(crate) const CABECERA: usize = 8;
pub(crate) const FIJO: usize = 18;
pub const MAX_DATOS: usize = 64 << 20;

const TABLA: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

pub fn crc32(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in bytes {
        c = TABLA[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

fn codificar(buf: &mut Vec<u8>, secuencia: u64, instante: Instante, tipo: u16, datos: &[u8]) {
    let ini = buf.len();
    buf.extend_from_slice(&[0; CABECERA]);
    buf.extend_from_slice(&secuencia.to_le_bytes());
    buf.extend_from_slice(&instante.to_le_bytes());
    buf.extend_from_slice(&tipo.to_le_bytes());
    buf.extend_from_slice(datos);
    let cuerpo = &buf[ini + CABECERA..];
    let (len, crc) = (cuerpo.len() as u32, crc32(cuerpo));
    buf[ini..ini + 4].copy_from_slice(&len.to_le_bytes());
    buf[ini + 4..ini + 8].copy_from_slice(&crc.to_le_bytes());
}

pub(crate) enum Fallo {
    Truncado,
    Corrupto,
}

pub(crate) fn decodificar(bytes: &[u8], off: usize) -> Result<(Entrada, usize), Fallo> {
    let resto = &bytes[off..];
    if resto.len() < CABECERA {
        return Err(Fallo::Truncado);
    }
    let len = u32::from_le_bytes(resto[0..4].try_into().unwrap()) as usize;
    let crc = u32::from_le_bytes(resto[4..8].try_into().unwrap());
    if !(FIJO..=FIJO + MAX_DATOS).contains(&len) {
        return Err(Fallo::Corrupto);
    }
    if resto.len() < CABECERA + len {
        return Err(Fallo::Truncado);
    }
    let cuerpo = &resto[CABECERA..CABECERA + len];
    if crc32(cuerpo) != crc {
        return Err(Fallo::Corrupto);
    }
    let e = Entrada {
        secuencia: u64::from_le_bytes(cuerpo[0..8].try_into().unwrap()),
        instante: i64::from_le_bytes(cuerpo[8..16].try_into().unwrap()),
        tipo: u16::from_le_bytes(cuerpo[16..18].try_into().unwrap()),
        datos: cuerpo[FIJO..].to_vec(),
    };
    Ok((e, off + CABECERA + len))
}

pub(crate) struct Segmento {
    pub inicio: u64,
    pub ruta: PathBuf,
}

pub(crate) fn nombre_segmento(inicio: u64) -> String {
    format!("registro-{inicio:020}.log")
}

pub(crate) fn listar_segmentos(dir: &Path) -> io::Result<Vec<Segmento>> {
    let mut v = Vec::new();
    for e in fs::read_dir(dir)? {
        let e = e?;
        let n = e.file_name();
        let Some(n) = n.to_str() else { continue };
        if let Some(num) = n.strip_prefix("registro-").and_then(|s| s.strip_suffix(".log")) {
            if let Ok(inicio) = num.parse::<u64>() {
                v.push(Segmento { inicio, ruta: e.path() });
            }
        }
    }
    v.sort_by_key(|s| s.inicio);
    Ok(v)
}

pub(crate) struct Escaneo {
    pub avisos: Vec<Aviso>,
    pub ultima: u64,
    pub corte: Option<(usize, u64)>,
    pub hueco: bool,
    pub fin_ultimo_segmento: Option<u64>,
    pub segmentos: Vec<Segmento>,
}

pub(crate) fn escanear(dir: &Path, despues: u64, sink: &mut dyn FnMut(Entrada)) -> io::Result<Escaneo> {
    let segmentos = listar_segmentos(dir)?;
    let mut esc = Escaneo { avisos: vec![], ultima: despues, corte: None, hueco: false, fin_ultimo_segmento: None, segmentos: vec![] };
    let mut esperada = despues + 1;
    'segs: for (i, seg) in segmentos.iter().enumerate() {
        let bytes = fs::read(&seg.ruta)?;
        let nombre = seg.ruta.file_name().unwrap().to_string_lossy().into_owned();
        let mut fin_seg = seg.inicio.saturating_sub(1);
        let mut off = 0usize;
        while off < bytes.len() {
            match decodificar(&bytes, off) {
                Ok((e, sig)) => {
                    if e.secuencia <= despues || esc.hueco {
                        fin_seg = e.secuencia;
                        off = sig;
                        continue;
                    }
                    if e.secuencia < esperada {
                        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("secuencia repetida en {nombre} (byte {off})")));
                    }
                    if e.secuencia > esperada {
                        esc.avisos.push(Aviso::Hueco { esperada, hallada: e.secuencia });
                        esc.hueco = true;
                        off = sig;
                        continue;
                    }
                    esperada += 1;
                    esc.ultima = e.secuencia;
                    fin_seg = e.secuencia;
                    off = sig;
                    sink(e);
                }
                Err(f) => {
                    let (segmento, desplazamiento, descartados) = (nombre, off as u64, (bytes.len() - off) as u64);
                    esc.avisos.push(match f {
                        Fallo::Truncado => Aviso::RegistroTruncado { segmento, desplazamiento, descartados },
                        Fallo::Corrupto => Aviso::RegistroCorrupto { segmento, desplazamiento, descartados },
                    });
                    esc.corte = Some((i, off as u64));
                    esc.fin_ultimo_segmento = Some(fin_seg);
                    break 'segs;
                }
            }
        }
        if i + 1 == segmentos.len() {
            esc.fin_ultimo_segmento = Some(fin_seg);
        }
    }
    esc.segmentos = segmentos;
    Ok(esc)
}

pub struct Registro {
    dir: PathBuf,
    max_segmento: u64,
    sincronia: Sincronia,
    pub(crate) solo_consulta: bool,
    fallido: bool,
    archivo: Option<File>,
    inicio_activo: u64,
    tam: u64,
    siguiente: u64,
    buf: Vec<u8>,
    sin_sincronizar: bool,
    ultimo_sync: Instant,
}

pub(crate) fn leer_mundo(dir: &Path, sink: &mut dyn FnMut(Entrada)) -> io::Result<(Option<Foto>, Escaneo)> {
    let fotos = foto::listar(dir)?;
    let anunciada = fotos.last().map_or(0, |f| f.0);
    let mut avisos = Vec::new();
    let mut foto = None;
    for (_, ruta) in fotos.into_iter().rev() {
        match foto::leer(&ruta)? {
            Ok(f) => {
                foto = Some(f);
                break;
            }
            Err(motivo) => avisos.push(Aviso::FotoCorrupta { archivo: ruta.file_name().unwrap().to_string_lossy().into_owned(), motivo }),
        }
    }
    let mut esc = escanear(dir, foto.as_ref().map_or(0, |f| f.secuencia), sink)?;
    if let Some((i, off)) = esc.corte {
        let ruta = &esc.segmentos[i].ruta;
        return Err(io::Error::new(io::ErrorKind::InvalidData,
            format!("registro dañado en {} (byte {off}). Revisar manualmente antes de continuar", ruta.display())));
    }
    if !esc.hueco && esc.ultima < anunciada {
        esc.hueco = true;
        esc.avisos.push(Aviso::FaltaHistorial { desde: esc.ultima + 1, hasta: anunciada });
    }
    avisos.append(&mut esc.avisos);
    esc.avisos = avisos;
    Ok((foto, esc))
}

impl Registro {
    pub fn abrir(dir: &Path, max_segmento: u64, sincronia: Sincronia) -> io::Result<(Registro, Vec<Aviso>)> {
        fs::create_dir_all(dir)?;
        let (_, esc) = leer_mundo(dir, &mut |_| {})?;
        Self::desde_escaneo(dir, max_segmento, sincronia, esc)
    }

    pub(crate) fn abrir_diario(dir: &Path, max_segmento: u64) -> io::Result<(Registro, Vec<Aviso>)> {
        fs::create_dir_all(dir)?;
        let mut esc = escanear(dir, 0, &mut |_| {})?;
        if esc.hueco {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("hueco en el registro: {:?}", esc.avisos)));
        }
        if let Some((i, off)) = esc.corte {
            OpenOptions::new().write(true).open(&esc.segmentos[i].ruta)?.set_len(off)?;
            for s in &esc.segmentos[i + 1..] {
                let mut nuevo = s.ruta.clone().into_os_string();
                nuevo.push(".descartado");
                fs::rename(&s.ruta, &nuevo)?;
                esc.avisos.push(Aviso::SegmentoDescartado { archivo: s.ruta.file_name().unwrap().to_string_lossy().into_owned() });
            }
            esc.segmentos.truncate(i + 1);
        }
        Self::desde_escaneo(dir, max_segmento, Sincronia::Nunca, esc)
    }

    pub(crate) fn desde_escaneo(dir: &Path, max_segmento: u64, sincronia: Sincronia, esc: Escaneo) -> io::Result<(Registro, Vec<Aviso>)> {
        let siguiente = esc.ultima + 1;
        let activo = match (esc.segmentos.last(), esc.fin_ultimo_segmento) {
            (Some(s), Some(fin)) if fin + 1 == siguiente => Some((s.inicio, s.ruta.clone())),
            _ => None,
        };
        let mut r = Registro {
            dir: dir.to_path_buf(),
            max_segmento: max_segmento.max(1),
            sincronia,
            solo_consulta: esc.hueco,
            fallido: false,
            archivo: None,
            inicio_activo: 0,
            tam: 0,
            siguiente,
            buf: Vec::new(),
            sin_sincronizar: false,
            ultimo_sync: Instant::now(),
        };
        if let Some((inicio, ruta)) = activo.filter(|_| !esc.hueco) {
            r.archivo = Some(OpenOptions::new().append(true).open(&ruta)?);
            r.tam = fs::metadata(&ruta)?.len();
            r.inicio_activo = inicio;
        }
        Ok((r, esc.avisos))
    }

    pub fn siguiente_secuencia(&self) -> u64 {
        self.siguiente
    }

    pub fn anadir(&mut self, instante: Instante, tipo: u16, datos: &[u8]) -> io::Result<u64> {
        self.anadir_lote([(instante, tipo, datos)])
    }

    pub fn anadir_lote<'a>(&mut self, entradas: impl IntoIterator<Item = (Instante, u16, &'a [u8])>) -> io::Result<u64> {
        for (instante, tipo, datos) in entradas {
            self.anadir_ubicado(instante, tipo, datos)?;
        }
        self.confirmar()?;
        Ok(self.siguiente - 1)
    }

    pub fn anadir_ubicado(&mut self, instante: Instante, tipo: u16, datos: &[u8]) -> io::Result<Ubicacion> {
        self.escribir(|r| r.empujar(instante, tipo, datos))
    }

    fn escribir<T>(&mut self, operacion: impl FnOnce(&mut Self) -> io::Result<T>) -> io::Result<T> {
        if self.fallido {
            return Err(io::Error::other("falló una escritura anterior. Reabrir el registro y comprobar la última secuencia antes de continuar"));
        }
        let resultado = operacion(self);
        self.fallido = resultado.is_err();
        resultado
    }

    pub fn confirmar(&mut self) -> io::Result<()> {
        self.escribir(Self::confirmar_lote)
    }

    fn confirmar_lote(&mut self) -> io::Result<()> {
        self.volcar()?;
        let toca = match self.sincronia {
            Sincronia::Nunca => false,
            Sincronia::PorLote => true,
            Sincronia::Intervalo(d) => self.ultimo_sync.elapsed() >= d,
        };
        if toca {
            self.fsync()?;
        }
        Ok(())
    }

    pub fn sincronizar(&mut self) -> io::Result<()> {
        self.escribir(|r| {
            r.volcar()?;
            r.fsync()
        })
    }

    fn empujar(&mut self, instante: Instante, tipo: u16, datos: &[u8]) -> io::Result<Ubicacion> {
        crate::exigir_escritura(self.solo_consulta)?;
        if datos.len() > MAX_DATOS {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "entrada demasiado grande"));
        }
        if self.archivo.is_some() && self.tam + self.buf.len() as u64 >= self.max_segmento {
            self.volcar()?;
            self.fsync()?;
            self.archivo = None;
        }
        if self.archivo.is_none() {
            let ruta = self.dir.join(nombre_segmento(self.siguiente));
            self.archivo = Some(OpenOptions::new().create(true).append(true).open(ruta)?);
            self.tam = 0;
            self.inicio_activo = self.siguiente;
        }
        let u = Ubicacion { segmento: self.inicio_activo, desplazamiento: self.tam + self.buf.len() as u64 };
        codificar(&mut self.buf, self.siguiente, instante, tipo, datos);
        self.siguiente += 1;
        Ok(u)
    }

    fn volcar(&mut self) -> io::Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        crate::exigir_escritura(self.solo_consulta)?;
        let f = self.archivo.as_mut().expect("hay segmento activo si hay bytes pendientes");
        f.write_all(&self.buf)?;
        self.tam += self.buf.len() as u64;
        self.buf.clear();
        self.sin_sincronizar = true;
        Ok(())
    }

    fn fsync(&mut self) -> io::Result<()> {
        if self.sin_sincronizar {
            if let Some(f) = &self.archivo {
                f.sync_data()?;
            }
            self.sin_sincronizar = false;
        }
        self.ultimo_sync = Instant::now();
        Ok(())
    }
}
