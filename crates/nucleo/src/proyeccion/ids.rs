macro_rules! ids {
    ($($tipo:ty, $prefijo:literal, $nombre:ident, $parse:ident;)*) => {$(
        pub fn $nombre(n: $tipo) -> String {
            format!(concat!($prefijo, "-{}"), n)
        }
        pub fn $parse(s: &str) -> Option<$tipo> {
            s.strip_prefix(concat!($prefijo, "-"))?.parse().ok()
        }
    )*};
}

ids! {
    u32, "f", faccion, parse_faccion;
    u64, "as", asentamiento, parse_asentamiento;
    u64, "heroe", heroe, parse_heroe;
    u64, "esc", escuadra, parse_escuadra;
    u64, "ej", ejercito, parse_ejercito;
    u64, "car", caravana, parse_caravana;
    u64, "conv", convocatoria, parse_convocatoria;
    u32, "camp", campamento, parse_campamento;
    u64, "band", bandidos, parse_bandidos;
    u64, "acu", acuerdo, parse_acuerdo;
    u64, "ord", orden_de_mercado, parse_orden_de_mercado;
    u64, "pueblo", pueblo, parse_pueblo;
    u64, "av", avanzada, parse_avanzada;
    u64, "cerco", cerco, parse_cerco;
    u64, "obra", obra, parse_obra;
    u64, "loadout", loadout, parse_loadout;
    u32, "nodo", nodo, parse_nodo;
    u64, "mirada", mirada, parse_mirada;
    u32, "parcela", parcela, parse_parcela;
    u64, "rel", relacion, parse_relacion;
    u64, "prop", propuesta, parse_propuesta;
    u64, "grupo", grupo, parse_grupo;
    u64, "encargo", encargo, parse_encargo;
}

pub fn objeto(n: u64) -> String {
    format!("obj-{n}")
}

pub fn aeda(n: u32) -> String {
    format!("aeda-{n}")
}

pub fn aeda_residente(n: u32) -> String {
    format!("aeda-r{n}")
}

pub fn parse_aeda_residente(s: &str) -> Option<u32> {
    s.strip_prefix("aeda-r")?.parse().ok()
}

pub fn informe(heroe: u64, objetivo: &str) -> String {
    format!("insp-{heroe}-{objetivo}")
}

pub fn edificio(plaza: u64, n: u32) -> String {
    format!("ed-{plaza}-{n}")
}

pub fn recinto(plaza: u64, n: u32) -> String {
    format!("recinto-{plaza}-{n}")
}

pub fn parse_edificio(s: &str) -> Option<(u64, u32)> {
    parse_en_plaza(s.strip_prefix("ed-")?)
}

pub fn parse_recinto(s: &str) -> Option<(u64, u32)> {
    parse_en_plaza(s.strip_prefix("recinto-")?)
}

fn parse_en_plaza(resto: &str) -> Option<(u64, u32)> {
    let (plaza, n) = resto.split_once('-')?;
    Some((plaza.parse().ok()?, n.parse().ok()?))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_id_da_la_vuelta_y_no_se_confunde_con_otro() {
        assert_eq!(faccion(3), "f-3");
        assert_eq!(parse_faccion("f-3"), Some(3));
        assert_eq!(parse_ejercito(&ejercito(7)), Some(7));
        assert_eq!(parse_heroe(&heroe(7)), Some(7));
        assert_eq!(parse_pueblo(&pueblo(9)), Some(9));
        assert_eq!(parse_avanzada(&avanzada(9)), Some(9));
        assert_eq!(parse_caravana(&caravana(2)), Some(2));
        assert_eq!((aeda_residente(4).as_str(), parse_aeda_residente("aeda-r4"), parse_aeda_residente("aeda-4")), ("aeda-r4", Some(4), None));
        assert_eq!(parse_campamento(&campamento(4)), Some(4));
        assert_eq!(parse_nodo(&nodo(12)), Some(12));
        assert_eq!(parse_edificio(&edificio(5, 11)), Some((5, 11)));
        assert_eq!(parse_recinto(&recinto(5, 2)), Some((5, 2)));
        assert_eq!(informe(3, &ejercito(5)), "insp-3-ej-5");
        assert_eq!(parse_avanzada("as-9"), None);
        assert_eq!(parse_escuadra("ej-1"), None);
        assert_eq!(parse_ejercito("ej-"), None);
        assert_eq!(parse_ejercito("ej-1x"), None);
        assert_eq!(parse_edificio("ed-5"), None);
        assert_eq!(parse_recinto(&edificio(5, 1)), None);
    }
}
