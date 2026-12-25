use super::*;
use crate::nucleo::mercado::id32;
use crate::estado_cercos::{Cerco, Cita};
use combate::cerco::DIA;

impl Nucleo {
    pub(super) fn ejecutar_asalto(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let &Comando::AbrirAsalto { heroe, asentamiento } = &p.comando else { unreachable!("solo se llama con AbrirAsalto") };
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        let (columna, e) = self.columna_a_bordo(heroe)?;
        if e.en_batalla {
            return Err(rechazo(rechazos::COLUMNA_EN_BATALLA, "la columna está apartada por una batalla"));
        }
        if e.columna.es_formacion() {
            return Err(rechazo(rechazos::COLUMNA_EN_FORMACION, "una formación no se mueve ni combate: espera a ser un ejército"));
        }
        if !Self::es_ejercito(e) {
            return Err(rechazo(rechazos::COMBATE_SOLO_UN_EJERCITO, "solo un ejército planta un cerco"));
        }
        if e.columna.lider != heroe {
            return Err(rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder del ejército planta el cerco"));
        }
        let Some(yo) = e.columna.faccion else { return Err(rechazo(rechazos::COMBATE_SIN_FACCION, "una columna sin Facción no cerca nada")) };
        let plaza = self.plaza_o_rechazo(asentamiento)?;
        let (defensor, posicion, huella, protegida_hasta, nivel) = (plaza.faccion, plaza.posicion, self.radio_de_plaza(plaza), plaza.protegida_hasta, plaza.economia.nivel_actual());
        if defensor == yo {
            return Err(rechazo(rechazos::COMBATE_PLAZA_PROPIA, "no se cerca una plaza de tu Facción"));
        }
        if !self.manda_cercos(heroe, yo) {
            return Err(rechazo(rechazos::CERCO_SOLO_REY_O_GENERAL, "un cerco lo planta el Rey o un General"));
        }
        if self.son_amigas(yo, defensor) {
            return Err(rechazo(rechazos::CERCO_AMIGOS, "con esa Facción hay alianza o vasallaje: hay que romper antes"));
        }
        if combate::conquista::esta_protegida(protegida_hasta, t) {
            return Err(rechazo(rechazos::COMBATE_PLAZA_PROTEGIDA, "esa plaza está protegida (recién fundada o conquistada): todavía no se la puede cercar"));
        }
        if self.cercos_de(asentamiento).any(|c| c.atacante == yo) {
            return Err(rechazo(rechazos::CERCO_YA_LA_CERCAS, "tu Facción ya tiene un cerco en esa ciudad"));
        }
        if self.bloqueos().asentamientos.contains(&id32(asentamiento)) {
            return Err(rechazo(rechazos::BATALLA_BLOQUEADO, "esa plaza ya está en una batalla"));
        }
        let e = &self.estado.ejercitos[&columna];
        let guerra = self.comprobar_agresion(e, t, posicion, huella, Some(defensor), true)?;
        let heroes = Self::participantes_de(e);
        let soldados = heroes.iter().filter_map(|&h| self.heroe(h)).flat_map(|h| h.heroe.escuadras.iter()).filter(|s| s.contenedor == militar::escuadra::Contenedor::Ejercito(columna)).map(|s| s.cantidad).sum::<i64>();
        if soldados == 0 {
            return Err(rechazo(rechazos::COMBATE_SIN_ATACANTES, "sin soldados no hay con quién combatir: un héroe solo no planta un cerco"));
        }
        let cr = self.estado.reglas.economia.combate.cerco.clone();
        let en = t + cr.convocatoria;
        let mut cerco = Cerco {
            id: 0,
            plaza: asentamiento,
            atacante: yo,
            defensor,
            lider: heroe,
            posicion: e.posicion_en(t),
            plantado_en: t,
            desde: t,
            hora: self.hora_de(defensor, t),
            primera_hora: en,
            pagado: Default::default(),
            dotacion: (soldados, heroes.len()),
            almacen: Default::default(),
            ampliaciones: 0,
            sin_viveres_desde: None,
            ultima_salida_ganada: None,
            cita: Some(Cita { en, fase: 0, fases: if nivel >= 5 { 2 } else { 1 }, peso: self.peso_de(yo, t) }),
            batalla: None,
            eleccion: None,
            reconquista: false,
            armas: [0; 3],
            armando: None,
        };
        if let Some(h) = heroes.iter().find(|&&h| !self.cerco_admite(&cerco, h)) {
            return Err(rechazo(rechazos::CERCO_FACCION_AJENA, &format!("el campamento del cerco no admite al héroe {h}")));
        }
        cerco.id = self.nuevo_id();
        let id = cerco.id;
        if let Some((a, b)) = guerra {
            self.declarar_guerra(t, a, b);
        }
        self.poner_cerco(t, cerco);
        self.meter_en_cerco(t, p, id, heroe)?;
        self.mirar_asaltos(asentamiento, t);
        Ok(vec![id])
    }

    pub(super) fn mirar_asaltos(&mut self, plaza: u64, t: Instante) {
        let convocatoria = self.estado.reglas.economia.combate.cerco.convocatoria;
        let listos: Vec<u64> = self.cercos_de(plaza).filter(|c| c.libre() && c.cita.is_some_and(|x| t >= x.en - convocatoria)).map(|c| c.id).collect();
        for id in listos {
            let c = self.cerco(id).expect("recién listado").clone();
            let en = c.cita.expect("con cita").en;
            if self.bloqueos().asentamientos.contains(&id32(plaza)) {
                if t >= en {
                    self.aplazar_cita(id, t);
                }
                continue;
            }
            let batalla = self.abrir_batalla_hasta(t, self.apertura_de_asalto(&c, t), Some(en.max(t + 1)));
            let puesto = self.cerco_mut(id).expect("existe");
            (puesto.batalla, puesto.armas) = (Some(batalla), [0; 3]);
            let datos = vec![("batalla", batalla as i64), ("empiezaEn", en)];
            self.avisar_de_cerco(t, "cerco.asalto_convocado", &c, datos);
        }
    }

    pub(in crate::nucleo) fn salio_despues(&self, heroe: u64, desde: Instante) -> bool {
        self.estado.politica.facciones.salidas().get(&heroe).is_some_and(|&s| s > desde)
    }

    pub(in crate::nucleo) fn fin_de_asalto(&mut self, t: Instante, id: u64, gana: bool, presentado: bool, jugado: bool, (columnas, lucharon): (Vec<u64>, Vec<(u64, Vec<u64>)>)) {
        let Some(c) = self.cerco_mut(id) else { return };
        c.batalla = None;
        let c = c.clone();
        if !gana {
            return self.perder_asalto(t, id, presentado, jugado);
        }
        match c.cita.filter(|x| x.fases == 2 && x.fase == 0) {
            Some(x) => {
                self.cerco_mut(id).expect("existe").cita = Some(Cita { en: x.en + DIA, fase: 1, ..x });
                let datos = vec![("siguiente", x.en + DIA)];
                self.avisar_de_cerco(t, "cerco.fase_ganada", &c, datos);
            }
            None => self.abrir_eleccion(t, id, columnas, lucharon),
        }
    }
}
