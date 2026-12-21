use persistencia::{Almacen, Aviso, Config, Diario, Foto, Sincronia};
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
    let (mut a, r) = Almacen::abrir_y_recuperar(d.path(), config()).unwrap();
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
        let (mut a, r) = Almacen::abrir_y_recuperar(d.path(), config()).unwrap();
        assert_eq!(r.foto.unwrap().secuencia, 100);
        assert!(r.avisos.contains(&Aviso::Hueco {
            esperada: 101,
            hallada: 121
        }));
        assert!(a.solo_consulta());
        assert!(a.compactar().is_err());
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
        let (mut a, r) = Almacen::abrir_y_recuperar(d.path(), config()).unwrap();
        assert_eq!(r.foto.unwrap().secuencia, 100);
        assert_eq!(r.entradas_posteriores.count(), 0);
        assert!(r.avisos.contains(&Aviso::FaltaHistorial { desde: 101, hasta: 120 }));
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
fn per_03_dano_incluso_antes_de_la_foto_o_despues_del_hueco() {
    for sec in [1, 122] {
        let d = tempdir().unwrap();
        preparar(d.path(), false, true);
        fs::write(foto(d.path(), 120), b"corte").unwrap();
        fs::write(log(d.path(), sec), b"incompleto").unwrap();
        let tmp = d.path().join("foto-00000000000000000121.tmp");
        fs::write(&tmp, b"pendiente").unwrap();
        assert!(matches!(Almacen::abrir(d.path(), config()), Err(e) if e.kind() == std::io::ErrorKind::InvalidData));
        assert_eq!(fs::read(log(d.path(), sec)).unwrap(), b"incompleto");
        assert_eq!(fs::read(tmp).unwrap(), b"pendiente");
    }
}

#[test]
fn per_04_un_error_de_lectura_no_equivale_a_foto_corrupta() {
    let d = tempdir().unwrap();
    let mut a = abrir(d.path());
    a.registro().anadir(1, 2, &[]).unwrap();
    guardar(&a, 1);
    drop(a);
    fs::create_dir(foto(d.path(), 2)).unwrap();
    assert!(Almacen::abrir_y_recuperar(d.path(), config()).is_err());
    assert!(Almacen::abrir(d.path(), config()).is_err());
}

#[test]
fn per_05_un_lote_fallido_exige_reabrir_antes_de_continuar() {
    let d = tempdir().unwrap();
    let cfg = Config { max_segmento: 1, ..config() };
    let mut a = Almacen::abrir(d.path(), cfg).unwrap();
    let obstaculo = log(d.path(), 2);
    fs::create_dir(&obstaculo).unwrap();
    let lote = [(1, 1, &b"A"[..]), (2, 1, &b"B"[..])];
    assert!(a.registro().anadir_lote(lote).is_err());
    fs::remove_dir(&obstaculo).unwrap();
    assert!(a.registro().anadir_lote(lote).is_err());
    assert!(a.registro().confirmar().is_err());
    assert!(a.registro().sincronizar().is_err());
    assert!(a.registro().anadir_ubicado(2, 1, b"B").is_err());
    drop(a);
    let (mut a, r) = Almacen::abrir_y_recuperar(d.path(), cfg).unwrap();
    assert_eq!(r.entradas_posteriores.map(|e| e.datos).collect::<Vec<_>>(), [b"A"]);
    assert_eq!(a.registro().anadir(2, 1, b"B").unwrap(), 2);
    drop(a);
    let (_, r) = Almacen::abrir_y_recuperar(d.path(), cfg).unwrap();
    assert_eq!(r.entradas_posteriores.map(|e| e.datos).collect::<Vec<_>>(), [b"A", b"B"]);
}

#[test]
fn per_11_una_foto_rota_no_desplaza_un_respaldo_valido() {
    let d = tempdir().unwrap();
    let cfg = Config { fotos_conservadas: 2, ..config() };
    let mut a = Almacen::abrir(d.path(), cfg).unwrap();
    for i in 1..=4 {
        a.registro().anadir(i, 2, &[]).unwrap();
        guardar(&a, i as u64);
        if i == 2 { fs::write(foto(d.path(), 2), b"corte").unwrap(); }
        if i == 3 { assert!(foto(d.path(), 1).exists()); }
    }
    assert!(!foto(d.path(), 1).exists());
    assert_eq!(fs::read(foto(d.path(), 2)).unwrap(), b"corte");
    assert!(foto(d.path(), 3).exists());
    assert!(foto(d.path(), 4).exists());
}

#[test]
fn per_12_no_borra_temporales_ajenos() {
    let d = tempdir().unwrap();
    let nombres = ["notas.tmp", "foto-1.tmp", "foto-0000000000000000000x.tmp"];
    for nombre in nombres {
        fs::write(d.path().join(nombre), b"ajeno").unwrap();
    }
    drop(abrir(d.path()));
    for nombre in nombres {
        assert_eq!(fs::read(d.path().join(nombre)).unwrap(), b"ajeno");
    }
}

#[test]
fn per_13_una_foto_publicada_se_puede_reabrir_tras_cierre_normal() {
    let d = tempdir().unwrap();
    let mut a = Almacen::abrir(d.path(), Config::default()).unwrap();
    a.registro().anadir(1, 2, &[]).unwrap();
    guardar(&a, 1);
    guardar(&a, 1);
    drop(a);
    let (_, r) = Almacen::abrir_y_recuperar(d.path(), config()).unwrap();
    assert_eq!(r.foto.unwrap().secuencia, 1);
    assert!(r.avisos.is_empty());
}

fn cronica(dir: &Path) {
    let (mut d, _) = Diario::abrir(dir, 1, 0).unwrap();
    for i in 1..=5 {
        d.anadir(i, i as i64, b"suceso").unwrap();
    }
    d.confirmar().unwrap();
}

#[test]
fn per_dt02_la_cronica_derivada_recorta_un_dano_intermedio_y_no_admite_huecos() {
    let d = tempdir().unwrap();
    cronica(d.path());
    let mut bytes = fs::read(log(d.path(), 3)).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    fs::write(log(d.path(), 3), bytes).unwrap();
    let (diario, avisos) = Diario::abrir(d.path(), 1, 5).unwrap();
    assert_eq!(diario.total(), 2);
    assert!(matches!(avisos[..], [Aviso::RegistroCorrupto { .. }, Aviso::SegmentoDescartado { .. }, Aviso::SegmentoDescartado { .. }]), "{avisos:?}");

    let d = tempdir().unwrap();
    cronica(d.path());
    fs::remove_file(log(d.path(), 3)).unwrap();
    assert!(matches!(Diario::abrir(d.path(), 1, 5), Err(e) if e.kind() == std::io::ErrorKind::InvalidData));
    assert!([1, 2, 4, 5].iter().all(|&n| log(d.path(), n).exists()));
}
