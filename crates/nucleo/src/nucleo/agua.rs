use super::lugar::Muestras;
use super::zonas::Geografia;
use super::*;
use crate::estado::Asentamiento;
use asentamiento::edificio::Edificios;
use asentamiento::Tipo;
use contrato::v1::ClaseTerreno;
use mundo::TAMANO_CELDA;
use politica::relaciones::Relaciones;
use rutas::{Cabeza, Puente};
use trazado::{celdas_de_la_ventana, Agua, AguaDelSitio, Celda, Relieve};

const LADO_CELDA: Mil = 182;
const ALCANCE_DEL_AGUA: Mil = 70 * LADO_CELDA;
const MAR_ADENTRO: Mil = 800;
const ENLACES_POR_CABEZA: usize = 3;

fn centro_de_celda(plaza: Punto, c: Celda) -> Punto {
    let en = |k: i32| (2 * i64::from(k) + 1) * LADO_CELDA / 2;
    Punto::new(plaza.x + en(c.col), plaza.y + en(c.row))
}

fn celda_en(plaza: Punto, p: Punto) -> Celda {
    let en = |v: Mil| i32::try_from(v.div_euclid(LADO_CELDA)).expect("el mapa cabe en 32 bits");
    Celda::new(en(p.x - plaza.x), en(p.y - plaza.y))
}

fn recto_en_seco(agua: &Agua, plaza: Punto, a: Punto, b: Punto) -> bool {
    let n = 2 * a.dist(b) / LADO_CELDA + 1;
    (0..=n).all(|k| agua.es_tierra(celda_en(plaza, Punto::new(a.x + (b.x - a.x) * k / n, a.y + (b.y - a.y) * k / n))))
}

fn puente_abierto(a: &Asentamiento) -> bool {
    a.economia.edificios.activos(Tipo::Puente) > 0
}

fn cabezas_en_el_mapa(a: &Asentamiento) -> Option<[Punto; 2]> {
    let en_medio = |par: [Celda; 2]| {
        let [p, q] = par.map(|c| centro_de_celda(a.posicion, c));
        Punto::new((p.x + q.x) / 2, (p.y + q.y) / 2)
    };
    Some(a.urbe.ciudad().agua()?.cabezas_de_puente()?.map(en_medio))
}

fn puede_cruzar(r: &Relaciones, quien: u32, duena: u32, comercia: bool) -> bool {
    quien == duena || r.estan_aliadas(quien, duena) || (comercia && r.comercian(quien, duena))
}

impl Geografia {
    fn moja_fuera_de_los_rios(&self, finas: &mut Option<Muestras>, p: Punto) -> bool {
        match finas {
            Some(m) => m.agua_en(p.x, p.y),
            None => self.mundo().terreno_en(p.x, p.y) == Some(ClaseTerreno::TerrenoAgua),
        }
    }

    pub(super) fn agua_a_menos_de(&self, p: Punto, radio: Mil) -> bool {
        if self.cauces.moja(p, radio) {
            return true;
        }
        let t = i64::from(TAMANO_CELDA);
        let agua_cerca = (-1..=1).any(|i| (-1..=1).any(|j| self.mundo().terreno_en(p.x + i * t, p.y + j * t) == Some(ClaseTerreno::TerrenoAgua)));
        let mut finas = self.mundo().relieve().map(Muestras::de);
        agua_cerca && (0..=3).any(|k| (0..24).any(|g| {
            let (co, se) = trazado::cos_sen_1000(g * 15);
            let d = radio * k / 3;
            self.moja_fuera_de_los_rios(&mut finas, Punto::new(p.x + d * i64::from(co) / 1000, p.y + d * i64::from(se) / 1000))
        }))
    }

    pub(super) fn agua_del_sitio(&self, plaza: Punto) -> Option<AguaDelSitio> {
        let mut finas = self.mundo().relieve().map(Muestras::de);
        let puntos: Vec<Punto> = celdas_de_la_ventana().map(|c| centro_de_celda(plaza, c)).collect();
        let celdas: Vec<bool> = puntos.iter().map(|&p| self.cauces.moja(p, 0) || self.moja_fuera_de_los_rios(&mut finas, p)).collect();
        let orilla = puntos.iter().zip(&celdas).filter(|(_, &moja)| moja).map(|(&p, _)| p).min_by_key(|p| p.dist2(plaza))?;
        let d = orilla.dist(plaza).max(1);
        let dentro = |v: i64, desde: i64| v + (v - desde) * MAR_ADENTRO / d;
        let mar = !self.cauces.moja(orilla, 0) && self.mundo().mar_en(dentro(orilla.x, plaza.x), dentro(orilla.y, plaza.y));
        (d <= ALCANCE_DEL_AGUA).then_some(AguaDelSitio { celdas, mar, puente_hecho: false })
    }
}

impl Geografia {
    pub(super) fn relieve_del_sitio(&self, plaza: Punto) -> Option<Relieve> {
        let mut finas = Muestras::de(self.mundo().relieve()?);
        let centro = finas.decimetros_en(plaza);
        let cotas: Option<Vec<i16>> = celdas_de_la_ventana().map(|c| i16::try_from(finas.decimetros_en(centro_de_celda(plaza, c)) - centro).ok()).collect();
        Relieve::nuevo(&cotas?)
    }
}

impl Nucleo {
    pub(super) fn otra_orilla(&self, centro: Punto) -> impl Fn(Punto) -> bool + '_ {
        let agua = self.estado.asentamientos.values().find(|a| a.posicion == centro).filter(|a| !puente_abierto(a)).and_then(|a| a.urbe.ciudad().agua());
        move |p| agua.is_some_and(|g| g.en_la_otra_orilla(celda_en(centro, p)))
    }

    pub(super) fn abrir_puente(&mut self, plaza: u64) {
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        a.urbe.abrir_puente();
        let faccion = a.faccion;
        self.estado.comercio.rutas_acarreo.retain(|_, r| r.faccion != faccion);
        self.invalidar_red();
    }

    pub(super) fn cruza_un_puente_cerrado(&self, faccion: u32, puntos: &[Punto]) -> bool {
        let cerrado = |a: &&Asentamiento| !puente_abierto(a) || !puede_cruzar(&self.estado.politica.relaciones, faccion, a.faccion, true);
        self.estado.asentamientos.values().filter(cerrado).filter_map(cabezas_en_el_mapa).any(|[p, q]| puntos.windows(2).any(|w| w == [p, q] || w == [q, p]))
    }

    pub(super) fn puentes_para(&self, faccion: Option<u32>, comercia: bool, origen: Punto, destino: Punto) -> Vec<Puente> {
        let encallada = self.geografia.as_ref().is_some_and(|g| !g.transitable(origen));
        let puente = |a: &Asentamiento| {
            let agua = a.urbe.ciudad().agua()?;
            let radio = self.radio_de_plaza(a);
            let cerca = |p: Punto| p.dist(a.posicion) <= radio + 2 * self.rutas.espaciado();
            let encima = encallada && cerca(origen);
            if !puente_abierto(a) || !(encima || faccion.is_some_and(|f| puede_cruzar(&self.estado.politica.relaciones, f, a.faccion, comercia))) {
                return None;
            }
            let sobre_el_agua = encima && !agua.es_tierra(celda_en(a.posicion, origen));
            let cabezas = cabezas_en_el_mapa(a)?.map(|en| {
                let seco = |p: Punto| recto_en_seco(agua, a.posicion, en, p);
                let cercanos = self.rutas.nodos_cerca(en, radio + 2 * self.rutas.espaciado()).into_iter();
                let nodos = cercanos.filter(|&(_, p)| p.dist(a.posicion) > radio && seco(p)).take(ENLACES_POR_CABEZA).map(|(i, _)| i).collect();
                Cabeza { en, nodos, origen: sobre_el_agua || (cerca(origen) && seco(origen)), destino: cerca(destino) && seco(destino) }
            });
            Some(Puente { cabezas })
        };
        self.estado.asentamientos.values().filter_map(puente).collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::tierra::pruebas::{nucleo, poner};
    use super::*;
    use asentamiento::edificio::{Edificio, Estado as EstadoEdificio};
    use politica::relaciones::{EstadoRelacion, RelacionPolitica, TipoRelacion};

    fn con_una_ciudad_junto_al_rio() -> Nucleo {
        let mut n = nucleo(None);
        poner(&mut n, 1, 1, Punto::new(100_000, 100_000));
        let celdas = celdas_de_la_ventana().map(|c| (12..16).contains(&c.col)).collect();
        let urbe = crate::urbanismo::Urbe::fundar(&n.estado.reglas.economia, 1, 1, Some(AguaDelSitio { celdas, mar: false, puente_hecho: false }), None);
        n.estado.asentamientos.get_mut(&1).unwrap().urbe = urbe;
        n
    }

    #[test]
    fn la_batalla_de_la_ciudad_lleva_el_agua_de_la_visita() {
        let n = con_una_ciudad_junto_al_rio();
        let agua = crate::proyeccion::batalla::mapa_de_plaza(&n, 1, &Default::default(), Punto::default(), None).trazado.unwrap().agua;
        assert!(!agua.is_empty());
        assert_eq!(agua, crate::proyeccion::interior::trazado_de(&n, 1).unwrap().agua);
    }

    #[test]
    fn el_puente_lo_cruzan_su_faccion_y_sus_aliadas_con_acuerdo_solo_las_caravanas_y_arrasado_nadie() {
        let mut n = con_una_ciudad_junto_al_rio();
        let a = n.estado.asentamientos.get_mut(&1).unwrap();
        a.economia.edificios.push(Edificio::nuevo(99, Tipo::Puente, EstadoEdificio::Activo));
        let paso = cabezas_en_el_mapa(a).expect("la calle mayor cruza un río recto");
        let relacion = |id, tipo, b| RelacionPolitica { id, tipo, a: 1, b, tributo: None, creada_en: 0, estado: EstadoRelacion::Activa, rota_por: None, rota_en: None, paz_propuesta_por: None, sin_rebelion_hasta: None };
        n.estado.politica.relaciones = Relaciones::desde([relacion(1, TipoRelacion::Alianza, 3), relacion(2, TipoRelacion::Vasallaje, 4)]);
        n.estado.politica.relaciones.firmar_acuerdo(1, 2, 0);

        let cruzan = |n: &Nucleo| [1, 2, 3, 4, 5].map(|f| [false, true].map(|comercia| n.puentes_para(Some(f), comercia, paso[0], paso[1]).len()));
        assert_eq!(cruzan(&n), [[1, 1], [0, 1], [1, 1], [0, 1], [0, 0]]);
        let ruta = [Punto::new(0, 0), paso[1], paso[0]];
        assert_eq!([1, 2, 5].map(|f| n.cruza_un_puente_cerrado(f, &ruta)), [false, false, true]);

        n.estado.asentamientos.get_mut(&1).unwrap().economia.edificios.iter_mut().find(|e| e.tipo == Tipo::Puente).unwrap().estado = EstadoEdificio::EnCola;
        assert_eq!(cruzan(&n), [[0; 2]; 5]);
        assert!(n.cruza_un_puente_cerrado(1, &ruta) && !n.cruza_un_puente_cerrado(1, &ruta[..2]));
    }
}
