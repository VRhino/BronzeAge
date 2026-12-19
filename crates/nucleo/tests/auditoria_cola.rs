use nucleo::{entidad_titulos, Carga, Estado, Reglas, PRIO_TITULOS};

fn estado() -> Estado {
    let mut e = Estado::nuevo(Reglas::default(), "prueba-cola".into(), 42, 100);
    let id = entidad_titulos();
    e.cola
        .programar(120, PRIO_TITULOS, e.generaciones.clave(id), Carga::Titulos);
    e.generaciones.subir(id);
    e.cola
        .programar(150, PRIO_TITULOS, e.generaciones.clave(id), Carga::Titulos);
    e
}

fn recuperar(bytes: &[u8]) -> Result<Estado, impl std::fmt::Debug> {
    Estado::deserializar(bytes, &Reglas::default(), "prueba-cola")
}

#[test]
fn col_05_una_cita_anulada_adelanta_la_consulta_pero_no_se_ejecuta() {
    let mut e = estado();
    let mut copia = recuperar(&e.serializar()).unwrap();
    assert_eq!(e.cola.proximo_instante(), Some(120));
    assert_eq!(copia.cola.proximo_instante(), Some(150));
    assert_eq!(e.hash(), copia.hash());
    for s in [&mut e, &mut copia] {
        let vigente = |k| s.generaciones.es_vigente(k);
        assert!(s.cola.siguiente_hasta(120, &vigente).is_none());
        let ev = s.cola.siguiente_hasta(150, &vigente).unwrap();
        assert_eq!((ev.instante, ev.secuencia), (150, 1));
        assert!(s.cola.is_empty());
    }
    assert_eq!(e.hash(), copia.hash());
}

// Localizamos el segundo evento vigente por su cabecera BAN90 para modificar
// sólo el campo bajo prueba, sin depender de un desplazamiento fijo en la foto.
fn foto_con_dos_citas() -> (Vec<u8>, usize) {
    let mut e = estado();
    let id = entidad_titulos();
    e.cola
        .programar(160, PRIO_TITULOS, e.generaciones.clave(id), Carga::Titulos);
    let bytes = e.serializar();
    assert_eq!(recuperar(&bytes).unwrap().hash(), e.hash());
    let mut cabecera = 160_i64.to_le_bytes().to_vec();
    cabecera.push(PRIO_TITULOS);
    cabecera.extend(2_u64.to_le_bytes());
    cabecera.extend(id.to_le_bytes());
    let mut indices = bytes
        .windows(cabecera.len())
        .enumerate()
        .filter(|(_, b)| *b == cabecera.as_slice());
    let inicio = indices.next().expect("falta la segunda cita").0;
    assert!(indices.next().is_none());
    (bytes, inicio)
}

#[test]
fn col_04_rechaza_prioridad_invalida_en_la_foto() {
    let (mut bytes, inicio) = foto_con_dos_citas();
    bytes[inicio + 8] = 0;
    assert!(recuperar(&bytes).is_err(), "se aceptó la prioridad 0");
}

#[test]
fn col_04_rechaza_secuencias_repetidas_en_la_foto() {
    let (mut bytes, inicio) = foto_con_dos_citas();
    bytes[inicio + 9..inicio + 17].copy_from_slice(&1_u64.to_le_bytes());
    assert!(
        recuperar(&bytes).is_err(),
        "se aceptaron dos eventos con secuencia 1"
    );
}

#[test]
fn col_04_rechaza_secuencia_futura_sin_panico() {
    let (mut bytes, inicio) = foto_con_dos_citas();
    bytes[inicio + 9..inicio + 17].copy_from_slice(&3_u64.to_le_bytes());
    assert!(
        recuperar(&bytes).is_err(),
        "se aceptó la secuencia reservada para la próxima alta"
    );
}

#[test]
fn col_06_un_plazo_antiguo_sobrevive_a_la_foto() {
    let mut e = estado();
    e.ahora = 151;
    let copia = recuperar(&e.serializar()).unwrap();
    assert_eq!(copia.ahora, 151);
    assert_eq!(copia.cola.proximo_instante(), Some(150));
}

#[test]
fn per_col_04_una_foto_integra_no_legitima_una_prioridad_invalida() {
    for invalida in [false, true] {
        let (mut bytes, inicio) = foto_con_dos_citas();
        if invalida {
            bytes[inicio + 8] = 0;
        }
        let d = tempfile::tempdir().unwrap();
        let abrir = || persistencia::Almacen::abrir(d.path(), Default::default()).unwrap();
        let mut a = abrir();
        a.registro().anadir(100, 2, &[]).unwrap();
        a.fotos().guardar(&persistencia::Foto::nueva(1, 100, bytes)).unwrap();
        drop(a);
        let copia = abrir();
        let r = copia.recuperar().unwrap();
        assert!(r.avisos.is_empty());
        assert_eq!(recuperar(&r.foto.unwrap().datos).is_err(), invalida);
    }
}
