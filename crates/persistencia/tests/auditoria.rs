use persistencia::{Almacen, Aviso, Config, Diario, Foto, Sincronia, CADA};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::tempdir;

fn config() -> Config {
    Config {
        sincronia: Sincronia::Nunca,
        ..Config::default()
    }
}
fn abrir(dir: &Path) -> Almacen {
    Almacen::abrir(dir, config()).unwrap()
}
fn foto(dir: &Path, n: u64) -> PathBuf {
    dir.join(format!("foto-{n:020}.zst"))
}
fn log(dir: &Path, n: u64) -> PathBuf {
    dir.join(format!("registro-{n:020}.log"))
}
fn guardar(a: &Almacen, n: u64) {
    a.fotos()
        .guardar(&Foto::nueva(n, n as i64, n.to_le_bytes().to_vec()))
        .unwrap();
}

// Una foto válida puede cubrir segmentos que ya no están. Simular la pérdida
// del tramo posterior sólo en una copia temporal antes de reabrir el escritor.
fn preparar(dir: &Path, completa: bool, posterior: bool) {
    let mut a = Almacen::abrir(
        dir,
        Config {
            max_segmento: 1,
            ..config()
        },
    )
    .unwrap();
    for n in 1..=if posterior { 121 } else { 120 } {
        assert_eq!(a.registro().anadir(n as i64, 2, &[]).unwrap(), n);
        if n == 100 || n == 120 {
            guardar(&a, n);
        }
    }
    drop(a);
    if !completa {
        for n in 101..=120 {
            fs::remove_file(log(dir, n)).unwrap();
        }
    }
}

#[test]
fn per_01_una_foto_rota_con_registro_completo_admite_continuar() {
    let d = tempdir().unwrap();
    preparar(d.path(), true, true);
    fs::write(foto(d.path(), 120), b"corte").unwrap();
    let mut a = abrir(d.path());
    let r = a.recuperar().unwrap();
    assert_eq!(r.foto.unwrap().secuencia, 100);
    assert_eq!(
        r.entradas_posteriores
            .map(|e| e.secuencia)
            .collect::<Vec<_>>(),
        (101..=121).collect::<Vec<_>>()
    );
    assert_eq!(a.registro().anadir(122, 2, &[]).unwrap(), 122);
}

#[test]
fn per_01_no_escribir_tras_un_hueco_desde_la_ultima_foto_valida() {
    let d = tempdir().unwrap();
    preparar(d.path(), false, true);
    fs::write(foto(d.path(), 120), b"corte").unwrap();
    let antes = fs::read(log(d.path(), 121)).unwrap();
    {
        let mut a = abrir(d.path());
        {
            let r = a.recuperar().unwrap();
            assert_eq!(r.foto.unwrap().secuencia, 100);
            assert!(r.avisos.contains(&Aviso::Hueco {
                esperada: 101,
                hallada: 121
            }));
        }
        let alta = a.registro().anadir(122, 2, &[]);
        assert!(alta.is_err(), "se escribió {alta:?} sin 101..120");
    }
    assert_eq!(fs::read(log(d.path(), 121)).unwrap(), antes);
}

#[test]
fn per_02_el_nombre_de_una_foto_corrupta_no_reserva_secuencias() {
    let d = tempdir().unwrap();
    preparar(d.path(), false, false);
    assert_eq!(abrir(d.path()).registro().siguiente_secuencia(), 121);
    fs::write(foto(d.path(), 120), b"corte").unwrap();
    {
        let mut a = abrir(d.path());
        let r = a.recuperar().unwrap();
        assert_eq!(r.foto.unwrap().secuencia, 100);
        assert_eq!(r.entradas_posteriores.count(), 0);
        let siguiente = a.registro().siguiente_secuencia();
        let guarda = a.fotos().guardar(&Foto::nueva(101, 101, vec![1])).is_ok();
        let escribe = a.registro().anadir(121, 2, &[]).is_ok();
        assert!(
            !guarda && !escribe,
            "lector en 100, escritor en {siguiente}, guarda={guarda}, escribe={escribe}"
        );
    }
}

#[test]
fn per_03_dano_intermedio() {
    comprobar_bloqueo(false);
}
#[test]
fn per_03_ultima_entrada_incompleta() {
    comprobar_bloqueo(true);
}
fn comprobar_bloqueo(cola: bool) {
    let d = tempdir().unwrap();
    let p = log(d.path(), 1);
    let mut a = abrir(d.path());
    for i in 1..=3 {
        a.registro().anadir(i, 1, b"control").unwrap();
    }
    drop(a);
    let mut bytes = fs::read(&p).unwrap();
    let mitad = bytes.len() / 2;
    if cola {
        bytes.pop();
    } else {
        bytes[mitad] ^= 1;
    }
    fs::write(&p, &bytes).unwrap();
    let apertura = Almacen::abrir(d.path(), config());
    assert!(
        apertura.is_err() && fs::read(&p).unwrap() == bytes,
        "bloqueado={}, antes={}, después={}",
        apertura.is_err(),
        bytes.len(),
        fs::metadata(&p).unwrap().len()
    );
}

#[test]
fn per_04_un_error_de_lectura_no_equivale_a_foto_corrupta() {
    let d = tempdir().unwrap();
    let mut a = abrir(d.path());
    a.registro().anadir(1, 2, &[]).unwrap();
    guardar(&a, 1);
    drop(a);
    fs::create_dir(foto(d.path(), 2)).unwrap();
    if let Ok(a) = Almacen::abrir(d.path(), config()) {
        assert!(
            a.recuperar().is_err(),
            "la ruta de la foto no es un archivo legible"
        );
    }
}

#[test]
fn per_05_un_lote_fallido_no_se_confirma_a_medias_al_reintentar() {
    let d = tempdir().unwrap();
    let cfg = Config {
        max_segmento: 1,
        ..config()
    };
    let mut a = Almacen::abrir(d.path(), cfg).unwrap();
    let obstaculo = log(d.path(), 2);
    fs::create_dir(&obstaculo).unwrap();
    let lote = [(1, 1, &b"A"[..]), (2, 1, &b"B"[..])];
    let fallo = a.registro().anadir_lote(lote).unwrap_err();
    fs::remove_dir(&obstaculo).unwrap();
    let reintento = a.registro().anadir_lote(lote);
    drop(a);
    let datos: Vec<_> = Almacen::abrir(d.path(), cfg)
        .unwrap()
        .recuperar()
        .unwrap()
        .entradas_posteriores
        .map(|e| e.datos)
        .collect();
    eprintln!(
        "error {:?}, reintento {reintento:?}, datos {datos:?}",
        fallo.kind()
    );
    if reintento.is_ok() {
        assert_eq!(datos, [b"A", b"B"]);
    }
}

#[test]
fn per_06_la_recuperacion_materializa_toda_la_cola_en_orden() {
    let d = tempdir().unwrap();
    let mut a = abrir(d.path());
    let datos = [42; 1024];
    a.registro()
        .anadir_lote((1..=2048).map(|t| (t, 1, datos.as_slice())))
        .unwrap();
    let r = a.recuperar().unwrap();
    assert_eq!(r.entradas_posteriores.len(), 2048);
    let bytes: usize = r
        .entradas_posteriores
        .enumerate()
        .map(|(i, e)| {
            assert_eq!(e.secuencia, i as u64 + 1);
            e.datos.len()
        })
        .sum();
    assert_eq!(bytes, 2 << 20);
}

#[test]
fn per_07_y_10_foto_compresible_y_compactacion_con_respaldo_valido() {
    let d = tempdir().unwrap();
    let mut a = Almacen::abrir(
        d.path(),
        Config {
            max_segmento: 1,
            ..config()
        },
    )
    .unwrap();
    for n in 1..=3 {
        a.registro().anadir(n, 2, &[]).unwrap();
    }
    let bytes = vec![0; 1 << 20];
    a.fotos()
        .guardar(&Foto::nueva(1, 1, bytes.clone()))
        .unwrap();
    guardar(&a, 2);
    fs::write(foto(d.path(), 2), b"corte").unwrap();
    eprintln!(
        "foto de {} bytes ocupa {} bytes",
        bytes.len(),
        fs::metadata(foto(d.path(), 1)).unwrap().len()
    );
    assert_eq!(a.compactar().unwrap(), 1);
    let r = a.recuperar().unwrap();
    assert_eq!(r.foto.unwrap().datos, bytes);
    assert_eq!(
        r.entradas_posteriores
            .map(|e| e.secuencia)
            .collect::<Vec<_>>(),
        [2, 3]
    );
}

#[test]
fn per_11_una_foto_rota_no_desplaza_un_respaldo_valido() {
    let d = tempdir().unwrap();
    let mut a = Almacen::abrir(
        d.path(),
        Config {
            fotos_conservadas: 2,
            ..config()
        },
    )
    .unwrap();
    for n in 1..=3 {
        a.registro().anadir(n, 2, &[]).unwrap();
        guardar(&a, n as u64);
        if n == 2 {
            fs::write(foto(d.path(), 2), b"corte").unwrap();
        }
    }
    assert_eq!(a.recuperar().unwrap().foto.unwrap().secuencia, 3);
    assert!(
        foto(d.path(), 1).exists(),
        "se podó la foto válida 1 y se conservó la dañada 2"
    );
}

#[test]
fn per_12_no_borra_temporales_ajenos() {
    let d = tempdir().unwrap();
    let p = d.path().join("notas.tmp");
    fs::write(&p, b"ajeno").unwrap();
    drop(abrir(d.path()));
    assert_eq!(fs::read(p).ok().as_deref(), Some(&b"ajeno"[..]));
}

#[test]
fn per_13_una_foto_publicada_se_puede_reabrir_tras_cierre_normal() {
    let d = tempdir().unwrap();
    let mut a = Almacen::abrir(d.path(), Config::default()).unwrap();
    a.registro().anadir(1, 2, &[]).unwrap();
    guardar(&a, 1);
    drop(a);
    let r = abrir(d.path()).recuperar().unwrap();
    assert_eq!(r.foto.unwrap().secuencia, 1);
    assert!(r.avisos.is_empty());
}

#[test]
fn per_14_rechazar_clave_decreciente_sin_cambiar_el_diario() {
    let d = tempdir().unwrap();
    let (mut diario, _) = Diario::abrir(d.path(), 1024, 0).unwrap();
    diario.anadir(2, 10, b"uno").unwrap();
    diario.anadir(2, 11, b"dos").unwrap();
    let respuesta = diario.anadir(1, 12, b"atras");
    assert_eq!((respuesta.is_err(), diario.total()), (true, 2));
}

#[test]
fn per_15_dos_entradas_distintas_con_la_misma_secuencia() {
    let d = tempdir().unwrap();
    let otro = tempdir().unwrap();
    abrir(d.path()).registro().anadir(1, 1, b"A").unwrap();
    abrir(otro.path()).registro().anadir(1, 1, b"B").unwrap();
    let p = log(d.path(), 1);
    let mut bytes = fs::read(&p).unwrap();
    bytes.extend(fs::read(log(otro.path(), 1)).unwrap());
    fs::write(p, bytes).unwrap();
    if let Ok(a) = Almacen::abrir(d.path(), config()) {
        {
            let r = a.recuperar().unwrap();
            assert!(
                !r.avisos.is_empty(),
                "se recuperó sin aviso sólo {:?}",
                r.entradas_posteriores.map(|e| e.datos).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn per_16_dos_escritores_no_pueden_confirmar_la_misma_secuencia() {
    let d = tempdir().unwrap();
    let mut a = abrir(d.path());
    if let Ok(mut b) = Almacen::abrir(d.path(), config()) {
        let s = a.registro().anadir(1, 1, b"A").unwrap();
        if let Ok(t) = b.registro().anadir(2, 1, b"B") {
            assert_ne!(s, t);
        }
    }
}

#[test]
fn per_17_una_entrada_sin_clave_da_error_en_vez_de_panico() {
    let d = tempdir().unwrap();
    abrir(d.path()).registro().anadir(1, 1, b"corto").unwrap();
    assert!(Diario::abrir(d.path(), 1024, 10).is_err());
}

#[test]
fn per_17_el_diario_no_acepta_otro_tipo_de_entrada() {
    let d = tempdir().unwrap();
    abrir(d.path())
        .registro()
        .anadir(1, 9, &1_u64.to_le_bytes())
        .unwrap();
    assert!(Diario::abrir(d.path(), 1024, 10).is_err());
}

#[test]
fn per_18_crc32_ieee_conocido() {
    assert_eq!(persistencia::crc32(b""), 0);
    assert_eq!(persistencia::crc32(b"123456789"), 0xcbf43926);
}

#[test]
fn per_19_y_20_formato_del_registro_y_datos_independientes() {
    let d = tempdir().unwrap();
    let mut a = abrir(d.path());
    let mut datos = [7, 8, 9];
    a.registro().anadir(-2, 17, &datos).unwrap();
    datos.fill(0);
    let bytes = fs::read(log(d.path(), 1)).unwrap();
    assert_eq!(bytes.len(), 8 + 18 + 3);
    assert_eq!(&bytes[..4], &21_u32.to_le_bytes());
    assert_eq!(&bytes[8..16], &1_u64.to_le_bytes());
    assert_eq!(&bytes[16..24], &(-2_i64).to_le_bytes());
    assert_eq!(&bytes[24..26], &17_u16.to_le_bytes());
    assert_eq!(
        a.recuperar()
            .unwrap()
            .entradas_posteriores
            .next()
            .unwrap()
            .datos,
        [7, 8, 9]
    );
}

#[test]
fn per_08_09_21_22_reabrir_y_paginar_sin_partir_una_clave_grande() {
    let d = tempdir().unwrap();
    let (mut diario, _) = Diario::abrir(d.path(), 4096, 0).unwrap();
    for k in [1]
        .into_iter()
        .chain(std::iter::repeat_n(2, CADA as usize + 1))
        .chain([3, 4])
    {
        diario.anadir(k, 0, b"x").unwrap();
    }
    diario.confirmar().unwrap();
    drop(diario);
    let (mut diario, avisos) = Diario::abrir(d.path(), 4096, 3).unwrap();
    assert!(avisos.is_empty());
    assert_eq!(diario.total(), CADA + 3);
    diario.anadir(4, 1, b"nuevo").unwrap();
    diario.confirmar().unwrap();
    let a = diario.pagina(Some(2), None, 2).unwrap();
    let b = diario.pagina(None, Some(2), 2).unwrap();
    assert_eq!(a, b);
    assert!(a.mas_antiguas && a.mas_recientes);
    assert_eq!(a.apuntes.len() as u64, CADA + 1);
    assert!(a.apuntes.iter().all(|e| e.clave == 2));
    let cola = diario.pagina(None, None, 2).unwrap();
    assert_eq!(
        cola.apuntes.iter().map(|e| e.clave).collect::<Vec<_>>(),
        [3, 4]
    );
    assert_eq!(cola.apuntes[1].datos, b"nuevo");
}

#[test]
fn per_21_limite_maximo_no_desborda_la_pagina() {
    let d = tempdir().unwrap();
    let (mut diario, _) = Diario::abrir(d.path(), 4096, 0).unwrap();
    for k in 1..=4 {
        diario.anadir(k, 0, b"x").unwrap();
    }
    diario.confirmar().unwrap();
    let normal = diario.pagina(Some(2), None, 3).unwrap();
    assert_eq!(normal.apuntes.len(), 3);
    assert_eq!(diario.pagina(Some(2), None, u64::MAX).unwrap(), normal);
}
