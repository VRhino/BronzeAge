//! La experiencia de combate de las escuadras y de los héroes (Combate §4.3, Heroe_Y_Tropa §4.3 y §10.2; Tecnologia_Aedas §2.1 y §4.1): **un solo punto de entrada** para la escuadra
//! ([`Nucleo::experiencia_de_escuadra`]) y otro para el héroe ([`Nucleo::experiencia_de_heroe`]), por los que pasan el combate con números y la batalla de Unity.
//!
//! - **Con números**, 1 si su bando gana y 0,5 si pierde (`MILITAR.experienciaGanadaPor…`): a cada escuadra que combatió, la que anota su [`Baja`], y a cada héroe sano que combatió con
//!   ellas, una vez por combate ([`Nucleo::experiencia_de_bando`]).
//! - **En Unity**, 4 o 2 según gane su bando (`experienciaUnityPor…`, D7: el motor no lee la de Unity): a cada escuadra que entró y a cada héroe que participó (`aplicar_resultado`). Una
//!   salida anticipada no da nada.
//! - **Ejército permanente** (`bonusExperiencia`): las escuadras de los héroes de una Facción que la tiene ganan un 10 % más. El héroe, no.
//! - **`escuadras.veteranas`**: suma 1 cada vez que una escuadra cruza el nivel 5, también con una medalla de tropa ([`Nucleo::sumar_experiencia_de_escuadra`]).
//! - El héroe que sube de nivel emite `heroe.nivel_subio` con su nivel nuevo; si es un mercenario, gana además una pieza de equipo propio por nivel.

use super::*;
use crate::estado::Dato;
use asentamiento::datos::{por, UNO};
use combate::resolucion::{Baja, Informe, Lado};
use militar::escuadra::{Contenedor, Escuadra};
use militar::heroe::Residencia;
use tecnologia::contador::{Contador, Delta};

/// El nivel que cuenta para `escuadras.veteranas` (Tecnologia_Aedas §2.1: «una escuadra llega al nivel 5»): es la definición del contador, como los hoplitas de `batallas.conHoplitas`.
const NIVEL_VETERANA: u8 = 5;

impl Nucleo {
    /// El punto de entrada de la experiencia de combate de una escuadra (milésimas), sobre la copia que se volcará al estado: con el bonus de Ejército permanente si su héroe es de una
    /// Facción que lo tiene, y lo demás como [`Nucleo::sumar_experiencia_de_escuadra`].
    pub(super) fn experiencia_de_escuadra(&mut self, t: Instante, e: &mut Escuadra, ganada: Mil) {
        let mr = &self.estado.reglas.economia.militar;
        let con_bonus = self.heroe(e.heroe).and_then(|h| h.faccion).is_some_and(|f| self.estado.tiene_tecnologia(f, &mr.militar.tecnologia_bonus_experiencia));
        let ganada = if con_bonus { por(ganada, UNO + mr.militar.bonus_experiencia) } else { ganada };
        self.sumar_experiencia_de_escuadra(t, e, ganada);
    }

    /// La experiencia que gana una escuadra (milésimas), sin bonus: sube los niveles que cruce y cuenta `escuadras.veteranas` si cruza el nivel 5. La usan el combate y la medalla de tropa (Objetos_Del_Heroe §3.5), que no lleva el bonus de Ejército permanente.
    pub(super) fn sumar_experiencia_de_escuadra(&mut self, t: Instante, e: &mut Escuadra, ganada: Mil) {
        let mr = &self.estado.reglas.economia.militar;
        let antes = e.nivel;
        e.con_experiencia(mr, ganada);
        if antes < NIVEL_VETERANA && e.nivel >= NIVEL_VETERANA {
            self.contar(t, Delta::uno(Contador::EscuadrasVeteranas));
        }
    }

    /// El punto de entrada de la experiencia de combate de un héroe (milésimas): sube los niveles que cruce, con sus puntos y su Liderazgo (`Heroe::con_experiencia`), y si sube emite
    /// `heroe.nivel_subio`.
    pub(super) fn experiencia_de_heroe(&mut self, t: Instante, heroe: u64, ganada: Mil) {
        let Some(h) = self.estado.militar.heroes.get_mut(&heroe) else { return };
        self.tr.tocar(Clase::Heroe, heroe);
        let antes = h.heroe.nivel;
        if h.heroe.con_experiencia(&self.estado.reglas.economia.militar, ganada) {
            let nivel = h.heroe.nivel;
            self.emitir_propio(t, "heroe.nivel_subio", vec![], vec![("heroe", heroe as i64), ("nivel", i64::from(nivel))]);
            self.equipo_propio_al_subir_de_nivel(t, heroe, nivel - antes);
            self.puntos_de_mercenario_al_subir_de_nivel(heroe);
            // El tablón enseña su nivel (`OfertaMercenario.nivel`).
            self.tocar_tablon_de(heroe);
        }
    }

    /// Un bando de un combate con números, antes de volcar sus escuadras: a cada una que combatió, la experiencia de su [`Baja`]; a cada héroe que combatió con ellas, la de su bando
    /// según gane o pierda.
    pub(super) fn experiencia_de_bando(&mut self, t: Instante, escuadras: &mut [Escuadra], bajas: &[Baja], heroes: &[u64], victoria: bool) {
        for b in bajas {
            if let Some(e) = escuadras.iter_mut().find(|e| e.id == b.escuadra) {
                let antes = e.experiencia;
                self.experiencia_de_escuadra(t, e, self.con_bono_de_grupo(b.experiencia, e.heroe, heroes));
                self.avisar_cedida_que_combate(t, e, victoria, b.antes - e.cantidad, e.experiencia - antes, 0);
            }
        }
        let p = &self.estado.reglas.economia.combate.poder;
        let ganada = if victoria { p.xp_victoria } else { p.xp_derrota };
        for &h in heroes {
            self.experiencia_de_heroe(t, h, self.con_bono_de_grupo(ganada, h, heroes));
        }
    }

    /// Un bando de una batalla con números que paga **solo experiencia** ([`super::batallas::paga_solo_experiencia`]): la de [`Nucleo::experiencia_de_bando`] más la de Facción de los héroes y la cuenta
    /// de batallas de sus misiones. Ni monedas, ni botín, ni chatarra, ni prestigio.
    pub(super) fn solo_experiencia_de_bando(&mut self, t: Instante, escuadras: &mut [Escuadra], bajas: &[Baja], heroes: &[u64], victoria: bool) {
        self.experiencia_de_bando(t, escuadras, bajas, heroes, victoria);
        let mut por_faccion = std::collections::BTreeMap::new();
        for f in heroes.iter().filter_map(|&h| self.heroe(h).and_then(|x| x.faccion)) {
            *por_faccion.entry(f).or_insert(0u32) += 1;
        }
        self.experiencia_de_batalla(t, por_faccion);
        self.avance_de_heroes(t, heroes, "batallas", 1);
    }

    /// El aviso al dueño de una escuadra cedida (guarnición de plaza, pueblo o avanzada, o escolta de caravana) que acaba de combatir, `escuadra.combatio`, **solo a su canal**: escuadra, tropa, dónde
    /// (`lugar` 1 plaza, 2 pueblo, 3 avanzada, 4 caravana, y su id en `donde`), `batalla` (la de Unity, 0 con números), si ganó su bando, las bajas, la experiencia ganada (milésimas) y si quedó
    /// aniquilada. El dueño oye además el informe del combate entero (`Transicion::duenos_de_cedidas`, que lee el hecho que lo resuelve). `s` es la escuadra con su estado de después.
    pub(super) fn avisar_cedida_que_combate(&mut self, t: Instante, s: &Escuadra, gana: bool, bajas: i64, experiencia: Mil, batalla: u64) {
        let residencia = || self.heroe(s.heroe).and_then(|h| h.heroe.residencia).and_then(|r| if let Residencia::Asentamiento(a) = r { Some(a as u64) } else { None });
        let (lugar, donde) = match s.contenedor {
            Contenedor::Plaza(x) => (1, x),
            Contenedor::Campamento if s.en_guarnicion => match residencia() {
                Some(plaza) => (1, plaza),
                None => return,
            },
            Contenedor::Pueblo(x) => (2, x),
            Contenedor::Avanzada(x) => (3, x as u64),
            Contenedor::Escolta(x) => (4, x as u64),
            Contenedor::Campamento | Contenedor::Ejercito(_) | Contenedor::Fuera => return,
        };
        if !self.estado.militar.heroes.contains_key(&s.heroe) {
            return;
        }
        let datos = vec![("escuadra", s.id as i64), ("lugar", lugar), ("donde", donde as i64), ("batalla", batalla as i64), ("gana", gana as i64), ("bajas", bajas), ("experiencia", experiencia), ("aniquilada", (s.cantidad == 0) as i64)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![s.heroe], valores: vec![("tropa", Dato::Texto(s.tropa.nombre().into()))], ..EventoNucleo::nuevo("escuadra.combatio", t, datos) });
        // Con Unity el informe ya nombra a los dueños (`hecho_de_batalla`); con números lo toma el hecho que resuelve el combate.
        if batalla == 0 {
            self.tr.duenos_de_cedidas.push(s.heroe);
        }
    }

    /// Los dos bandos de un combate con números que acaba en un [`Informe`] (columna contra columna, asedio, saqueo de un pueblo y ataque a una avanzada).
    pub(super) fn experiencia_de_informe(&mut self, t: Instante, i: &Informe, atacante: &mut [Escuadra], defensor: &mut [Escuadra]) {
        self.experiencia_de_bando(t, atacante, &i.atacante.bajas, &i.atacante.heroes, i.ganador == Lado::Atacante);
        self.experiencia_de_bando(t, defensor, &i.defensor.bajas, &i.defensor.heroes, i.ganador == Lado::Defensor);
    }
}

#[cfg(test)]
mod pruebas {
    //! Los dos puntos de entrada sobre un núcleo sin mundo: el combate que los llama lo prueban `tests/combate.rs` (con números) y `tests/batallas.rs` (Unity); aquí, lo que no cabe en
    //! unos pocos combates (cruzar el nivel 5 o el 2 del héroe).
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
    fn cada_companero_de_grupo_en_el_mismo_bando_suma_un_10_por_ciento_al_heroe_y_a_sus_escuadras() {
        let mut n = nucleo_con_heroe();
        let mr = n.estado.reglas.economia.militar.clone();
        for h in 11..=16 {
            n.estado.militar.insertar(HeroeNucleo::nuevo(Heroe::nuevo(&mr, h, Controlador::Humano, 0, h, "dagas").expect("una clase del catálogo"), "x", Some(FACCION)));
        }
        let grupo = |n: &mut Nucleo, miembros: &[u64]| {
            n.estado.grupos.grupos.insert(1, crate::grupos::Grupo { id: 1, jefe: miembros[0], miembros: miembros.to_vec() });
        };
        // Gana el bando: lo que suma a cada héroe y a la escuadra del 11 (que gana 1 punto sin bono).
        let gana = |n: &mut Nucleo, bando: &[u64]| -> (Vec<i64>, i64) {
            let antes: Vec<i64> = bando.iter().map(|&h| n.heroe(h).unwrap().heroe.experiencia).collect();
            let mut e = Escuadra::nueva(&mr, 21, 11, Tropa::MiliciaLanceros, 10, None, 0);
            let baja = Baja { escuadra: 21, tropa: e.tropa, antes: 10, despues: 10, experiencia: 1_000 };
            n.experiencia_de_bando(0, std::slice::from_mut(&mut e), &[baja], bando, true);
            (bando.iter().zip(antes).map(|(&h, a)| n.heroe(h).unwrap().heroe.experiencia - a).collect(), e.experiencia)
        };
        let todos = [11, 12, 13, 14, 15, 16];
        assert_eq!(gana(&mut n, &todos), (vec![1_000; 6], 1_000), "sin grupo, 1 punto como siempre");
        grupo(&mut n, &[11, 12]);
        assert_eq!(gana(&mut n, &todos), (vec![1_100, 1_100, 1_000, 1_000, 1_000, 1_000], 1_100), "un compañero: +10 % al héroe y a su escuadra");
        assert_eq!(gana(&mut n, &[11, 13, 16]).0, vec![1_000; 3], "un compañero que no está en el bando no cuenta");
        grupo(&mut n, &[11, 12, 13, 14, 15]);
        assert_eq!(gana(&mut n, &todos), (vec![1_400, 1_400, 1_400, 1_400, 1_400, 1_000], 1_400), "cuatro compañeros: +40 %; el sexto, sin grupo, no cambia");
    }

    #[test]
    fn la_escuadra_que_cruza_el_nivel_5_cuenta_una_veterana_una_sola_vez() {
        let mut n = nucleo_con_heroe();
        let mut e = escuadra(&n);
        // 10 + 25 + 50 + 100 = 185 para el nivel 5.
        n.experiencia_de_escuadra(0, &mut e, 184_000);
        assert_eq!((e.nivel, n.tecnologia().contador(Contador::EscuadrasVeteranas)), (4, 0));
        n.experiencia_de_escuadra(0, &mut e, 1_000);
        assert_eq!((e.nivel, n.tecnologia().contador(Contador::EscuadrasVeteranas)), (5, 1));
        n.experiencia_de_escuadra(0, &mut e, 200_000);
        assert_eq!((e.nivel, n.tecnologia().contador(Contador::EscuadrasVeteranas)), (6, 1), "ya era veterana");
    }
}
