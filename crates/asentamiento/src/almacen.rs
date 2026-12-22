use crate::recurso::{Recurso, N, TODOS};
use base::{entero, entero_arriba, Mil, UNIDAD};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Almacen {
    cantidad: [Mil; N],
    capacidad: [Mil; N],
    resto: [Mil; N],
    flujos: Option<Box<Flujos>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flujos {
    pub producido: [Mil; N],
    pub consumido: [Mil; N],
    pub produccion: [Mil; N],
}

impl Default for Flujos {
    fn default() -> Self {
        Flujos { producido: [0; N], consumido: [0; N], produccion: [0; N] }
    }
}

impl Almacen {
    pub fn nuevo(capacidad: Mil) -> Self {
        Self { cantidad: [0; N], capacidad: [capacidad; N], resto: [0; N], flujos: None }
    }

    pub fn partes(&self) -> (&[Mil; N], &[Mil; N], &[Mil; N]) {
        (&self.cantidad, &self.capacidad, &self.resto)
    }

    pub fn desde_partes(cantidad: [Mil; N], capacidad: [Mil; N], resto: [Mil; N]) -> Self {
        Self { cantidad, capacidad, resto, flujos: None }
    }

    pub fn registrar_flujos(&mut self) {
        self.flujos = Some(Box::default());
    }

    pub fn tomar_flujos(&mut self) -> Flujos {
        self.flujos.take().map_or_else(Flujos::default, |f| *f)
    }

    pub fn cantidad(&self, r: Recurso) -> Mil {
        let i = r.indice();
        self.cantidad[i] - if self.resto[i] < 0 { UNIDAD } else { 0 }
    }

    pub fn visible(&self, r: Recurso) -> Mil {
        self.cantidad[r.indice()]
    }

    pub fn disponible(&self, r: Recurso) -> Mil {
        self.cantidad[r.indice()] + self.resto[r.indice()]
    }

    pub fn capacidad(&self, r: Recurso) -> Mil {
        self.capacidad[r.indice()]
    }

    pub fn espacio(&self, r: Recurso) -> Mil {
        entero((self.capacidad(r) - self.cantidad[r.indice()]).max(0))
    }

    pub fn hueco(&self, r: Recurso) -> Mil {
        (self.capacidad(r) - self.disponible(r)).max(0)
    }

    fn ajustar(&mut self, i: usize) {
        self.resto[i] = self.resto[i].min((self.capacidad[i] - self.cantidad[i]).max(0));
        if self.cantidad[i] == 0 {
            self.resto[i] = self.resto[i].max(0);
        }
    }

    pub fn poner(&mut self, r: Recurso, n: Mil) {
        let i = r.indice();
        self.cantidad[i] = entero(n).clamp(0, entero(self.capacidad[i].max(0)));
        self.resto[i] = self.resto[i].max(0);
        self.ajustar(i);
    }

    pub fn agregar(&mut self, r: Recurso, n: Mil) -> Mil {
        let entra = entero(n.max(0)).min(self.espacio(r));
        let i = r.indice();
        self.cantidad[i] += entra;
        self.ajustar(i);
        entra
    }

    pub fn quitar(&mut self, r: Recurso, n: Mil) -> Mil {
        let sale = entero(n.max(0)).min(self.cantidad(r));
        self.cantidad[r.indice()] -= sale;
        sale
    }

    pub fn producir(&mut self, r: Recurso, n: Mil) -> Mil {
        let entra = n.max(0).min(self.hueco(r));
        let i = r.indice();
        if let Some(f) = &mut self.flujos {
            f.producido[i] += entra;
            f.produccion[i] += n.max(0);
        }
        self.resto[i] += entra;
        if self.resto[i] >= UNIDAD {
            let unidades = entero(self.resto[i]);
            self.cantidad[i] += unidades;
            self.resto[i] -= unidades;
        }
        entra
    }

    pub fn apuntar_produccion(&mut self, r: Recurso, n: Mil) {
        if let Some(f) = &mut self.flujos {
            f.produccion[r.indice()] += n.max(0);
        }
    }

    pub fn consumir(&mut self, r: Recurso, n: Mil) -> Mil {
        let sale = n.max(0).min(self.disponible(r));
        let i = r.indice();
        if let Some(f) = &mut self.flujos {
            f.consumido[i] += sale;
        }
        self.resto[i] -= sale;
        if self.resto[i] <= -UNIDAD {
            let unidades = entero(-self.resto[i]);
            self.cantidad[i] -= unidades;
            self.resto[i] += unidades;
        }
        sale
    }

    pub fn tiene(&self, costo: &[(Recurso, Mil)]) -> bool {
        costo.iter().all(|&(r, n)| self.cantidad(r) >= n)
    }

    pub fn pagar(&mut self, costo: &[(Recurso, Mil)]) -> bool {
        if !self.tiene(costo) {
            return false;
        }
        costo.iter().for_each(|&(r, n)| self.cantidad[r.indice()] -= entero_arriba(n.max(0)));
        true
    }

    pub fn devolver(&mut self, costo: &[(Recurso, Mil)]) {
        costo.iter().for_each(|&(r, n)| {
            self.agregar(r, n);
        });
    }

    pub fn ampliar(&mut self, r: Recurso, extra: Mil) {
        let i = r.indice();
        self.capacidad[i] = (self.capacidad[i] + extra).max(0);
        self.cantidad[i] = self.cantidad[i].min(entero(self.capacidad[i]));
        self.ajustar(i);
    }

    pub fn ampliar_todos(&mut self, extra: Mil) {
        TODOS.iter().for_each(|&r| self.ampliar(r, extra));
    }
}


#[cfg(test)]
mod pruebas {
    use super::*;
    use Recurso::*;

    #[test]
    fn agregar_respeta_la_capacidad_y_devuelve_lo_que_cupo() {
        let mut a = Almacen::nuevo(400_000);
        assert_eq!(a.agregar(Madera, 300_000), 300_000);
        assert_eq!(a.agregar(Madera, 300_000), 100_000, "solo cabían 100");
        assert_eq!(a.cantidad(Madera), 400_000);
        assert_eq!(a.espacio(Madera), 0);
        assert_eq!(a.agregar(Madera, -5), 0);
    }

    #[test]
    fn lo_discreto_va_en_unidades_enteras_hacia_abajo() {
        let mut a = Almacen::nuevo(400_000);
        assert_eq!(a.agregar(Oro, 11_250), 11_000, "una comisión de 11,25 acuña 11");
        assert_eq!(a.quitar(Oro, 2_999), 2_000);
        a.poner(Cobre, 7_600);
        assert_eq!((a.cantidad(Oro), a.cantidad(Cobre)), (9_000, 7_000));
        assert!(a.pagar(&[(Oro, 1_650)]));
        assert_eq!(a.cantidad(Oro), 7_000);
        assert!(!a.tiene(&[(Oro, 7_001)]));
    }

    #[test]
    fn mientras_se_registra_lo_producido_y_lo_consumido_se_suman_por_separado_y_solo_lo_que_entro_o_salio() {
        let mut a = Almacen::nuevo(10_000);
        a.poner(Trigo, 5_000);
        a.producir(Trigo, 1_000);
        assert_eq!(a.tomar_flujos(), Flujos::default(), "sin registrar no se apunta nada");
        a.registrar_flujos();
        a.producir(Trigo, 2_500);
        a.consumir(Trigo, 1_200);
        a.agregar(Trigo, 1_000);
        a.producir(Trigo, 9_000);
        a.consumir(Madera, 500);
        let f = a.tomar_flujos();
        assert_eq!((f.producido[Trigo.indice()], f.consumido[Trigo.indice()], f.consumido[Madera.indice()]), (2_500 + 1_700, 1_200, 0), "producción y consumo no se compensan; lo discreto no cuenta");
        assert_eq!(f.produccion[Trigo.indice()], 2_500 + 9_000, "la producción cuenta lo que rindió el flujo, quepa o no");
        assert_eq!(a.tomar_flujos(), Flujos::default(), "tomar cierra el registro");
        assert_eq!(a, { let mut b = a.clone(); b.registrar_flujos(); b.tomar_flujos(); b }, "fuera del registro no cuenta en la igualdad");
    }

    #[test]
    fn un_flujo_da_en_n_minutos_exactamente_la_suma_entera() {
        let mut a = Almacen::nuevo(400_000);
        let mut visto = vec![];
        for _ in 0..10 {
            a.producir(Trigo, 370);
            visto.push(a.cantidad(Trigo) / 1000);
        }
        assert_eq!(visto, vec![0, 0, 1, 1, 1, 2, 2, 2, 3, 3], "0,37 por minuto: entra una unidad cada vez que el resto la completa");
        assert_eq!(a.disponible(Trigo), 3_700, "nada se pierde ni se crea: lo exacto es la suma");
        let mut b = Almacen::nuevo(4_000_000);
        b.poner(Madera, 2_000_000);
        for _ in 0..1000 {
            assert_eq!(b.consumir(Madera, 1_650), 1_650);
            assert_eq!(b.visible(Madera) % 1000, 0);
            assert!(b.cantidad(Madera) <= b.disponible(Madera) && b.disponible(Madera) <= b.visible(Madera), "lo que se mueve nunca pasa de lo exacto; lo que se ve, la unidad empezada");
            assert!(b.visible(Madera) - b.disponible(Madera) < 1_000);
        }
        assert_eq!((b.cantidad(Madera), b.visible(Madera), b.disponible(Madera)), (350_000, 350_000, 350_000));
    }

    #[test]
    fn la_unidad_sale_al_completarse_su_consumo_como_en_la_poblacion() {
        let mut a = Almacen::nuevo(400_000);
        a.poner(Trigo, 10_000);
        let mut visto = vec![];
        for _ in 0..4 {
            a.consumir(Trigo, 500);
            visto.push((a.visible(Trigo) / 1000, a.cantidad(Trigo) / 1000));
        }
        assert_eq!(visto, vec![(10, 9), (9, 9), (9, 8), (8, 8)], "0,5 por minuto sobre 10: la unidad sale cada dos minutos, al acabarse; mientras tanto se ve pero no se mueve");
        assert_eq!(a.quitar(Trigo, 10_000), 8_000);
    }

    #[test]
    fn el_consumo_no_pasa_de_lo_exacto_y_produccion_y_consumo_se_compensan_en_el_resto() {
        let mut a = Almacen::nuevo(400_000);
        a.poner(Trigo, 1_000);
        a.producir(Trigo, 600);
        assert_eq!((a.cantidad(Trigo), a.disponible(Trigo)), (1_000, 1_600));
        assert_eq!(a.consumir(Trigo, 900), 900);
        assert_eq!((a.visible(Trigo), a.cantidad(Trigo), a.disponible(Trigo)), (1_000, 0, 700), "la unidad empezada sigue (se ve, no se mueve) hasta acabarse");
        assert_eq!(a.quitar(Trigo, 1_000), 0, "no se vende lo que ya se está comiendo");
        assert_eq!(a.consumir(Trigo, 5_000), 700, "no se come lo que no hay");
        assert_eq!((a.visible(Trigo), a.disponible(Trigo)), (0, 0));
    }

    #[test]
    fn el_flujo_se_para_en_la_capacidad() {
        let mut a = Almacen::nuevo(2_000);
        a.poner(Piedra, 1_000);
        assert_eq!(a.producir(Piedra, 700), 700);
        assert_eq!(a.producir(Piedra, 700), 300, "solo cabía hasta 2");
        assert_eq!((a.cantidad(Piedra), a.disponible(Piedra), a.hueco(Piedra)), (2_000, 2_000, 0));
        let mut b = Almacen::nuevo(2_000);
        b.producir(Piedra, 1_500);
        assert_eq!(b.agregar(Piedra, 1_000), 1_000);
        assert_eq!(b.disponible(Piedra), 2_000);
    }

    #[test]
    fn ninguna_operacion_crea_recursos_y_todo_queda_en_unidades_enteras() {
        let mut rng = base::Rng::nuevo(42);
        let mut a = Almacen::nuevo(50_000);
        for _ in 0..10_000 {
            let n = rng.por_debajo(9_000) as Mil;
            let antes = a.disponible(Trigo);
            let delta = match rng.por_debajo(5) {
                0 => a.agregar(Trigo, n),
                1 => -a.quitar(Trigo, n),
                2 => a.producir(Trigo, n),
                3 => -a.consumir(Trigo, n),
                _ => {
                    if a.pagar(&[(Trigo, n)]) {
                        -entero_arriba(n)
                    } else {
                        0
                    }
                }
            };
            assert!(delta <= n, "nunca entra más de lo pedido");
            assert!(a.disponible(Trigo) <= antes + delta, "nada se crea: {antes} {delta} {}", a.disponible(Trigo));
            let (c, k, r) = (a.visible(Trigo), a.capacidad(Trigo), a.partes().2[Trigo.indice()]);
            assert!(c % 1_000 == 0 && (-999..1_000).contains(&r) && c + r <= k && c + r >= 0 && a.cantidad(Trigo) <= c + r, "{c} {r} {k}");
        }
    }

    #[test]
    fn pagar_es_todo_o_nada() {
        let mut a = Almacen::nuevo(400_000);
        a.poner(Madera, 50_000);
        a.poner(Piedra, 10_000);
        let costo = [(Madera, 40_000), (Piedra, 20_000)];
        assert!(!a.pagar(&costo));
        assert_eq!((a.cantidad(Madera), a.cantidad(Piedra)), (50_000, 10_000), "no se toca nada si falta algo");
        a.poner(Piedra, 20_000);
        assert!(a.pagar(&costo));
        assert_eq!((a.cantidad(Madera), a.cantidad(Piedra)), (10_000, 0));
        a.devolver(&costo);
        assert_eq!((a.cantidad(Madera), a.cantidad(Piedra)), (50_000, 20_000));
    }

    #[test]
    fn quitar_nunca_deja_negativo() {
        let mut a = Almacen::nuevo(400_000);
        a.poner(Trigo, 5_000);
        assert_eq!(a.quitar(Trigo, 9_000), 5_000);
        assert_eq!(a.cantidad(Trigo), 0);
    }

    #[test]
    fn ampliar_y_reducir_capacidad() {
        let mut a = Almacen::nuevo(400_000);
        a.poner(Trigo, 400_000);
        a.ampliar(Trigo, 2_000_000);
        assert_eq!(a.capacidad(Trigo), 2_400_000);
        a.ampliar_todos(300_000);
        assert_eq!((a.capacidad(Madera), a.capacidad(Trigo)), (700_000, 2_700_000));
        a.ampliar(Trigo, -9_000_000);
        assert_eq!((a.capacidad(Trigo), a.cantidad(Trigo)), (0, 0), "la capacidad no baja de 0 y lo que no cabe se pierde");
    }

    #[test]
    fn al_reducir_capacidad_solo_se_pierde_el_exceso_y_no_reaparece_al_ampliarla() {
        let mut a = Almacen::nuevo(10_000);
        a.producir(Madera, 9_750);
        a.ampliar(Madera, -3_000);
        assert_eq!((a.cantidad(Madera), a.disponible(Madera)), (7_000, 7_000));
        a.ampliar(Madera, 3_000);
        assert_eq!(a.disponible(Madera), 7_000);
    }

    #[test]
    fn llenar_por_entrega_descarta_la_fraccion_que_ya_no_cabe() {
        let mut a = Almacen::nuevo(10_000);
        a.producir(Madera, 9_500);
        assert_eq!(a.agregar(Madera, 1_000), 1_000);
        assert_eq!(a.disponible(Madera), 10_000);
        a.quitar(Madera, 1_000);
        assert_eq!(a.disponible(Madera), 9_000);
    }
}
