use persistencia::{Almacen, Aviso, Config, Foto, Sincronia};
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
        let mut a = abrir(d.path());
        let r = a.recuperar().unwrap();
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
