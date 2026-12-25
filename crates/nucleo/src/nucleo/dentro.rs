use super::*;
use militar::columna::TipoColumna;
use militar::presencia::Ubicacion;
use crate::estado_cercos::Cerco;
use crate::estado_militar::Relacion;
use combate::ciclo::{Contexto, FaseDeAsalto};
use combate::resolucion::Lado;
use combate::union::{lado_para_unirse, Donde, Reparto};

type Sitios = Vec<(u64, Punto)>;

pub(super) const MOTIVO_PUERTA_CERRADA: i64 = 0;
pub(super) const MOTIVO_RUINA: i64 = 1;
pub(super) const MOTIVO_CAMBIA_DE_DUENO: i64 = 2;
pub(super) const MOTIVO_DESTRUIDO: i64 = 3;
pub(super) const MOTIVO_OCUPADO: i64 = 4;
pub(super) const MOTIVO_CERCO_LEVANTADO: i64 = 5;

struct Sitio {
    lugar: Ubicacion,
    id: u64,
    madre: u64,
    puerta: Punto,
}

impl Sitio {
    fn es_cerco(&self) -> bool {
        matches!(self.lugar, Ubicacion::Cerco(_))
    }

    fn avisados(&self) -> Vec<u64> {
        if self.es_cerco() {
            vec![]
        } else {
            vec![self.madre]
        }
    }
}

fn clase_e_id(lugar: Ubicacion) -> (i64, u64) {
    match lugar {
        Ubicacion::Asentamiento(a) => (0, a as u64),
        Ubicacion::Pueblo(x) => (1, x),
        Ubicacion::Avanzada(x) => (2, x),
        Ubicacion::Cerco(x) => (3, x),
        Ubicacion::Columna(_) | Ubicacion::Mercenarios(_) | Ubicacion::Caravana(_) | Ubicacion::Desconectado(_) => unreachable!("solo se echa de una plaza, un pueblo, una avanzada o un campamento de cerco"),
    }
}

impl Nucleo {
    fn sitio_de_pueblo(&self, pueblo: u64, para_entrar: bool) -> Result<Sitio, Respuesta> {
        let v = self.estado.version;
        let (madre, pu) = self.pueblo(pueblo).ok_or_else(|| Respuesta::rechazo(rechazos::PUEBLO_DESCONOCIDO, ids::pueblo(pueblo), v))?;
        if para_entrar && !pu.activo() {
            return Err(Respuesta::rechazo(rechazos::PUEBLO_NO_ESTA_ACTIVO, "el pueblo aún es una obra: no tiene puerta", v));
        }
        if para_entrar && pu.ocupado() {
            return Err(Respuesta::rechazo(rechazos::ORDEN_ESTRUCTURA_OCUPADA, "los rebeldes ocupan el pueblo: no se entra", v));
        }
        let puerta = self.posicion_de_pueblo(pueblo).ok_or_else(|| Respuesta::rechazo(rechazos::SIN_MUNDO, "el núcleo no tiene mundo cargado", v))?;
        Ok(Sitio { lugar: Ubicacion::Pueblo(pueblo), id: pueblo, madre, puerta })
    }

    fn sitio_de_avanzada(&self, avanzada: u64, para_entrar: bool) -> Result<Sitio, Respuesta> {
        let v = self.estado.version;
        let (Some(madre), av) = self.avanzada(avanzada).ok_or_else(|| Respuesta::rechazo(rechazos::AVANZADA_DESCONOCIDA, ids::avanzada(avanzada), v))? else {
            return Err(Respuesta::rechazo(rechazos::AVANZADA_DESCONOCIDA, ids::avanzada(avanzada), v));
        };
        if para_entrar && !av.operativa() {
            return Err(Respuesta::rechazo(rechazos::AVANZADA_NO_OPERATIVA, "en obra o en ruinas no funciona nada, ni la puerta", v));
        }
        if para_entrar && av.ocupada() {
            return Err(Respuesta::rechazo(rechazos::ORDEN_ESTRUCTURA_OCUPADA, "los rebeldes ocupan la atalaya: no se entra", v));
        }
        Ok(Sitio { lugar: Ubicacion::Avanzada(avanzada), id: avanzada, madre, puerta: av.posicion })
    }

    fn sitio_de_cerco(&self, cerco: u64) -> Result<Sitio, Respuesta> {
        let c = self.cerco_o_rechazo(cerco)?;
        Ok(Sitio { lugar: Ubicacion::Cerco(cerco), id: cerco, madre: c.plaza, puerta: c.posicion })
    }

    pub(super) fn cerco_admite(&self, cerco: &Cerco, heroe: u64) -> bool {
        let Some(f) = self.heroe(heroe).and_then(|h| h.faccion) else { return false };
        if f == cerco.atacante {
            return true;
        }
        let aliadas = |a: u32, b: u32| matches!(self.estado.relacion(a, b), Some(Relacion::Alianza | Relacion::Vasallaje));
        let amigas = |a: u32, b: u32| self.son_amigas(a, b);
        let contexto = Contexto::Asedio { asentamiento: u32::try_from(cerco.plaza).expect("id de plaza"), cerco: cerco.id, fase: FaseDeAsalto::Unica, con_muralla: false, puerta_abierta: false, armas: [0; 3] };
        let admite = self.faccion(cerco.atacante).is_some_and(|x| x.admite_otras_en_ataques);
        let reparto = Reparto { contexto, atacante: Some(cerco.atacante), defensor: Some(cerco.defensor), aliadas_en_batalla: &aliadas, amigas: &amigas, rey_admite_otras: admite, donde: Donde::Fuera };
        admite && lado_para_unirse(&reparto, Some(f), false, None) == Ok(Lado::Atacante)
    }

    pub(super) fn ejecutar_dentro(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        match &p.comando {
            Comando::EntrarEnPueblo { pueblo, heroe } => {
                let sitio = self.sitio_de_pueblo(*pueblo, true)?;
                self.entrar_en_sitio(t, p, &sitio, *heroe)
            }
            Comando::SalirDePueblo { pueblo, heroe } => {
                let sitio = self.sitio_de_pueblo(*pueblo, false)?;
                self.salir_de_sitio(t, p, &sitio, *heroe)
            }
            Comando::EntrarEnAvanzada { avanzada, heroe } => {
                let sitio = self.sitio_de_avanzada(*avanzada, true)?;
                self.entrar_en_sitio(t, p, &sitio, *heroe)
            }
            Comando::SalirDeAvanzada { avanzada, heroe } => {
                let sitio = self.sitio_de_avanzada(*avanzada, false)?;
                self.salir_de_sitio(t, p, &sitio, *heroe)
            }
            Comando::EntrarEnCerco { cerco, heroe } => self.meter_en_cerco(t, p, *cerco, *heroe),
            Comando::SalirDeCerco { cerco, heroe } => {
                let sitio = self.sitio_de_cerco(*cerco)?;
                self.salir_de_sitio(t, p, &sitio, *heroe)
            }
            _ => unreachable!("solo se llama con órdenes de entrar y salir de un pueblo, una avanzada o un campamento de cerco"),
        }
    }

    pub(super) fn meter_en_cerco(&mut self, t: Instante, p: &Peticion, cerco: u64, heroe: u64) -> Result<Vec<u64>, Respuesta> {
        let sitio = self.sitio_de_cerco(cerco)?;
        let llegada = self.llegada_a_cerco(cerco, heroe);
        let creadas = self.entrar_en_sitio(t, p, &sitio, heroe)?;
        if let Some(llegada) = llegada {
            self.escolta_de_cerco(t, cerco, llegada);
        }
        Ok(creadas)
    }

    fn entrar_en_sitio(&mut self, t: Instante, p: &Peticion, sitio: &Sitio, heroe: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        let (id, e) = self.columna_a_bordo(heroe)?;
        let solo = e.columna.tipo == TipoColumna::Personal && e.columna.participantes.len() == 1;
        if solo && e.columna.es_formacion() {
            return Err(rechazo(rechazos::COLUMNA_EN_FORMACION, "cancela antes la formación".into()));
        }
        if !solo && e.columna.lider != heroe {
            return Err(rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder hace entrar al ejército".into()));
        }
        if !p.admin && !self.a_la_puerta(sitio.puerta, self.radio_en(sitio.puerta), e.posicion_en(t)) {
            let codigo = match sitio.lugar {
                Ubicacion::Pueblo(_) => rechazos::PUEBLO_FUERA_DE_LA_PUERTA,
                Ubicacion::Cerco(_) => rechazos::CERCO_FUERA_DE_LA_PUERTA,
                _ => rechazos::AVANZADA_FUERA_DE_LA_PUERTA,
            };
            return Err(rechazo(codigo, "la columna no está a la puerta".into()));
        }
        let antes = Self::participantes_de(e);
        if let Ubicacion::Cerco(x) = sitio.lugar {
            let cerco = self.cerco_o_rechazo(x)?;
            if let Some(h) = antes.iter().find(|&&h| !self.cerco_admite(cerco, h)) {
                return Err(rechazo(rechazos::CERCO_FACCION_AJENA, format!("el campamento del cerco no admite al héroe {h}")));
            }
        } else if let Some(h) = antes.iter().find(|&&h| !self.puede_entrar_en_plaza(h, sitio.madre)) {
            return Err(rechazo(rechazos::PUERTA_CERRADA, format!("la plaza madre no abre su puerta al héroe {h}")));
        }
        let caravanas = e.caravanas_adjuntas.len() as i64;
        if !solo {
            self.desarmar_columna(t, id);
        }
        for &h in &antes {
            let columna = self.estado.ejercito_de_heroe(h).expect("va en una columna");
            self.quedar_dentro_de_visita(t, h, columna, sitio.lugar);
            let (codigo, clave) = match sitio.lugar {
                Ubicacion::Pueblo(_) => ("jugador.entra_en_pueblo", "pueblo"),
                Ubicacion::Cerco(_) => ("jugador.entra_en_cerco", "cerco"),
                _ => ("jugador.entra_en_avanzada", "avanzada"),
            };
            self.emitir_propio(t, codigo, sitio.avisados(), vec![("heroe", h as i64), (clave, sitio.id as i64), ("ejercito", columna as i64), ("caravanas", self.estado.ejercitos[&columna].caravanas_adjuntas.len() as i64)]);
        }
        if !solo {
            let (codigo, clave) = match sitio.lugar {
                Ubicacion::Pueblo(_) => ("ejercito.entra_en_pueblo", "pueblo"),
                Ubicacion::Cerco(_) => ("ejercito.entra_en_cerco", "cerco"),
                _ => ("ejercito.entra_en_avanzada", "avanzada"),
            };
            self.emitir_nombrando(t, codigo, sitio.avisados(), antes.clone(), vec![("ejercito", id as i64), (clave, sitio.id as i64), ("heroes", antes.len() as i64), ("caravanas", caravanas)]);
        }
        Ok(vec![])
    }

    fn salir_de_sitio(&mut self, t: Instante, p: &Peticion, sitio: &Sitio, heroe: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.autorizar_heroe(p, heroe, false)?;
        if self.heroe(heroe).expect("existe").heroe.presencia.ubicacion != sitio.lugar {
            let (codigo, nombre) = match sitio.lugar {
                Ubicacion::Pueblo(_) => (rechazos::HEROE_NO_ESTA_EN_EL_PUEBLO, "pueblo"),
                Ubicacion::Cerco(_) => (rechazos::CERCO_NO_ESTAS_DENTRO, "cerco"),
                _ => (rechazos::HEROE_NO_ESTA_EN_LA_AVANZADA, "avanzada"),
            };
            return Err(Respuesta::rechazo(codigo, format!("el héroe no está dentro de {nombre}-{}", sitio.id), v));
        }
        let columna = self.salir_al_mapa(t, heroe, sitio.puerta);
        let (codigo, clave) = match sitio.lugar {
            Ubicacion::Pueblo(_) => ("jugador.sale_de_pueblo", "pueblo"),
            Ubicacion::Cerco(_) => ("jugador.sale_de_cerco", "cerco"),
            _ => ("jugador.sale_de_avanzada", "avanzada"),
        };
        self.emitir_propio(t, codigo, sitio.avisados(), vec![("heroe", heroe as i64), (clave, sitio.id as i64), ("ejercito", columna as i64)]);
        Ok(vec![])
    }

    pub(super) fn quedar_dentro_de_visita(&mut self, t: Instante, heroe: u64, columna: u64, dentro: Ubicacion) {
        if self.estado.ejercitos[&columna].marchando() {
            self.detener(columna, t);
        }
        self.heroe_mut(heroe).heroe.presencia.ubicacion = dentro;
        self.tocar_batallas_del_lugar(dentro);
        if matches!(dentro, Ubicacion::Cerco(_)) {
            self.reanclar_consumo(columna, t);
            self.reprogramar_columna(columna, t);
        }
        self.anunciar_columna(columna, Motivo::Plan);
        self.tr.tocar(Clase::Ejercito, columna);
    }

    pub(super) fn salir_al_mapa(&mut self, t: Instante, heroe: u64, puerta: Punto) -> u64 {
        let hn = self.heroe(heroe).expect("existe");
        let (columna, faccion) = (hn.columna, hn.faccion);
        let de_cerco = matches!(hn.heroe.presencia.ubicacion, Ubicacion::Cerco(_));
        match columna {
            Some(c) => {
                self.ubicar_en_columna(heroe, c);
                if de_cerco {
                    self.reanclar_consumo(c, t);
                    self.reprogramar_columna(c, t);
                }
                self.tr.tocar(Clase::Ejercito, c);
                c
            }
            None => self.columna_de_salida(t, heroe, puerta, faccion, &[]),
        }
    }

    pub(super) fn dentro_de(&self, lugar: Ubicacion) -> Vec<u64> {
        self.heroes().filter(|h| h.heroe.presencia.ubicacion == lugar).map(|h| h.heroe.id).collect()
    }

    fn expulsar(&mut self, t: Instante, heroes: Vec<u64>, lugar: Ubicacion, puerta: Punto, plaza: u64, motivo: i64) {
        let (clase, id) = clase_e_id(lugar);
        let plazas = if !matches!(lugar, Ubicacion::Cerco(_)) && self.estado.asentamientos.contains_key(&plaza) { vec![plaza] } else { vec![] };
        for h in heroes {
            let columna = self.salir_al_mapa(t, h, puerta);
            self.emitir_propio(t, "heroe.expulsado", plazas.clone(), vec![("heroe", h as i64), ("lugar", clase), ("sitio", id as i64), ("ejercito", columna as i64), ("motivo", motivo)]);
            self.si_esta_fuera_sale_del_mundo(h, t);
        }
    }

    pub(super) fn echar_si_ya_no_entra(&mut self, t: Instante, heroe: u64, motivo: i64) -> Option<u64> {
        let lugar = self.heroe(heroe)?.heroe.presencia.ubicacion;
        let (plaza, puerta) = match lugar {
            Ubicacion::Asentamiento(a) => (u64::from(a), self.estado.asentamientos.get(&u64::from(a))?.posicion),
            Ubicacion::Pueblo(x) => (self.pueblo(x)?.0, self.posicion_de_pueblo(x)?),
            Ubicacion::Avanzada(x) => (self.avanzada(x)?.0?, self.posicion_de_avanzada(x)?),
            Ubicacion::Cerco(x) => (self.cerco(x)?.plaza, self.cerco(x)?.posicion),
            Ubicacion::Columna(_) | Ubicacion::Mercenarios(_) | Ubicacion::Caravana(_) | Ubicacion::Desconectado(_) => return None,
        };
        let entra = match lugar {
            Ubicacion::Cerco(x) => self.cerco_admite(self.cerco(x)?, heroe),
            _ => self.puede_entrar_en_plaza(heroe, plaza),
        };
        if entra {
            return None;
        }
        self.expulsar(t, vec![heroe], lugar, puerta, plaza, motivo);
        self.heroe(heroe)?.columna
    }

    pub(super) fn vaciar_lugar(&mut self, t: Instante, lugar: Ubicacion, puerta: Punto, plaza: u64, motivo: i64) {
        let dentro = self.dentro_de(lugar);
        self.expulsar(t, dentro, lugar, puerta, plaza, motivo);
    }

    pub(super) fn vaciar_pueblos_y_avanzadas(&mut self, t: Instante, plaza: u64, pueblos: &[(u64, Punto)], avanzadas: &[(u64, Punto)]) {
        for &(x, puerta) in pueblos {
            self.vaciar_lugar(t, Ubicacion::Pueblo(x), puerta, plaza, MOTIVO_RUINA);
        }
        for &(x, puerta) in avanzadas {
            self.vaciar_lugar(t, Ubicacion::Avanzada(x), puerta, plaza, MOTIVO_RUINA);
        }
    }

    pub(super) fn vaciar_tras_conquista(&mut self, t: Instante, plaza: u64) {
        let (pueblos, avanzadas) = self.sitios_de(plaza);
        for (lugar, puerta) in Self::ubicaciones(pueblos, avanzadas) {
            let fuera: Vec<u64> = self.dentro_de(lugar).into_iter().filter(|&h| !self.acceso_deja_pasar(h, plaza)).collect();
            self.expulsar(t, fuera, lugar, puerta, plaza, MOTIVO_CAMBIA_DE_DUENO);
        }
    }

    fn ubicaciones(pueblos: Vec<(u64, Punto)>, avanzadas: Vec<(u64, Punto)>) -> Vec<(Ubicacion, Punto)> {
        pueblos.into_iter().map(|(x, p)| (Ubicacion::Pueblo(x), p)).chain(avanzadas.into_iter().map(|(x, p)| (Ubicacion::Avanzada(x), p))).collect()
    }

    pub(super) fn sitios_en_batalla(&self, plaza: u64) -> bool {
        let b = self.bloqueos();
        self.pueblos_de(plaza).iter().any(|p| b.pueblos.contains(&p.id)) || self.avanzadas_de(plaza).iter().any(|a| b.avanzadas.contains(&a.id))
    }

    pub(super) fn sitios_de(&self, plaza: u64) -> (Sitios, Sitios) {
        let pueblos = self.pueblos_de(plaza).iter().filter_map(|p| self.posicion_de_pueblo(p.id).map(|pos| (p.id, pos))).collect();
        let avanzadas = self.avanzadas_de(plaza).iter().map(|a| (a.id, a.posicion)).collect();
        (pueblos, avanzadas)
    }

    pub(super) fn cerrar_la_puerta(&mut self, t: Instante, plaza: u64) {
        let (pueblos, avanzadas) = self.sitios_de(plaza);
        let puerta = self.estado.asentamientos[&plaza].posicion;
        let sitios = [(Ubicacion::Asentamiento(plaza as u32), puerta)].into_iter().chain(Self::ubicaciones(pueblos, avanzadas));
        for (lugar, puerta) in sitios.collect::<Vec<_>>() {
            let fuera: Vec<u64> = self.dentro_de(lugar).into_iter().filter(|&h| !self.puede_entrar_en_plaza(h, plaza)).collect();
            self.expulsar(t, fuera, lugar, puerta, plaza, MOTIVO_PUERTA_CERRADA);
        }
    }
}
