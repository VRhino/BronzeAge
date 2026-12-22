use super::ids;
use super::vista::Perspectiva;
use contrato::v1 as pb;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ambito {
    Heroe(u64),
    Faccion(u32),
    Asentamiento(u64),
    Campamento(u32),
    Batalla(u64),
    Vista(Perspectiva),
    Admin,
}

impl Ambito {
    fn tipo(self) -> pb::AmbitoTipo {
        match self {
            Ambito::Heroe(_) => pb::AmbitoTipo::AmbitoHeroe,
            Ambito::Faccion(_) => pb::AmbitoTipo::AmbitoFaccion,
            Ambito::Asentamiento(_) => pb::AmbitoTipo::AmbitoAsentamiento,
            Ambito::Campamento(_) => pb::AmbitoTipo::AmbitoCampamento,
            Ambito::Batalla(_) => pb::AmbitoTipo::AmbitoBatalla,
            Ambito::Vista(_) => pb::AmbitoTipo::AmbitoVista,
            Ambito::Admin => pb::AmbitoTipo::AmbitoAdmin,
        }
    }

    fn id(self, uuid_de_batalla: &dyn Fn(u64) -> String) -> String {
        match self {
            Ambito::Heroe(h) => ids::heroe(h),
            Ambito::Faccion(f) | Ambito::Vista(Perspectiva::Faccion(f)) => ids::faccion(f),
            Ambito::Vista(Perspectiva::Heroe(h) | Perspectiva::Grupo { faccion: None, heroe: h }) => ids::heroe(h),
            Ambito::Vista(Perspectiva::Grupo { faccion: Some(f), .. }) => ids::faccion(f),
            Ambito::Asentamiento(a) => ids::asentamiento(a),
            Ambito::Campamento(c) => ids::campamento(c),
            Ambito::Batalla(b) => uuid_de_batalla(b),
            Ambito::Admin => String::new(),
        }
    }

    pub fn a_contrato(self, uuid_de_batalla: &dyn Fn(u64) -> String) -> pb::Ambito {
        pb::Ambito { tipo: self.tipo() as i32, id: self.id(uuid_de_batalla) }
    }

    pub fn clave(self, uuid_de_batalla: &dyn Fn(u64) -> String) -> String {
        format!("{}:{}", self.tipo().as_str_name().trim_start_matches("AMBITO_"), self.id(uuid_de_batalla))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_ambito_se_nombra_con_los_ids_del_contrato_y_su_clave_es_tipo_dos_puntos_id() {
        let uuid = |b: u64| format!("uuid-{b}");
        let casos = [
            (Ambito::Heroe(3), pb::AmbitoTipo::AmbitoHeroe, "heroe-3", "HEROE:heroe-3"),
            (Ambito::Faccion(1), pb::AmbitoTipo::AmbitoFaccion, "f-1", "FACCION:f-1"),
            (Ambito::Asentamiento(7), pb::AmbitoTipo::AmbitoAsentamiento, "as-7", "ASENTAMIENTO:as-7"),
            (Ambito::Campamento(2), pb::AmbitoTipo::AmbitoCampamento, "camp-2", "CAMPAMENTO:camp-2"),
            (Ambito::Batalla(5), pb::AmbitoTipo::AmbitoBatalla, "uuid-5", "BATALLA:uuid-5"),
            (Ambito::Vista(Perspectiva::Faccion(1)), pb::AmbitoTipo::AmbitoVista, "f-1", "VISTA:f-1"),
            (Ambito::Vista(Perspectiva::Heroe(3)), pb::AmbitoTipo::AmbitoVista, "heroe-3", "VISTA:heroe-3"),
            (Ambito::Admin, pb::AmbitoTipo::AmbitoAdmin, "", "ADMIN:"),
        ];
        for (ambito, tipo, id, clave) in casos {
            let c = ambito.a_contrato(&uuid);
            assert_eq!((c.tipo, c.id.as_str(), ambito.clave(&uuid).as_str()), (tipo as i32, id, clave));
        }
        assert_eq!(Ambito::Heroe(3).clave(&uuid), "HEROE:heroe-3");
    }
}
