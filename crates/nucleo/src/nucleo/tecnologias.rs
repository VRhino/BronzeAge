use super::*;
use crate::estado::{entidad_tecnologia, Asentamiento, Dato, SucesoTecnologia, PRIO_TECNOLOGIA};
use asentamiento::catalogo::Tipo;
use asentamiento::edificio::Edificios;
use asentamiento::Recurso;
use politica::autorizacion::{Actor, Vista};
use std::cell::OnceCell;
use tecnologia::adopcion::ErrorAdopcion;
use tecnologia::hito::VistaFaccion;
use tecnologia::{Conjunto, TecId};

pub(super) struct VistaDeFaccion<'a> {
    n: &'a Nucleo,
    faccion: u32,
    capital: OnceCell<Option<&'a Asentamiento>>,
}

impl<'a> VistaDeFaccion<'a> {
    pub(super) fn de(n: &'a Nucleo, faccion: u32) -> Self {
        VistaDeFaccion { n, faccion, capital: OnceCell::new() }
    }

    fn capital(&self) -> Option<&'a Asentamiento> {
        *self.capital.get_or_init(|| self.n.capital_de(self.faccion).and_then(|c| self.n.estado.asentamientos.get(&c)))
    }

    fn tiene_activo(&self, a: &Asentamiento, tipo: Tipo, nivel: u8) -> bool {
        let datos = &self.n.estado.reglas.economia.datos;
        let corral = tipo == Tipo::Corral && a.economia.pueblos.iter().any(|p| p.activo() && p.tiene_corrales(datos));
        let pueblo = tipo.es_de_pueblo() && a.economia.pueblos.iter().any(|p| p.tipo == tipo && p.activo());
        a.economia.edificios.hay_activo_con_nivel(tipo, nivel) || corral || pueblo
    }

    fn ciudadanos(&self) -> &'a [u64] {
        self.n.estado.politica.facciones.get(self.faccion).map_or(&[], |f| &f.ciudadanos)
    }
}

impl VistaFaccion for VistaDeFaccion<'_> {
    fn edificio_activo(&self, tipo: Tipo, nivel: u8) -> bool {
        self.n.plazas_de(self.faccion).any(|a| self.tiene_activo(a, tipo, nivel))
    }

    fn recurso_en_capital(&self, r: Recurso) -> bool {
        self.capital().is_some_and(|a| a.economia.almacen.cantidad(r) > 0)
    }

    fn capital_en_nivel(&self, nivel: u8, con: Tipo) -> bool {
        self.capital().is_some_and(|a| a.nivel_actual() >= u32::from(nivel) && a.economia.edificios.activos(con) > 0)
    }

    fn yacimiento_en_territorio(&self, r: Recurso) -> bool {
        let Some(g) = self.n.geografia.as_ref() else { return false };
        let (mapa, catalogo) = (&g.mapa, &self.n.estado.reglas.economia.datos.catalogo);
        let de_ese_recurso = |&i: &u32| catalogo.tipo(mapa.nodos[i as usize].tipo).produccion.is_some_and(|(x, _)| x == r);
        self.n.plazas_de(self.faccion).any(|a| {
            let radio = self.n.radio_que_cubre(a.id);
            let cerca = [mapa.piedra_en(a.posicion, radio), mapa.minerales_en(a.posicion, radio)];
            cerca.iter().flatten().filter(|i| de_ese_recurso(i)).any(|&i| self.n.en_zona(a.id, mapa.nodos[i as usize].pos))
        })
    }

    fn escuadras_vivas(&self) -> u32 {
        self.ciudadanos().iter().filter_map(|&h| self.n.heroe(h)).map(|h| h.heroe.escuadras.iter().filter(|s| s.con_soldados()).count() as u32).sum()
    }

    fn heroes(&self) -> u32 {
        self.ciudadanos().len() as u32
    }

    fn plaza_en_nivel(&self, nivel: u8) -> bool {
        self.n.plazas_de(self.faccion).any(|a| a.nivel_actual() >= u32::from(nivel))
    }

    fn nivel(&self) -> u32 {
        self.n.nivel_de_faccion(self.faccion)
    }

    fn columnas_en_marcha(&self) -> u32 {
        self.n.estado.ejercitos.values().filter(|e| e.columna.faccion == Some(self.faccion) && e.marchando() && self.n.columna_en_el_mapa(e)).count() as u32
    }

    fn edificio_en_plaza_de_nivel(&self, tipo: Tipo, nivel_interno: u8, nivel_plaza: u8) -> bool {
        self.n.plazas_de(self.faccion).any(|a| a.nivel_actual() >= u32::from(nivel_plaza) && self.tiene_activo(a, tipo, nivel_interno))
    }
}

fn rechazo_de_adopcion(e: ErrorAdopcion) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorAdopcion::SinCapital => (TECNOLOGIA_SIN_CAPITAL, "la Facción no tiene capital: no le queda ninguna plaza"),
        ErrorAdopcion::ReyFueraDeLaCapital => (TECNOLOGIA_REY_FUERA_DE_LA_CAPITAL, "el Rey tiene que estar dentro de la capital"),
        ErrorAdopcion::YaAdoptada => (TECNOLOGIA_YA_ADOPTADA, "la Facción ya la tiene adoptada"),
        ErrorAdopcion::NoAparecida => (TECNOLOGIA_NO_APARECIDA, "a la Facción aún no le ha aparecido"),
        ErrorAdopcion::FaltaPrevia => (TECNOLOGIA_FALTA_PREVIA, "la Facción no ha adoptado una tecnología previa de su hito"),
        ErrorAdopcion::SinTarifa => (TECNOLOGIA_SIN_TARIFA, "el almacén de la capital no tiene la tarifa de su Era"),
    }
}

impl Nucleo {
    pub(super) fn mirar_aparicion(&mut self, faccion: u32) {
        self.aparicion_pendiente.insert(faccion);
    }

    pub(super) fn mirar_aparicion_de_todas(&mut self) {
        self.aparicion_pendiente.extend(self.espacio.plazas_por_faccion.keys().copied());
    }

    pub(super) fn mirar_paso_de_capital(&mut self, faccion: u32) {
        let (r, e) = (&self.estado.reglas.economia.tecnologia, &self.estado.tecnologia);
        if r.piden_capital.iter().any(|t| e.logro_cumplido(t)) && !e.listas_por_hito(r, faccion, &VistaDeFaccion::de(self, faccion), r.piden_capital).is_empty() {
            self.mirar_aparicion(faccion);
        }
    }

    pub(super) fn apariciones(&mut self, t: Instante) {
        if self.aparicion_pendiente.is_empty() {
            return;
        }
        let r = self.estado.reglas.economia.tecnologia.clone();
        for f in std::mem::take(&mut self.aparicion_pendiente) {
            if !self.espacio.plazas_por_faccion.contains_key(&f) {
                continue;
            }
            let listas = self.estado.tecnologia.listas_por_hito(&r, f, &VistaDeFaccion::de(self, f), r.todas());
            if listas.is_empty() {
                let cierra = !self.tr.tocados.esta_vacio() || !self.tr.eventos.is_empty();
                if cierra && !self.estado.tecnologia.de(&r, f).reveladas.is_empty() {
                    self.tr.tocar(Clase::Faccion, u64::from(f));
                }
                continue;
            }
            let capital = self.capital_de(f);
            let punto = capital.and_then(|c| self.estado.asentamientos.get(&c)).map(|a| a.posicion);
            for x in listas {
                let Some(primera) = self.registrar_aparicion(f, x, t) else { continue };
                let datos = vec![("faccion", i64::from(f)), ("primera", primera as i64)];
                let valores = vec![("tecnologia", Dato::Texto(r.def(x).id.clone()))];
                self.tr.emitir(&self.estado, EventoNucleo { asentamientos: capital.into_iter().collect(), punto, valores, ..EventoNucleo::nuevo("tecnologia.aparece", t, datos) });
            }
            self.tr.tocar(Clase::Faccion, u64::from(f));
        }
    }

    pub(super) fn registrar_aparicion(&mut self, faccion: u32, x: TecId, t: Instante) -> Option<bool> {
        let r = self.estado.reglas.economia.tecnologia.clone();
        let primera = self.estado.tecnologia.hacer_aparecer(&r, faccion, x, t)?;
        if primera {
            self.citas_del_descubrimiento(x, t);
        }
        self.epicas_sobrantes(t, faccion, x);
        Some(primera)
    }

    pub(super) fn citas_del_descubrimiento(&mut self, x: TecId, t: Instante) {
        let r = &self.estado.reglas.economia.tecnologia;
        let (conocimiento, campamento) = (t + r.aedas.retraso_conocimiento, t + r.campamento.tras_la_primera);
        let clave = self.estado.generaciones.clave(entidad_tecnologia(x));
        self.estado.cola.programar(conocimiento, PRIO_TECNOLOGIA, clave, Carga::Tecnologia(SucesoTecnologia::Conocimiento));
        self.estado.cola.programar(campamento, PRIO_TECNOLOGIA, clave, Carga::Tecnologia(SucesoTecnologia::Campamento));
    }

    pub(super) fn cita_de_tecnologia(&mut self, suceso: SucesoTecnologia, t: Instante) {
        match suceso {
            SucesoTecnologia::Conocimiento => self.cantar(t),
            SucesoTecnologia::Campamento => self.tocar_todos_los_campamentos(),
        }
    }

    pub(super) fn cantar(&mut self, t: Instante) {
        let r = self.estado.reglas.economia.tecnologia.clone();
        let cantadas = self.estado.tecnologia.cantar(&r, t);
        for &(x, f) in &cantadas {
            let valores = vec![("tecnologia", Dato::Texto(r.def(x).id.clone()))];
            self.tr.emitir(&self.estado, EventoNucleo { valores, publico: true, ..EventoNucleo::nuevo("aedas.canta_descubrimiento", t, vec![("faccion", i64::from(f))]) });
        }
        if !cantadas.is_empty() {
            self.revelar_donde_hay_aedas();
            self.tr.tocar(Clase::Tecnologia, 0);
        }
    }

    pub fn reveladas_con_detalle(&self, faccion: u32) -> Vec<(TecId, Option<u32>, Vec<bool>)> {
        let (r, e) = (&self.estado.reglas.economia.tecnologia, &self.estado.tecnologia);
        let propias = e.de(r, faccion);
        if propias.reveladas.is_empty() {
            return Vec::new();
        }
        let vista = VistaDeFaccion::de(self, faccion);
        propias
            .reveladas
            .iter()
            .map(|x| {
                let faltan = tecnologia::hito::faltan(r, x, &propias, &vista);
                let cumplidas = (0..r.def(x).hito.len()).map(|i| !faltan.contains(&(i as u8))).collect();
                (x, e.primeros[x as usize].map(|p| p.faccion), cumplidas)
            })
            .collect()
    }

    pub fn epicas_posibles(&self, faccion: u32) -> Conjunto {
        let (r, e) = (&self.estado.reglas.economia.tecnologia, &self.estado.tecnologia);
        let propias = e.de(r, faccion);
        let mut cantan = Conjunto::VACIO;
        self.estado.residentes.aedas.iter().filter(|a| a.faccion == faccion).filter_map(|a| a.epica.as_ref()).for_each(|x| cantan.poner(x.tec));
        let mut v = Conjunto::VACIO;
        (0..r.catalogo.len() as TecId).filter(|&x| r.def(x).epica.is_some() && e.logro_cumplido(x) && e.era_abierta(r, x) && !propias.aparecidas.contiene(x) && !cantan.contiene(x)).for_each(|x| v.poner(x));
        v
    }

    pub(super) fn ejecutar_adopcion(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let Comando::AdoptarTecnologia { heroe, faccion, tecnologia: x } = p.comando else { unreachable!("solo adoptar una tecnología") };
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        if !self.estado.politica.facciones.existe(faccion) {
            return Err(rechazo(rechazos::FACCION_NO_EXISTE, "la Facción no existe"));
        }
        if !(Actor { yo: heroe, politica: &self.estado.politica, vista: self }).rey_de_faccion(faccion) {
            return Err(rechazo(rechazos::NO_AUTORIZADO, "solo el Rey adopta una tecnología"));
        }
        let r = self.estado.reglas.economia.tecnologia.clone();
        if usize::from(x) >= r.catalogo.len() {
            return Err(rechazo(rechazos::TECNOLOGIA_DESCONOCIDA, "esa tecnología no existe"));
        }
        let capital = self.capital_de(faccion);
        let en_capital = capital.is_some_and(|c| self.presente(heroe, c as u32));
        let Estado { tecnologia, asentamientos, .. } = &mut self.estado;
        let almacen = capital.map(|c| &mut asentamientos.get_mut(&c).expect("la capital existe").economia.almacen);
        tecnologia.adoptar(&r, faccion, x, almacen, en_capital).map_err(|e| {
            let (c, m) = rechazo_de_adopcion(e);
            rechazo(c, m)
        })?;
        let capital = capital.expect("adoptada en la capital");
        let punto = self.estado.asentamientos.get(&capital).map(|a| a.posicion);
        let datos = vec![("faccion", i64::from(faccion)), ("capital", capital as i64)];
        let valores = vec![("tecnologia", Dato::Texto(r.def(x).id.clone()))];
        self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![capital], punto, valores, ..EventoNucleo::nuevo("tecnologia.adoptada", t, datos) });
        self.avance(t, Dueno::Faccion(faccion), "tecnologias", 1);
        self.tr.tocar(Clase::Asentamiento, capital);
        self.tocar_armerias_de(faccion);
        self.subir_estilo_de_faccion(faccion);
        self.tocar_todos_los_campamentos();
        self.mirar_aparicion(faccion);
        self.hecho_epico(Some(tecnologia::epicas::Hecho::adopcion(faccion, x)));
        Ok(vec![])
    }

    pub(crate) fn estilo_de_faccion(&self, faccion: u32) -> tecnologia::estilo::Estilo {
        let r = &self.estado.reglas.economia.tecnologia;
        tecnologia::estilo::estilo_de(r, self.estado.tecnologia.de(r, faccion).adoptadas)
    }

    pub(super) fn subir_estilo(&mut self, id: u64) {
        let Some(faccion) = self.estado.asentamientos.get(&id).map(|a| a.faccion) else { return };
        let nuevo = self.estilo_de_faccion(faccion);
        let a = self.estado.asentamientos.get_mut(&id).expect("existe");
        if nuevo <= a.estilo {
            return;
        }
        a.estilo = nuevo;
        let (pueblos, avanzadas): (Vec<u64>, Vec<u64>) = (a.economia.pueblos.iter().map(|p| p.id).collect(), a.economia.avanzadas.iter().map(|v| v.id).collect());
        self.tr.tocar(Clase::Asentamiento, id);
        self.tr.tocar_todos(Clase::Pueblo, pueblos);
        self.tr.tocar_todos(Clase::Avanzada, avanzadas);
    }

    pub(super) fn subir_estilo_de_faccion(&mut self, faccion: u32) {
        let plazas: Vec<u64> = self.plazas_de(faccion).map(|a| a.id).collect();
        plazas.into_iter().for_each(|id| self.subir_estilo(id));
    }

    pub(super) fn tecnologias_de_los_campamentos(&self) -> Conjunto {
        let vivas: Vec<u32> = self.espacio.plazas_por_faccion.keys().copied().collect();
        self.estado.tecnologia.tecnologias_del_campamento(&self.estado.reglas.economia.tecnologia, &vivas, self.estado.ahora)
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::tomada::pruebas::dos_plazas;
    use super::*;

    #[test]
    fn el_yacimiento_se_busca_en_la_tierra_de_la_plaza_y_no_en_su_radio() {
        let Some((mut n, ..)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        n.estado.asentamientos.values_mut().for_each(|a| a.radio = 1_000);
        let vista = VistaDeFaccion { n: &n, faccion: 1, capital: OnceCell::new() };
        assert!(vista.yacimiento_en_territorio(Recurso::Piedra));
    }
}
