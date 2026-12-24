use crate::faccion::Faccion;
use crate::tipos::{Cargo, Cargos, FaccionId, HeroeId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCargo {
    PlazaAjena,
    NoCiudadano,
    NoReside,
    SinGobernador,
    Marcado,
    Recluta,
}

pub fn asignar_cargo_local(cargos: &mut Cargos, faccion_de_la_plaza: FaccionId, dueña: &Faccion, cargo: Cargo, h: HeroeId, reside: bool) -> Result<(), ErrorCargo> {
    if faccion_de_la_plaza != dueña.id {
        return Err(ErrorCargo::PlazaAjena);
    }
    if !dueña.es_ciudadano(h) {
        return Err(ErrorCargo::NoCiudadano);
    }
    if dueña.marcas.contains_key(&h) {
        return Err(ErrorCargo::Marcado);
    }
    if dueña.reclutas.contains(&h) {
        return Err(ErrorCargo::Recluta);
    }
    if !reside {
        return Err(ErrorCargo::NoReside);
    }
    if cargo != Cargo::Gobernador && !cargos.ocupado(Cargo::Gobernador) {
        return Err(ErrorCargo::SinGobernador);
    }
    cargos.fijar(cargo, Some(h));
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::faccion::pruebas::con_faccion;
    use crate::faccion::Facciones;

    fn micenas() -> Facciones {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[11]);
        fs
    }

    #[test]
    fn un_recluta_no_recibe_cargo_local() {
        let mut fs = micenas();
        let mut f = fs.get(1).unwrap().clone();
        f.reclutas.insert(11);
        fs.insertar(f);
        assert_eq!(asignar_cargo_local(&mut Cargos::default(), 1, fs.get(1).unwrap(), Cargo::Gobernador, 11, true), Err(ErrorCargo::Recluta));
    }

    #[test]
    fn el_designado_debe_ser_ciudadano_de_la_faccion() {
        let fs = micenas();
        let mut c = Cargos::default();
        assert_eq!(asignar_cargo_local(&mut c, 1, fs.get(1).unwrap(), Cargo::Gobernador, 99, true), Err(ErrorCargo::NoCiudadano));
        assert_eq!(asignar_cargo_local(&mut c, 2, fs.get(1).unwrap(), Cargo::Gobernador, 10, true), Err(ErrorCargo::PlazaAjena));
    }

    #[test]
    fn un_marcado_no_tiene_cargos() {
        let mut fs = micenas();
        fs.otorgar_marcado(1, 20, crate::faccion::Marca::Permanente).unwrap();
        let mut c = Cargos::default();
        assert_eq!(asignar_cargo_local(&mut c, 1, fs.get(1).unwrap(), Cargo::Gobernador, 20, true), Err(ErrorCargo::Marcado));
    }

    #[test]
    fn el_resto_de_cargos_exige_que_ya_haya_gobernador() {
        let fs = micenas();
        let mut c = Cargos::default();
        assert_eq!(asignar_cargo_local(&mut c, 1, fs.get(1).unwrap(), Cargo::Tesorero, 11, true), Err(ErrorCargo::SinGobernador));
        asignar_cargo_local(&mut c, 1, fs.get(1).unwrap(), Cargo::Gobernador, 10, true).unwrap();
        asignar_cargo_local(&mut c, 1, fs.get(1).unwrap(), Cargo::Tesorero, 11, true).unwrap();
        assert_eq!(c.titular(Cargo::Tesorero), Some(11));
        asignar_cargo_local(&mut c, 1, fs.get(1).unwrap(), Cargo::General, 10, true).unwrap();
        assert_eq!(c.vaciar_de(10), vec![Cargo::Gobernador, Cargo::General], "un héroe puede ocupar varios");
    }

    #[test]
    fn q4_hay_que_residir_para_ser_designado() {
        let fs = micenas();
        let mut c = Cargos::default();
        assert_eq!(asignar_cargo_local(&mut c, 1, fs.get(1).unwrap(), Cargo::Gobernador, 11, false), Err(ErrorCargo::NoReside));
        assert!(!c.ocupado(Cargo::Gobernador));
    }
}
