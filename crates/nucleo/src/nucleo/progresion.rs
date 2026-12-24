use super::*;
use crate::estado::{Dato, PRIO_CONTRATO};
use crate::estado_militar::entidad_medalla;
use asentamiento::datos::{por, UNO};
use combate::resolucion::{Baja, Informe, Lado};
use militar::escuadra::{Contenedor, Escuadra};
use militar::heroe::Residencia;
use tecnologia::contador::{Contador, Delta};

const NIVEL_VETERANA: u8 = 5;

#[derive(Clone, Copy)]
pub(super) enum Rival {
    Bandidos(u8),
    Jugadores,
    Rebeldes,
}

impl Nucleo {
    pub(super) fn experiencia_de_escuadra(&mut self, t: Instante, e: &mut Escuadra, ganada: Mil) {
        let mr = &self.estado.reglas.economia.militar;
        let con_bonus = self.heroe(e.heroe).and_then(|h| h.faccion).is_some_and(|f| self.estado.tiene_tecnologia(f, &mr.militar.tecnologia_bonus_experiencia));
        let ganada = if con_bonus { por(ganada, UNO + mr.militar.bonus_experiencia) } else { ganada };
        self.sumar_experiencia_de_escuadra(t, e, ganada);
    }

    pub(super) fn sumar_experiencia_de_escuadra(&mut self, t: Instante, e: &mut Escuadra, ganada: Mil) {
        let mr = &self.estado.reglas.economia.militar;
        let antes = e.nivel;
        e.con_experiencia(mr, ganada);
        if antes < NIVEL_VETERANA && e.nivel >= NIVEL_VETERANA {
            self.contar(t, Delta::uno(Contador::EscuadrasVeteranas));
        }
    }

    pub(super) fn experiencia_de_heroe(&mut self, t: Instante, heroe: u64, ganada: Mil) {
        let Some(h) = self.estado.militar.heroes.get_mut(&heroe) else { return };
        self.tr.tocar(Clase::Heroe, heroe);
        let antes = h.heroe.nivel;
        if h.heroe.con_experiencia(&self.estado.reglas.economia.militar, ganada) {
            let nivel = h.heroe.nivel;
            self.emitir_propio(t, "heroe.nivel_subio", vec![], vec![("heroe", heroe as i64), ("nivel", i64::from(nivel))]);
            self.equipo_propio_al_subir_de_nivel(t, heroe, nivel - antes);
            self.puntos_de_mercenario_al_subir_de_nivel(heroe);
            self.tocar_tablon_de(heroe);
        }
    }

    pub(super) fn experiencia_de_batalla_del_heroe(&mut self, t: Instante, heroe: u64, rival: Rival, victoria: bool, con_numeros: bool) {
        let m = &self.estado.reglas.economia.militar.militar;
        let ganada = match rival {
            _ if !victoria => m.experiencia_heroe_derrota,
            Rival::Bandidos(nivel) => m.experiencia_heroe_bandidos[usize::from(nivel.max(1) - 1).min(m.experiencia_heroe_bandidos.len() - 1)],
            Rival::Jugadores => m.experiencia_heroe_jugadores,
            Rival::Rebeldes => m.experiencia_heroe_rebeldes,
        };
        let ganada = if con_numeros { ganada / m.experiencia_heroe_parte_con_numeros } else { ganada };
        let Some(h) = self.heroe(heroe) else { return };
        let pct = h.medalla.filter(|x| x.corre_en(t)).map_or(0, |x| x.pct);
        let sin_medalla = self.con_bono_de_grupo(ganada, heroe);
        let ganada = sin_medalla * (100 + pct) / 100;
        self.emitir_propio(t, "heroe.experiencia_de_batalla", vec![], vec![("heroe", heroe as i64), ("ganada", ganada), ("medalla", ganada - sin_medalla)]);
        self.experiencia_de_heroe(t, heroe, ganada);
    }

    pub(super) fn correr_medalla(&mut self, t: Instante, heroe: u64) {
        let Some(medalla) = self.estado.militar.heroes.get_mut(&heroe).and_then(|h| h.medalla.as_mut()).filter(|m| m.desde.is_none()) else { return };
        medalla.desde = Some(t);
        let vence = t + medalla.queda;
        self.tr.tocar(Clase::Heroe, heroe);
        let clave = self.estado.generaciones.clave(entidad_medalla(heroe));
        self.estado.cola.programar(vence, PRIO_CONTRATO, clave, Carga::Medalla);
    }

    pub(super) fn parar_medalla(&mut self, t: Instante, heroe: u64) {
        let Some(h) = self.estado.militar.heroes.get_mut(&heroe) else { return };
        let Some(medalla) = h.medalla.as_mut() else { return };
        let Some(desde) = medalla.desde.take() else { return };
        medalla.queda -= t - desde;
        if medalla.queda <= 0 {
            h.medalla = None;
        }
        self.tr.tocar(Clase::Heroe, heroe);
        self.estado.generaciones.subir(entidad_medalla(heroe));
    }

    pub(super) fn medalla_vence(&mut self, heroe: u64) {
        if let Some(h) = self.estado.militar.heroes.get_mut(&heroe) {
            h.medalla = None;
            self.tr.tocar(Clase::Heroe, heroe);
        }
    }

    pub(super) fn experiencia_de_bando(&mut self, t: Instante, escuadras: &mut [Escuadra], bajas: &[Baja], heroes: &[u64], rival: Rival, victoria: bool) {
        for b in bajas {
            if let Some(e) = escuadras.iter_mut().find(|e| e.id == b.escuadra) {
                let antes = e.experiencia;
                self.experiencia_de_escuadra(t, e, self.con_bono_de_grupo(b.experiencia, e.heroe));
                self.avisar_cedida_que_combate(t, e, victoria, b.antes - e.cantidad, e.experiencia - antes, 0);
            }
        }
        for &h in heroes {
            self.experiencia_de_batalla_del_heroe(t, h, rival, victoria, true);
        }
    }

    pub(super) fn solo_experiencia_de_bando(&mut self, t: Instante, escuadras: &mut [Escuadra], bajas: &[Baja], heroes: &[u64], victoria: bool) {
        self.experiencia_de_bando(t, escuadras, bajas, heroes, Rival::Rebeldes, victoria);
        let mut por_faccion = std::collections::BTreeMap::new();
        for f in heroes.iter().filter_map(|&h| self.heroe(h).and_then(|x| x.faccion)) {
            *por_faccion.entry(f).or_insert(0u32) += 1;
        }
        self.experiencia_de_batalla(t, por_faccion);
        self.avance_de_heroes(t, heroes, "batallas", 1);
    }

    pub(super) fn avisar_cedida_que_combate(&mut self, t: Instante, s: &Escuadra, gana: bool, bajas: i64, experiencia: Mil, batalla: u64) {
        let residencia = || self.heroe(s.heroe).and_then(|h| h.heroe.residencia).and_then(|r| if let Residencia::Asentamiento(a) = r { Some(a as u64) } else { None });
        let (lugar, donde) = match s.contenedor {
            Contenedor::Plaza(x) => (1, x),
            Contenedor::Campamento if s.en_guarnicion => match residencia() {
                Some(plaza) => (1, plaza),
                None => return,
            },
            Contenedor::Pueblo(x) => (2, x),
            Contenedor::Avanzada(x) => (3, x),
            Contenedor::Escolta(x) => (4, x),
            Contenedor::Cerco(x) => (5, x),
            Contenedor::Campamento | Contenedor::Ejercito(_) | Contenedor::Fuera => return,
        };
        if !self.estado.militar.heroes.contains_key(&s.heroe) {
            return;
        }
        let datos = vec![("escuadra", s.id as i64), ("lugar", lugar), ("donde", donde as i64), ("batalla", batalla as i64), ("gana", gana as i64), ("bajas", bajas), ("experiencia", experiencia), ("aniquilada", (s.cantidad == 0) as i64)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![s.heroe], valores: vec![("tropa", Dato::Texto(s.tropa.nombre().into()))], ..EventoNucleo::nuevo("escuadra.combatio", t, datos) });
        if batalla == 0 {
            self.tr.duenos_de_cedidas.push(s.heroe);
        }
    }

    pub(super) fn experiencia_de_informe(&mut self, t: Instante, i: &Informe, atacante: &mut [Escuadra], defensor: &mut [Escuadra]) {
        self.experiencia_de_bando(t, atacante, &i.atacante.bajas, &i.atacante.heroes, Rival::Jugadores, i.ganador == Lado::Atacante);
        self.experiencia_de_bando(t, defensor, &i.defensor.bajas, &i.defensor.heroes, Rival::Jugadores, i.ganador == Lado::Defensor);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::estado_militar::HeroeNucleo;
    use crate::{Ajustes, Arranque, Reglas};
    use contrato::v1::GrafoNavegacion;
    use militar::catalogo::Tropa;
    use militar::heroe::{Controlador, Heroe};
    use rutas::Rutas;
    use std::sync::Arc;

    const HEROE: u64 = 7;
    const FACCION: u32 = 1;

    fn nucleo_con_heroe() -> Nucleo {
        let reglas = Reglas::default();
        let rutas = Arc::new(Rutas::desde_grafo(&GrafoNavegacion::default()));
        let mut n = Nucleo::nuevo(Arranque { reglas: reglas.clone(), ajustes: Ajustes::default(), semilla: 1, inicio: 0, rutas, mundo_hash: "h".into(), mundo: None });
        n.estado.militar.insertar(HeroeNucleo::nuevo(Heroe::nuevo(&reglas.economia.militar, HEROE, Controlador::Humano, 0, 1, "dagas").expect("una clase del catálogo"), "ana", Some(FACCION)));
        n
    }

    fn escuadra(n: &Nucleo) -> Escuadra {
        Escuadra::nueva(&n.estado.reglas.economia.militar, 20, HEROE, Tropa::MiliciaLanceros, 10, None, 0)
    }

    #[test]
    fn el_heroe_que_cruza_un_nivel_gana_su_punto_y_su_liderazgo_y_emite_nivel_subio() {
        let mut n = nucleo_con_heroe();
        n.experiencia_de_heroe(0, HEROE, 2_500);
        let h = &n.heroe(HEROE).unwrap().heroe;
        assert_eq!((h.nivel, h.puntos_de_atributo, h.liderazgo_base), (1, 0, 14));
        assert!(n.tr.eventos.iter().all(|e| e.codigo != "heroe.nivel_subio"), "aún no llega a 3");

        n.experiencia_de_heroe(0, HEROE, 500);
        let h = &n.heroe(HEROE).unwrap().heroe;
        assert_eq!((h.nivel, h.experiencia, h.puntos_de_atributo, h.liderazgo_base), (2, 3_000, 1, 17));
        let subidos: Vec<_> = n.tr.eventos.iter().filter(|e| e.codigo == "heroe.nivel_subio").collect();
        assert_eq!((subidos.len(), subidos[0].dato("heroe"), subidos[0].dato("nivel")), (1, Some(HEROE as i64), Some(2)));
    }

    #[test]
    fn la_experiencia_del_heroe_va_por_rival_y_con_numeros_es_la_cuarta_parte() {
        let casos = [
            (Rival::Bandidos(1), 3_000),
            (Rival::Bandidos(2), 4_000),
            (Rival::Bandidos(3), 6_000),
            (Rival::Bandidos(4), 9_000),
            (Rival::Bandidos(5), 12_000),
            (Rival::Jugadores, 12_000),
            (Rival::Rebeldes, 4_000),
        ];
        for (rival, gana) in casos {
            for (victoria, con_numeros, esperado) in [(true, false, gana), (true, true, gana / 4), (false, false, 1_000), (false, true, 250)] {
                let mut n = nucleo_con_heroe();
                n.experiencia_de_batalla_del_heroe(0, HEROE, rival, victoria, con_numeros);
                assert_eq!(n.heroe(HEROE).unwrap().heroe.experiencia, esperado);
            }
        }
    }

    #[test]
    fn cada_combate_le_dice_a_su_heroe_y_solo_a_el_lo_que_gana_y_lo_que_puso_la_medalla() {
        let mut n = nucleo_con_heroe();
        let mr = n.estado.reglas.economia.militar.clone();
        for (h, faccion) in [(8, FACCION), (9, FACCION + 1)] {
            n.estado.militar.insertar(HeroeNucleo::nuevo(Heroe::nuevo(&mr, h, Controlador::Humano, 0, h, "dagas").expect("una clase del catálogo"), "x", Some(faccion)));
        }
        n.estado.militar.heroes.get_mut(&HEROE).unwrap().medalla = Some(crate::estado_militar::MedallaActiva { pct: 50, queda: 1_000, desde: Some(0) });
        n.experiencia_de_bando(0, &mut [], &[], &[HEROE, 8, 9], Rival::Bandidos(1), true);
        let hechos: Vec<_> = n.tr.eventos.iter().filter(|e| e.codigo == "heroe.experiencia_de_batalla").collect();
        assert_eq!(hechos.len(), 3);
        for (e, h) in hechos.iter().zip([HEROE, 8, 9]) {
            assert_eq!((&e.heroes[..], e.dato("heroe")), (&[h][..], Some(h as i64)));
            assert!(e.facciones.is_empty() && e.asentamientos.is_empty() && e.ejercitos.is_empty() && !e.publico, "solo a su cuenta: {e:?}");
            assert_eq!(e.dato("ganada"), Some(n.heroe(h).unwrap().heroe.experiencia));
        }
        assert_eq!((hechos[0].dato("ganada"), hechos[0].dato("medalla")), (Some(1_125), Some(375)), "con números, la cuarta parte de 3.000 y la mitad más");
        assert_eq!((hechos[1].dato("ganada"), hechos[1].dato("medalla")), (Some(750), Some(0)));
    }

    #[test]
    fn ejercito_permanente_da_un_10_por_ciento_mas_a_las_escuadras_y_nada_al_heroe() {
        let mut n = nucleo_con_heroe();
        let mut e = escuadra(&n);
        n.experiencia_de_escuadra(0, &mut e, 1_000);
        assert_eq!(e.experiencia, 1_000, "sin la tecnología, la de siempre");

        n.fijar_tecnologias(0, FACCION, &["ejercito_permanente".into()]).unwrap();
        n.experiencia_de_escuadra(0, &mut e, 1_000);
        assert_eq!(e.experiencia, 2_100, "con ella, 1,1");
        n.experiencia_de_heroe(0, HEROE, 1_000);
        assert_eq!(n.heroe(HEROE).unwrap().heroe.experiencia, 1_000, "el héroe, no");
    }

    #[test]
    fn estar_en_un_grupo_suma_un_10_por_ciento_fijo_al_heroe_y_a_sus_escuadras() {
        let mut n = nucleo_con_heroe();
        let mr = n.estado.reglas.economia.militar.clone();
        for h in 11..=16 {
            n.estado.militar.insertar(HeroeNucleo::nuevo(Heroe::nuevo(&mr, h, Controlador::Humano, 0, h, "dagas").expect("una clase del catálogo"), "x", Some(FACCION)));
        }
        let grupo = |n: &mut Nucleo, miembros: &[u64]| {
            n.estado.grupos.grupos.insert(1, crate::grupos::Grupo { id: 1, jefe: miembros[0], miembros: miembros.to_vec() });
        };
        let gana = |n: &mut Nucleo, bando: &[u64]| -> (Vec<i64>, i64) {
            let antes: Vec<i64> = bando.iter().map(|&h| n.heroe(h).unwrap().heroe.experiencia).collect();
            let mut e = Escuadra::nueva(&mr, 21, 11, Tropa::MiliciaLanceros, 10, None, 0);
            let baja = Baja { escuadra: 21, tropa: e.tropa, antes: 10, despues: 10, experiencia: 1_000 };
            n.experiencia_de_bando(0, std::slice::from_mut(&mut e), &[baja], bando, Rival::Jugadores, true);
            (bando.iter().zip(antes).map(|(&h, a)| n.heroe(h).unwrap().heroe.experiencia - a).collect(), e.experiencia)
        };
        let todos = [11, 12, 13, 14, 15, 16];
        assert_eq!(gana(&mut n, &todos), (vec![3_000; 6], 1_000), "sin grupo, la cuarta parte de los 12 y 1 punto a la escuadra");
        grupo(&mut n, &[11, 12]);
        assert_eq!(gana(&mut n, &todos), (vec![3_300, 3_300, 3_000, 3_000, 3_000, 3_000], 1_100), "en grupo: +10 % al héroe y a su escuadra");
        assert_eq!(gana(&mut n, &[11, 13, 16]).0, vec![3_300, 3_000, 3_000], "también sin el compañero en la batalla");
        grupo(&mut n, &[11, 12, 13, 14, 15]);
        assert_eq!(gana(&mut n, &todos), (vec![3_300, 3_300, 3_300, 3_300, 3_300, 3_000], 1_100), "con cinco sigue en +10 %; el sexto, sin grupo, no cambia");
    }

    #[test]
    fn la_escuadra_que_cruza_el_nivel_5_cuenta_una_veterana_una_sola_vez() {
        let mut n = nucleo_con_heroe();
        let mut e = escuadra(&n);
        n.experiencia_de_escuadra(0, &mut e, 184_000);
        assert_eq!((e.nivel, n.tecnologia().contador(Contador::EscuadrasVeteranas)), (4, 0));
        n.experiencia_de_escuadra(0, &mut e, 1_000);
        assert_eq!((e.nivel, n.tecnologia().contador(Contador::EscuadrasVeteranas)), (5, 1));
        n.experiencia_de_escuadra(0, &mut e, 200_000);
        assert_eq!((e.nivel, n.tecnologia().contador(Contador::EscuadrasVeteranas)), (6, 1), "ya era veterana");
    }
}
