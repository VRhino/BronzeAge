use super::*;
use std::collections::BTreeSet;
use combate::resolucion::Informe;

pub(super) mod motivo {
    pub const VICTORIA: i64 = 1;
    pub const CONQUISTA: i64 = 2;
    pub const FUNDACION: i64 = 3;
    pub const ASCENSO: i64 = 4;
    pub const COMERCIO: i64 = 5;
}

impl Nucleo {
    pub(super) fn dar_prestigio(&mut self, t: Instante, faccion: u32, ganado: i64, motivo: i64) {
        let Some(total) = self.estado.politica.facciones.sumar_prestigio(faccion, ganado) else { return };
        self.tr.tocar(Clase::Faccion, u64::from(faccion));
        self.emitir_propio(t, "faccion.prestigio", vec![], vec![("faccion", i64::from(faccion)), ("ganado", ganado), ("total", total), ("motivo", motivo)]);
    }

    pub(super) fn prestigio_para_obras(&self, faccion: u32) -> (bool, u32) {
        let prestigio = self.estado.politica.facciones.get(faccion).map_or(0, |f| f.prestigio);
        let r = &self.estado.reglas.economia.politica.prestigio;
        (prestigio >= r.maravilla, r.estatuas.iter().filter(|&&umbral| prestigio >= umbral).count() as u32)
    }

    pub(super) fn prestigio_de_informe(&mut self, t: Instante, informe: &Informe) {
        let (ganadores, perdedores) = self.bandos_con_faccion(informe);
        self.prestigio_por_victoria(t, &ganadores, &perdedores);
    }

    pub(super) fn prestigio_por_victoria(&mut self, t: Instante, ganadores: &[(u64, u32)], perdedores: &[(u64, u32)]) {
        let victoria = self.estado.reglas.economia.politica.prestigio.victoria;
        for faccion in facciones_vencedoras(ganadores, perdedores) {
            self.dar_prestigio(t, faccion, victoria, motivo::VICTORIA);
        }
    }
}

fn facciones_vencedoras(ganadores: &[(u64, u32)], perdedores: &[(u64, u32)]) -> BTreeSet<u32> {
    ganadores.iter().map(|&(_, f)| f).filter(|&f| perdedores.iter().any(|&(_, p)| p != f)).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_gana_prestigio_la_faccion_que_vence_a_otra_y_una_sola_vez_aunque_ganen_varios_heroes() {
        assert_eq!(facciones_vencedoras(&[(1, 3), (2, 3)], &[(3, 1), (4, 3)]), BTreeSet::from([3]));
        assert!(facciones_vencedoras(&[(1, 2), (3, 2)], &[(4, 2)]).is_empty());
        assert!(facciones_vencedoras(&[(1, 2)], &[]).is_empty());
        assert_eq!(facciones_vencedoras(&[(1, 5), (2, 7)], &[(3, 2)]), BTreeSet::from([5, 7]));
    }
}
