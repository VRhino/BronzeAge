//! Conquista, desalojo, protección y ocupación (Combate §8-§10, Murallas `OCUPACION`, Reloj_Y_Eventos §3.1, fase 4D). Cuando un asedio con números tumba una
//! plaza, [`Nucleo::conquistar_plaza`] ejecuta, en este orden y en el mismo instante: la ciudad cambia de dueño y se saquea (`combate::conquista`: población,
//! edificios dañados, obra de ascenso y decisiones del gobierno perdidas), queda protegida y ocupada, los héroes de dentro y los residentes se desalojan,
//! el comercio se cierra con la plaza (`Motivo::Conquista`: su flota pasa al conquistador, los trueques se anulan, la caravana aparcada **en la plaza** se destruye) y, si era la
//! última plaza de su Facción, se anota la derrota.
//!
//! # Quien estaba dentro (Entrar con todo, 2026-10-22)
//! Defienden los de dentro que son de la misma Facción, aliados o vasallos y se han unido (la defensa los cuenta antes, en `defensa_de_plaza` o en la batalla de Unity) y
//! quedan sujetos al resultado: heridos si la plaza cae, con las bajas que hayan sufrido, y **todos** pierden la mitad de su carro, residentes o visitantes amigos (tercera ronda), que va
//! al botín del vencedor. Los demás —neutrales y enemigos a los que su dueño abrió la puerta, y los amigos que no se unieron— no defienden y **no pierden nada**: salen al mapa con la columna con la que entraron (tropa, carro, víveres y caravanas), y el residente que no trajo
//! columna sale con una nueva con su carro y sus víveres. Cada héroe defensor queda fuera con las escuadras con las que combatió y sobrevivieron (en una columna nueva o, si
//! conservaba la suya para llevar caravanas, sumadas a ella); el resto del campamento de los residentes, guarnición incluida, queda a 0 y se va con ellos a la plaza más cercana
//! de su Facción (sin ninguna, al campamento de mercenarios más cercano), donde pasan a residir; no hay captura de guarnición. Nadie queda dentro de una plaza que cambia de dueño.
//! Sus pueblos y avanzadas pasan al conquistador con el acceso heredado de la plaza (`dentro`), que **vuelve al de por defecto** al conquistarla (todos menos enemigos, respecto al dueño nuevo; él lo cambia luego con `FijarPuerta`): salen al mapa con lo suyo solo quienes ese acceso ya no deja entrar (sus enemigos y los
//! que cierra); los demás se quedan dentro.
//!
//! # La protección y la ocupación son eventos
//! La plaza guarda `protegida_hasta` (inatacable un día) y `ocupada_hasta` (hora y media con la recaudación y el crecimiento a la mitad y el mantenimiento
//! congelado). Cada una tiene su evento en la cola, ligado a la generación de [`entidad_conquista`] (una conquista nueva descarta los de la anterior): al vencer
//! se limpia el campo y se cuenta. Mientras la plaza está ocupada, el paso de minuto de su economía pasa los factores de la ocupación al `Exterior`
//! (`felicidad_extra` y `recaudacion_extra`, que existían para esto) y `Asentamiento::ocupado` congela su mantenimiento. Nada recurre por plaza.
//!
//! # La muralla
//! Cada recinto **completo y sin mejora en curso** pierde `fraccionDanoMuralla` (30 %) de sus celdas (`combate::conquista::aplicar_conquista`); uno en obra o en mejora no recibe daño y
//! lo sigue el nuevo dueño. El recinto dañado deja de contar (multiplicador, cupo de guarnición, requisito del nivel 4) hasta repararse y se repara solo, por la obra normal de la
//! plaza, a costa del nuevo dueño (Q2); la ciudad se rehace sin la preferencia intramuros. La conquista es la misma por los números y por el resultado de Unity: el daño no
//! depende de cómo se resolvió el asedio.
//!
//! # Lo provisional
//! Los cargos, los fundadores y las casas compradas quedan vacíos cuando existan (sistema 5: hoy no hay nada que vaciar). La derrota de la Facción solo se
//! cuenta (`faccion.derrotada`); qué hace después quien la gobierna, la reputación y la experiencia de Facción por conquistar son del sistema político. El traslado de los residentes no mira el cupo de viviendas del destino (Combate §9).

use super::*;
use crate::estado::{Forja, SucesoCombate, PRIO_ASENTAMIENTO};
use crate::estado_combate::entidad_conquista;
use asentamiento::Recurso;
use combate::conquista::{aplicar_conquista, aplicar_desalojo, faccion_derrotada, planear_desalojo, refugio, residencia_tras_desalojo, Afectado, Salida};
use comercio::ruina::Motivo as MotivoDeCierre;
use militar::columna::{Columna, Politica, TipoColumna};
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;
use militar::{total, Carga as Mercancia};
use std::collections::BTreeSet;

impl Nucleo {
    // ───────────────────────────── Consultas ─────────────────────────────

    /// Hasta cuándo es inatacable la plaza tras su última conquista, si lo es todavía.
    pub fn protegida_hasta(&self, plaza: u64) -> Option<Instante> {
        self.estado.asentamientos.get(&plaza)?.protegida_hasta
    }

    /// Hasta cuándo está ocupada la plaza (recaudación y crecimiento a la mitad), si lo está todavía.
    pub fn ocupada_hasta(&self, plaza: u64) -> Option<Instante> {
        self.estado.asentamientos.get(&plaza)?.ocupada_hasta
    }

    // ───────────────────────────── El saqueo del oro ─────────────────────────────

    /// El saqueo del oro de `plaza` (Combate §8.1) por la conquista o la bandera del Tesoro: sale del almacén de la plaza ([`combate::conquista::saquear_oro`]) y
    /// llega **directo**, a partes iguales, a la plaza de residencia de cada héroe de `atacantes` (los que participaron) que reside en una (quien no, no cuenta en el
    /// reparto: decisión del autor del 2026-12-16). Lo que no cabe en una plaza y el resto de la división se pierden, y todo si ninguno reside en una plaza. Se llama
    /// **antes** de [`Nucleo::conquistar_plaza`], que daña el Tesoro.
    pub(super) fn saquear_oro(&mut self, t: Instante, plaza: u64, atacantes: &[u64]) {
        if atacantes.is_empty() {
            return;
        }
        let (cr, datos) = (self.estado.reglas.economia.combate.clone(), self.estado.reglas.economia.datos.clone());
        let robado = combate::conquista::saquear_oro(&cr, &datos, &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia, t);
        if robado == 0 {
            return;
        }
        self.tr.tocar(Clase::Asentamiento, plaza);
        let casas: Vec<u64> = atacantes
            .iter()
            .filter_map(|&h| match self.heroe(h)?.heroe.residencia {
                Some(Residencia::Asentamiento(casa)) => Some(u64::from(casa)),
                _ => None,
            })
            .filter(|casa| self.estado.asentamientos.contains_key(casa))
            .collect();
        if casas.is_empty() {
            return;
        }
        let parte = robado / casas.len() as i64;
        for casa in casas {
            self.estado.asentamientos.get_mut(&casa).expect("filtrada").economia.almacen.agregar(Recurso::Oro, parte);
            self.tr.tocar(Clase::Asentamiento, casa);
        }
    }

    // ───────────────────────────── La conquista ─────────────────────────────

    /// La plaza cae en manos de `conquistador` (la Facción del ejército `ejercito`). `lucharon` son los héroes que la defendieron en persona con las
    /// escuadras con que lo hicieron: si sobreviven, salen con ellos. La llaman el asedio con números y el resultado de una batalla de Unity. Devuelve la mitad del carro que
    /// pierden los residentes que defendieron, para el botín de quien la cobra.
    pub(super) fn conquistar_plaza(&mut self, t: Instante, plaza: u64, conquistador: u32, ejercito: u64, lucharon: &[(u64, Vec<u64>)]) -> Mercancia {
        let cr = self.estado.reglas.economia.combate.clone();
        let datos = self.estado.reglas.economia.datos.clone();
        let (vieja, posicion) = {
            let a = &self.estado.asentamientos[&plaza];
            (a.faccion, a.posicion)
        };

        // 1. Quién se ve afectado, mirado antes de que nada cambie: los residentes (estén o no dentro) y quien está dentro de visita.
        let dentro = Ubicacion::Asentamiento(plaza as u32);
        let ids: BTreeSet<u64> = self.estado.militar.residentes_de(plaza).map(|h| h.heroe.id).chain(self.heroes().filter(|h| h.heroe.presencia.ubicacion == dentro).map(|h| h.heroe.id)).collect();
        let afectados: Vec<Afectado> = ids
            .into_iter()
            .map(|id| {
                let h = self.heroe(id).expect("existe");
                let sobrevivieron = |ids: &Vec<u64>| ids.iter().copied().filter(|s| h.heroe.escuadra(*s).is_some_and(|e| e.con_soldados())).collect();
                Afectado {
                    heroe: id,
                    residente: h.heroe.residencia == Some(Residencia::Asentamiento(plaza as u32)),
                    dentro: h.heroe.presencia.ubicacion == dentro,
                    columna: h.columna,
                    lucharon: lucharon.iter().find(|(l, _)| *l == id).map(|(_, ids)| sobrevivieron(ids)).unwrap_or_default(),
                }
            })
            .collect();

        // Los miembros de las dos Facciones (Participacion §3): la participación en la plaza deja de sumar en una y empieza a sumar en la otra, y sus cargos se vacían.
        self.tr.tocar(Clase::Faccion, u64::from(vieja));
        self.tr.tocar(Clase::Faccion, u64::from(conquistador));
        // 2. La ciudad cambia de dueño y se saquea; queda protegida y ocupada, con sus dos plazos en la cola.
        let forja_de_partida = Forja::de_partida(&self.estado.reglas.economia.militar.objetos.forja);
        let c = {
            let a = self.estado.asentamientos.get_mut(&plaza).expect("existe");
            a.faccion = conquistador;
            // La puerta vuelve a la de por defecto y los cargos se vacían (5E): los decidía el dueño de antes, y sus titulares ya no son de la Facción dueña.
            (a.puerta, a.cargos) = Default::default();
            // Y sin fundadores (5H, 5B-9; `combate.ts` dejaba `heroesFundadoresIds` vacío): los que residían salen con el desalojo.
            a.fundadores.clear();
            // Es del conquistador desde ahora: para la capital efectiva cuenta este instante, no su fundación (5C-1). Lo que decidía su dueño de antes se olvida: el resto de su tributo
            // y la apertura de su almacén a los aliados (5D) y su cierre a los ciudadanos (2026-10-29), como el acceso.
            a.de_la_faccion_desde = t;
            (a.resto_tributo, a.permite_reabastecer_aliados, a.almacen_cerrado_a_ciudadanos, a.reclutamiento_cerrado_a_ciudadanos) = (0, false, false, false);
            // La forja vuelve a la de partida, cerrada a los de fuera con su recargo; su fondo pasa con la plaza (Combate §8).
            a.forja = Forja { fondo: a.forja.fondo, ..forja_de_partida };
            // La marca de capital sobrevive al cambio de dueño y deja de valer (Diplomacia_Facciones §3.7).
            let c = aplicar_conquista(&cr, &datos, &mut a.economia, t);
            (a.protegida_hasta, a.conquistada_hasta, a.ocupada_hasta) = (Some(c.protegida_hasta), Some(c.protegida_hasta), Some(c.ocupacion_hasta));
            a.economia.limitar_orden_por_conquista(&datos);
            // Una plaza tomada que conquistan deja de estarlo (Orden_Publico §10.7), antes de reiniciar su descontento y sus incidentes.
            (a.economia.tomada, a.economia.retomada_hasta) = (None, None);
            c
        };
        if c.muralla_danada {
            self.reparar_muralla_danada(t, plaza);
        }
        let entidad = entidad_conquista(plaza);
        self.estado.generaciones.subir(entidad);
        let clave = self.estado.generaciones.clave(entidad);
        self.estado.cola.programar(c.protegida_hasta, PRIO_ASENTAMIENTO, clave, Carga::Combate(SucesoCombate::FinProteccion));
        self.estado.cola.programar(c.ocupacion_hasta, PRIO_ASENTAMIENTO, clave, Carga::Combate(SucesoCombate::FinOcupacion));
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.descontento_tras_conquista(plaza, t);
        self.incidentes_tras_conquista(plaza, t);
        self.levantamiento_tras_conquista(plaza, vieja, t);
        self.cambiar_plaza_de_faccion(plaza, vieja, Some(conquistador));
        // Sus Aedas residentes pasan a la conquistadora y pierden la épica; el saqueo (el Palacio dañado, la nobleza perdida) puede bajar su cupo (6E).
        self.residentes_tras_la_conquista(t, plaza, vieja, conquistador);
        // Las dos Facciones cambian (sus plazas, su capital); el conquistador gana la experiencia de la conquista (§3.5).
        self.tr.tocar_todos(Clase::Faccion, [u64::from(vieja), u64::from(conquistador)]);
        self.dar_experiencia_por(t, conquistador, politica::nivel::Hecho::Conquista, super::experiencia::motivo::CONQUISTA);
        self.dar_prestigio(t, conquistador, self.estado.reglas.economia.politica.prestigio.conquista, super::prestigio::motivo::CONQUISTA);
        // Sus avanzadas pasan con ella: la guarnición de jugadores de los antiguos residentes se va (derrota) y la de serie se reinicia.
        self.avanzadas_de_la_madre_conquistada(plaza, t);
        // La plaza cambió de bandera: sus fronteras con otras Facciones se miran de nuevo.
        self.contactos_nuevos(plaza, t);
        // Sus pueblos y avanzadas pasan al conquistador con el acceso heredado de la plaza, ya reiniciado: salen al mapa con lo suyo solo quienes ya no podrían entrar con él; los demás se quedan dentro.
        self.vaciar_tras_conquista(t, plaza);
        self.guarnicion_de_pueblos_tras_conquista(plaza);
        // Lo que dejaron de visita los de la Facción vencida vuelve, intacto, al campamento de cada héroe (2026-11-04).
        let nueva = self.estado.asentamientos[&plaza].faccion;
        self.liberar_guarnicion_de_visita(plaza, |h| h.faccion != Some(nueva));
        // Quien defendió y perdió, sea residente o visitante amigo, pierde la mitad del carro que llevaba (antes de que salga a la calle con él).
        let defensores: Vec<u64> = lucharon.iter().map(|(h, _)| *h).collect();
        let robado = self.pierden_la_mitad_del_carro(&defensores);

        // Sus convocatorias se disuelven antes de desalojar a nadie (hallazgo 33).
        self.disolver_convocatorias_de_plaza(t, plaza);
        // 3. Los residentes y quien estaba dentro (Combate §9).
        let refugio_de = refugio(&self.estado.asentamientos.values().filter(|a| a.faccion == vieja && a.id != plaza).map(|a| (a.id as u32, a.posicion.dist(posicion))).collect::<Vec<_>>());
        // Un artefacto de mundo siempre trae campamentos de mercenarios; sin ellos nadie se queda sin casa porque no hay casa que dar.
        let campamento = self.geografia.as_ref().and_then(|g| g.mapa.campamentos.iter().enumerate().min_by_key(|(_, c)| c.dist2(posicion)).map(|(i, _)| i as u32)).unwrap_or(0);
        let nueva = residencia_tras_desalojo(refugio_de, campamento);
        for d in planear_desalojo(&afectados, nueva) {
            if d.residencia.is_some() {
                self.mudar_de_residencia(d.heroe, d.residencia);
                aplicar_desalojo(&mut self.heroe_mut(d.heroe).heroe, &d);
            }
            match &d.salida {
                None => {}
                Some(Salida::ALaColumna { columna, escuadras }) => {
                    if !escuadras.is_empty() {
                        self.tras_retomar(t, *columna, escuadras, &Mercancia::new(), 0, TipoColumna::Personal, Politica::Rechazar);
                    }
                    self.ubicar_en_columna(d.heroe, *columna);
                }
                Some(Salida::ColumnaNueva { con_faccion_de_la_plaza, escuadras }) => {
                    self.columna_de_salida(t, d.heroe, posicion, con_faccion_de_la_plaza.then_some(vieja), escuadras);
                }
            }
            self.emitir_propio(t, "heroe.desalojado", vec![plaza], vec![("heroe", d.heroe as i64), ("residente", d.residencia.is_some() as i64), ("dentro", d.salida.is_some() as i64)]);
        }

        // 4. El comercio se cierra con la plaza que cambia de dueño.
        self.cerrar_comercio(plaza, MotivoDeCierre::Conquista, t);

        // 5. La Facción que se queda sin plazas queda derrotada.
        let quedan = self.plazas_de(vieja).count();
        if faccion_derrotada(quedan) {
            self.registrar_derrota(vieja, Some(conquistador));
            // El desarme del señor y la vasalla conquistada, en el instante de la caída (§5.5, C7).
            self.diplomacia_tras_derrota(t, vieja);
            self.emitir_propio(t, "faccion.derrotada", vec![plaza], vec![("faccion", vieja as i64), ("por", conquistador as i64)]);
            self.reprogramar_anillos(t);
        }
        self.emitir_propio(
            t,
            "asentamiento.conquistada",
            vec![plaza],
            vec![
                ("faccionAnterior", vieja as i64),
                ("faccion", conquistador as i64),
                ("ejercito", ejercito as i64),
                ("protegidaHasta", c.protegida_hasta),
                ("ocupadaHasta", c.ocupacion_hasta),
                ("edificiosDanados", c.edificios_danados.len() as i64),
                ("pesantsPerdidos", c.poblacion_perdida.0),
                ("artesanosPerdidos", c.poblacion_perdida.1),
                ("noblezaPerdida", c.poblacion_perdida.2),
                ("murallaCompleta", c.muralla_completa as i64),
                ("murallaDanada", c.muralla_danada as i64),
                ("carroPerdido", total(&robado)),
            ],
        );
        robado
    }

    /// La conquista dejó celdas por levantar en algún recinto (`recintos::danar_por_conquista`): la ciudad se rehace con la muralla incompleta (ya no hay preferencia intramuros)
    /// y empieza la reparación, que es la obra normal de la plaza a costa del nuevo dueño (Murallas §9.6, Q2): la primera celda sale en este instante, si hay con qué, y deja la cita de
    /// la siguiente; si no hay materiales o se bajaría de la reserva, no hay cita y el paso de minuto lo reintenta. La plaza ocupada tiene el mantenimiento congelado, pero la obra sigue.
    /// La reparación empieza en el instante de la conquista (el TypeScript la dejaba a la pasada de obra siguiente; decisión del autor, 2026-10-23).
    fn reparar_muralla_danada(&mut self, t: Instante, plaza: u64) {
        self.sincronizar_recintos(plaza);
        let sucesos = self.con_exterior(plaza, t, |eco, x| {
            let mut ev = vec![];
            eco.levantar_recintos(t, x, &mut ev);
            ev
        });
        // Sin mundo cargado no hay `Exterior` (ni plazas fundadas): no hay nada que reparar.
        self.anotar_sucesos(plaza, t, &sucesos.unwrap_or_default());
    }

    /// Quien estaba dentro y no trajo columna sale a la calle con todo lo suyo (Combate §9, Entrar con todo): nace una columna personal quieta en el borde de lo que hay en `posicion`, con el
    /// carro que llevaba (el de su residencia), los víveres del héroe y las escuadras con que defendió y sobrevivieron. Devuelve su id.
    pub(super) fn columna_de_salida(&mut self, t: Instante, heroe: u64, posicion: Punto, faccion: Option<u32>, escuadras: &[u64]) -> u64 {
        // En el contorno de lo que hay en `posicion` (2026-11-23), no en su centro.
        let posicion = self.al_borde(posicion);
        let mr = self.militar_de(faccion);
        let id = self.nuevo_id();
        let hn = self.heroe_mut(heroe);
        let (viveres, carro) = (std::mem::take(&mut hn.heroe.viveres), std::mem::take(&mut hn.carro));
        let heroes = [heroe];
        let militar = &self.estado.militar;
        let columna = Columna::salir(&mr, id, faccion, heroe, TipoColumna::Personal, Politica::Rechazar, escuadras.to_vec(), carro, viveres, t, &|ids| militar.soldados_de(&heroes, ids));
        let e = self.columna_suelta(columna, posicion);
        self.alta_de_columna(t, e);
        self.ubicar_en_columna(heroe, id);
        id
    }

    // ───────────────────────────── Los plazos ─────────────────────────────

    /// Una plaza recién fundada nace protegida un día, como una recién conquistada (Doc 1.2, 5.12.9): el mismo plazo (`OCUPACION.proteccionMinutos`) y el
    /// mismo evento de fin, sin ventana de ocupación.
    pub(super) fn proteger_al_fundar(&mut self, plaza: u64, t: Instante) {
        let hasta = t + self.estado.reglas.economia.combate.ocupacion.proteccion;
        self.estado.asentamientos.get_mut(&plaza).expect("existe").protegida_hasta = Some(hasta);
        let clave = self.estado.generaciones.clave(entidad_conquista(plaza));
        self.estado.cola.programar(hasta, PRIO_ASENTAMIENTO, clave, Carga::Combate(SucesoCombate::FinProteccion));
    }

    /// Acaba la protección de una plaza conquistada o recién fundada: se la puede asediar otra vez. (Si una conquista nueva se llevó la plaza antes, este evento ya no existe.)
    pub(super) fn fin_de_proteccion(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        a.protegida_hasta = None;
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.emitir_propio(t, "asentamiento.proteccion_terminada", vec![plaza], vec![]);
    }

    /// Acaba la ocupación: vuelven la recaudación, el crecimiento y el mantenimiento de la plaza.
    pub(super) fn fin_de_ocupacion(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        (a.ocupada_hasta, a.economia.ocupado) = (None, false);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.emitir_propio(t, "asentamiento.ocupacion_terminada", vec![plaza], vec![]);
    }
}
