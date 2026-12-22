use crate::registro::{decodificar, listar_segmentos, nombre_segmento, Fallo, Ubicacion, CABECERA, FIJO};
use crate::{Aviso, Registro};
use base::Instante;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const CADA: u64 = 256;
const TIPO: u16 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Apunte {
    pub secuencia: u64,
    pub clave: u64,
    pub instante: Instante,
    pub datos: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pagina {
    pub apuntes: Vec<Apunte>,
    pub mas_antiguas: bool,
    pub mas_recientes: bool,
}

struct Marca {
    clave: u64,
    secuencia: u64,
    en: Ubicacion,
}

pub struct Diario {
    dir: PathBuf,
    registro: Registro,
    marcas: Vec<Marca>,
    total: u64,
}

impl Diario {
    pub fn abrir(dir: &Path, max_segmento: u64, hasta: u64) -> io::Result<(Diario, Vec<Aviso>)> {
        let perdido = (hasta > 0 && !dir.exists()).then(|| Aviso::DiarioPerdido { directorio: dir.display().to_string() });
        let (registro, mut avisos) = Registro::abrir_diario(dir, max_segmento)?;
        avisos.extend(perdido);
        drop(registro);
        let mut marcas = Vec::new();
        let mut total = 0;
        let mut corte = None;
        'segs: for seg in listar_segmentos(dir)? {
            let bytes = fs::read(&seg.ruta)?;
            let mut off = 0;
            while off < bytes.len() {
                let (e, sig) = decodificar(&bytes, off).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "diario dañado tras repararlo"))?;
                let en = Ubicacion { segmento: seg.inicio, desplazamiento: off as u64 };
                let clave = clave_de(&e.datos);
                if clave > hasta {
                    corte = Some(en);
                    break 'segs;
                }
                total = e.secuencia;
                if (total - 1).is_multiple_of(CADA) {
                    marcas.push(Marca { clave, secuencia: total, en });
                }
                off = sig;
            }
        }
        if let Some(c) = corte {
            OpenOptions::new().write(true).open(dir.join(nombre_segmento(c.segmento)))?.set_len(c.desplazamiento)?;
            for s in listar_segmentos(dir)?.into_iter().filter(|s| s.inicio > c.segmento) {
                fs::remove_file(&s.ruta)?;
            }
        }
        let (registro, _) = Registro::abrir_diario(dir, max_segmento)?;
        debug_assert_eq!(registro.siguiente_secuencia(), total + 1);
        Ok((Diario { dir: dir.to_path_buf(), registro, marcas, total }, avisos))
    }

    pub fn total(&self) -> u64 {
        self.total
    }

    pub fn anadir(&mut self, clave: u64, instante: Instante, datos: &[u8]) -> io::Result<()> {
        let mut d = Vec::with_capacity(8 + datos.len());
        d.extend_from_slice(&clave.to_le_bytes());
        d.extend_from_slice(datos);
        let en = self.registro.anadir_ubicado(instante, TIPO, &d)?;
        self.total += 1;
        if (self.total - 1).is_multiple_of(CADA) {
            debug_assert!(self.marcas.last().is_none_or(|m| m.clave <= clave));
            self.marcas.push(Marca { clave, secuencia: self.total, en });
        }
        Ok(())
    }

    pub fn confirmar(&mut self) -> io::Result<()> {
        self.registro.confirmar()
    }

    pub fn sincronizar(&mut self) -> io::Result<()> {
        self.registro.sincronizar()
    }

    pub fn pagina(&self, desde: Option<u64>, hasta: Option<u64>, limite: u64) -> io::Result<Pagina> {
        let limite = limite.max(1);
        let ini = match desde {
            Some(d) => self.primera_desde(d)?,
            None => 1,
        };
        let fin = match hasta {
            Some(h) => self.ultima_hasta(h)?,
            None => self.total,
        };
        if fin < ini {
            return Ok(Pagina { apuntes: vec![], mas_antiguas: ini.min(fin + 1) > 1, mas_recientes: ini.max(fin + 1) <= self.total });
        }
        let apuntes = if desde.is_some() {
            let fin_primera = self.ultima_hasta(self.clave(ini)?)?.min(fin);
            if fin_primera + 1 - ini >= limite {
                self.leer(ini, fin_primera)?
            } else {
                let b = (ini + limite - 1).min(fin);
                let mut v = self.leer(ini, (b + 1).min(fin))?;
                if v.len() as u64 > b + 1 - ini {
                    let partida = v.pop().expect("leída").clave;
                    v.retain(|a| a.clave != partida);
                }
                v
            }
        } else {
            let ini_ultima = self.primera_desde(self.clave(fin)?)?.max(ini);
            if fin + 1 - ini_ultima >= limite {
                self.leer(ini_ultima, fin)?
            } else {
                let a = (fin + 1).saturating_sub(limite).max(ini);
                let mut v = self.leer(a.saturating_sub(1).max(ini), fin)?;
                if v.len() as u64 > fin + 1 - a {
                    let partida = v.remove(0).clave;
                    v.retain(|x| x.clave != partida);
                }
                v
            }
        };
        let (primera, ultima) = (apuntes[0].secuencia, apuntes[apuntes.len() - 1].secuencia);
        Ok(Pagina { apuntes, mas_antiguas: primera > 1, mas_recientes: ultima < self.total })
    }

    fn clave(&self, s: u64) -> io::Result<u64> {
        Ok(self.leer(s, s)?[0].clave)
    }

    fn primera_desde(&self, k: u64) -> io::Result<u64> {
        let b = self.marcas.partition_point(|m| m.clave < k);
        if b == 0 {
            return Ok(1);
        }
        let fin_bloque = self.marcas.get(b).map_or(self.total, |m| m.secuencia - 1);
        let bloque = self.leer(self.marcas[b - 1].secuencia, fin_bloque)?;
        Ok(bloque.iter().find(|a| a.clave >= k).map_or(fin_bloque + 1, |a| a.secuencia))
    }

    fn ultima_hasta(&self, k: u64) -> io::Result<u64> {
        let b = self.marcas.partition_point(|m| m.clave <= k);
        if b == 0 {
            return Ok(0);
        }
        let fin_bloque = self.marcas.get(b).map_or(self.total, |m| m.secuencia - 1);
        let bloque = self.leer(self.marcas[b - 1].secuencia, fin_bloque)?;
        Ok(bloque.iter().rev().find(|a| a.clave <= k).expect("la marca la cumple").secuencia)
    }

    fn leer(&self, a: u64, b: u64) -> io::Result<Vec<Apunte>> {
        let m = &self.marcas[((a - 1) / CADA) as usize];
        let mut v = Vec::with_capacity((b + 1 - a) as usize);
        let (mut seg, mut off, mut s) = (m.en.segmento, m.en.desplazamiento, m.secuencia);
        let mut buf = Vec::new();
        while s <= b {
            let mut f = BufReader::new(File::open(self.dir.join(nombre_segmento(seg)))?);
            f.seek(SeekFrom::Start(off))?;
            let antes = s;
            while s <= b {
                buf.resize(CABECERA, 0);
                match f.read_exact(&mut buf) {
                    Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
                    r => r?,
                }
                let len = u32::from_le_bytes(buf[0..4].try_into().unwrap()) as usize;
                buf.resize(CABECERA + len.min(crate::MAX_DATOS + FIJO), 0);
                f.read_exact(&mut buf[CABECERA..])?;
                let (e, _) = decodificar(&buf, 0).map_err(|f| io::Error::new(io::ErrorKind::InvalidData, match f {
                    Fallo::Truncado => "entrada del diario incompleta",
                    Fallo::Corrupto => "entrada del diario dañada",
                }))?;
                debug_assert_eq!(e.secuencia, s);
                if s >= a {
                    v.push(Apunte { secuencia: s, clave: clave_de(&e.datos), instante: e.instante, datos: e.datos[8..].to_vec() });
                }
                s += 1;
            }
            if s == antes {
                return Err(io::Error::new(io::ErrorKind::InvalidData, format!("falta la entrada {s} del diario")));
            }
            (seg, off) = (s, 0);
        }
        Ok(v)
    }
}

fn clave_de(datos: &[u8]) -> u64 {
    u64::from_le_bytes(datos[..8].try_into().expect("una entrada del diario lleva su clave"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn llenar(d: &mut Diario, claves: std::ops::RangeInclusive<u64>) -> Vec<(u64, Vec<u8>)> {
        let mut todo = Vec::new();
        for k in claves {
            for j in 0..(k % 3 + 1) {
                let datos = format!("{k}-{j}").into_bytes();
                d.anadir(k, k as i64 * 10, &datos).unwrap();
                todo.push((k, datos));
            }
            if k.is_multiple_of(50) {
                d.confirmar().unwrap();
            }
        }
        d.confirmar().unwrap();
        todo
    }

    fn de(p: &Pagina) -> Vec<(u64, Vec<u8>)> {
        p.apuntes.iter().map(|a| (a.clave, a.datos.clone())).collect()
    }

    fn esperada(todo: &[(u64, Vec<u8>)], desde: Option<u64>, hasta: Option<u64>, limite: usize) -> Vec<(u64, Vec<u8>)> {
        let sel: Vec<_> = todo.iter().filter(|(k, _)| desde.is_none_or(|d| *k >= d) && hasta.is_none_or(|h| *k <= h)).cloned().collect();
        let mut grupos: Vec<Vec<(u64, Vec<u8>)>> = Vec::new();
        for e in sel {
            match grupos.last_mut() {
                Some(g) if g[0].0 == e.0 => g.push(e),
                _ => grupos.push(vec![e]),
            }
        }
        if desde.is_none() {
            grupos.reverse();
        }
        let mut out: Vec<Vec<(u64, Vec<u8>)>> = Vec::new();
        let mut n = 0;
        for g in grupos {
            if !out.is_empty() && n + g.len() > limite {
                break;
            }
            n += g.len();
            out.push(g);
        }
        if desde.is_none() {
            out.reverse();
        }
        out.concat()
    }

    #[test]
    fn las_paginas_recortan_por_claves_enteras_hacia_atras_y_hacia_delante() {
        let dir = tempfile::tempdir().unwrap();
        let (mut d, _) = Diario::abrir(dir.path(), 4 << 10, 0).unwrap();
        let todo = llenar(&mut d, 1..=700);
        assert!(listar_segmentos(dir.path()).unwrap().len() > 3, "la lectura cruza segmentos");
        for limite in [1, 2, 3, 5, 200, 1_000, 5_000] {
            for (desde, hasta) in [(None, None), (None, Some(1)), (None, Some(300)), (Some(1), None), (Some(299), None), (Some(299), Some(310)), (Some(700), None), (Some(701), None), (None, Some(0)), (Some(400), Some(399))] {
                let p = d.pagina(desde, hasta, limite).unwrap();
                let e = esperada(&todo, desde, hasta, limite as usize);
                assert_eq!(de(&p), e, "desde {desde:?} hasta {hasta:?} límite {limite}");
                if let (Some(a), Some(z)) = (p.apuntes.first(), p.apuntes.last()) {
                    assert_eq!((p.mas_antiguas, p.mas_recientes), (a.secuencia > 1, z.secuencia < d.total()));
                }
            }
        }
        for limite in [1, 7, 200] {
            let (mut atras, mut hasta) = (Vec::new(), None);
            loop {
                let p = d.pagina(None, hasta, limite).unwrap();
                atras.splice(0..0, de(&p));
                if !p.mas_antiguas {
                    break;
                }
                hasta = Some(p.apuntes[0].clave - 1);
            }
            assert_eq!(atras, todo, "hacia atrás con límite {limite}");
            let (mut delante, mut desde) = (Vec::new(), 0);
            loop {
                let p = d.pagina(Some(desde), None, limite).unwrap();
                delante.extend(de(&p));
                if !p.mas_recientes {
                    break;
                }
                desde = p.apuntes.last().unwrap().clave + 1;
            }
            assert_eq!(delante, todo, "hacia delante con límite {limite}");
        }
    }

    #[test]
    fn al_abrir_se_trunca_lo_posterior_a_la_foto_y_se_sigue_sin_huecos() {
        let dir = tempfile::tempdir().unwrap();
        let (mut d, _) = Diario::abrir(dir.path(), 4 << 10, 0).unwrap();
        let todo = llenar(&mut d, 1..=600);
        drop(d);
        let (mut d, avisos) = Diario::abrir(dir.path(), 4 << 10, 400).unwrap();
        assert!(avisos.is_empty(), "{avisos:?}");
        let quedan: Vec<_> = todo.iter().filter(|(k, _)| *k <= 400).cloned().collect();
        assert_eq!(d.total(), quedan.len() as u64);
        assert_eq!(de(&d.pagina(Some(0), None, 10_000).unwrap()), quedan);
        llenar(&mut d, 401..=600);
        drop(d);
        let (d, _) = Diario::abrir(dir.path(), 4 << 10, u64::MAX).unwrap();
        assert_eq!(de(&d.pagina(Some(0), None, 10_000).unwrap()), todo);
        drop(d);
        let (d, _) = Diario::abrir(dir.path(), 4 << 10, 0).unwrap();
        assert_eq!((d.total(), d.pagina(None, None, 200).unwrap()), (0, Pagina::default()));
        let (d, avisos) = Diario::abrir(&dir.path().join("otro"), 4 << 10, 7).unwrap();
        assert!(d.total() == 0 && matches!(avisos[..], [Aviso::DiarioPerdido { .. }]), "{avisos:?}");
    }

    #[test]
    fn una_cola_cortada_se_repara_y_avisa() {
        let dir = tempfile::tempdir().unwrap();
        let (mut d, _) = Diario::abrir(dir.path(), 64 << 20, 0).unwrap();
        let todo = llenar(&mut d, 1..=20);
        drop(d);
        let seg = listar_segmentos(dir.path()).unwrap().pop().unwrap().ruta;
        let len = fs::metadata(&seg).unwrap().len();
        OpenOptions::new().write(true).open(&seg).unwrap().set_len(len - 3).unwrap();
        let (d, avisos) = Diario::abrir(dir.path(), 64 << 20, u64::MAX).unwrap();
        assert!(matches!(avisos[..], [Aviso::RegistroTruncado { .. }]), "{avisos:?}");
        assert_eq!(de(&d.pagina(Some(0), None, 1_000).unwrap()), todo[..todo.len() - 1]);
    }

    #[test]
    #[ignore]
    fn historial_largo() {
        use std::time::Instant;
        let dir = tempfile::tempdir().unwrap();
        let (mut d, _) = Diario::abrir(dir.path(), 64 << 20, 0).unwrap();
        let datos = vec![7u8; 120];
        let t = Instant::now();
        for i in 0..100_000u64 {
            d.anadir(i / 2 + 1, i as i64, &datos).unwrap();
            if i % 8 == 7 {
                d.confirmar().unwrap();
            }
        }
        d.sincronizar().unwrap();
        let escribir = t.elapsed();
        let bytes: u64 = listar_segmentos(dir.path()).unwrap().iter().map(|s| fs::metadata(&s.ruta).unwrap().len()).sum();
        drop(d);
        let t = Instant::now();
        let (d, _) = Diario::abrir(dir.path(), 64 << 20, u64::MAX).unwrap();
        let abrir = t.elapsed();
        let medir = |desde, hasta, limite| {
            let t = Instant::now();
            let n = (0..100).map(|_| d.pagina(desde, hasta, limite).unwrap().apuntes.len()).sum::<usize>() / 100;
            (t.elapsed() / 100, n)
        };
        let ultimas = medir(None, None, 200);
        let mitad = medir(None, Some(25_000), 1_000);
        let principio = medir(Some(0), None, 200);
        println!("100.000 entradas, {bytes} bytes: escribir {escribir:?}, abrir e indexar {abrir:?}; página de las últimas 200 {:?} ({}), 1.000 hasta la mitad {:?} ({}), 200 desde el principio {:?} ({})", ultimas.0, ultimas.1, mitad.0, mitad.1, principio.0, principio.1);
        assert_eq!((ultimas.1, mitad.1, principio.1), (200, 1_000, 200));
    }

    #[test]
    fn una_clave_mayor_que_un_bloque_de_marcas_sale_entera() {
        let dir = tempfile::tempdir().unwrap();
        let (mut d, _) = Diario::abrir(dir.path(), 4 << 10, 0).unwrap();
        for k in [1].into_iter().chain(std::iter::repeat_n(2, CADA as usize + 1)).chain([3, 4]) {
            d.anadir(k, 0, b"x").unwrap();
        }
        d.confirmar().unwrap();
        drop(d);
        let (d, _) = Diario::abrir(dir.path(), 4 << 10, 3).unwrap();
        assert_eq!(d.total(), CADA + 3);
        for p in [d.pagina(Some(2), None, 2).unwrap(), d.pagina(None, Some(2), 2).unwrap()] {
            assert!(p.mas_antiguas && p.mas_recientes);
            assert_eq!(p.apuntes.len() as u64, CADA + 1);
            assert!(p.apuntes.iter().all(|a| a.clave == 2));
        }
    }
}
