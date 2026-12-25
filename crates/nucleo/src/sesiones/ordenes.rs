use crate::comando::{rechazos, AccionReloj, Comando, FinDeAsalto, LadoDelFondo, ObjetivoAtaque, OrigenIntel, PagarCon, Peticion, Respuesta, TipoInformeRegion, TipoRumor, PETICION_ID_MAX};
use crate::estado_encargos::{DuenoEncargo, ObjetivoEncargo, Paga};
use crate::memoria::Sitio;
use crate::estado_militar::{Aspecto, Relacion};
use crate::nucleo::Nucleo;
use crate::proyeccion::ids;
use asentamiento::orden::Fiesta;
use asentamiento::poblacion::PoliticaAlimentaria;
use asentamiento::pueblos::Cultivo;
use asentamiento::{Cargo, Recurso, Tipo};
use base::{Mil, Punto};
use combate::cerco::Arma;
use combate::resolucion::Lado;
use comercio::caravana::{Animal, TipoCarro};
use comercio::encargo::{LineaDejar, LineaRecoger, Modo, Parada};
use contrato::v1 as pb;
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::{Controlador, Residencia};
use militar::inspeccion::Objetivo;
use militar::presencia::Ubicacion;
use objetos::datos::Hueco;
use mercenarios::{Objetivo as ObjetivoMercenario, TipoOrden, Trabajo};
use pb::orden::Cuerpo;
use prost_types::{value::Kind, Struct};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obra {
    Pueblo,
    Avanzada,
}

pub trait Consulta {
    fn version(&self) -> u64;
    fn heroe_de_cuenta(&self, cuenta: &str) -> Option<u64>;
    fn columna_de(&self, heroe: u64) -> Option<u64>;
    fn posicion_de_plaza(&self, plaza: u64) -> Option<Punto>;
    fn lugar_de_repostar(&self, heroe: u64) -> Option<Ubicacion>;
    fn campamento_del_heroe(&self, heroe: u64) -> Option<u32>;
    fn obra(&self, id: u64) -> Option<Obra>;
    fn batalla(&self, uuid: &str) -> Option<u64>;
    fn alijo(&self, id: &str) -> Option<u32>;
    fn tecnologia(&self, id: &str) -> Option<u8>;
}

impl Consulta for Nucleo {
    fn version(&self) -> u64 {
        Nucleo::version(self)
    }
    fn heroe_de_cuenta(&self, cuenta: &str) -> Option<u64> {
        Nucleo::heroe_de_cuenta(self, cuenta).map(|h| h.heroe.id)
    }
    fn columna_de(&self, heroe: u64) -> Option<u64> {
        self.estado().ejercito_de_heroe(heroe)
    }
    fn posicion_de_plaza(&self, plaza: u64) -> Option<Punto> {
        self.estado().asentamientos.get(&plaza).map(|a| a.posicion)
    }
    fn lugar_de_repostar(&self, heroe: u64) -> Option<Ubicacion> {
        Nucleo::lugar_de_repostar(self, heroe)
    }
    fn campamento_del_heroe(&self, heroe: u64) -> Option<u32> {
        Nucleo::campamento_del_heroe(self, heroe)
    }
    fn obra(&self, id: u64) -> Option<Obra> {
        self.pueblo(id).map(|_| Obra::Pueblo).or_else(|| self.avanzada(id).map(|_| Obra::Avanzada))
    }
    fn batalla(&self, uuid: &str) -> Option<u64> {
        self.id_de_batalla(uuid)
    }
    fn alijo(&self, id: &str) -> Option<u32> {
        self.alijo_por_id(id)
    }
    fn tecnologia(&self, id: &str) -> Option<u8> {
        self.estado().reglas.economia.tecnologia.buscar(id)
    }
}

fn sigilo(s: &pb::orden_crear_faccion::Sigilo) -> politica::sigilo::Sigilo {
    politica::sigilo::Sigilo {
        forma: s.forma_id.clone(),
        campo: s.campo_id.clone(),
        emblema: s.emblema_id.clone(),
        color_primario: s.color_primario_id.clone(),
        color_secundario: s.color_secundario_id.clone(),
        color_emblema: s.color_emblema_id.clone(),
        orla: s.orla_id.clone(),
        color_orla: s.color_orla_id.clone(),
    }
}

pub fn traducir(mundo: &dyn Consulta, orden: &pb::Orden, cliente: &str, admin: bool, bot: bool) -> Result<Peticion, Respuesta> {
    let x = Ctx { mundo, cliente, bot };
    if orden.peticion_id.is_empty() {
        return Err(x.no(rechazos::ORDEN_FORMA_INVALIDA, "la peticion_id no puede estar vacía"));
    }
    if orden.peticion_id.len() > PETICION_ID_MAX {
        return Err(x.no(rechazos::PETICION_ID_LARGO, format!("la peticion_id tiene como mucho {PETICION_ID_MAX} bytes")));
    }
    let Some(cuerpo) = &orden.cuerpo else { return Err(x.no(rechazos::ORDEN_NO_SOPORTADA, "orden vacía")) };
    let comando = x.comando(cuerpo, admin)?;
    Ok(Peticion { actor: cliente.into(), admin, peticion_id: orden.peticion_id.clone(), version_esperada: orden.version_esperada, comando })
}

type R<T> = Result<T, Respuesta>;

struct Ctx<'a> {
    mundo: &'a dyn Consulta,
    cliente: &'a str,
    bot: bool,
}

impl Ctx<'_> {
    fn no(&self, codigo: &'static str, texto: impl Into<String>) -> Respuesta {
        Respuesta::rechazo(codigo, texto, self.mundo.version())
    }

    fn forma<T>(&self, texto: impl Into<String>) -> R<T> {
        Err(self.no(rechazos::ORDEN_FORMA_INVALIDA, texto))
    }

    fn id<T>(&self, parse: fn(&str) -> Option<T>, codigo: &'static str, texto: &str) -> R<T> {
        parse(texto).ok_or_else(|| self.no(codigo, texto))
    }

    fn grupo(&self, s: &str) -> R<u64> {
        self.id(ids::parse_grupo, rechazos::GRUPO_INVITACION_CADUCADA, s)
    }
    fn heroe(&self, s: &str) -> R<u64> {
        self.id(ids::parse_heroe, rechazos::HEROE_DESCONOCIDO, s)
    }
    fn pagar_con(&self, s: Option<&str>) -> R<Option<PagarCon>> {
        match s {
            None => Ok(None),
            Some("almacenPersonal") => Ok(Some(PagarCon::AlmacenPersonal)),
            Some("carro") => Ok(Some(PagarCon::Carro)),
            Some(otro) => self.forma(format!("forma de pago desconocida: {otro}")),
        }
    }
    fn pagar_con_de_contrato(&self, s: Option<&str>) -> R<Option<PagarCon>> {
        match s {
            Some("monedas") => Ok(Some(PagarCon::Monedas)),
            Some("almacenPlaza") => Ok(Some(PagarCon::AlmacenPlaza)),
            Some("fondoPlaza") => Ok(Some(PagarCon::FondoPlaza)),
            Some("vale") => Ok(Some(PagarCon::Vale)),
            _ => self.pagar_con(s),
        }
    }
    fn hueco(&self, s: &str) -> R<Hueco> {
        Ok(match s {
            "arma" => Hueco::Arma,
            "casco" => Hueco::Casco,
            "torso" => Hueco::Torso,
            "guantes" => Hueco::Guantes,
            "pantalones" => Hueco::Pantalones,
            "botas" => Hueco::Botas,
            "montura" => Hueco::Montura,
            otro => return self.forma(format!("hueco del equipo desconocido: {otro}")),
        })
    }
    fn cultivo(&self, s: Option<&str>) -> R<Cultivo> {
        match s {
            None => Ok(Cultivo::Trigo),
            Some(n) => Cultivo::desde_nombre(n).map_or_else(|| self.forma(format!("cultivo desconocido: {n}")), Ok),
        }
    }
    fn ejercito(&self, s: &str) -> R<u64> {
        self.id(ids::parse_ejercito, rechazos::EJERCITO_DESCONOCIDO, s)
    }
    fn plaza(&self, s: &str) -> R<u64> {
        self.id(ids::parse_asentamiento, rechazos::ASENTAMIENTO_DESCONOCIDO, s)
    }
    fn caravana(&self, s: &str) -> R<u64> {
        self.id(ids::parse_caravana, rechazos::CARAVANA_DESCONOCIDA, s)
    }
    fn escuadra(&self, s: &str) -> R<u64> {
        self.id(ids::parse_escuadra, rechazos::ORDEN_FORMA_INVALIDA, s)
    }
    fn escuadras(&self, v: &[String]) -> R<Vec<u64>> {
        v.iter().map(|s| self.escuadra(s)).collect()
    }
    fn orden_de_mercado(&self, s: &str) -> R<u64> {
        self.id(ids::parse_orden_de_mercado, rechazos::ORDEN_DESCONOCIDA, s)
    }
    fn pueblo(&self, s: &str) -> R<u64> {
        self.id(ids::parse_pueblo, rechazos::PUEBLO_DESCONOCIDO, s)
    }
    fn avanzada(&self, s: &str) -> R<u64> {
        self.id(ids::parse_avanzada, rechazos::AVANZADA_DESCONOCIDA, s)
    }
    fn cerco(&self, s: &str) -> R<u64> {
        self.id(ids::parse_cerco, rechazos::CERCO_DESCONOCIDO, s)
    }
    fn convocatoria(&self, s: &str) -> R<u64> {
        self.id(ids::parse_convocatoria, rechazos::CONVOCATORIA_DESCONOCIDA, s)
    }
    fn loadout(&self, s: &str) -> R<u64> {
        self.id(ids::parse_loadout, rechazos::LOADOUT_DESCONOCIDO, s)
    }
    fn campamento(&self, s: &str) -> R<u32> {
        self.id(ids::parse_campamento, rechazos::CAMPAMENTO_DESCONOCIDO, s)
    }
    fn bandidos(&self, s: &str) -> R<u64> {
        self.id(ids::parse_bandidos, rechazos::CAMPAMENTO_DE_BANDIDOS_DESCONOCIDO, s)
    }
    fn faccion(&self, s: &str) -> R<u32> {
        self.id(ids::parse_faccion, rechazos::ORDEN_FORMA_INVALIDA, s)
    }
    fn encargo(&self, s: &str) -> R<u64> {
        self.id(ids::parse_encargo, rechazos::ENCARGO_DESCONOCIDO, s)
    }
    fn dueno_de_encargo(&self, s: &str) -> R<DuenoEncargo> {
        if let Some(a) = ids::parse_asentamiento(s) {
            Ok(DuenoEncargo::Ciudad(a))
        } else if let Some(c) = ids::parse_cerco(s) {
            Ok(DuenoEncargo::Cerco(c))
        } else {
            self.faccion(s).map(DuenoEncargo::Faccion)
        }
    }
    fn sitio_de_encargo(&self, s: &str) -> R<Sitio> {
        if let Some(p) = ids::parse_pueblo(s) {
            Ok(Sitio::Pueblo(p))
        } else if let Some(v) = ids::parse_avanzada(s) {
            Ok(Sitio::Avanzada(v))
        } else {
            self.plaza(s).map(Sitio::Plaza)
        }
    }
    fn objetivo_de_encargo(&self, o: &pb::ObjetivoDeEncargo) -> R<ObjetivoEncargo> {
        let id = o.objetivo_id.as_str();
        let recurso = || self.recurso(o.recurso.as_deref().unwrap_or_default());
        Ok(match o.tipo.as_str() {
            "porte" => ObjetivoEncargo::Porte { recurso: recurso()?, destino: self.plaza(id)?, origen: o.origen_id.as_deref().map(|s| self.plaza(s)).transpose()? },
            "material" => ObjetivoEncargo::Material { recurso: recurso()?, sitio: self.sitio_de_encargo(id)? },
            "escolta" => ObjetivoEncargo::Escolta { caravana: self.caravana(id)? },
            "limpieza" => ObjetivoEncargo::Limpieza { campamento: self.bandidos(id)? },
            "guarnicion" => ObjetivoEncargo::Guarnicion { sitio: self.sitio_de_encargo(id)? },
            "salida" => ObjetivoEncargo::Salida,
            "asalto" => ObjetivoEncargo::Asalto,
            "ataque" => ObjetivoEncargo::Ataque {
                objetivo: if let Some(x) = ids::parse_ejercito(id) {
                    ObjetivoAtaque::Ejercito(x)
                } else if let Some(x) = ids::parse_caravana(id) {
                    ObjetivoAtaque::Caravana(x)
                } else if let Some(x) = ids::parse_pueblo(id) {
                    ObjetivoAtaque::Pueblo(x)
                } else if let Some(x) = ids::parse_avanzada(id) {
                    ObjetivoAtaque::Avanzada(x)
                } else {
                    ObjetivoAtaque::Asentamiento(self.plaza(id)?)
                },
            },
            otro => return self.forma(format!("tipo de encargo desconocido: {otro}")),
        })
    }
    fn dueno_de_mision(&self, s: &str) -> R<crate::misiones::Dueno> {
        use crate::misiones::Dueno;
        if let Some(h) = ids::parse_heroe(s) {
            Ok(Dueno::Heroe(h))
        } else if let Some(a) = ids::parse_asentamiento(s) {
            Ok(Dueno::Asentamiento(a))
        } else {
            self.faccion(s).map(Dueno::Faccion)
        }
    }
    fn relacion(&self, s: &str) -> R<u64> {
        self.id(ids::parse_relacion, rechazos::DIPLOMACIA_RELACION_DESCONOCIDA, s)
    }
    fn propuesta(&self, s: &str) -> R<u64> {
        self.id(ids::parse_propuesta, rechazos::DIPLOMACIA_PROPUESTA_DESCONOCIDA, s)
    }
    fn nodo(&self, s: &str) -> R<u32> {
        self.id(ids::parse_nodo, rechazos::PUEBLO_NODO_DESCONOCIDO, s)
    }
    fn batalla(&self, uuid: &str) -> R<u64> {
        self.mundo.batalla(uuid).ok_or_else(|| self.no(rechazos::BATALLA_NO_EXISTE, uuid))
    }
    fn alijo(&self, id: &str) -> R<u32> {
        self.mundo.alijo(id).ok_or_else(|| self.no(rechazos::ALIJO_DESCONOCIDO, id))
    }
    fn tecnologia(&self, id: &str) -> R<u8> {
        self.mundo.tecnologia(id).ok_or_else(|| self.no(rechazos::TECNOLOGIA_DESCONOCIDA, id))
    }
    fn aeda_residente(&self, s: &str) -> R<u32> {
        self.id(ids::parse_aeda_residente, rechazos::EPICA_NO_VIVE_AQUI, s)
    }

    fn edificio(&self, plaza: u64, s: &str) -> R<u32> {
        match ids::parse_edificio(s) {
            Some((p, n)) if p == plaza => Ok(n),
            _ => Err(self.no(rechazos::EDIFICIO_DESCONOCIDO, s)),
        }
    }

    fn recinto(&self, plaza: u64, s: &str) -> R<u32> {
        match ids::parse_recinto(s) {
            Some((p, n)) if p == plaza => Ok(n),
            _ => Err(self.no(rechazos::MURALLAS_RECINTO_DESCONOCIDO, s)),
        }
    }

    fn obra(&self, s: &str) -> R<(Obra, u64)> {
        let id = self.id(ids::parse_obra, rechazos::OBRA_DE_MAPA_DESCONOCIDA, s)?;
        self.mundo.obra(id).map(|o| (o, id)).ok_or_else(|| self.no(rechazos::OBRA_DE_MAPA_DESCONOCIDA, s))
    }

    fn mi_heroe(&self) -> R<u64> {
        self.mundo.heroe_de_cuenta(self.cliente).ok_or_else(|| self.no(rechazos::HEROE_DESCONOCIDO, "la cuenta no tiene héroe"))
    }

    fn columna(&self, heroe: u64) -> R<u64> {
        self.mundo.columna_de(heroe).ok_or_else(|| self.no(rechazos::HEROE_SIN_COLUMNA, "el héroe no va en ninguna columna"))
    }

    fn recurso(&self, s: &str) -> R<Recurso> {
        Recurso::desde_nombre(s).map_or_else(|| self.forma(format!("recurso desconocido: {s}")), Ok)
    }

    fn tropa(&self, s: &str) -> R<Tropa> {
        Tropa::desde_nombre(s).map_or_else(|| self.forma(format!("tropa desconocida: {s}")), Ok)
    }

    fn cargo(&self, s: &str) -> R<Cargo> {
        Cargo::desde_clave(s).map_or_else(|| self.forma(format!("cargo desconocido: {s}")), Ok)
    }

    fn politica_alimentaria(&self, s: &str) -> R<PoliticaAlimentaria> {
        PoliticaAlimentaria::TODAS.into_iter().find(|p| p.nombre() == s).map_or_else(|| self.forma(format!("política alimentaria desconocida: {s}")), Ok)
    }

    fn fiesta(&self, s: &str) -> R<Fiesta> {
        Fiesta::TODAS.into_iter().find(|f| f.nombre() == s).map_or_else(|| self.forma(format!("fiesta desconocida: {s}")), Ok)
    }

    fn politica(&self, s: &str) -> R<Politica> {
        match s {
            "rechazar" => Ok(Politica::Rechazar),
            "aceptar" => Ok(Politica::Aceptar),
            "preguntar" => Ok(Politica::Preguntar),
            _ => self.forma(format!("política de unión desconocida: {s}")),
        }
    }

    fn politica_o_rechazar(&self, s: Option<&str>) -> R<Politica> {
        s.map_or(Ok(Politica::Rechazar), |s| self.politica(s))
    }

    fn lado_del_fondo(&self, s: &str) -> R<LadoDelFondo> {
        match s {
            "almacen" => Ok(LadoDelFondo::Almacen),
            "carro" => Ok(LadoDelFondo::Carro),
            _ => self.forma(format!("lado del fondo desconocido: {s}")),
        }
    }

    fn lado(&self, s: &str) -> R<Lado> {
        match s {
            "atacante" => Ok(Lado::Atacante),
            "defensor" => Ok(Lado::Defensor),
            _ => self.forma(format!("lado desconocido: {s}")),
        }
    }

    fn modo_de_encargo(&self, s: &str) -> R<Modo> {
        match s {
            "ruta" => Ok(Modo::Ruta),
            "envio" => Ok(Modo::Envio),
            _ => self.forma(format!("modo de encargo desconocido: {s}")),
        }
    }

    fn tipo_de_informe_region(&self, s: &str) -> R<TipoInformeRegion> {
        match s {
            "plazas" => Ok(TipoInformeRegion::Plazas),
            "ordenes" => Ok(TipoInformeRegion::Ordenes),
            _ => self.forma(format!("tipo de informe de región desconocido: {s}")),
        }
    }

    fn tipo_de_rumor(&self, s: &str) -> R<TipoRumor> {
        match s {
            "vetas_estano" => Ok(TipoRumor::VetasEstano),
            _ => self.forma(format!("tipo de rumor desconocido: {s}")),
        }
    }

    fn mas_paradas(&self, ps: &[pb::ParadaEncargoEn]) -> R<Vec<(u64, Parada)>> {
        ps.iter().map(|p| Ok((self.plaza(&p.asentamiento_id)?, self.parada(p.parada.as_ref())?))).collect()
    }

    fn parada(&self, p: Option<&pb::ParadaEncargo>) -> R<Parada> {
        let Some(p) = p else { return Ok(Parada::default()) };
        Ok(Parada {
            recoger: p.recoger.iter().map(|l| Ok(LineaRecoger { recurso: self.recurso(&l.recurso)?, cantidad: l.cantidad, precio_max: l.precio_max })).collect::<R<_>>()?,
            esperar_existencias: p.esperar_existencias,
            dejar: p.dejar.iter().map(|l| Ok(LineaDejar { recurso: self.recurso(&l.recurso)?, tope: l.tope, precio_min: l.precio_min })).collect::<R<_>>()?,
            desechar_sobrante: p.desechar_sobrante,
        })
    }

    fn cantidades(&self, c: Option<&pb::Cantidades>) -> R<Vec<(Recurso, Mil)>> {
        c.map_or(Ok(vec![]), |c| c.por_id.iter().map(|(r, n)| Ok((self.recurso(r)?, *n))).collect())
    }

    fn entero_u32(&self, n: i64, que: &str) -> R<u32> {
        u32::try_from(n).map_or_else(|_| self.forma(format!("{que} fuera de rango: {n}")), Ok)
    }

    fn punto(&self, p: Option<&pb::Punto>) -> R<Punto> {
        p.map_or_else(|| self.forma("falta la posición"), |p| Ok(Punto::new(p.x, p.y)))
    }

    fn trabajo(&self, s: &str) -> R<Trabajo> {
        Trabajo::TODOS.into_iter().find(|t| t.id() == s).map_or_else(|| self.forma(format!("trabajo de mercenario desconocido: {s}")), Ok)
    }

    fn tipo_de_orden(&self, s: &str) -> R<TipoOrden> {
        TipoOrden::desde_id(s).map_or_else(|| self.forma(format!("orden de mercenario desconocida: {s}")), Ok)
    }

    fn dias(&self, n: u32) -> R<u8> {
        u8::try_from(n).map_or_else(|_| self.forma(format!("plazo fuera de rango: {n} días")), Ok)
    }

    fn objetivo_mercenario(&self, o: Option<&pb::ObjetivoMercenario>) -> R<ObjetivoMercenario> {
        use pb::objetivo_mercenario::Tipo;
        Ok(match o.and_then(|x| x.tipo.as_ref()) {
            Some(Tipo::AsentamientoId(s)) => ObjetivoMercenario::Plaza(self.plaza(s)?),
            Some(Tipo::PuebloId(s)) => ObjetivoMercenario::Pueblo(self.pueblo(s)?),
            Some(Tipo::AvanzadaId(s)) => ObjetivoMercenario::Avanzada(self.avanzada(s)?),
            Some(Tipo::CaravanaId(s)) => ObjetivoMercenario::Caravana(self.caravana(s)?),
            Some(Tipo::CampamentoId(s)) => ObjetivoMercenario::Bandidos(self.bandidos(s)?),
            Some(Tipo::EjercitoId(s)) => ObjetivoMercenario::Ejercito(self.ejercito(s)?),
            Some(Tipo::ConvocatoriaId(s)) => ObjetivoMercenario::Convocatoria(self.convocatoria(s)?),
            Some(Tipo::FaccionId(s)) => ObjetivoMercenario::Faccion(self.faccion(s)?),
            Some(Tipo::HeroeId(s)) => ObjetivoMercenario::Heroe(self.heroe(s)?),
            None => return self.forma("la orden no trae objetivo"),
        })
    }

    fn origen_de_intel(&self, o: Option<(&str, &str)>) -> R<OrigenIntel> {
        match o {
            Some(("asentamiento", id)) => Ok(OrigenIntel::Plaza(self.plaza(id)?)),
            Some(("campamento", id)) => Ok(OrigenIntel::Campamento(self.campamento(id)?)),
            Some((otro, _)) => self.forma(format!("taberna desconocida: {otro}")),
            None => self.forma("falta la taberna (origen)"),
        }
    }

    fn comando(&self, cuerpo: &Cuerpo, admin: bool) -> R<Comando> {
        Ok(match cuerpo {
            Cuerpo::CrearHeroe(o) => {
                let nombre = Some(o.display_name.trim().to_owned()).filter(|x| !x.is_empty());
                let controlador = if self.bot { Controlador::Bot } else { Controlador::Humano };
                let femenino = match o.genero.as_str() {
                    "" | "masculino" => false,
                    "femenino" => true,
                    otro => return self.forma(format!("género desconocido: {otro}")),
                };
                let a = o.avatar.clone().unwrap_or_default();
                let aspecto = Aspecto { femenino, cabeza: a.cabeza_id, pelo: a.pelo_id, barba: a.barba_id, cejas: a.cejas_id };
                Comando::CrearHeroe { cuenta: self.cliente.into(), campamento: self.campamento(&o.campamento_id)?, controlador, nombre, clase: o.class_definition_id.clone(), aspecto }
            }
            Cuerpo::ReclutarTropa(o) => Comando::ReclutarTropa { asentamiento: self.plaza(&o.asentamiento_id)?, heroe: self.heroe(&o.heroe_id)?, tropa: self.tropa(&o.tropa_id)? },
            Cuerpo::ReclutarEnCampamento(o) => {
                let pagar_con = match o.pagar_con.as_deref() {
                    None | Some("almacenPersonal") => PagarCon::AlmacenPersonal,
                    Some("carro") => PagarCon::Carro,
                    Some(otro) => return self.forma(format!("forma de pago desconocida: {otro}")),
                };
                Comando::ReclutarEnCampamento { heroe: self.mi_heroe()?, tropa: self.tropa(&o.tropa_id)?, pagar_con }
            }
            Cuerpo::GuardarLoadout(o) => Comando::GuardarLoadout {
                heroe: self.mi_heroe()?,
                loadout: o.loadout_id.as_deref().map(|s| self.loadout(s)).transpose()?,
                nombre: o.display_name.clone(),
                escuadras: self.escuadras(&o.squad_ids)?,
                activo: o.activo,
            },
            Cuerpo::BorrarLoadout(o) => Comando::BorrarLoadout { heroe: self.mi_heroe()?, loadout: self.loadout(&o.loadout_id)? },
            Cuerpo::RepartirPuntos(o) => {
                let a = o.atributos.unwrap_or_default();
                Comando::RepartirPuntos { heroe: self.mi_heroe()?, fuerza: a.fuerza.unwrap_or(0), destreza: a.destreza.unwrap_or(0), armadura: a.armadura.unwrap_or(0), vitalidad: a.vitalidad.unwrap_or(0) }
            }
            Cuerpo::ElegirPiezaDeMercenario(o) => Comando::ElegirPiezaDeMercenario { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, hueco: self.hueco(&o.hueco)? },
            Cuerpo::RepartirPuntosDeMercenario(o) => {
                let a = o.atributos.unwrap_or_default();
                Comando::RepartirPuntosDeMercenario { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, fuerza: a.fuerza.unwrap_or(0), destreza: a.destreza.unwrap_or(0), armadura: a.armadura.unwrap_or(0), vitalidad: a.vitalidad.unwrap_or(0) }
            }
            Cuerpo::OrdenarEscuadras(o) => Comando::OrdenarEscuadras { heroe: self.mi_heroe()?, escuadras: self.escuadras(&o.escuadron_ids)? },
            Cuerpo::ReponerCedida(o) => Comando::ReponerCedida { heroe: self.heroe(&o.heroe_id)?, escuadra: self.escuadra(&o.escuadra_id)? },
            Cuerpo::ElegirFormacion(o) => Comando::ElegirFormacion { heroe: self.mi_heroe()?, escuadra: self.escuadra(&o.escuadron_id)?, formacion: o.formacion.clone() },
            Cuerpo::EquiparObjeto(o) => Comando::EquiparObjeto { heroe: self.mi_heroe()?, casilla: o.casilla },
            Cuerpo::DesequiparObjeto(o) => Comando::DesequiparObjeto { heroe: self.mi_heroe()?, hueco: self.hueco(&o.hueco)? },
            Cuerpo::GuardarObjeto(o) => Comando::GuardarObjeto { heroe: self.mi_heroe()?, casilla: o.casilla, cantidad: o.cantidad },
            Cuerpo::SacarObjeto(o) => Comando::SacarObjeto { heroe: self.mi_heroe()?, casilla: o.casilla, cantidad: o.cantidad },
            Cuerpo::ComprarObjeto(o) => Comando::ComprarObjeto { heroe: self.mi_heroe()?, objeto: o.objeto.clone() },
            Cuerpo::VenderObjeto(o) => Comando::VenderObjeto { heroe: self.mi_heroe()?, casilla: o.casilla, cantidad: o.cantidad },
            Cuerpo::ForjarObjeto(o) => Comando::ForjarObjeto { heroe: self.mi_heroe()?, objeto: o.objeto.clone() },
            Cuerpo::UsarObjeto(o) => Comando::UsarObjeto { heroe: self.mi_heroe()?, casilla: o.casilla, escuadra: o.escuadron_id.as_deref().map(|e| self.escuadra(e)).transpose()? },
            Cuerpo::ConfigurarForja(o) => {
                let grupo = match politica::Grupo::desde_nombre(&o.grupo) {
                    Some(g @ (politica::Grupo::Aliados | politica::Grupo::Neutrales | politica::Grupo::Enemigos)) => g,
                    Some(politica::Grupo::Aedas) | None => return self.forma(format!("grupo de la forja desconocido: {}", o.grupo)),
                };
                Comando::ConfigurarForja { asentamiento: self.plaza(&o.asentamiento_id)?, grupo, abierta: o.abierta, recargo_pct: o.recargo_pct }
            }
            Cuerpo::AsignarGuarnicion(o) => Comando::AsignarGuarnicion { heroe: self.mi_heroe()?, escuadra: self.escuadra(&o.squad_id)? },
            Cuerpo::RetirarGuarnicion(o) => Comando::RetirarGuarnicion { heroe: self.mi_heroe()?, escuadra: self.escuadra(&o.squad_id)? },
            Cuerpo::PasarAViveres(o) => Comando::PasarAViveres { heroe: self.mi_heroe()?, cantidad: o.cantidad },
            Cuerpo::AsignarEscolta(o) => Comando::AsignarEscolta { caravana: self.caravana(&o.caravana_id)?, heroe: self.heroe(&o.heroe_id)?, escuadras: self.escuadras(&o.escuadron_ids)? },
            Cuerpo::RecuperarEscolta(o) => Comando::RecuperarEscolta { caravana: self.caravana(&o.caravana_id)?, heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::QuitarEscolta(o) => {
                let escuadras = if o.escuadron_ids.is_empty() { None } else { Some(self.escuadras(&o.escuadron_ids)?) };
                Comando::QuitarEscolta { caravana: self.caravana(&o.caravana_id)?, heroe: self.heroe(&o.heroe_id)?, escuadras }
            }
            Cuerpo::Desconectarse(o) => Comando::Desconectarse { heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::Conectarse(o) => Comando::Conectarse { heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::CerrarSesion(o) => Comando::CerrarSesion { heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::ComprarEnCampamento(o) => {
                let heroe = self.mi_heroe()?;
                let campamento = self.campamento_o_el_del(heroe, o.campamento_id.as_deref())?;
                let pagar_con = self.pagar_con(o.pagar_con.as_deref())?;
                Comando::ComprarEnCampamento { heroe, campamento, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad, pagar_con }
            }
            Cuerpo::RepostarEnCampamento(o) => {
                let heroe = self.mi_heroe()?;
                Comando::RepostarEnCampamento { heroe, campamento: self.campamento_o_el_del(heroe, o.campamento_id.as_deref())? }
            }

            Cuerpo::MarcharA(o) => {
                use pb::orden_marchar_a::objetivo::Tipo;
                let heroe = self.heroe(&o.heroe_id)?;
                let destino = match o.objetivo.as_ref().and_then(|x| x.tipo.as_ref()) {
                    Some(Tipo::Punto(p)) => Punto::new(p.x, p.y),
                    Some(Tipo::AsentamientoId(s)) => self.mundo.posicion_de_plaza(self.plaza(s)?).ok_or_else(|| self.no(rechazos::ASENTAMIENTO_DESCONOCIDO, s.as_str()))?,
                    None => return self.forma("la marcha no trae objetivo"),
                };
                Comando::MarcharA { ejercito: self.columna(heroe)?, destino }
            }
            Cuerpo::EstacionarEjercito(o) => Comando::Estacionar { ejercito: self.ejercito(&o.ejercito_id)? },
            Cuerpo::MarchaForzada(o) => Comando::MarchaForzada { ejercito: self.ejercito(&o.ejercito_id)?, activa: o.activa },
            Cuerpo::ControlarReloj(c) => Comando::Reloj(match (c.accion.as_str(), c.factor_milesimas, c.hasta_ms) {
                ("pausar", ..) => AccionReloj::Pausar,
                ("reanudar", ..) => AccionReloj::Reanudar,
                ("fijar_factor", Some(f), _) => match u32::try_from(f) {
                    Ok(f) => AccionReloj::FijarFactor(f),
                    Err(_) => return Err(self.no(rechazos::RELOJ_INVALIDO, "factor fuera de rango")),
                },
                ("avanzar_hasta", _, Some(h)) => AccionReloj::AvanzarHasta(h),
                _ => return Err(self.no(rechazos::RELOJ_INVALIDO, "acción de reloj desconocida o incompleta")),
            }),
            Cuerpo::Fundar(o) => Comando::Fundar {
                ejercito: self.columna(self.mi_heroe()?)?,
                calle: match o.calle_mayor() {
                    pb::EjeDeCalle::NoEspecificado => None,
                    pb::EjeDeCalle::NorteSur => Some(trazado::Eje::NorteSur),
                    pb::EjeDeCalle::EsteOeste => Some(trazado::Eje::EsteOeste),
                },
            },
            Cuerpo::SalirAlMundo(o) => Comando::SalirAlMundo { asentamiento: self.plaza(&o.asentamiento_id)?, heroe: self.heroe(&o.heroe_id)?, escuadras: self.escuadras(&o.escuadron_ids)?, carga: self.cantidades(o.carga.as_ref())? },
            Cuerpo::MovilizarEjercito(o) => {
                if o.objetivo.is_some() {
                    return Err(self.no(rechazos::OBJETIVO_NO_SOPORTADO, "el ejército sale sin destino: después, marchar_a"));
                }
                Comando::MovilizarEjercito {
                    asentamiento: self.plaza(&o.asentamiento_id)?,
                    heroe: self.heroe(&o.heroe_id)?,
                    escuadras: self.escuadras(&o.escuadron_ids)?,
                    carga: self.cantidades(o.carga.as_ref())?,
                    politica: self.politica_o_rechazar(o.politica_de_union.as_deref())?,
                    caravana_fundacion: o.caravana_fundacion_id.as_deref().map(|c| self.caravana(c)).transpose()?,
                }
            }
            Cuerpo::SalirDelCampamento(o) => {
                if o.objetivo.is_some() {
                    return Err(self.no(rechazos::OBJETIVO_NO_SOPORTADO, "la columna sale sin destino: después, marchar_a"));
                }
                Comando::SalirDelCampamento {
                    campamento: self.campamento(&o.campamento_id)?,
                    heroe: self.heroe(&o.heroe_id)?,
                    escuadras: self.escuadras(&o.escuadron_ids)?,
                    carga: self.cantidades(o.carga.as_ref())?,
                    politica: self.politica_o_rechazar(o.politica_de_union.as_deref())?,
                    caravana_fundacion: o.caravana_fundacion_id.as_deref().map(|c| self.caravana(c)).transpose()?,
                }
            }
            Cuerpo::EntrarEnAsentamiento(o) => Comando::EntrarEnAsentamiento { asentamiento: self.plaza(&o.asentamiento_id)?, heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::SalirDeAsentamiento(o) => Comando::SalirDeAsentamiento { asentamiento: self.plaza(&o.asentamiento_id)?, heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::Guarnecer(o) => Comando::Guarnecer { asentamiento: self.plaza(&o.asentamiento_id)?, heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::EntrarEnCampamento(o) => Comando::EntrarEnCampamento { campamento: self.campamento(&o.campamento_id)?, heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::UnirseAEjercito(o) => {
                Comando::UnirseAEjercito { asentamiento: self.plaza(&o.asentamiento_id)?, heroe: self.heroe(&o.heroe_id)?, ejercito: self.ejercito(&o.ejercito_id)?, escuadras: self.escuadras(&o.escuadron_ids)?, carga: vec![] }
            }
            Cuerpo::UnirseEnCampo(o) => Comando::UnirseEnCampo { heroe: self.heroe(&o.heroe_id)?, ejercito: self.ejercito(&o.ejercito_id)? },
            Cuerpo::ResponderMudanzaAlFundar(o) => Comando::ResponderMudanzaAlFundar { heroe: self.heroe(&o.heroe_id)?, mudarse: o.mudarse },
            Cuerpo::CancelarFundacionPendiente(o) => Comando::CancelarFundacionPendiente { heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::ResponderPeticionDeUnion(o) => {
                Comando::ResponderPeticionDeUnion { heroe: self.heroe(&o.heroe_id)?, ejercito: self.ejercito(&o.ejercito_id)?, solicitante: self.heroe(&o.solicitante_id)?, aceptar: o.aceptar }
            }
            Cuerpo::SepararseDelEjercito(o) => Comando::SepararseDelEjercito { heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::CederLiderazgo(o) => Comando::CederLiderazgo { heroe: self.heroe(&o.heroe_id)?, sucesor: self.heroe(&o.sucesor_id)? },
            Cuerpo::OrganizarEjercito(o) => Comando::OrganizarEjercito { heroe: self.heroe(&o.heroe_id)?, politica: self.politica(&o.politica_de_union)? },
            Cuerpo::CancelarFormacion(o) => Comando::CancelarFormacion { heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::Repostar(o) => {
                let heroe = self.heroe(&o.heroe_id)?;
                match o.lugar_id.as_deref() {
                    Some(s) if ids::parse_avanzada(s).is_some() => Comando::RepostarEnAvanzada { heroe, avanzada: self.avanzada(s)? },
                    Some(s) if ids::parse_cerco(s).is_some() => Comando::RepostarEnCerco { heroe, cerco: self.cerco(s)? },
                    Some(s) => Comando::Repostar { heroe, asentamiento: self.plaza(s)? },
                    None => match self.mundo.lugar_de_repostar(heroe) {
                        Some(Ubicacion::Asentamiento(a)) => Comando::Repostar { heroe, asentamiento: u64::from(a) },
                        Some(Ubicacion::Avanzada(avanzada)) => Comando::RepostarEnAvanzada { heroe, avanzada },
                        Some(Ubicacion::Cerco(cerco)) => Comando::RepostarEnCerco { heroe, cerco },
                        _ => return Err(self.no(rechazos::REPOSTAR_SIN_LUGAR, "no hay ninguna plaza ni avanzada operativa a la puerta de la columna")),
                    },
                }
            }
            Cuerpo::ConvocarEjercito(o) => {
                Comando::ConvocarEjercito { heroe: self.heroe(&o.heroe_id)?, escuadras: self.escuadras(&o.escuadron_ids)?, carga: self.cantidades(o.carga.as_ref())?, politica: self.politica(&o.politica_de_union)? }
            }
            Cuerpo::UnirseAConvocatoria(o) => {
                Comando::UnirseAConvocatoria { heroe: self.heroe(&o.heroe_id)?, convocatoria: self.convocatoria(&o.convocatoria_id)?, escuadras: self.escuadras(&o.escuadron_ids)?, carga: self.cantidades(o.carga.as_ref())? }
            }
            Cuerpo::ResponderPeticionDeConvocatoria(o) => Comando::ResponderPeticionDeConvocatoria {
                heroe: self.heroe(&o.heroe_id)?,
                convocatoria: self.convocatoria(&o.convocatoria_id)?,
                solicitante: self.heroe(&o.solicitante_id)?,
                aceptar: o.aceptar,
            },
            Cuerpo::CambiarSeleccionDeConvocatoria(o) => Comando::CambiarSeleccionDeConvocatoria { heroe: self.heroe(&o.heroe_id)?, escuadras: self.escuadras(&o.escuadron_ids)?, carga: self.cantidades(o.carga.as_ref())? },
            Cuerpo::SepararseDeConvocatoria(o) => Comando::SepararseDeConvocatoria { heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::CancelarConvocatoria(o) => Comando::CancelarConvocatoria { heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::PartirConvocatoria(o) => Comando::PartirConvocatoria {
                heroe: self.heroe(&o.heroe_id)?,
                caravana_fundacion: o.caravana_fundacion_id.as_deref().map(|c| self.caravana(c)).transpose()?,
                caravanas: o.caravanas.iter().map(|c| Ok((self.caravana(&c.caravana_id)?, self.cantidades(c.carga.as_ref())?))).collect::<R<_>>()?,
            },

            Cuerpo::Perseguir(o) => {
                use pb::orden_perseguir::objetivo::Tipo;
                let objetivo = match o.objetivo.as_ref().and_then(|x| x.tipo.as_ref()) {
                    Some(Tipo::EjercitoId(s)) => Objetivo::Ejercito(self.ejercito(s)?),
                    Some(Tipo::CaravanaId(s)) => Objetivo::Caravana(self.caravana(s)?),
                    None => return self.forma("la persecución no trae objetivo"),
                };
                Comando::Perseguir { heroe: self.heroe(&o.heroe_id)?, objetivo }
            }
            Cuerpo::DejarDePerseguir(o) => Comando::DejarDePerseguir { heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::Inspeccionar(o) => {
                use pb::orden_inspeccionar::objetivo::Tipo;
                let objetivo = match o.objetivo.as_ref().and_then(|x| x.tipo.as_ref()) {
                    Some(Tipo::EjercitoId(s)) => Objetivo::Ejercito(self.ejercito(s)?),
                    Some(Tipo::CaravanaId(s)) => Objetivo::Caravana(self.caravana(s)?),
                    Some(Tipo::AsentamientoId(s)) => Objetivo::Asentamiento(self.plaza(s)?),
                    None => return self.forma("la inspección no trae objetivo"),
                };
                Comando::Inspeccionar { heroe: self.heroe(&o.heroe_id)?, objetivo }
            }
            Cuerpo::Atacar(o) => {
                use pb::orden_atacar::objetivo::Tipo;
                let objetivo = match o.objetivo.as_ref().and_then(|x| x.tipo.as_ref()) {
                    Some(Tipo::EjercitoId(s)) => ObjetivoAtaque::Ejercito(self.ejercito(s)?),
                    Some(Tipo::CaravanaId(s)) => ObjetivoAtaque::Caravana(self.caravana(s)?),
                    Some(Tipo::CampamentoId(s)) => ObjetivoAtaque::Campamento(self.bandidos(s)?),
                    Some(Tipo::PuebloId(s)) => ObjetivoAtaque::Pueblo(self.pueblo(s)?),
                    Some(Tipo::AvanzadaId(s)) => ObjetivoAtaque::Avanzada(self.avanzada(s)?),
                    Some(Tipo::CercoId(s)) => ObjetivoAtaque::Cerco(self.cerco(s)?),
                    None => return self.forma("el ataque no trae objetivo"),
                };
                Comando::Atacar { heroe: self.heroe(&o.heroe_id)?, objetivo, declara_guerra: o.declara_guerra.unwrap_or(false) }
            }
            Cuerpo::UnirseABatalla(o) => Comando::UnirseABatalla {
                heroe: self.heroe(&o.heroe_id)?,
                batalla: self.batalla(&o.battle_id)?,
                lado: o.lado.as_deref().map(|l| self.lado(l)).transpose()?,
                escuadras: self.escuadras(&o.escuadron_ids)?,
            },
            Cuerpo::CancelarBatalla(o) => Comando::CancelarBatalla { heroe: self.mi_heroe()?, batalla: self.batalla(&o.battle_id)? },
            Cuerpo::BajarseDeBatalla(o) => Comando::BajarseDeBatalla { heroe: self.mi_heroe()?, batalla: self.batalla(&o.battle_id)? },
            Cuerpo::ElegirEscuadrasDeBatalla(o) => Comando::ElegirEscuadrasDeBatalla { heroe: self.mi_heroe()?, batalla: self.batalla(&o.battle_id)?, escuadras: self.escuadras(&o.escuadron_ids)? },

            Cuerpo::ColocarAvanzada(o) => Comando::ColocarAvanzada { asentamiento: self.plaza(&o.asentamiento_id)?, heroe: self.heroe(&o.heroe_id)?, posicion: self.punto(o.posicion.as_ref())? },
            Cuerpo::EntregarEnObra(o) => {
                let ejercito = self.columna(self.heroe(&o.heroe_id)?)?;
                match self.obra(&o.obra_id)? {
                    (Obra::Pueblo, pueblo) => Comando::EntregarMateriales { ejercito, pueblo },
                    (Obra::Avanzada, avanzada) => Comando::EntregarMaterialesAAvanzada { ejercito, avanzada },
                }
            }
            Cuerpo::CancelarObra(o) => {
                let heroe = self.heroe(&o.heroe_id)?;
                match self.obra(&o.obra_id)? {
                    (Obra::Avanzada, avanzada) => Comando::CancelarObraDeAvanzada { heroe, avanzada },
                    (Obra::Pueblo, pueblo) => Comando::CancelarObraDePueblo { pueblo },
                }
            }
            Cuerpo::MejorarAvanzada(o) => Comando::MejorarAvanzada { heroe: self.heroe(&o.heroe_id)?, avanzada: self.avanzada(&o.avanzada_id)? },
            Cuerpo::RepararAvanzada(o) => Comando::RepararAvanzada { heroe: self.heroe(&o.heroe_id)?, avanzada: self.avanzada(&o.avanzada_id)? },
            Cuerpo::DestruirAvanzada(o) => Comando::DestruirAvanzada { heroe: self.heroe(&o.heroe_id)?, avanzada: self.avanzada(&o.avanzada_id)? },
            Cuerpo::ElegirTropaDeAvanzada(o) => Comando::ElegirTropaDeAvanzada { heroe: self.heroe(&o.heroe_id)?, avanzada: self.avanzada(&o.avanzada_id)?, tropa: self.tropa(&o.tropa_id)? },
            Cuerpo::GuarnecerAvanzada(o) => Comando::GuarnecerAvanzada { heroe: self.heroe(&o.heroe_id)?, avanzada: self.avanzada(&o.avanzada_id)?, escuadras: self.escuadras(&o.escuadron_ids)? },
            Cuerpo::RetirarDeAvanzada(o) => Comando::RetirarDeAvanzada { heroe: self.heroe(&o.heroe_id)?, avanzada: self.avanzada(&o.avanzada_id)?, escuadras: self.escuadras(&o.escuadron_ids)? },
            Cuerpo::DepositarEnAvanzada(o) => {
                Comando::DepositarEnAvanzada { ejercito: self.ejercito(&o.ejercito_id)?, avanzada: self.avanzada(&o.avanzada_id)?, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad }
            }
            Cuerpo::PlantarCerco(o) => Comando::PlantarCerco { heroe: self.heroe(&o.heroe_id)?, asentamiento: self.plaza(&o.asentamiento_id)?, declara_guerra: o.declara_guerra.unwrap_or(false) },
            Cuerpo::LevantarCerco(o) => Comando::LevantarCerco { heroe: self.heroe(&o.heroe_id)?, cerco: self.cerco(&o.cerco_id)? },
            Cuerpo::EntrarEnCerco(o) => Comando::EntrarEnCerco { cerco: self.cerco(&o.cerco_id)?, heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::SalirDeCerco(o) => Comando::SalirDeCerco { cerco: self.cerco(&o.cerco_id)?, heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::GuarnecerCerco(o) => Comando::GuarnecerCerco { heroe: self.heroe(&o.heroe_id)?, cerco: self.cerco(&o.cerco_id)?, escuadras: self.escuadras(&o.escuadron_ids)? },
            Cuerpo::RetirarDeCerco(o) => Comando::RetirarDeCerco { heroe: self.heroe(&o.heroe_id)?, cerco: self.cerco(&o.cerco_id)?, escuadras: self.escuadras(&o.escuadron_ids)? },
            Cuerpo::DepositarEnCerco(o) => {
                Comando::DepositarEnCerco { ejercito: self.ejercito(&o.ejercito_id)?, cerco: self.cerco(&o.cerco_id)?, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad }
            }
            Cuerpo::FijarHoraDeAsalto(o) => Comando::FijarHoraDeAsalto {
                heroe: self.heroe(&o.heroe_id)?,
                faccion: self.faccion(&o.faccion_id)?,
                hora: u8::try_from(o.hora).map_or_else(|_| self.forma(format!("hora fuera de rango: {}", o.hora)), Ok)?,
            },
            Cuerpo::AmpliarAlmacenDeCerco(o) => Comando::AmpliarAlmacenDeCerco { heroe: self.heroe(&o.heroe_id)?, cerco: self.cerco(&o.cerco_id)? },
            Cuerpo::ArmarEnCerco(o) => {
                let arma = match o.arma() {
                    pb::ArmaDeAsedio::ArmaEscalas => Arma::Escalas,
                    pb::ArmaDeAsedio::ArmaAriete => Arma::Ariete,
                    pb::ArmaDeAsedio::ArmaTorre => Arma::Torre,
                    pb::ArmaDeAsedio::ArmaNoEspecificada => return self.forma("falta qué arma se arma"),
                };
                Comando::ArmarEnCerco { heroe: self.heroe(&o.heroe_id)?, cerco: self.cerco(&o.cerco_id)?, arma }
            }
            Cuerpo::ElegirFinDeCerco(o) => {
                let fin = match o.fin() {
                    pb::FinDeAsalto::FinQuedarsela => FinDeAsalto::Quedarsela,
                    pb::FinDeAsalto::FinArrasarla => FinDeAsalto::Arrasarla,
                    pb::FinDeAsalto::FinVasalla => FinDeAsalto::Vasalla,
                    pb::FinDeAsalto::FinNoEspecificado => return self.forma("falta qué hacer con la plaza"),
                };
                let tributo = match (o.tributo_recurso.as_deref(), o.tributo_por_minuto) {
                    (Some(r), Some(n)) => Some((self.recurso(r)?, n)),
                    (None, None) => None,
                    _ => return self.forma("el tributo lleva recurso y cantidad"),
                };
                Comando::ElegirFinDeCerco { heroe: self.heroe(&o.heroe_id)?, cerco: self.cerco(&o.cerco_id)?, fin, tributo }
            }
            Cuerpo::RepararBrecha(o) => Comando::RepararBrecha { asentamiento: self.plaza(&o.asentamiento_id)?, cargo: self.cargo(&o.cargo)?, brecha: o.brecha },
            Cuerpo::EntrarEnAvanzada(o) => Comando::EntrarEnAvanzada { avanzada: self.avanzada(&o.avanzada_id)?, heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::SalirDeAvanzada(o) => Comando::SalirDeAvanzada { avanzada: self.avanzada(&o.avanzada_id)?, heroe: self.heroe(&o.heroe_id)? },

            Cuerpo::FijarPuerta(o) => {
                let grupos = o.cerrada_a.iter().map(|g| politica::Grupo::desde_nombre(g).map_or_else(|| self.forma(format!("grupo de la puerta desconocido: {g}")), Ok)).collect::<R<Vec<_>>>()?;
                Comando::FijarPuerta { heroe: self.heroe(&o.heroe_id)?, asentamiento: self.plaza(&o.asentamiento_id)?, cerrada_a: politica::Grupos::de(grupos) }
            }
            Cuerpo::VetarJugador(o) => Comando::VetarJugador { heroe: self.heroe(&o.heroe_id)?, asentamiento: self.plaza(&o.asentamiento_id)?, vetado: self.heroe(&o.vetado_id)?, vetar: o.vetar },
            Cuerpo::AsignarCargoLocal(o) => Comando::AsignarCargoLocal { heroe: self.mi_heroe()?, asentamiento: self.plaza(&o.asentamiento_id)?, cargo: self.cargo(&o.cargo)?, designado: self.heroe(&o.heroe_id)? },
            Cuerpo::ComprometerRecinto(o) => {
                let nivel = o.nivel.parse::<u8>().map_or_else(|_| self.forma(format!("nivel de recinto desconocido: {}", o.nivel)), Ok)?;
                Comando::ComprometerRecinto { asentamiento: self.plaza(&o.asentamiento_id)?, cargo: self.cargo(&o.cargo)?, nivel }
            }
            Cuerpo::MejorarRecinto(o) => {
                let plaza = self.plaza(&o.asentamiento_id)?;
                Comando::MejorarRecinto { asentamiento: plaza, cargo: self.cargo(&o.cargo)?, recinto: self.recinto(plaza, &o.recinto_id)? }
            }
            Cuerpo::AbandonarRecinto(o) => {
                let plaza = self.plaza(&o.asentamiento_id)?;
                Comando::AbandonarRecinto { asentamiento: plaza, recinto: self.recinto(plaza, &o.recinto_id)? }
            }

            Cuerpo::AnadirEdificioManualmente(o) => {
                let tipo = Tipo::desde_nombre(&o.tipo).map_or_else(|| self.forma(format!("tipo de edificio desconocido: {}", o.tipo)), Ok)?;
                Comando::AnadirEdificio { asentamiento: self.plaza(&o.asentamiento_id)?, tipo }
            }
            Cuerpo::QuitarDeCola(o) => {
                let plaza = self.plaza(&o.asentamiento_id)?;
                Comando::QuitarDeCola { asentamiento: plaza, edificio: self.edificio(plaza, &o.edificio_id)? }
            }
            Cuerpo::CancelarConstruccion(o) => {
                let plaza = self.plaza(&o.asentamiento_id)?;
                Comando::CancelarConstruccion { asentamiento: plaza, edificio: self.edificio(plaza, &o.edificio_id)? }
            }
            Cuerpo::MoverEnCola(o) => {
                let plaza = self.plaza(&o.asentamiento_id)?;
                let arriba = match o.direccion.as_str() {
                    "arriba" => true,
                    "abajo" => false,
                    otra => return self.forma(format!("dirección de la cola desconocida: {otra}")),
                };
                Comando::MoverEnCola { asentamiento: plaza, edificio: self.edificio(plaza, &o.edificio_id)?, arriba }
            }
            Cuerpo::MejorarEdificioAhora(o) => {
                let plaza = self.plaza(&o.asentamiento_id)?;
                Comando::MejorarEdificio { asentamiento: plaza, edificio: self.edificio(plaza, &o.edificio_id)? }
            }
            Cuerpo::AsignarBuey(o) => {
                let plaza = self.plaza(&o.asentamiento_id)?;
                Comando::AsignarBuey { asentamiento: plaza, edificio: self.edificio(plaza, &o.edificio_id)? }
            }
            Cuerpo::ElegirReceta(o) => {
                let plaza = self.plaza(&o.asentamiento_id)?;
                Comando::ElegirReceta { asentamiento: plaza, edificio: self.edificio(plaza, &o.edificio_id)?, insumo: self.recurso(&o.insumo)? }
            }
            Cuerpo::AlternarAutoConstruccion(o) => Comando::AlternarAutoConstruccion { asentamiento: self.plaza(&o.asentamiento_id)?, pausada: o.pausada },
            Cuerpo::AlternarReceta(o) => Comando::AlternarReceta { asentamiento: self.plaza(&o.asentamiento_id)?, recurso: self.recurso(&o.recurso)?, pausada: o.pausada },
            Cuerpo::PausarConsumo(o) => Comando::PausarConsumo { asentamiento: self.plaza(&o.asentamiento_id)?, recurso: self.recurso(&o.recurso)?, pausado: o.pausado },
            Cuerpo::InvitarAGrupo(o) => Comando::InvitarAGrupo { heroe: self.mi_heroe()?, nombre: o.nombre.clone() },
            Cuerpo::ResponderInvitacionGrupo(o) => Comando::ResponderInvitacionGrupo { heroe: self.mi_heroe()?, grupo: self.grupo(&o.grupo_id)?, si: o.si },
            Cuerpo::PedirEntrarEnGrupo(o) => Comando::PedirEntrarEnGrupo { heroe: self.mi_heroe()?, nombre: o.nombre.clone() },
            Cuerpo::ResponderSolicitudGrupo(o) => Comando::ResponderSolicitudGrupo { heroe: self.mi_heroe()?, solicitante: self.heroe(&o.heroe_id)?, si: o.si },
            Cuerpo::SalirDelGrupo(_) => Comando::SalirDelGrupo { heroe: self.mi_heroe()? },
            Cuerpo::ExpulsarDelGrupo(o) => Comando::ExpulsarDelGrupo { heroe: self.mi_heroe()?, miembro: self.heroe(&o.heroe_id)? },
            Cuerpo::PasarMandoDelGrupo(o) => Comando::PasarMandoDelGrupo { heroe: self.mi_heroe()?, miembro: self.heroe(&o.heroe_id)? },
            Cuerpo::CelebrarFiesta(o) => Comando::CelebrarFiesta { asentamiento: self.plaza(&o.asentamiento_id)?, fiesta: self.fiesta(&o.fiesta)? },
            Cuerpo::SofocarLevantamiento(o) => Comando::SofocarLevantamiento { heroe: self.heroe(&o.heroe_id)?, asentamiento: self.plaza(&o.asentamiento_id)? },
            Cuerpo::ComprarCabezas(o) => Comando::ComprarCabezas { asentamiento: self.plaza(&o.asentamiento_id)?, pueblo: self.pueblo(&o.pueblo_id)?, cantidad: o.cantidad },
            Cuerpo::ElegirPoliticaAlimentaria(o) => Comando::ElegirPoliticaAlimentaria { asentamiento: self.plaza(&o.asentamiento_id)?, politica: self.politica_alimentaria(&o.politica)? },
            Cuerpo::CalibrarReservaManual(o) => Comando::CalibrarReserva { asentamiento: self.plaza(&o.asentamiento_id)?, recurso: self.recurso(&o.recurso)?, valor: o.valor },
            Cuerpo::SolicitarAscenso(o) => Comando::SolicitarAscenso { asentamiento: self.plaza(&o.asentamiento_id)? },
            Cuerpo::ElegirDecision(o) => Comando::ElegirDecision { asentamiento: self.plaza(&o.asentamiento_id)?, decision: o.decision_id.clone() },

            Cuerpo::RecuperarEstructura(o) => {
                use pb::orden_recuperar_estructura::Estructura;
                let objetivo = match o.estructura.as_ref() {
                    Some(Estructura::PuebloId(s)) => ObjetivoAtaque::Pueblo(self.pueblo(s)?),
                    Some(Estructura::AvanzadaId(s)) => ObjetivoAtaque::Avanzada(self.avanzada(s)?),
                    Some(Estructura::AsentamientoId(s)) => ObjetivoAtaque::Asentamiento(self.plaza(s)?),
                    None => return self.forma("la recuperación no trae estructura"),
                };
                Comando::RecuperarEstructura { heroe: self.heroe(&o.heroe_id)?, objetivo }
            }
            Cuerpo::ColocarOrdenMercado(o) => {
                let venta = match o.tipo.as_str() {
                    "venta" => true,
                    "compra" => false,
                    otro => return self.forma(format!("tipo de orden de mercado desconocido: {otro}")),
                };
                Comando::ColocarOrdenMercado { asentamiento: self.plaza(&o.asentamiento_id)?, venta, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad, precio: o.precio, a_cambio: o.a_cambio, duracion: o.duracion_ms }
            }
            Cuerpo::CancelarOrdenMercado(o) => Comando::CancelarOrdenMercado { orden: self.orden_de_mercado(&o.orden_id)? },
            Cuerpo::ComerciarEnPlaza(o) => Comando::ComerciarEnPlaza { ejercito: self.columna(self.heroe(&o.heroe_id)?)?, orden: self.orden_de_mercado(&o.orden_id)?, cantidad: o.cantidad },
            Cuerpo::ComerciarACambio(o) => Comando::ComerciarACambio { ejercito: self.columna(self.heroe(&o.heroe_id)?)?, venta: self.orden_de_mercado(&o.orden_venta_id)?, compra: self.orden_de_mercado(&o.orden_compra_id)?, cantidad: o.cantidad },
            Cuerpo::CrearCaravana(o) => Comando::CrearCaravana { asentamiento: self.plaza(&o.asentamiento_id)? },
            Cuerpo::AgregarCarroCaravana(o) => {
                let tipo = match o.tipo_carro.as_str() {
                    "basico" => TipoCarro::Basico,
                    "reforzado" => TipoCarro::Reforzado,
                    otro => return self.forma(format!("tipo de carro desconocido: {otro}")),
                };
                Comando::AnadirCarro { caravana: self.caravana(&o.caravana_id)?, tipo }
            }
            Cuerpo::ComprarAnimalCaravana(o) => {
                let animal = match o.tipo_animal.as_str() {
                    "buey" => Animal::Buey,
                    "caballo" => Animal::Caballo,
                    "camello" => Animal::Camello,
                    otro => return self.forma(format!("animal desconocido: {otro}")),
                };
                Comando::AnadirAnimal { caravana: self.caravana(&o.caravana_id)?, carro: self.entero_u32(o.carro_indice, "índice de carro")?, animal }
            }
            Cuerpo::MoverCarroCaravana(o) => {
                Comando::MoverCarro { de: self.caravana(&o.desde_caravana_id)?, a: self.caravana(&o.hacia_caravana_id)?, carro: self.entero_u32(o.carro_indice, "índice de carro")? }
            }
            Cuerpo::QuitarCarroCaravana(o) => Comando::QuitarCarro { caravana: self.caravana(&o.caravana_id)?, carro: self.entero_u32(o.carro_indice, "índice de carro")? },
            Cuerpo::AsignarCarroLibre(o) => Comando::AsignarCarroLibre { caravana: self.caravana(&o.caravana_id)?, carro: self.entero_u32(o.carro_indice, "índice de carro")? },
            Cuerpo::DestruirCarroLibre(o) => Comando::DestruirCarroLibre { asentamiento: self.plaza(&o.asentamiento_id)?, carro: self.entero_u32(o.carro_indice, "índice de carro")? },
            Cuerpo::DisolverCaravana(o) => Comando::DisolverCaravana { caravana: self.caravana(&o.caravana_id)? },
            Cuerpo::LlevarCaravanaAlTaller(o) => Comando::LlevarCaravanaAlTaller { caravana: self.caravana(&o.caravana_id)? },
            Cuerpo::TerminarCaravana(o) => Comando::TerminarCaravana { caravana: self.caravana(&o.caravana_id)? },
            Cuerpo::RenombrarCaravana(o) => Comando::RenombrarCaravana { caravana: self.caravana(&o.caravana_id)?, nombre: o.nombre.clone() },
            Cuerpo::PrepararCaravana(o) => {
                let escolta = if o.escolta_escuadron_ids.is_empty() { None } else { Some((self.heroe(&o.heroe_id)?, self.escuadras(&o.escolta_escuadron_ids)?)) };
                Comando::PrepararCaravana { caravana: self.caravana(&o.caravana_id)?, destino: self.plaza(&o.destino_asentamiento_id)?, carga: self.cantidades(o.carga.as_ref())?, salir_en: o.salir_en, escolta }
            }
            Cuerpo::CancelarCaravana(o) => Comando::CancelarCaravana { caravana: self.caravana(&o.caravana_id)? },
            Cuerpo::MoverCargaCaravanaAparcada(o) => {
                let cargar = match o.sentido.as_str() {
                    "cargar" => true,
                    "descargar" => false,
                    otro => return self.forma(format!("sentido desconocido: {otro}")),
                };
                Comando::MoverCargaAparcada { caravana: self.caravana(&o.caravana_id)?, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad, cargar }
            }
            Cuerpo::EnviarCaravanaAlOrigen(o) => Comando::EnviarCaravanaAlOrigen { caravana: self.caravana(&o.caravana_id)? },
            Cuerpo::AdjuntarCaravana(o) => Comando::AdjuntarCaravana { caravana: self.caravana(&o.caravana_id)?, ejercito: self.ejercito(&o.ejercito_id)? },
            Cuerpo::EncargarCaravana(o) => Comando::EncargarCaravana {
                caravana: self.caravana(&o.caravana_id)?,
                destino: self.plaza(&o.destino_asentamiento_id)?,
                modo: self.modo_de_encargo(&o.modo)?,
                salir_en: o.salir_en_ms,
                en_origen: self.parada(o.parada_origen.as_ref())?,
                en_destino: self.parada(o.parada_destino.as_ref())?,
                mas: self.mas_paradas(&o.mas_paradas)?,
            },
            Cuerpo::CambiarEncargo(o) => Comando::CambiarEncargo {
                caravana: self.caravana(&o.caravana_id)?,
                destino: self.plaza(&o.destino_asentamiento_id)?,
                salir_en: o.salir_en_ms,
                en_origen: self.parada(o.parada_origen.as_ref())?,
                en_destino: self.parada(o.parada_destino.as_ref())?,
                mas: self.mas_paradas(&o.mas_paradas)?,
            },
            Cuerpo::CancelarEncargo(o) => Comando::CancelarEncargo { caravana: self.caravana(&o.caravana_id)? },
            Cuerpo::DetenerEncargo(o) => Comando::DetenerEncargo { caravana: self.caravana(&o.caravana_id)? },
            Cuerpo::TomarOrdenADistancia(o) => Comando::TomarOrdenADistancia { asentamiento: self.plaza(&o.asentamiento_id)?, orden: self.orden_de_mercado(&o.orden_id)?, cantidad: o.cantidad },

            Cuerpo::MarcarPueblo(o) => Comando::MarcarPueblo { asentamiento: self.plaza(&o.asentamiento_id)?, nodo: self.nodo(&o.nodo_id)? },
            Cuerpo::DestruirPueblo(o) => Comando::DestruirPueblo { pueblo: self.pueblo(&o.pueblo_id)? },
            Cuerpo::ReponerCarroDeAcarreo(o) => Comando::ReponerCarro { pueblo: self.pueblo(&o.pueblo_id)? },
            Cuerpo::MejorarCarroDeAcarreo(o) => Comando::MejorarCarro { pueblo: self.pueblo(&o.pueblo_id)? },
            Cuerpo::MarcarAldea(o) => Comando::MarcarAldea { asentamiento: self.plaza(&o.asentamiento_id)?, punto: self.punto(o.punto.as_ref())?, cultivo: self.cultivo(o.cultivo.as_deref())? },
            Cuerpo::MejorarAldea(o) => Comando::MejorarAldea { pueblo: self.pueblo(&o.pueblo_id)? },
            Cuerpo::EntrarEnPueblo(o) => Comando::EntrarEnPueblo { pueblo: self.pueblo(&o.pueblo_id)?, heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::SalirDePueblo(o) => Comando::SalirDePueblo { pueblo: self.pueblo(&o.pueblo_id)?, heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::Desechar(o) => {
                use pb::orden_desechar::Vehiculo;
                let caravana = match &o.vehiculo {
                    Some(Vehiculo::CaravanaId(id)) => Some(self.caravana(id)?),
                    Some(Vehiculo::CarroHeroe(true)) => None,
                    _ => return self.forma("indica la caravana o el carro del héroe"),
                };
                if !o.confirmar || (o.todo && o.cantidad != 0) || (!o.todo && o.cantidad <= 0) {
                    return self.forma("confirma el descarte e indica una cantidad positiva o todo el recurso");
                }
                Comando::Desechar { heroe: self.heroe(&o.heroe_id)?, caravana, recurso: self.recurso(&o.recurso)?, cantidad: (!o.todo).then_some(o.cantidad) }
            }
            Cuerpo::VaciarCarro(o) => Comando::VaciarCarro { heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::VolverABase(o) => Comando::VolverABase { heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::PedirAmistad(o) => Comando::PedirAmistad { heroe: self.mi_heroe()?, nombre: o.nombre.clone() },
            Cuerpo::ResponderAmistad(o) => Comando::ResponderAmistad { heroe: self.mi_heroe()?, de: self.heroe(&o.heroe_id)?, si: o.si },
            Cuerpo::QuitarAmistad(o) => Comando::QuitarAmistad { heroe: self.mi_heroe()?, otro: self.heroe(&o.heroe_id)? },
            Cuerpo::Bloquear(o) => Comando::Bloquear { heroe: self.mi_heroe()?, nombre: o.nombre.clone() },
            Cuerpo::Desbloquear(o) => Comando::Desbloquear { heroe: self.mi_heroe()?, otro: self.heroe(&o.heroe_id)? },

            Cuerpo::FijarMisionesUnicas(o) => Comando::FijarMisionesUnicas { catalogo: o.catalogo.clone() },
            Cuerpo::Administracion(o) => {
                if !admin {
                    return Err(self.no(rechazos::NO_AUTORIZADO, "solo una sesión de administración da órdenes de administración"));
                }
                self.administracion(&o.codigo, o.parametros.as_ref().unwrap_or(&Struct::default()))?
            }

            Cuerpo::CrearFaccion(o) => Comando::CrearFaccion { heroe: self.mi_heroe()?, nombre: o.nombre.clone(), sigilo: o.sigilo.as_ref().map(sigilo) },
            Cuerpo::SolicitarIngreso(o) => Comando::SolicitarIngreso { heroe: self.mi_heroe()?, faccion: self.faccion(&o.faccion_id)? },
            Cuerpo::CancelarSolicitud(o) => Comando::CancelarSolicitud { heroe: self.mi_heroe()?, faccion: self.faccion(&o.faccion_id)? },
            Cuerpo::DejarFaccion(_) => Comando::DejarFaccion { heroe: self.mi_heroe()? },
            Cuerpo::ResponderSolicitud(o) => Comando::ResponderSolicitud { heroe: self.mi_heroe()?, faccion: self.faccion(&o.faccion_id)?, solicitante: self.heroe(&o.heroe_id)?, aceptar: o.aceptar },
            Cuerpo::AscenderRecluta(o) => Comando::AscenderRecluta { heroe: self.mi_heroe()?, faccion: self.faccion(&o.faccion_id)?, recluta: self.heroe(&o.heroe_id)? },
            Cuerpo::ExpulsarDeFaccion(o) => Comando::ExpulsarDeFaccion { heroe: self.mi_heroe()?, faccion: self.faccion(&o.faccion_id)?, expulsado: self.heroe(&o.heroe_id)? },
            Cuerpo::FijarPuertaDeFaccion(o) => {
                let puerta = match o.puerta() {
                    pb::PuertaDeFaccion::ConPermiso => politica::Admision::ConPermiso,
                    pb::PuertaDeFaccion::Abierta => politica::Admision::Abierta,
                    pb::PuertaDeFaccion::Cerrada => politica::Admision::Cerrada,
                    pb::PuertaDeFaccion::NoEspecificada => return self.forma("falta cómo queda la puerta"),
                };
                Comando::FijarPuertaDeFaccion { heroe: self.mi_heroe()?, faccion: self.faccion(&o.faccion_id)?, puerta }
            }
            Cuerpo::FijarBuscaDeFaccion(o) => Comando::FijarBuscaDeFaccion { heroe: self.mi_heroe()?, faccion: self.faccion(&o.faccion_id)?, texto: o.texto.clone() },
            Cuerpo::AsignarRey(o) => Comando::AsignarRey { heroe: self.mi_heroe()?, faccion: self.faccion(&o.faccion_id)?, designado: self.heroe(&o.heroe_id)? },
            Cuerpo::AsignarEmbajador(o) => Comando::AsignarEmbajador { heroe: self.mi_heroe()?, faccion: self.faccion(&o.faccion_id)?, designado: self.heroe(&o.heroe_id)? },
            Cuerpo::CambiarResidencia(o) => Comando::CambiarResidencia { heroe: self.heroe(&o.heroe_id)?, asentamiento: self.plaza(&o.destino_id)? },
            Cuerpo::ResidirEnCampamento(o) => Comando::ResidirEnCampamento { heroe: self.heroe(&o.heroe_id)?, campamento: self.campamento(&o.campamento_id)? },
            Cuerpo::DejarResidencia(o) => Comando::DejarResidencia { heroe: self.heroe(&o.heroe_id)? },
            Cuerpo::DesignarCapital(o) => Comando::DesignarCapital { heroe: self.mi_heroe()?, faccion: self.faccion(&o.faccion_id)?, asentamiento: self.plaza(&o.asentamiento_id)? },
            Cuerpo::RenombrarAsentamiento(o) => Comando::RenombrarAsentamiento { heroe: self.mi_heroe()?, asentamiento: self.plaza(&o.asentamiento_id)?, nombre: o.nombre.clone() },
            Cuerpo::RenombrarPueblo(o) => Comando::RenombrarPueblo { heroe: self.mi_heroe()?, pueblo: self.pueblo(&o.pueblo_id)?, nombre: o.nombre.clone() },

            Cuerpo::ProponerRelacion(o) => {
                let vasallaje = match o.tipo.as_str() {
                    "alianza" => false,
                    "vasallaje" => true,
                    otro => return self.forma(format!("una propuesta es de alianza o de vasallaje, no «{otro}»")),
                };
                let tributo = match (o.tributo_recurso.as_deref(), o.tributo_cantidad) {
                    (None, None) => None,
                    (r, n) => Some((r.map_or(Ok(Recurso::Trigo), |r| self.recurso(r))?, n.unwrap_or(0))),
                };
                Comando::ProponerRelacion { heroe: self.mi_heroe()?, a: self.faccion(&o.faccion_a_id)?, b: self.faccion(&o.faccion_b_id)?, vasallaje, tributo }
            }
            Cuerpo::ResponderRelacion(o) => Comando::ResponderRelacion { heroe: self.mi_heroe()?, propuesta: self.propuesta(&o.propuesta_id)?, aceptar: o.aceptar },
            Cuerpo::RetirarRelacion(o) => Comando::RetirarRelacion { heroe: self.mi_heroe()?, propuesta: self.propuesta(&o.propuesta_id)? },
            Cuerpo::DeclararGuerra(o) => Comando::DeclararGuerra { heroe: self.mi_heroe()?, a: self.faccion(&o.faccion_a_id)?, b: self.faccion(&o.faccion_b_id)? },
            Cuerpo::ProponerPaz(o) => Comando::ProponerPaz { heroe: self.mi_heroe()?, relacion: self.relacion(&o.relacion_id)?, faccion: self.faccion(&o.faccion_id)? },
            Cuerpo::RomperRelacion(o) => Comando::RomperRelacion { heroe: self.mi_heroe()?, relacion: self.relacion(&o.relacion_id)?, iniciador: self.faccion(&o.iniciador_faccion_id)? },
            Cuerpo::ProponerAcuerdoComercial(o) => Comando::ProponerAcuerdoComercial { heroe: self.mi_heroe()?, a: self.faccion(&o.faccion_a_id)?, b: self.faccion(&o.faccion_b_id)? },
            Cuerpo::RomperAcuerdoComercial(o) => Comando::RomperAcuerdoComercial { heroe: self.mi_heroe()?, a: self.faccion(&o.faccion_a_id)?, b: self.faccion(&o.faccion_b_id)? },
            Cuerpo::RebelionVasallo(o) => Comando::RebelionVasallo { heroe: self.mi_heroe()?, relacion: self.relacion(&o.relacion_id)? },
            Cuerpo::AdmitirOtrasFacciones(o) => Comando::AdmitirOtrasFacciones { heroe: self.mi_heroe()?, faccion: self.faccion(&o.faccion_id)?, admitir: o.admitir },
            Cuerpo::AlternarReabastecerAliados(o) => Comando::AlternarReabastecerAliados { asentamiento: self.plaza(&o.asentamiento_id)?, permitido: o.permitido },

            Cuerpo::ProponerAnexion(o) => Comando::ProponerAnexion { heroe: self.mi_heroe()?, absorbente: self.faccion(&o.faccion_a_id)?, absorbida: self.faccion(&o.faccion_b_id)? },
            Cuerpo::ResponderAnexion(o) => Comando::ResponderAnexion { heroe: self.mi_heroe()?, propuesta: self.propuesta(&o.propuesta_id)?, aceptar: o.aceptar },
            Cuerpo::RetirarAnexion(o) => Comando::RetirarAnexion { heroe: self.mi_heroe()?, propuesta: self.propuesta(&o.propuesta_id)? },
            Cuerpo::ProponerFusion(o) => Comando::ProponerFusion {
                heroe: self.mi_heroe()?,
                a: self.faccion(&o.faccion_a_id)?,
                b: self.faccion(&o.faccion_b_id)?,
                nombre: o.nuevo_nombre.clone(),
                rey: self.heroe(&o.nuevo_rey_id)?,
            },
            Cuerpo::ResponderFusion(o) => Comando::ResponderFusion { heroe: self.mi_heroe()?, propuesta: self.propuesta(&o.propuesta_id)?, aceptar: o.aceptar },
            Cuerpo::RetirarFusion(o) => Comando::RetirarFusion { heroe: self.mi_heroe()?, propuesta: self.propuesta(&o.propuesta_id)? },

            Cuerpo::ComprarTecnologiaAeda(o) => Comando::ComprarTecnologiaAeda { heroe: self.mi_heroe()?, asentamiento: self.plaza(&o.asentamiento_id)?, tecnologia: self.tecnologia(&o.tecnologia_id)? },
            Cuerpo::EmpezarEpica(o) => Comando::EmpezarEpica { heroe: self.mi_heroe()?, asentamiento: self.plaza(&o.asentamiento_id)?, aeda: self.aeda_residente(&o.aeda_id)?, tecnologia: self.tecnologia(&o.tecnologia_id)? },
            Cuerpo::AbandonarEpica(o) => Comando::AbandonarEpica { heroe: self.mi_heroe()?, asentamiento: self.plaza(&o.asentamiento_id)?, aeda: self.aeda_residente(&o.aeda_id)? },
            Cuerpo::AdoptarTecnologia(o) => Comando::AdoptarTecnologia { heroe: self.mi_heroe()?, faccion: self.faccion(&o.faccion_id)?, tecnologia: self.tecnologia(&o.tecnologia_id)? },
            Cuerpo::AbrirAlijo(o) => Comando::AbrirAlijo { heroe: self.mi_heroe()?, alijo: self.alijo(&o.alijo_id)? },
            Cuerpo::ReclamarRecompensa(o) => Comando::ReclamarRecompensa { heroe: self.mi_heroe()?, dueno: self.dueno_de_mision(&o.dueno_id)?, mision: o.mision_id.clone() },
            Cuerpo::GuarnecerPueblo(o) => Comando::GuarnecerPueblo { heroe: self.mi_heroe()?, pueblo: self.pueblo(&o.pueblo_id)?, escuadras: self.escuadras(&o.escuadron_ids)? },
            Cuerpo::RetirarDePueblo(o) => Comando::RetirarDePueblo { heroe: self.mi_heroe()?, pueblo: self.pueblo(&o.pueblo_id)?, escuadras: self.escuadras(&o.escuadron_ids)? },
            Cuerpo::CargarDePueblo(o) => Comando::CargarDePueblo { heroe: self.mi_heroe()?, pueblo: self.pueblo(&o.pueblo_id)?, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad },
            Cuerpo::DejarEnPueblo(o) => Comando::DejarEnPueblo { heroe: self.mi_heroe()?, pueblo: self.pueblo(&o.pueblo_id)?, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad },
            Cuerpo::CargarDePlaza(o) => Comando::CargarDePlaza { heroe: self.mi_heroe()?, asentamiento: self.plaza(&o.asentamiento_id)?, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad },
            Cuerpo::DejarEnPlaza(o) => Comando::DejarEnPlaza { heroe: self.mi_heroe()?, asentamiento: self.plaza(&o.asentamiento_id)?, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad },
            Cuerpo::CerrarAlmacenACiudadanos(o) => Comando::CerrarAlmacenACiudadanos { asentamiento: self.plaza(&o.asentamiento_id)?, cerrado: o.cerrado },
            Cuerpo::CerrarReclutamientoACiudadanos(o) => Comando::CerrarReclutamientoACiudadanos { asentamiento: self.plaza(&o.asentamiento_id)?, cerrado: o.cerrado },

            Cuerpo::ContratarMercenario(o) => Comando::ContratarMercenario {
                heroe: self.mi_heroe()?,
                mercenario: self.heroe(&o.mercenario_id)?,
                trabajo: self.trabajo(&o.trabajo)?,
                plazo: o.plazo_dias.map(|n| self.dias(n)).transpose()?,
                residencia: o.residencia_asentamiento_id.as_deref().map(|s| self.plaza(s)).transpose()?,
                pagar_con: self.pagar_con_de_contrato(o.pagar_con.as_deref())?,
            },
            Cuerpo::ProrrogarContrato(o) => Comando::ProrrogarContrato {
                heroe: self.mi_heroe()?,
                mercenario: self.heroe(&o.mercenario_id)?,
                plazo: self.dias(o.plazo_dias)?,
                pagar_con: self.pagar_con_de_contrato(o.pagar_con.as_deref())?,
            },
            Cuerpo::OrdenarMercenario(o) => Comando::OrdenarMercenario {
                heroe: self.mi_heroe()?,
                mercenarios: o.mercenario_ids.iter().map(|s| self.heroe(s)).collect::<R<_>>()?,
                tipo: self.tipo_de_orden(&o.tipo)?,
                objetivo: self.objetivo_mercenario(o.objetivo.as_ref())?,
            },
            Cuerpo::TerminarOrdenMercenario(o) => Comando::TerminarOrdenMercenario { heroe: self.mi_heroe()?, mercenarios: o.mercenario_ids.iter().map(|s| self.heroe(s)).collect::<R<_>>()? },
            Cuerpo::MudarMercenario(o) => Comando::MudarMercenario { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, plaza: self.plaza(&o.asentamiento_id)? },
            Cuerpo::PriorizarSequito(o) => Comando::PriorizarSequito { heroe: self.mi_heroe()?, mercenarios: o.mercenario_ids.iter().map(|s| self.heroe(s)).collect::<R<_>>()? },
            Cuerpo::DespedirMercenario(o) => Comando::DespedirMercenario { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)? },
            Cuerpo::ValorarMercenario(o) => Comando::ValorarMercenario { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, buena: o.buena },
            Cuerpo::ElegirPremioDeTropa(o) => Comando::ElegirPremioDeTropa { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, tropa: self.tropa(&o.tropa_id)? },
            Cuerpo::ProponerCesion(o) => Comando::ProponerCesion { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, a: self.heroe(&o.comandante_id)? },
            Cuerpo::ResponderCesion(o) => Comando::ResponderCesion { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, acepta: o.acepta },
            Cuerpo::AcabarCesion(o) => Comando::AcabarCesion { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)? },
            Cuerpo::JuramentarMercenario(o) => Comando::Juramentar { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, pagar_con: self.pagar_con_de_contrato(o.pagar_con.as_deref())? },
            Cuerpo::ReponerMercenario(o) => Comando::ReponerMercenario { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, escuadra: o.escuadra_id.as_deref().map(|s| self.escuadra(s)).transpose()? },
            Cuerpo::ConfigurarRenovacion(o) => Comando::ConfigurarRenovacion { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, plazo: o.plazo_dias.map(|n| self.dias(n)).transpose()? },
            Cuerpo::EquiparAMercenario(o) => Comando::EquiparAMercenario { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, casilla: o.casilla },
            Cuerpo::FijarLoadoutDeMercenario(o) => Comando::FijarLoadoutDeMercenario { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, escuadras: self.escuadras(&o.squad_ids)? },
            Cuerpo::SoltarEquipoDeMercenario(o) => Comando::SoltarEquipoDeMercenario { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)?, hueco: self.hueco(&o.hueco)? },
            Cuerpo::AnadirMercenarioACaravana(o) => Comando::AnadirMercenarioACaravana { heroe: self.heroe(&o.heroe_id)?, caravana: self.caravana(&o.caravana_id)?, mercenario: self.heroe(&o.mercenario_id)? },
            Cuerpo::EntrarEnCaravana(o) => Comando::EntrarEnCaravana { heroe: self.heroe(&o.heroe_id)?, caravana: self.caravana(&o.caravana_id)? },
            Cuerpo::QuitarMercenarioDeCaravana(o) => Comando::QuitarMercenarioDeCaravana { heroe: self.heroe(&o.heroe_id)?, caravana: self.caravana(&o.caravana_id)?, mercenario: self.heroe(&o.mercenario_id)? },
            Cuerpo::AnadirAlEjercito(o) => Comando::AnadirAlEjercito { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)? },
            Cuerpo::QuitarDelEjercito(o) => Comando::QuitarDelEjercito { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)? },
            Cuerpo::RecogerDeLaConsigna(o) => Comando::RecogerDeLaConsigna { heroe: self.mi_heroe()?, casilla: o.casilla },
            Cuerpo::SoltarLoadoutDeMercenario(o) => Comando::SoltarLoadoutDeMercenario { heroe: self.mi_heroe()?, mercenario: self.heroe(&o.mercenario_id)? },
            Cuerpo::ColgarEncargo(o) => {
                let dueno = self.dueno_de_encargo(&o.dueno_id)?;
                let Some(objetivo) = o.objetivo.as_ref() else { return self.forma("el encargo no trae objetivo") };
                Comando::ColgarEncargo { heroe: self.mi_heroe()?, dueno, objetivo: self.objetivo_de_encargo(objetivo)?, cantidad: o.cantidad, puestos: o.puestos, plazo: o.plazo_ms, paga: paga_de_encargo(o.paga.as_ref()), texto: o.texto.clone() }
            }
            Cuerpo::AceptarEncargo(o) => Comando::AceptarEncargo { heroe: self.mi_heroe()?, encargo: self.encargo(&o.encargo_id)? },
            Cuerpo::DejarEncargo(o) => Comando::DejarEncargo { heroe: self.mi_heroe()?, encargo: self.encargo(&o.encargo_id)? },
            Cuerpo::RetirarEncargo(o) => Comando::RetirarEncargo { heroe: self.mi_heroe()?, encargo: self.encargo(&o.encargo_id)? },
            Cuerpo::CobrarEncargo(o) => Comando::CobrarEncargo { heroe: self.mi_heroe()?, encargo: self.encargo(&o.encargo_id)? },
            Cuerpo::PremiarEncargo(o) => Comando::PremiarEncargo { heroe: self.mi_heroe()?, encargo: self.encargo(&o.encargo_id)?, premio: paga_de_encargo(o.premio.as_ref()) },
            Cuerpo::ElegirRama(o) => {
                let Some(rama) = crate::misiones::Rama::de_nombre(&o.rama) else { return self.forma("la rama es «unirse» o «fundar»") };
                Comando::ElegirRama { heroe: self.mi_heroe()?, rama }
            }
            Cuerpo::SaltarCapitulo(o) => Comando::SaltarCapitulo { heroe: self.mi_heroe()?, capitulo: u8::try_from(o.capitulo).unwrap_or(0) },
            Cuerpo::ComprarMirada(o) => Comando::ComprarMirada { heroe: self.mi_heroe()?, origen: self.origen_de_intel(o.origen.as_ref().map(|x| (x.tipo.as_str(), x.id.as_str())))?, centro: self.punto(o.centro.as_ref())? },
            Cuerpo::ComprarRumor(o) => Comando::ComprarRumor { heroe: self.mi_heroe()?, origen: self.origen_de_intel(o.origen.as_ref().map(|x| (x.tipo.as_str(), x.id.as_str())))?, tipo: self.tipo_de_rumor(&o.tipo)? },
            Cuerpo::ComprarInformeRegion(o) => Comando::ComprarInformeRegion { heroe: self.mi_heroe()?, asentamiento: self.plaza(&o.asentamiento_id)?, tipo: self.tipo_de_informe_region(&o.tipo)? },
            Cuerpo::ComprarInformePlaza(o) => {
                Comando::ComprarInformePlaza { heroe: self.mi_heroe()?, origen: self.origen_de_intel(o.origen.as_ref().map(|x| (x.tipo.as_str(), x.id.as_str())))?, asentamiento: self.plaza(&o.asentamiento_id)? }
            }

            Cuerpo::AportarARefundacion(o) => Comando::AportarARefundacion { heroe: self.mi_heroe()?, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad, lado: self.lado_del_fondo(&o.lado)? },
            Cuerpo::RetirarDeRefundacion(o) => Comando::RetirarDeRefundacion { heroe: self.mi_heroe()?, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad, lado: self.lado_del_fondo(&o.lado)? },
            Cuerpo::ComprarCaravanaDeRefundacion(_) => Comando::ComprarCaravanaDeRefundacion { heroe: self.mi_heroe()? },
            Cuerpo::LanzarCaravanaFundacion(o) => Comando::LanzarCaravanaFundacion { heroe: self.mi_heroe()?, asentamiento: self.plaza(&o.origen_asentamiento_id)? },
            Cuerpo::DesarmarCaravanaFundacion(o) => Comando::DesarmarCaravanaFundacion { heroe: self.mi_heroe()?, caravana: self.caravana(&o.caravana_id)? },

            Cuerpo::GuardarEnAlmacenPersonal(o) => Comando::GuardarEnAlmacenPersonal { heroe: self.mi_heroe()?, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad },
            Cuerpo::SacarDelAlmacenPersonal(o) => Comando::SacarDelAlmacenPersonal { heroe: self.mi_heroe()?, recurso: self.recurso(&o.recurso)?, cantidad: o.cantidad },
            Cuerpo::DescargarCaravana(o) => Comando::DescargarCaravana {
                ejercito: self.ejercito(&o.ejercito_id)?,
                caravana: self.caravana(&o.caravana_id)?,
                asentamiento: self.plaza(&o.asentamiento_id)?,
                recurso: self.recurso(&o.recurso)?,
                cantidad: o.cantidad,
            },
            Cuerpo::CargarCaravana(o) => Comando::CargarCaravana {
                ejercito: self.ejercito(&o.ejercito_id)?,
                caravana: self.caravana(&o.caravana_id)?,
                asentamiento: self.plaza(&o.asentamiento_id)?,
                recurso: self.recurso(&o.recurso)?,
                cantidad: o.cantidad,
            },
            Cuerpo::ReclamarCaravana(o) => {
                Comando::ReclamarCaravana { heroe: self.heroe(&o.heroe_id)?, caravana: self.caravana(&o.caravana_id)?, politica: self.politica_o_rechazar(o.politica_de_union.as_deref())? }
            }
            Cuerpo::LlamarCaravanaACasa(o) => Comando::LlamarCaravanaACasa { heroe: self.heroe(&o.heroe_id)?, caravana: self.caravana(&o.caravana_id)? },
            Cuerpo::ResponderLlamadaDeCaravana(o) => Comando::ResponderLlamadaDeCaravana { heroe: self.heroe(&o.heroe_id)?, caravana: self.caravana(&o.caravana_id)?, entregar: o.entregar },
            Cuerpo::SoltarCaravana(o) => Comando::SoltarCaravana { ejercito: self.ejercito(&o.ejercito_id)?, caravana: self.caravana(&o.caravana_id)?, heroe: self.heroe(&o.heroe_id)? },
        })
    }

    fn campamento_o_el_del(&self, heroe: u64, id: Option<&str>) -> R<u32> {
        match id {
            Some(s) => self.campamento(s),
            None => self.mundo.campamento_del_heroe(heroe).ok_or_else(|| self.no(rechazos::HEROE_NO_ESTA_EN_EL_CAMPAMENTO, "el héroe no está en ningún campamento")),
        }
    }

    fn campo<'p>(&self, p: &'p Struct, k: &str) -> R<&'p Kind> {
        match p.fields.get(k).and_then(|v| v.kind.as_ref()) {
            Some(Kind::NullValue(_)) | None => self.forma(format!("falta el parámetro «{k}»")),
            Some(v) => Ok(v),
        }
    }

    fn campo_opcional<'p>(&self, p: &'p Struct, k: &str) -> Option<&'p Kind> {
        p.fields.get(k).and_then(|v| v.kind.as_ref()).filter(|v| !matches!(v, Kind::NullValue(_)))
    }

    fn texto<'p>(&self, p: &'p Struct, k: &str) -> R<&'p str> {
        match self.campo(p, k)? {
            Kind::StringValue(s) => Ok(s),
            _ => self.forma(format!("«{k}» debe ser un texto")),
        }
    }

    fn texto_opcional<'p>(&self, p: &'p Struct, k: &str) -> R<Option<&'p str>> {
        match self.campo_opcional(p, k) {
            None => Ok(None),
            Some(Kind::StringValue(s)) => Ok(Some(s)),
            Some(_) => self.forma(format!("«{k}» debe ser un texto")),
        }
    }

    fn entero(&self, p: &Struct, k: &str) -> R<i64> {
        match self.campo(p, k)? {
            Kind::NumberValue(n) if n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_992.0 => Ok(*n as i64),
            _ => self.forma(format!("«{k}» debe ser un entero")),
        }
    }

    fn logico_opcional(&self, p: &Struct, k: &str) -> R<bool> {
        match self.campo_opcional(p, k) {
            None => Ok(false),
            Some(Kind::BoolValue(b)) => Ok(*b),
            Some(_) => self.forma(format!("«{k}» debe ser verdadero o falso")),
        }
    }

    fn punto_de(&self, p: &Struct, k: &str) -> R<Punto> {
        match self.campo(p, k)? {
            Kind::StructValue(s) => Ok(Punto::new(self.entero(s, "x")?, self.entero(s, "y")?)),
            _ => self.forma(format!("«{k}» debe ser un punto {{x, y}}")),
        }
    }

    fn lista_de_textos(&self, p: &Struct, k: &str) -> R<Vec<String>> {
        match self.campo(p, k)? {
            Kind::ListValue(l) => l.values.iter().map(|v| if let Some(Kind::StringValue(s)) = &v.kind { Ok(s.clone()) } else { self.forma(format!("«{k}» debe ser una lista de textos")) }).collect(),
            _ => self.forma(format!("«{k}» debe ser una lista de textos")),
        }
    }

    fn sitio(&self, s: &str) -> R<Ubicacion> {
        if let Some(a) = ids::parse_asentamiento(s) {
            return u32::try_from(a).map_or_else(|_| self.forma(format!("sitio fuera de rango: {s}")), |a| Ok(Ubicacion::Asentamiento(a)));
        }
        if let Some(c) = ids::parse_campamento(s) {
            return Ok(Ubicacion::Mercenarios(c));
        }
        ids::parse_ejercito(s).map_or_else(|| self.forma(format!("sitio desconocido: {s}")), |e| Ok(Ubicacion::Columna(e)))
    }

    fn administracion(&self, codigo: &str, p: &Struct) -> R<Comando> {
        let (t, n) = (|k| self.texto(p, k), |k| self.entero(p, k));
        let heroe = || self.heroe(t("heroe_id")?);
        let plaza = || self.plaza(t("asentamiento_id")?);
        let ejercito = || self.ejercito(t("ejercito_id")?);
        let recurso = || self.recurso(t("recurso")?);
        Ok(match codigo {
            "abrir_asalto" => Comando::AbrirAsalto { heroe: heroe()?, asentamiento: plaza()? },
            "crear_ejercito" => Comando::CrearEjercito { cuenta: t("cuenta")?.into(), faccion: self.faccion(t("faccion_id")?)?, posicion: self.punto_de(p, "posicion")?, velocidad: n("velocidad")?, viveres: n("viveres")? },
            "fijar_nivel_faccion" => Comando::FijarNivelFaccion { faccion: self.faccion(t("faccion_id")?)?, nivel: self.entero_u32(n("nivel")?, "nivel")? },
            "dar_caravana_fundacion" => Comando::DarCaravanaFundacion { ejercito: ejercito()? },
            "fijar_nivel_asentamiento" => Comando::FijarNivelAsentamiento { asentamiento: plaza()?, nivel: self.entero_u32(n("nivel")?, "nivel")? },
            "fijar_via_rapida" => Comando::FijarViaRapida { asentamiento: plaza()?, activa: self.logico_opcional(p, "activa")? },
            "agrandar_zona" => Comando::AgrandarZona { asentamiento: plaza()? },
            "reclamar_parcela" => Comando::ReclamarParcela { asentamiento: plaza()? },
            "soltar_parcela" => Comando::SoltarParcela { asentamiento: plaza()?, parcela: self.entero_u32(n("parcela")?, "parcela")? },
            "dar_recursos" => Comando::DarRecursos { asentamiento: plaza()?, recurso: recurso()?, cantidad: n("cantidad")? },
            "dar_suministro" => Comando::DarSuministro { ejercito: ejercito()?, recurso: recurso()?, cantidad: n("cantidad")? },
            "dar_almacen_personal" => Comando::DarAlmacenPersonal { heroe: heroe()?, recurso: recurso()?, cantidad: n("cantidad")? },
            "fijar_residencia" => {
                let residencia = match self.sitio_opcional(p, "residencia")? {
                    None => None,
                    Some(Ubicacion::Asentamiento(a)) => Some(Residencia::Asentamiento(a)),
                    Some(Ubicacion::Mercenarios(c)) => Some(Residencia::Campamento(c)),
                    Some(_) => return self.forma("la residencia es una plaza o un campamento"),
                };
                Comando::FijarResidencia { heroe: heroe()?, residencia }
            }
            "fijar_tecnologias" => Comando::FijarTecnologias { faccion: self.faccion(t("faccion_id")?)?, tecnologias: self.lista_de_textos(p, "tecnologias")? },
            "fijar_faccion_de_heroe" => Comando::FijarFaccionDeHeroe { heroe: heroe()?, faccion: self.texto_opcional(p, "faccion_id")?.map(|f| self.faccion(f)).transpose()? },
            "colocar_heroe" => Comando::ColocarHeroe { heroe: heroe()?, ubicacion: self.sitio(t("ubicacion")?)? },
            "herir_heroe" => Comando::HerirHeroe { heroe: heroe()? },
            "fijar_relacion" => {
                let relacion = match self.texto_opcional(p, "relacion")? {
                    None => None,
                    Some("alianza") => Some(Relacion::Alianza),
                    Some("vasallaje") => Some(Relacion::Vasallaje),
                    Some("guerra") => Some(Relacion::Guerra),
                    Some(otra) => return self.forma(format!("relación desconocida: {otra}")),
                };
                Comando::FijarRelacion { a: self.faccion(t("faccion_a_id")?)?, b: self.faccion(t("faccion_b_id")?)?, relacion }
            }
            "colocar_bandidos" => Comando::ColocarBandidos { posicion: self.punto_de(p, "posicion")?, nivel: u8::try_from(n("nivel")?).map_or_else(|_| self.forma("nivel fuera de rango"), Ok)? },
            "dar_escuadra" => Comando::DarEscuadra { heroe: heroe()?, tropa: self.tropa(t("tropa_id")?)?, cantidad: n("cantidad")? },
            "dar_monedas" => Comando::DarMonedas { heroe: heroe()?, cantidad: n("cantidad")? },
            "dar_fondo_monedas" => Comando::DarFondoMonedas { asentamiento: plaza()?, cantidad: n("cantidad")? },
            "colocar_aeda" => Comando::ColocarAeda { asentamiento: plaza()?, residente: self.logico_opcional(p, "residente")? },
            "fijar_controlador" => {
                let controlador = match t("controlador")? {
                    "humano" => Controlador::Humano,
                    "bot" => Controlador::Bot,
                    otro => return self.forma(format!("controlador desconocido: {otro}")),
                };
                Comando::FijarControlador { heroe: heroe()?, controlador }
            }
            otro => return self.forma(format!("orden de administración desconocida: {otro}")),
        })
    }

    fn sitio_opcional(&self, p: &Struct, k: &str) -> R<Option<Ubicacion>> {
        self.texto_opcional(p, k)?.map(|s| self.sitio(s)).transpose()
    }
}

#[cfg(test)]
mod pruebas;

fn paga_de_encargo(p: Option<&pb::PagaDeEncargo>) -> Paga {
    p.map_or_else(Paga::default, |p| Paga { monedas: p.monedas, medallas_heroe: p.medallas_heroe, medallas_unidad: p.medallas_unidad, planos_2: p.planos_2, planos_3: p.planos_3 })
}
