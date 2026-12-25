use super::*;
use crate::estado_cercos::Cerco;
use asentamiento::datos::{por, UNO};
use asentamiento::Costo;
use combate::cerco::primera_hora;
use combate::conquista::esta_protegida;
use std::collections::BTreeMap;

const MOTIVO_RETIRADA: i64 = 0;

impl Nucleo {
    pub(super) fn ejecutar_plantar(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        match p.comando {
            Comando::PlantarCerco { heroe, asentamiento, declara_guerra } => self.plantar_cerco(t, p, heroe, asentamiento, declara_guerra),
            Comando::LevantarCerco { heroe, cerco } => self.levantar_cerco(t, p, heroe, cerco),
            _ => unreachable!("solo se llama con órdenes de plantar y levantar"),
        }
    }

    pub(super) fn manda_cercos(&self, heroe: u64, faccion: u32) -> bool {
        self.faccion(faccion).is_some_and(|f| f.rey == Some(heroe)) || self.plazas_de(faccion).any(|a| a.cargos.es_titular(politica::Cargo::General, heroe))
    }

    pub(in crate::nucleo) fn exigir_mando(&self, heroe: u64, c: &Cerco) -> Result<(), Respuesta> {
        if self.heroe(heroe).and_then(|h| h.faccion) != Some(c.atacante) || (c.lider != heroe && !self.manda_cercos(heroe, c.atacante)) {
            return Err(Respuesta::rechazo(rechazos::CERCO_SOLO_REY_O_GENERAL, "eso es del Rey, de un General o del Líder que plantó el cerco", self.estado.version));
        }
        Ok(())
    }

    fn plantar_cerco(&mut self, t: Instante, p: &Peticion, heroe: u64, plaza: u64, declara_guerra: bool) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        let (columna, e) = self.columna_a_bordo(heroe)?;
        if e.en_batalla {
            return Err(rechazo(rechazos::COLUMNA_EN_BATALLA, "la columna está apartada por una batalla"));
        }
        if e.columna.es_formacion() {
            return Err(rechazo(rechazos::COLUMNA_EN_FORMACION, "una formación no planta un cerco"));
        }
        if self.heroe(heroe).is_some_and(|h| h.heroe.esta_herido(t)) {
            return Err(rechazo(rechazos::HEROE_HERIDO, "estás herido: no puedes plantar un cerco"));
        }
        if !Self::es_ejercito(e) {
            return Err(rechazo(rechazos::COMBATE_SOLO_UN_EJERCITO, "solo un ejército planta un cerco"));
        }
        if e.columna.lider != heroe {
            return Err(rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder planta el cerco"));
        }
        let Some(yo) = e.columna.faccion else {
            return Err(rechazo(rechazos::COMBATE_SIN_FACCION, "una columna sin Facción no conquista"));
        };
        let a = self.plaza_o_rechazo(plaza)?;
        let (defensor, posicion, huella, nivel, protegida) = (a.faccion, a.posicion, self.radio_de_plaza(a), i64::from(a.economia.nivel_actual()), a.protegida_hasta);
        if defensor == yo {
            return Err(rechazo(rechazos::COMBATE_PLAZA_PROPIA, "no se cerca una ciudad de tu Facción"));
        }
        if self.son_amigas(yo, defensor) {
            return Err(rechazo(rechazos::CERCO_AMIGOS, "con una alianza o un vasallaje de por medio no se cerca: hay que romperlo antes"));
        }
        let cr = self.estado.reglas.economia.combate.cerco.clone();
        let reconquista = self.estado.cercos.plazas.get(&plaza).and_then(|x| x.reconquista).is_some_and(|x| x.faccion == yo && t < x.hasta);
        if !reconquista && self.faccion(yo).is_none_or(|f| f.prestigio < cr.prestigio_minimo) {
            return Err(rechazo(rechazos::CERCO_SIN_PRESTIGIO, "a la Facción le falta prestigio para plantar un cerco"));
        }
        if esta_protegida(protegida, t) {
            return Err(rechazo(rechazos::COMBATE_PLAZA_PROTEGIDA, "esa plaza está protegida (recién fundada o conquistada): todavía no se la puede cercar"));
        }
        if self.cercos_de(plaza).any(|c| c.atacante == yo) {
            return Err(rechazo(rechazos::CERCO_YA_LA_CERCAS, "tu Facción ya tiene un cerco en esa ciudad"));
        }
        if self.estado.cercos.vetos.get(&(yo, plaza)).is_some_and(|&hasta| t < hasta) {
            return Err(rechazo(rechazos::CERCO_DERROTA_RECIENTE, "tu Facción perdió allí un cerco hace poco"));
        }
        if !self.manda_cercos(heroe, yo) {
            return Err(rechazo(rechazos::CERCO_SOLO_REY_O_GENERAL, "solo el Rey o un General planta un cerco"));
        }
        let fraccion = if reconquista { cr.coste_reconquista } else { UNO };
        let coste: Costo = cr.coste_por_nivel.iter().map(|&(r, n)| (r, por(n * nivel, fraccion))).collect();
        let llevado = self.material_de_columna(columna);
        if coste.iter().any(|(r, n)| llevado.get(r).copied().unwrap_or(0) < *n) {
            return Err(rechazo(rechazos::CERCO_SIN_MATERIALES, "los carros no traen la madera y el oro que cuesta el campamento"));
        }
        let e = &self.estado.ejercitos[&columna];
        let punto = e.posicion_en(t);
        let guerra = self.comprobar_agresion(e, t, posicion, huella, Some(defensor), declara_guerra)?;
        let heroes = Self::participantes_de(e);
        let dotacion = (self.estado.militar.soldados_de(&heroes, &e.columna.escuadras), heroes.len());
        let hora = self.hora_de(defensor, t);
        let desfase = self.estado.desfase_local;
        let cerco = Cerco {
            id: self.estado.siguiente_id,
            plaza,
            atacante: yo,
            defensor,
            lider: heroe,
            posicion: punto,
            plantado_en: t,
            desde: t,
            hora,
            primera_hora: primera_hora(t + cr.aviso_minimo, hora, desfase),
            pagado: coste.clone(),
            dotacion,
            almacen: BTreeMap::new(),
            ampliaciones: 0,
            sin_viveres_desde: None,
            ultima_salida_ganada: None,
            cita: None,
            batalla: None,
            eleccion: None,
            reconquista,
            armas: [0; 3],
            armando: None,
        };
        if let Some(h) = heroes.iter().find(|&&h| !self.cerco_admite(&cerco, h)) {
            return Err(Respuesta::rechazo(rechazos::CERCO_FACCION_AJENA, format!("el campamento del cerco no admite al héroe {h}"), v));
        }
        let id = cerco.id;
        self.estado.siguiente_id += 1;
        self.quitar_de_columna(columna, &coste);
        self.tr.tocar(Clase::Ejercito, columna);
        if let Some((a, b)) = guerra {
            self.declarar_guerra(t, a, b);
        }
        if reconquista {
            self.estado.cercos.plazas.entry(plaza).or_default().reconquista = None;
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
        self.poner_cerco(t, cerco);
        self.meter_en_cerco(t, p, id, heroe)?;
        Ok(vec![id])
    }

    fn levantar_cerco(&mut self, t: Instante, p: &Peticion, heroe: u64, cerco: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        let c = self.cerco_o_rechazo(cerco)?;
        let (en_asalto, citado) = (!c.libre(), c.cita.is_some());
        self.exigir_mando(heroe, c)?;
        self.columna_en_cerco(p, t, heroe, cerco)?;
        if en_asalto {
            return Err(rechazo(rechazos::CERCO_EN_ASALTO, "el asalto está en curso o por elegir su fin"));
        }
        if citado {
            self.perder_asalto(t, cerco, false, false);
            return Ok(vec![]);
        }
        let reembolso = self.estado.reglas.economia.combate.cerco.reembolso;
        let acabado = self.desmontar_cerco(t, cerco, MOTIVO_RETIRADA);
        let mut vuelta = acabado.almacen.clone();
        for (r, n) in acabado.pagado {
            *vuelta.entry(r).or_insert(0) += por(n, reembolso);
        }
        if let Some(columna) = self.columna_que_lleva(heroe) {
            let cargado = self.cargar_botin_en(columna, &vuelta);
            for (r, n) in acabado.almacen {
                self.sacar_para_encargos(t, heroe, acabado.plaza, r, n.min(cargado.get(&r).copied().unwrap_or(0)));
            }
        }
        Ok(vec![])
    }
}
