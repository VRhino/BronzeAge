use super::*;
use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::codec_economia::{cargo_a_u8, cargo_de_u8, recurso_a_u8, recurso_de_u8, tipo_a_u8, tipo_de_u8};
use crate::codec_comercio::{animal_a_u8, animal_de_u8, mas_escribir, mas_leer, modo_a_u8, modo_de_u8, parada_escribir, parada_leer, tipo_carro_a_u8, tipo_carro_de_u8};
use crate::codec_batallas::{asignacion_escribir, asignacion_leer, resultado_escribir, resultado_leer, salida_escribir, salida_leer, tokens_escribir, tokens_leer};
use crate::codec_cercos::arma_de_u8;
use crate::codec_columna::{politica_a_u8, politica_de_u8};
use crate::codec_contratos;
use crate::estado_fundacion::{calle_escribir, calle_leer};
use crate::codec_encargos::{escribir_dueno_de_encargo, escribir_objetivo_de_encargo, escribir_paga, leer_dueno_de_encargo, leer_objetivo_de_encargo, leer_paga};
use crate::codec_politica::{sigilo_escribir, sigilo_leer};
use crate::codec_militar::{controlador_a_u8, controlador_de_u8, hueco_a_u8, hueco_de_u8, objetivo_escribir, objetivo_leer, relacion_a_u8, relacion_de_u8, residencia_escribir, residencia_leer, tropa_a_u8, tropa_de_u8, ubicacion_escribir, ubicacion_leer};
use crate::memoria::{tipo_informe_region_leer, tipo_rumor_leer};

pub(crate) fn objetivo_de_ataque_escribir(w: &mut Escritor, o: &ObjetivoAtaque) {
    let (tag, id) = match *o {
        ObjetivoAtaque::Ejercito(x) => (0, x),
        ObjetivoAtaque::Caravana(x) => (1, x),
        ObjetivoAtaque::Campamento(x) => (2, x),
        ObjetivoAtaque::Asentamiento(x) => (3, x),
        ObjetivoAtaque::Pueblo(x) => (4, x),
        ObjetivoAtaque::Avanzada(x) => (5, x),
        ObjetivoAtaque::Cerco(x) => (6, x),
    };
    w.u8(tag);
    w.u64(id);
}

pub(crate) fn objetivo_de_ataque_leer(r: &mut Lector) -> Result<ObjetivoAtaque, ErrorFormato> {
    let (tag, id) = (r.u8()?, r.u64()?);
    Ok(match tag {
        0 => ObjetivoAtaque::Ejercito(id),
        1 => ObjetivoAtaque::Caravana(id),
        2 => ObjetivoAtaque::Campamento(id),
        3 => ObjetivoAtaque::Asentamiento(id),
        4 => ObjetivoAtaque::Pueblo(id),
        5 => ObjetivoAtaque::Avanzada(id),
        6 => ObjetivoAtaque::Cerco(id),
        _ => return Err(ErrorFormato("objetivo de ataque desconocido")),
    })
}

fn grupo_de_forja_a_u8(g: politica::Grupo) -> u8 {
    match g {
        politica::Grupo::Neutrales => 0,
        politica::Grupo::Aliados => 1,
        politica::Grupo::Enemigos => 2,
        politica::Grupo::Aedas => unreachable!("`ConfigurarForja` no lleva a los Aedas: la traducción y el registro los rechazan"),
    }
}

fn grupo_de_forja_de_u8(i: u8) -> Result<politica::Grupo, ErrorFormato> {
    Ok(match i {
        0 => politica::Grupo::Neutrales,
        1 => politica::Grupo::Aliados,
        2 => politica::Grupo::Enemigos,
        _ => return Err(ErrorFormato("grupo de la forja desconocido")),
    })
}

fn pagar_con_de_u8(i: u8) -> Result<PagarCon, ErrorFormato> {
    match i {
        0 => Ok(PagarCon::AlmacenPersonal),
        1 => Ok(PagarCon::Carro),
        2 => Ok(PagarCon::Monedas),
        3 => Ok(PagarCon::AlmacenPlaza),
        4 => Ok(PagarCon::FondoPlaza),
        5 => Ok(PagarCon::Vale),
        _ => Err(ErrorFormato("forma de pago desconocida")),
    }
}

fn lado_a_u8(l: LadoDelFondo) -> u8 {
    match l {
        LadoDelFondo::Almacen => 0,
        LadoDelFondo::Carro => 1,
    }
}

fn lado_de_u8(i: u8) -> Result<LadoDelFondo, ErrorFormato> {
    match i {
        0 => Ok(LadoDelFondo::Almacen),
        1 => Ok(LadoDelFondo::Carro),
        _ => Err(ErrorFormato("lado del fondo desconocido")),
    }
}

fn lineas(w: &mut Escritor, v: &[(Recurso, Mil)]) {
    w.u64(v.len() as u64);
    for &(r, n) in v {
        w.u8(recurso_a_u8(r));
        w.i64(n);
    }
}

fn leer_lineas(r: &mut Lector) -> Result<Vec<(Recurso, Mil)>, ErrorFormato> {
    let mut v = Vec::new();
    for _ in 0..r.cuenta()? {
        v.push((recurso_de_u8(r.u8()?)?, r.i64()?));
    }
    Ok(v)
}

fn origen_escribir(w: &mut Escritor, o: OrigenIntel) {
    match o {
        OrigenIntel::Plaza(a) => {
            w.u8(0);
            w.u64(a);
        }
        OrigenIntel::Campamento(c) => {
            w.u8(1);
            w.u32(c);
        }
    }
}

fn origen_leer(r: &mut Lector) -> Result<OrigenIntel, ErrorFormato> {
    Ok(match r.u8()? {
        0 => OrigenIntel::Plaza(r.u64()?),
        1 => OrigenIntel::Campamento(r.u32()?),
        _ => return Err(ErrorFormato("taberna de una compra de intel desconocida")),
    })
}

impl Peticion {
    pub fn nueva(actor: &str, peticion_id: &str, comando: Comando) -> Self {
        Self { actor: actor.into(), admin: false, peticion_id: peticion_id.into(), version_esperada: None, comando }
    }
    pub fn de_admin(mut self) -> Self {
        self.admin = true;
        self
    }
    pub fn de_servidor_de_batalla(servidor: &str, peticion_id: &str, comando: Comando) -> Self {
        Self::nueva(&format!("{ACTOR_SERVIDOR_DE_BATALLA}{servidor}"), peticion_id, comando)
    }

    pub(crate) fn codificar(&self) -> Vec<u8> {
        let mut w = Escritor::default();
        w.texto(&self.actor);
        w.bool(self.admin);
        w.texto(&self.peticion_id);
        w.opt_u64(self.version_esperada);
        match &self.comando {
            Comando::CrearEjercito { cuenta, faccion, posicion, velocidad, viveres } => {
                w.u8(1);
                w.texto(cuenta);
                w.u32(*faccion);
                w.punto(*posicion);
                w.i64(*velocidad);
                w.i64(*viveres);
            }
            Comando::MarcharA { ejercito, destino } => {
                w.u8(2);
                w.u64(*ejercito);
                w.punto(*destino);
            }
            Comando::Estacionar { ejercito } => {
                w.u8(3);
                w.u64(*ejercito);
            }
            Comando::MarchaForzada { ejercito, activa } => {
                w.u8(181);
                w.u64(*ejercito);
                w.bool(*activa);
            }
            Comando::Reloj(a) => {
                w.u8(4);
                match a {
                    AccionReloj::Pausar => w.u8(0),
                    AccionReloj::Reanudar => w.u8(1),
                    AccionReloj::FijarFactor(f) => {
                        w.u8(2);
                        w.u32(*f);
                    }
                    AccionReloj::AvanzarHasta(t) => {
                        w.u8(3);
                        w.i64(*t);
                    }
                }
            }
            Comando::FijarNivelFaccion { faccion, nivel } => {
                w.u8(5);
                w.u32(*faccion);
                w.u32(*nivel);
            }
            Comando::DarCaravanaFundacion { ejercito } => {
                w.u8(6);
                w.u64(*ejercito);
            }
            Comando::Fundar { ejercito, calle } => {
                w.u8(7);
                w.u64(*ejercito);
                calle_escribir(&mut w, *calle);
            }
            Comando::FijarNivelAsentamiento { asentamiento, nivel } => {
                w.u8(8);
                w.u64(*asentamiento);
                w.u32(*nivel);
            }
            Comando::AgrandarZona { asentamiento } => {
                w.u8(9);
                w.u64(*asentamiento);
            }
            Comando::ReclamarParcela { asentamiento } => {
                w.u8(10);
                w.u64(*asentamiento);
            }
            Comando::SoltarParcela { asentamiento, parcela } => {
                w.u8(11);
                w.u64(*asentamiento);
                w.u32(*parcela);
            }
            Comando::AnadirEdificio { asentamiento, tipo } => {
                w.u8(12);
                w.u64(*asentamiento);
                w.u8(tipo_a_u8(*tipo));
            }
            Comando::QuitarDeCola { asentamiento, edificio } => {
                w.u8(13);
                w.u64(*asentamiento);
                w.u32(*edificio);
            }
            Comando::CancelarConstruccion { asentamiento, edificio } => {
                w.u8(213);
                w.u64(*asentamiento);
                w.u32(*edificio);
            }
            Comando::AsignarBuey { asentamiento, edificio } => {
                w.u8(214);
                w.u64(*asentamiento);
                w.u32(*edificio);
            }
            Comando::ElegirReceta { asentamiento, edificio, insumo } => {
                w.u8(217);
                w.u64(*asentamiento);
                w.u32(*edificio);
                w.u8(recurso_a_u8(*insumo));
            }
            Comando::MoverEnCola { asentamiento, edificio, arriba } => {
                w.u8(14);
                w.u64(*asentamiento);
                w.u32(*edificio);
                w.bool(*arriba);
            }
            Comando::MejorarEdificio { asentamiento, edificio } => {
                w.u8(15);
                w.u64(*asentamiento);
                w.u32(*edificio);
            }
            Comando::AlternarAutoConstruccion { asentamiento, pausada } => {
                w.u8(16);
                w.u64(*asentamiento);
                w.bool(*pausada);
            }
            Comando::AlternarReceta { asentamiento, recurso, pausada } => {
                w.u8(17);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.bool(*pausada);
            }
            Comando::CalibrarReserva { asentamiento, recurso, valor } => {
                w.u8(18);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*valor);
            }
            Comando::SolicitarAscenso { asentamiento } => {
                w.u8(19);
                w.u64(*asentamiento);
            }
            Comando::ElegirDecision { asentamiento, decision } => {
                w.u8(EXTENDIDO);
                w.u8(195);
                w.u64(*asentamiento);
                w.texto(decision);
            }
            Comando::FijarViaRapida { asentamiento, activa } => {
                w.u8(EXTENDIDO);
                w.u8(196);
                w.u64(*asentamiento);
                w.bool(*activa);
            }
            Comando::ColocarOrdenMercado { asentamiento, venta, recurso, cantidad, precio, a_cambio, duracion } => {
                w.u8(24);
                w.u64(*asentamiento);
                w.bool(*venta);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
                w.opt_i64(*precio);
                w.bool(*a_cambio);
                w.opt_i64(*duracion);
            }
            Comando::CancelarOrdenMercado { orden } => {
                w.u8(25);
                w.u64(*orden);
            }
            Comando::ComerciarEnPlaza { ejercito, orden, cantidad } => {
                w.u8(26);
                w.u64(*ejercito);
                w.u64(*orden);
                w.i64(*cantidad);
            }
            Comando::CrearCaravana { asentamiento } => {
                w.u8(27);
                w.u64(*asentamiento);
            }
            Comando::AnadirCarro { caravana, tipo } => {
                w.u8(28);
                w.u64(*caravana);
                w.u8(tipo_carro_a_u8(*tipo));
            }
            Comando::AnadirAnimal { caravana, carro, animal } => {
                w.u8(29);
                w.u64(*caravana);
                w.u32(*carro);
                w.u8(animal_a_u8(*animal));
            }
            Comando::MoverCarro { de, a, carro } => {
                w.u8(30);
                w.u64(*de);
                w.u64(*a);
                w.u32(*carro);
            }
            Comando::QuitarCarro { caravana, carro } => {
                w.u8(EXTENDIDO);
                w.u8(0);
                w.u64(*caravana);
                w.u32(*carro);
            }
            Comando::AsignarCarroLibre { caravana, carro } => {
                w.u8(EXTENDIDO);
                w.u8(1);
                w.u64(*caravana);
                w.u32(*carro);
            }
            Comando::DestruirCarroLibre { asentamiento, carro } => {
                w.u8(EXTENDIDO);
                w.u8(2);
                w.u64(*asentamiento);
                w.u32(*carro);
            }
            Comando::DisolverCaravana { caravana } => {
                w.u8(EXTENDIDO);
                w.u8(3);
                w.u64(*caravana);
            }
            Comando::LlevarCaravanaAlTaller { caravana } => {
                w.u8(EXTENDIDO);
                w.u8(61);
                w.u64(*caravana);
            }
            Comando::ComerciarACambio { ejercito, venta, compra, cantidad } => {
                w.u8(EXTENDIDO);
                w.u8(130);
                w.u64(*ejercito);
                w.u64(*venta);
                w.u64(*compra);
                w.i64(*cantidad);
            }
            Comando::TerminarCaravana { caravana } => {
                w.u8(EXTENDIDO);
                w.u8(62);
                w.u64(*caravana);
            }
            Comando::RecuperarEstructura { heroe, objetivo } => {
                w.u8(EXTENDIDO);
                w.u8(64);
                w.u64(*heroe);
                objetivo_de_ataque_escribir(&mut w, objetivo);
            }
            Comando::PrepararCaravana { caravana, destino, carga, salir_en, escolta } => {
                w.u8(if escolta.is_some() { 179 } else { 32 });
                w.u64(*caravana);
                w.u64(*destino);
                lineas(&mut w, carga);
                w.opt_i64(*salir_en);
                if let Some((heroe, escuadras)) = escolta {
                    w.u64(*heroe);
                    w.lista_u64(escuadras);
                }
            }
            Comando::CancelarCaravana { caravana } => {
                w.u8(33);
                w.u64(*caravana);
            }
            Comando::MoverCargaAparcada { caravana, recurso, cantidad, cargar } => {
                w.u8(34);
                w.u64(*caravana);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
                w.bool(*cargar);
            }
            Comando::EnviarCaravanaAlOrigen { caravana } => {
                w.u8(35);
                w.u64(*caravana);
            }
            Comando::DarRecursos { asentamiento, recurso, cantidad } => {
                w.u8(37);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::DarSuministro { ejercito, recurso, cantidad } => {
                w.u8(38);
                w.u64(*ejercito);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::AdjuntarCaravana { caravana, ejercito } => {
                w.u8(39);
                w.u64(*caravana);
                w.u64(*ejercito);
            }
            Comando::ComprarEnCampamento { heroe, campamento, recurso, cantidad, pagar_con } => {
                w.u8(if pagar_con.is_some() { 208 } else { 41 });
                w.u64(*heroe);
                w.u32(*campamento);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
                if let Some(pagar_con) = pagar_con {
                    w.u8(*pagar_con as u8);
                }
            }
            Comando::RepostarEnCampamento { heroe, campamento } => {
                w.u8(42);
                w.u64(*heroe);
                w.u32(*campamento);
            }
            Comando::FijarResidencia { heroe, residencia } => {
                w.u8(43);
                w.u64(*heroe);
                residencia_escribir(&mut w, residencia);
            }
            Comando::DarAlmacenPersonal { heroe, recurso, cantidad } => {
                w.u8(44);
                w.u64(*heroe);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::MarcarPueblo { asentamiento, nodo } => {
                w.u8(45);
                w.u64(*asentamiento);
                w.u32(*nodo);
            }
            Comando::EntregarMateriales { ejercito, pueblo } => {
                w.u8(46);
                w.u64(*ejercito);
                w.u64(*pueblo);
            }
            Comando::DestruirPueblo { pueblo } => {
                w.u8(47);
                w.u64(*pueblo);
            }
            Comando::CancelarObraDePueblo { pueblo } => {
                w.u8(237);
                w.u64(*pueblo);
            }
            Comando::ReponerCarro { pueblo } => {
                w.u8(48);
                w.u64(*pueblo);
            }
            Comando::MejorarCarro { pueblo } => {
                w.u8(246);
                w.u64(*pueblo);
            }
            Comando::CrearHeroe { cuenta, campamento, controlador, nombre, clase, aspecto } => {
                w.u8(if nombre.is_some() { 180 } else { 49 });
                w.texto(cuenta);
                w.u32(*campamento);
                w.u8(controlador_a_u8(*controlador));
                if let Some(x) = nombre {
                    w.texto(x);
                }
                w.texto(clase);
                crate::codec_militar::aspecto_escribir(&mut w, aspecto);
            }
            Comando::ReclutarTropa { asentamiento, heroe, tropa } => {
                w.u8(50);
                w.u64(*asentamiento);
                w.u64(*heroe);
                w.u8(tropa_a_u8(*tropa));
            }
            Comando::ReclutarEnCampamento { heroe, tropa, pagar_con } => {
                w.u8(51);
                w.u64(*heroe);
                w.u8(tropa_a_u8(*tropa));
                w.u8(*pagar_con as u8);
            }
            Comando::GuardarLoadout { heroe, loadout, nombre, escuadras, activo } => {
                w.u8(54);
                w.u64(*heroe);
                w.opt_u64(*loadout);
                w.texto(nombre);
                w.lista_u64(escuadras);
                w.u8(activo.map_or(2, u8::from));
            }
            Comando::BorrarLoadout { heroe, loadout } => {
                w.u8(55);
                w.u64(*heroe);
                w.u64(*loadout);
            }
            Comando::RepartirPuntos { heroe, fuerza, destreza, armadura, vitalidad } => {
                w.u8(56);
                w.u64(*heroe);
                [fuerza, destreza, armadura, vitalidad].into_iter().for_each(|&p| w.i64(p));
            }
            Comando::OrdenarEscuadras { heroe, escuadras } => {
                w.u8(57);
                w.u64(*heroe);
                w.lista_u64(escuadras);
            }
            Comando::AsignarGuarnicion { heroe, escuadra } => {
                w.u8(58);
                w.u64(*heroe);
                w.u64(*escuadra);
            }
            Comando::RetirarGuarnicion { heroe, escuadra } => {
                w.u8(59);
                w.u64(*heroe);
                w.u64(*escuadra);
            }
            Comando::PasarAViveres { heroe, cantidad } => {
                w.u8(60);
                w.u64(*heroe);
                w.i64(*cantidad);
            }
            Comando::AsignarEscolta { caravana, heroe, escuadras } => {
                w.u8(61);
                w.u64(*caravana);
                w.u64(*heroe);
                w.lista_u64(escuadras);
            }
            Comando::QuitarEscolta { caravana, heroe, escuadras } => {
                w.u8(62);
                w.u64(*caravana);
                w.u64(*heroe);
                w.bool(escuadras.is_some());
                w.lista_u64(escuadras.as_deref().unwrap_or_default());
            }
            Comando::AnadirMercenarioACaravana { heroe, caravana, mercenario } => {
                w.u8(163);
                w.u64(*heroe);
                w.u64(*caravana);
                w.u64(*mercenario);
            }
            Comando::QuitarMercenarioDeCaravana { heroe, caravana, mercenario } => {
                w.u8(166);
                w.u64(*heroe);
                w.u64(*caravana);
                w.u64(*mercenario);
            }
            Comando::EntrarEnCaravana { heroe, caravana } => {
                w.u8(167);
                w.u64(*heroe);
                w.u64(*caravana);
            }
            Comando::Desconectarse { heroe } => {
                w.u8(63);
                w.u64(*heroe);
            }
            Comando::Conectarse { heroe } => {
                w.u8(64);
                w.u64(*heroe);
            }
            Comando::CerrarSesion { heroe } => {
                w.u8(207);
                w.u64(*heroe);
            }
            Comando::RenombrarCaravana { caravana, nombre } => {
                w.u8(209);
                w.u64(*caravana);
                w.texto(nombre);
            }
            Comando::ReponerCedida { heroe, escuadra } => {
                w.u8(248);
                w.u64(*heroe);
                w.u64(*escuadra);
            }
            Comando::ElegirFormacion { heroe, escuadra, formacion } => {
                w.u8(221);
                w.u64(*heroe);
                w.u64(*escuadra);
                w.texto(formacion);
            }
            Comando::EquiparObjeto { heroe, casilla } => {
                w.u8(222);
                w.u64(*heroe);
                w.u32(*casilla);
            }
            Comando::DesequiparObjeto { heroe, hueco } => {
                w.u8(223);
                w.u64(*heroe);
                w.u8(hueco_a_u8(*hueco));
            }
            Comando::GuardarObjeto { heroe, casilla, cantidad } => {
                w.u8(224);
                w.u64(*heroe);
                w.u32(*casilla);
                w.u32(*cantidad);
            }
            Comando::SacarObjeto { heroe, casilla, cantidad } => {
                w.u8(225);
                w.u64(*heroe);
                w.u32(*casilla);
                w.u32(*cantidad);
            }
            Comando::ComprarObjeto { heroe, objeto } => {
                w.u8(226);
                w.u64(*heroe);
                w.texto(objeto);
            }
            Comando::VenderObjeto { heroe, casilla, cantidad } => {
                w.u8(227);
                w.u64(*heroe);
                w.u32(*casilla);
                w.u32(*cantidad);
            }
            Comando::ForjarObjeto { heroe, objeto } => {
                w.u8(228);
                w.u64(*heroe);
                w.texto(objeto);
            }
            Comando::UsarObjeto { heroe, casilla, escuadra } => {
                w.u8(229);
                w.u64(*heroe);
                w.u32(*casilla);
                w.opt_u64(*escuadra);
            }
            Comando::ConfigurarForja { asentamiento, grupo, abierta, recargo_pct } => {
                w.u8(230);
                w.u64(*asentamiento);
                w.u8(grupo_de_forja_a_u8(*grupo));
                w.bool(*abierta);
                w.u32(*recargo_pct);
            }
            Comando::FijarTecnologias { faccion, tecnologias } => {
                w.u8(65);
                w.u32(*faccion);
                w.u64(tecnologias.len() as u64);
                tecnologias.iter().for_each(|t| w.texto(t));
            }
            Comando::FijarFaccionDeHeroe { heroe, faccion } => {
                w.u8(66);
                w.u64(*heroe);
                w.opt_u64(faccion.map(u64::from));
            }
            Comando::ColocarHeroe { heroe, ubicacion } => {
                w.u8(67);
                w.u64(*heroe);
                ubicacion_escribir(&mut w, ubicacion);
            }
            Comando::HerirHeroe { heroe } => {
                w.u8(68);
                w.u64(*heroe);
            }
            Comando::SalirAlMundo { asentamiento, heroe, escuadras, carga } => {
                w.u8(69);
                w.u64(*asentamiento);
                w.u64(*heroe);
                w.lista_u64(escuadras);
                lineas(&mut w, carga);
            }
            Comando::MovilizarEjercito { asentamiento, heroe, escuadras, carga, politica, caravana_fundacion } => {
                w.u8(70);
                w.u64(*asentamiento);
                w.u64(*heroe);
                w.lista_u64(escuadras);
                lineas(&mut w, carga);
                w.u8(politica_a_u8(*politica));
                w.opt_u64(*caravana_fundacion);
            }
            Comando::SalirDelCampamento { campamento, heroe, escuadras, carga, politica, caravana_fundacion } => {
                w.u8(71);
                w.u32(*campamento);
                w.u64(*heroe);
                w.lista_u64(escuadras);
                lineas(&mut w, carga);
                w.u8(politica_a_u8(*politica));
                w.opt_u64(*caravana_fundacion);
            }
            Comando::EntrarEnAsentamiento { asentamiento, heroe } => {
                w.u8(72);
                w.u64(*asentamiento);
                w.u64(*heroe);
            }
            Comando::SalirDeAsentamiento { asentamiento, heroe } => {
                w.u8(73);
                w.u64(*asentamiento);
                w.u64(*heroe);
            }
            Comando::Guarnecer { asentamiento, heroe } => {
                w.u8(74);
                w.u64(*asentamiento);
                w.u64(*heroe);
            }
            Comando::EntrarEnCampamento { campamento, heroe } => {
                w.u8(75);
                w.u32(*campamento);
                w.u64(*heroe);
            }
            Comando::UnirseAEjercito { asentamiento, heroe, ejercito, escuadras, carga } => {
                w.u8(76);
                w.u64(*asentamiento);
                w.u64(*heroe);
                w.u64(*ejercito);
                w.lista_u64(escuadras);
                lineas(&mut w, carga);
            }
            Comando::UnirseEnCampo { heroe, ejercito } => {
                w.u8(77);
                w.u64(*heroe);
                w.u64(*ejercito);
            }
            Comando::ResponderPeticionDeUnion { heroe, ejercito, solicitante, aceptar } => {
                w.u8(78);
                w.u64(*heroe);
                w.u64(*ejercito);
                w.u64(*solicitante);
                w.bool(*aceptar);
            }
            Comando::ResponderMudanzaAlFundar { heroe, mudarse } => {
                w.u8(EXTENDIDO);
                w.u8(58);
                w.u64(*heroe);
                w.bool(*mudarse);
            }
            Comando::CancelarFundacionPendiente { heroe } => {
                w.u8(EXTENDIDO);
                w.u8(59);
                w.u64(*heroe);
            }
            Comando::SepararseDelEjercito { heroe } => {
                w.u8(79);
                w.u64(*heroe);
            }
            Comando::CederLiderazgo { heroe, sucesor } => {
                w.u8(80);
                w.u64(*heroe);
                w.u64(*sucesor);
            }
            Comando::OrganizarEjercito { heroe, politica } => {
                w.u8(81);
                w.u64(*heroe);
                w.u8(politica_a_u8(*politica));
            }
            Comando::CancelarFormacion { heroe } => {
                w.u8(82);
                w.u64(*heroe);
            }
            Comando::Repostar { heroe, asentamiento } => {
                w.u8(83);
                w.u64(*heroe);
                w.u64(*asentamiento);
            }
            Comando::ConvocarEjercito { heroe, escuadras, carga, politica } => {
                w.u8(84);
                w.u64(*heroe);
                w.lista_u64(escuadras);
                lineas(&mut w, carga);
                w.u8(politica_a_u8(*politica));
            }
            Comando::UnirseAConvocatoria { heroe, convocatoria, escuadras, carga } => {
                w.u8(85);
                w.u64(*heroe);
                w.u64(*convocatoria);
                w.lista_u64(escuadras);
                lineas(&mut w, carga);
            }
            Comando::ResponderPeticionDeConvocatoria { heroe, convocatoria, solicitante, aceptar } => {
                w.u8(86);
                w.u64(*heroe);
                w.u64(*convocatoria);
                w.u64(*solicitante);
                w.bool(*aceptar);
            }
            Comando::CambiarSeleccionDeConvocatoria { heroe, escuadras, carga } => {
                w.u8(87);
                w.u64(*heroe);
                w.lista_u64(escuadras);
                lineas(&mut w, carga);
            }
            Comando::SepararseDeConvocatoria { heroe } => {
                w.u8(88);
                w.u64(*heroe);
            }
            Comando::CancelarConvocatoria { heroe } => {
                w.u8(89);
                w.u64(*heroe);
            }
            Comando::PartirConvocatoria { heroe, caravana_fundacion, caravanas } => {
                w.u8(90);
                w.u64(*heroe);
                w.opt_u64(*caravana_fundacion);
                w.u64(caravanas.len() as u64);
                for (k, carga) in caravanas {
                    w.u64(*k);
                    lineas(&mut w, carga);
                }
            }
            Comando::Perseguir { heroe, objetivo } => {
                w.u8(91);
                w.u64(*heroe);
                objetivo_escribir(&mut w, objetivo);
            }
            Comando::DejarDePerseguir { heroe } => {
                w.u8(92);
                w.u64(*heroe);
            }
            Comando::Inspeccionar { heroe, objetivo } => {
                w.u8(93);
                w.u64(*heroe);
                objetivo_escribir(&mut w, objetivo);
            }
            Comando::FijarRelacion { a, b, relacion } => {
                w.u8(94);
                w.u32(*a);
                w.u32(*b);
                w.bool(relacion.is_some());
                w.u8(relacion.map_or(0, relacion_a_u8));
            }
            Comando::Atacar { heroe, objetivo, declara_guerra } => {
                w.u8(95);
                w.u64(*heroe);
                objetivo_de_ataque_escribir(&mut w, objetivo);
                w.bool(*declara_guerra);
            }
            Comando::ColocarBandidos { posicion, nivel } => {
                w.u8(96);
                w.punto(*posicion);
                w.u8(*nivel);
            }
            Comando::DarEscuadra { heroe, tropa, cantidad } => {
                w.u8(97);
                w.u64(*heroe);
                w.u8(tropa_a_u8(*tropa));
                w.i64(*cantidad);
            }
            Comando::FijarControlador { heroe, controlador } => {
                w.u8(98);
                w.u64(*heroe);
                w.u8(controlador_a_u8(*controlador));
            }
            Comando::UnirseABatalla { heroe, batalla, lado, escuadras } => {
                w.u8(if escuadras.is_empty() { 99 } else { 231 });
                w.u64(*heroe);
                w.u64(*batalla);
                w.u8(match lado {
                    None => 0,
                    Some(Lado::Atacante) => 1,
                    Some(Lado::Defensor) => 2,
                });
                if !escuadras.is_empty() {
                    w.lista_u64(escuadras);
                }
            }
            Comando::CancelarBatalla { heroe, batalla } => {
                w.u8(100);
                w.u64(*heroe);
                w.u64(*batalla);
            }
            Comando::BajarseDeBatalla { heroe, batalla } => {
                w.u8(232);
                w.u64(*heroe);
                w.u64(*batalla);
            }
            Comando::ElegirEscuadrasDeBatalla { heroe, batalla, escuadras } => {
                w.u8(236);
                w.u64(*heroe);
                w.u64(*batalla);
                w.lista_u64(escuadras);
            }
            Comando::DarMonedas { heroe, cantidad } => {
                w.u8(233);
                w.u64(*heroe);
                w.i64(*cantidad);
            }
            Comando::DarFondoMonedas { asentamiento, cantidad } => {
                w.u8(234);
                w.u64(*asentamiento);
                w.i64(*cantidad);
            }
            Comando::ColocarAeda { asentamiento, residente } => {
                w.u8(235);
                w.u64(*asentamiento);
                w.bool(*residente);
            }
            Comando::RegistrarAsignacion { batalla, asignacion } => {
                w.u8(101);
                w.u64(*batalla);
                asignacion_escribir(&mut w, asignacion);
            }
            Comando::ConfirmarInicio { batalla, intento, revision } => {
                w.u8(102);
                w.u64(*batalla);
                w.texto(intento);
                w.u32(*revision);
            }
            Comando::RegistrarTokens { batalla, intento, tokens } => {
                w.u8(103);
                w.u64(*batalla);
                w.texto(intento);
                tokens_escribir(&mut w, tokens);
            }
            Comando::RegistrarSalida { batalla, salida } => {
                w.u8(104);
                w.u64(*batalla);
                salida_escribir(&mut w, salida);
            }
            Comando::AplicarResultado { batalla, resultado } => {
                w.u8(105);
                w.u64(*batalla);
                resultado_escribir(&mut w, resultado);
            }
            Comando::ColocarAvanzada { asentamiento, heroe, posicion } => {
                w.u8(106);
                w.u64(*asentamiento);
                w.u64(*heroe);
                w.punto(*posicion);
            }
            Comando::EntregarMaterialesAAvanzada { ejercito, avanzada } => {
                w.u8(107);
                w.u64(*ejercito);
                w.u64(*avanzada);
            }
            Comando::MejorarAvanzada { heroe, avanzada } => {
                w.u8(108);
                w.u64(*heroe);
                w.u64(*avanzada);
            }
            Comando::RepararAvanzada { heroe, avanzada } => {
                w.u8(109);
                w.u64(*heroe);
                w.u64(*avanzada);
            }
            Comando::DestruirAvanzada { heroe, avanzada } => {
                w.u8(110);
                w.u64(*heroe);
                w.u64(*avanzada);
            }
            Comando::ElegirTropaDeAvanzada { heroe, avanzada, tropa } => {
                w.u8(111);
                w.u64(*heroe);
                w.u64(*avanzada);
                w.u8(tropa_a_u8(*tropa));
            }
            Comando::GuarnecerAvanzada { heroe, avanzada, escuadras } => {
                w.u8(112);
                w.u64(*heroe);
                w.u64(*avanzada);
                w.lista_u64(escuadras);
            }
            Comando::RetirarDeAvanzada { heroe, avanzada, escuadras } => {
                w.u8(113);
                w.u64(*heroe);
                w.u64(*avanzada);
                w.lista_u64(escuadras);
            }
            Comando::RepostarEnAvanzada { heroe, avanzada } => {
                w.u8(114);
                w.u64(*heroe);
                w.u64(*avanzada);
            }
            Comando::DepositarEnAvanzada { ejercito, avanzada, recurso, cantidad } => {
                w.u8(115);
                w.u64(*ejercito);
                w.u64(*avanzada);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::CancelarObraDeAvanzada { heroe, avanzada } => {
                w.u8(116);
                w.u64(*heroe);
                w.u64(*avanzada);
            }
            Comando::EntrarEnPueblo { pueblo, heroe } => {
                w.u8(119);
                w.u64(*pueblo);
                w.u64(*heroe);
            }
            Comando::SalirDePueblo { pueblo, heroe } => {
                w.u8(120);
                w.u64(*pueblo);
                w.u64(*heroe);
            }
            Comando::EntrarEnAvanzada { avanzada, heroe } => {
                w.u8(121);
                w.u64(*avanzada);
                w.u64(*heroe);
            }
            Comando::SalirDeAvanzada { avanzada, heroe } => {
                w.u8(122);
                w.u64(*avanzada);
                w.u64(*heroe);
            }
            Comando::PlantarCerco { heroe, asentamiento, declara_guerra } => {
                w.u8(EXTENDIDO);
                w.u8(90);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.bool(*declara_guerra);
            }
            Comando::LevantarCerco { heroe, cerco } => {
                w.u8(EXTENDIDO);
                w.u8(91);
                w.u64(*heroe);
                w.u64(*cerco);
            }
            Comando::EntrarEnCerco { cerco, heroe } => {
                w.u8(EXTENDIDO);
                w.u8(92);
                w.u64(*cerco);
                w.u64(*heroe);
            }
            Comando::SalirDeCerco { cerco, heroe } => {
                w.u8(EXTENDIDO);
                w.u8(93);
                w.u64(*cerco);
                w.u64(*heroe);
            }
            Comando::GuarnecerCerco { heroe, cerco, escuadras } => {
                w.u8(EXTENDIDO);
                w.u8(94);
                w.u64(*heroe);
                w.u64(*cerco);
                w.lista_u64(escuadras);
            }
            Comando::RetirarDeCerco { heroe, cerco, escuadras } => {
                w.u8(EXTENDIDO);
                w.u8(95);
                w.u64(*heroe);
                w.u64(*cerco);
                w.lista_u64(escuadras);
            }
            Comando::DepositarEnCerco { ejercito, cerco, recurso, cantidad } => {
                w.u8(EXTENDIDO);
                w.u8(96);
                w.u64(*ejercito);
                w.u64(*cerco);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::RepostarEnCerco { heroe, cerco } => {
                w.u8(EXTENDIDO);
                w.u8(97);
                w.u64(*heroe);
                w.u64(*cerco);
            }
            Comando::AmpliarAlmacenDeCerco { heroe, cerco } => {
                w.u8(EXTENDIDO);
                w.u8(103);
                w.u64(*heroe);
                w.u64(*cerco);
            }
            Comando::ArmarEnCerco { heroe, cerco, arma } => {
                w.u8(EXTENDIDO);
                w.u8(104);
                w.u64(*heroe);
                w.u64(*cerco);
                w.u8(*arma as u8);
            }
            Comando::FijarHoraDeAsalto { heroe, faccion, hora } => {
                w.u8(EXTENDIDO);
                w.u8(98);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u8(*hora);
            }
            Comando::ElegirFinDeCerco { heroe, cerco, fin, tributo } => {
                w.u8(EXTENDIDO);
                w.u8(99);
                w.u64(*heroe);
                w.u64(*cerco);
                w.u8(match fin {
                    FinDeAsalto::Quedarsela => 0,
                    FinDeAsalto::Arrasarla => 1,
                    FinDeAsalto::Vasalla => 2,
                });
                w.bool(tributo.is_some());
                if let Some((recurso, cantidad)) = tributo {
                    w.u8(recurso_a_u8(*recurso));
                    w.i64(*cantidad);
                }
            }
            Comando::RepararBrecha { asentamiento, cargo, brecha } => {
                w.u8(EXTENDIDO);
                w.u8(100);
                w.u64(*asentamiento);
                w.u8(cargo_a_u8(*cargo));
                w.u32(*brecha);
            }
            Comando::AbrirAsalto { heroe, asentamiento } => {
                w.u8(EXTENDIDO);
                w.u8(101);
                w.u64(*heroe);
                w.u64(*asentamiento);
            }
            Comando::AjustarHora { desfase } => {
                w.u8(EXTENDIDO);
                w.u8(102);
                w.i64(*desfase);
            }
            Comando::VaciarCarro { heroe } => {
                w.u8(118);
                w.u64(*heroe);
            }
            Comando::VolverABase { heroe } => {
                w.u8(EXTENDIDO);
                w.u8(20);
                w.u64(*heroe);
            }
            Comando::PedirAmistad { heroe, nombre } => {
                w.u8(EXTENDIDO);
                w.u8(73);
                w.u64(*heroe);
                w.texto(nombre);
            }
            Comando::ResponderAmistad { heroe, de, si } => {
                w.u8(EXTENDIDO);
                w.u8(74);
                w.u64(*heroe);
                w.u64(*de);
                w.bool(*si);
            }
            Comando::QuitarAmistad { heroe, otro } => {
                w.u8(EXTENDIDO);
                w.u8(75);
                w.u64(*heroe);
                w.u64(*otro);
            }
            Comando::Bloquear { heroe, nombre } => {
                w.u8(EXTENDIDO);
                w.u8(76);
                w.u64(*heroe);
                w.texto(nombre);
            }
            Comando::Desechar { heroe, caravana, recurso, cantidad } => {
                w.u8(EXTENDIDO);
                w.u8(78);
                w.u64(*heroe);
                w.opt_u64(*caravana);
                w.u8(recurso_a_u8(*recurso));
                w.opt_i64(*cantidad);
            }
            Comando::DescargarCaravana { ejercito, caravana, asentamiento, recurso, cantidad } => {
                w.u8(EXTENDIDO);
                w.u8(80);
                w.u64(*ejercito);
                w.u64(*caravana);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::RecuperarEscolta { caravana, heroe } => {
                w.u8(EXTENDIDO);
                w.u8(82);
                w.u64(*caravana);
                w.u64(*heroe);
            }
            Comando::Desbloquear { heroe, otro } => {
                w.u8(EXTENDIDO);
                w.u8(77);
                w.u64(*heroe);
                w.u64(*otro);
            }
            Comando::AbrirAlijo { heroe, alijo } => {
                w.u8(174);
                w.u64(*heroe);
                w.u32(*alijo);
            }
            Comando::MarcarAldea { asentamiento, punto, cultivo } => {
                w.u8(183);
                w.u64(*asentamiento);
                w.punto(*punto);
                w.u8(*cultivo as u8);
            }
            Comando::MejorarAldea { pueblo } => {
                w.u8(184);
                w.u64(*pueblo);
            }
            Comando::ReclamarRecompensa { heroe, dueno, mision } => {
                w.u8(182);
                w.u64(*heroe);
                crate::misiones::escribir_dueno(&mut w, *dueno);
                w.texto(mision);
            }
            Comando::ColgarEncargo { heroe, dueno, objetivo, cantidad, puestos, plazo, paga, texto } => {
                w.u8(EXTENDIDO);
                w.u8(201);
                w.u64(*heroe);
                escribir_dueno_de_encargo(&mut w, *dueno);
                escribir_objetivo_de_encargo(&mut w, objetivo);
                w.i64(*cantidad);
                w.u32(*puestos);
                w.i64(*plazo);
                escribir_paga(&mut w, *paga);
                w.texto(texto);
            }
            Comando::AceptarEncargo { heroe, encargo } | Comando::DejarEncargo { heroe, encargo } | Comando::RetirarEncargo { heroe, encargo } | Comando::CobrarEncargo { heroe, encargo } => {
                w.u8(EXTENDIDO);
                w.u8(match self.comando {
                    Comando::AceptarEncargo { .. } => 202,
                    Comando::DejarEncargo { .. } => 203,
                    Comando::RetirarEncargo { .. } => 204,
                    _ => 205,
                });
                w.u64(*heroe);
                w.u64(*encargo);
            }
            Comando::PremiarEncargo { heroe, encargo, premio } => {
                w.u8(EXTENDIDO);
                w.u8(206);
                w.u64(*heroe);
                w.u64(*encargo);
                escribir_paga(&mut w, *premio);
            }
            Comando::ElegirRama { heroe, rama } => {
                w.u8(EXTENDIDO);
                w.u8(207);
                w.u64(*heroe);
                w.u8(*rama as u8);
            }
            Comando::SaltarCapitulo { heroe, capitulo } => {
                w.u8(EXTENDIDO);
                w.u8(208);
                w.u64(*heroe);
                w.u8(*capitulo);
            }
            Comando::GuarnecerPueblo { heroe, pueblo, escuadras } | Comando::RetirarDePueblo { heroe, pueblo, escuadras } => {
                w.u8(if matches!(self.comando, Comando::GuarnecerPueblo { .. }) { 188 } else { 189 });
                w.u64(*heroe);
                w.u64(*pueblo);
                w.lista_u64(escuadras);
            }
            Comando::CargarDePueblo { heroe, pueblo, recurso, cantidad } | Comando::DejarEnPueblo { heroe, pueblo, recurso, cantidad } => {
                w.u8(if matches!(self.comando, Comando::CargarDePueblo { .. }) { 190 } else { 191 });
                w.u64(*heroe);
                w.u64(*pueblo);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::CargarDePlaza { heroe, asentamiento, recurso, cantidad } | Comando::DejarEnPlaza { heroe, asentamiento, recurso, cantidad } => {
                w.u8(if matches!(self.comando, Comando::CargarDePlaza { .. }) { 192 } else { 193 });
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::CerrarAlmacenACiudadanos { asentamiento, cerrado } => {
                w.u8(194);
                w.u64(*asentamiento);
                w.bool(*cerrado);
            }
            Comando::CerrarReclutamientoACiudadanos { asentamiento, cerrado } => {
                w.u8(218);
                w.u64(*asentamiento);
                w.bool(*cerrado);
            }
            Comando::PausarConsumo { asentamiento, recurso, pausado } => {
                w.u8(219);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.bool(*pausado);
            }
            Comando::ElegirPoliticaAlimentaria { asentamiento, politica } => {
                w.u8(255);
                w.u64(*asentamiento);
                w.u8(*politica as u8);
            }
            Comando::CelebrarFiesta { asentamiento, fiesta } => {
                w.u8(EXTENDIDO);
                w.u8(65);
                w.u64(*asentamiento);
                w.u8(*fiesta as u8);
            }
            Comando::SofocarLevantamiento { heroe, asentamiento } => {
                w.u8(EXTENDIDO);
                w.u8(79);
                w.u64(*heroe);
                w.u64(*asentamiento);
            }
            Comando::ComprarCabezas { asentamiento, pueblo, cantidad } => {
                w.u8(EXTENDIDO);
                w.u8(83);
                w.u64(*asentamiento);
                w.u64(*pueblo);
                w.i64(*cantidad);
            }
            Comando::InvitarAGrupo { heroe, nombre } => {
                w.u8(EXTENDIDO);
                w.u8(66);
                w.u64(*heroe);
                w.texto(nombre);
            }
            Comando::ResponderInvitacionGrupo { heroe, grupo, si } => {
                w.u8(EXTENDIDO);
                w.u8(67);
                w.u64(*heroe);
                w.u64(*grupo);
                w.bool(*si);
            }
            Comando::PedirEntrarEnGrupo { heroe, nombre } => {
                w.u8(EXTENDIDO);
                w.u8(68);
                w.u64(*heroe);
                w.texto(nombre);
            }
            Comando::ResponderSolicitudGrupo { heroe, solicitante, si } => {
                w.u8(EXTENDIDO);
                w.u8(69);
                w.u64(*heroe);
                w.u64(*solicitante);
                w.bool(*si);
            }
            Comando::AscenderRecluta { heroe, faccion, recluta } => {
                w.u8(EXTENDIDO);
                w.u8(190);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u64(*recluta);
            }
            Comando::ExpulsarDeFaccion { heroe, faccion, expulsado } => {
                w.u8(EXTENDIDO);
                w.u8(191);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u64(*expulsado);
            }
            Comando::FijarPuertaDeFaccion { heroe, faccion, puerta } => {
                w.u8(EXTENDIDO);
                w.u8(192);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u8(crate::codec_politica::admision_a_u8(*puerta));
            }
            Comando::FijarBuscaDeFaccion { heroe, faccion, texto } => {
                w.u8(EXTENDIDO);
                w.u8(193);
                w.u64(*heroe);
                w.u32(*faccion);
                w.texto(texto);
            }
            Comando::SalirDelGrupo { heroe } => {
                w.u8(EXTENDIDO);
                w.u8(70);
                w.u64(*heroe);
            }
            Comando::ExpulsarDelGrupo { heroe, miembro } => {
                w.u8(EXTENDIDO);
                w.u8(71);
                w.u64(*heroe);
                w.u64(*miembro);
            }
            Comando::PasarMandoDelGrupo { heroe, miembro } => {
                w.u8(EXTENDIDO);
                w.u8(72);
                w.u64(*heroe);
                w.u64(*miembro);
            }
            Comando::ComprarRumor { heroe, origen, tipo } => {
                w.u8(220);
                w.u64(*heroe);
                origen_escribir(&mut w, *origen);
                w.u8(*tipo as u8);
            }
            Comando::EncargarCaravana { caravana, destino, modo, salir_en, en_origen, en_destino, mas } => {
                w.u8(195);
                w.u64(*caravana);
                w.u64(*destino);
                w.u8(modo_a_u8(*modo));
                w.opt_i64(*salir_en);
                parada_escribir(&mut w, en_origen);
                parada_escribir(&mut w, en_destino);
                mas_escribir(&mut w, mas);
            }
            Comando::CambiarEncargo { caravana, destino, salir_en, en_origen, en_destino, mas } => {
                w.u8(196);
                w.u64(*caravana);
                w.u64(*destino);
                w.opt_i64(*salir_en);
                parada_escribir(&mut w, en_origen);
                parada_escribir(&mut w, en_destino);
                mas_escribir(&mut w, mas);
            }
            Comando::CancelarEncargo { caravana } => {
                w.u8(197);
                w.u64(*caravana);
            }
            Comando::DetenerEncargo { caravana } => {
                w.u8(212);
                w.u64(*caravana);
            }
            Comando::ContratarMercenario { heroe, mercenario, trabajo, plazo, residencia, pagar_con } => {
                w.u8(if pagar_con.is_some() { 210 } else { 200 });
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u8(codec_contratos::trabajo_a_u8(*trabajo));
                w.opt_u64(plazo.map(u64::from));
                w.opt_u64(*residencia);
                if let Some(pagar_con) = pagar_con {
                    w.u8(*pagar_con as u8);
                }
            }
            Comando::ProrrogarContrato { heroe, mercenario, plazo, pagar_con } => {
                w.u8(if pagar_con.is_some() { 211 } else { 201 });
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u8(*plazo);
                if let Some(pagar_con) = pagar_con {
                    w.u8(*pagar_con as u8);
                }
            }
            Comando::OrdenarMercenario { heroe, mercenarios, tipo, objetivo } => {
                w.u8(202);
                w.u64(*heroe);
                w.lista_u64(mercenarios);
                w.u8(codec_contratos::tipo_orden_a_u8(*tipo));
                codec_contratos::objetivo_escribir(&mut w, objetivo);
            }
            Comando::TerminarOrdenMercenario { heroe, mercenarios } => {
                w.u8(EXTENDIDO);
                w.u8(60);
                w.u64(*heroe);
                w.lista_u64(mercenarios);
            }
            Comando::PriorizarSequito { heroe, mercenarios } => {
                w.u8(239);
                w.u64(*heroe);
                w.lista_u64(mercenarios);
            }
            Comando::MudarMercenario { heroe, mercenario, plaza } => {
                w.u8(203);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u64(*plaza);
            }
            Comando::DespedirMercenario { heroe, mercenario } => {
                w.u8(204);
                w.u64(*heroe);
                w.u64(*mercenario);
            }
            Comando::ValorarMercenario { heroe, mercenario, buena } => {
                w.u8(205);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.bool(*buena);
            }
            Comando::ElegirPremioDeTropa { heroe, mercenario, tropa } => {
                w.u8(243);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u8(tropa_a_u8(*tropa));
            }
            Comando::ProponerCesion { heroe, mercenario, a } => {
                w.u8(240);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u64(*a);
            }
            Comando::ResponderCesion { heroe, mercenario, acepta } => {
                w.u8(241);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.bool(*acepta);
            }
            Comando::AcabarCesion { heroe, mercenario } => {
                w.u8(242);
                w.u64(*heroe);
                w.u64(*mercenario);
            }
            Comando::Juramentar { heroe, mercenario, pagar_con } => {
                w.u8(244);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.bool(pagar_con.is_some());
                if let Some(pagar_con) = pagar_con {
                    w.u8(*pagar_con as u8);
                }
            }
            Comando::ReponerMercenario { heroe, mercenario, escuadra } => {
                w.u8(247);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.bool(escuadra.is_some());
                if let Some(escuadra) = escuadra {
                    w.u64(*escuadra);
                }
            }
            Comando::ConfigurarRenovacion { heroe, mercenario, plazo } => {
                w.u8(245);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.bool(plazo.is_some());
                if let Some(dias) = plazo {
                    w.u8(*dias);
                }
            }
            Comando::EquiparAMercenario { heroe, mercenario, casilla } => {
                w.u8(250);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u32(*casilla);
            }
            Comando::FijarLoadoutDeMercenario { heroe, mercenario, escuadras } => {
                w.u8(251);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.lista_u64(escuadras);
            }
            Comando::SoltarEquipoDeMercenario { heroe, mercenario, hueco } => {
                w.u8(252);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u8(hueco_a_u8(*hueco));
            }
            Comando::SoltarLoadoutDeMercenario { heroe, mercenario } => {
                w.u8(253);
                w.u64(*heroe);
                w.u64(*mercenario);
            }
            Comando::RecogerDeLaConsigna { heroe, casilla } => {
                w.u8(254);
                w.u64(*heroe);
                w.u32(*casilla);
            }
            Comando::AnadirAlEjercito { heroe, mercenario } => {
                w.u8(161);
                w.u64(*heroe);
                w.u64(*mercenario);
            }
            Comando::QuitarDelEjercito { heroe, mercenario } => {
                w.u8(162);
                w.u64(*heroe);
                w.u64(*mercenario);
            }
            Comando::ElegirPiezaDeMercenario { heroe, mercenario, hueco } => {
                w.u8(164);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u8(hueco_a_u8(*hueco));
            }
            Comando::RepartirPuntosDeMercenario { heroe, mercenario, fuerza, destreza, armadura, vitalidad } => {
                w.u8(165);
                w.u64(*heroe);
                w.u64(*mercenario);
                [fuerza, destreza, armadura, vitalidad].into_iter().for_each(|&p| w.i64(p));
            }
            Comando::AdoptarTecnologia { heroe, faccion, tecnologia } => {
                w.u8(175);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u8(*tecnologia);
            }
            Comando::ComprarTecnologiaAeda { heroe, asentamiento, tecnologia } => {
                w.u8(176);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u8(*tecnologia);
            }
            Comando::EmpezarEpica { heroe, asentamiento, aeda, tecnologia } => {
                w.u8(177);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u32(*aeda);
                w.u8(*tecnologia);
            }
            Comando::AbandonarEpica { heroe, asentamiento, aeda } => {
                w.u8(178);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u32(*aeda);
            }
            Comando::ComprometerRecinto { asentamiento, cargo, nivel } => {
                w.u8(123);
                w.u64(*asentamiento);
                w.u8(cargo_a_u8(*cargo));
                w.u8(*nivel);
            }
            Comando::MejorarRecinto { asentamiento, cargo, recinto } => {
                w.u8(124);
                w.u64(*asentamiento);
                w.u8(cargo_a_u8(*cargo));
                w.u32(*recinto);
            }
            Comando::AbandonarRecinto { asentamiento, recinto } => {
                w.u8(125);
                w.u64(*asentamiento);
                w.u32(*recinto);
            }
            Comando::ComprarMirada { heroe, origen, centro } => {
                w.u8(126);
                w.u64(*heroe);
                origen_escribir(&mut w, *origen);
                w.punto(*centro);
            }
            Comando::ComprarInformePlaza { heroe, origen, asentamiento } => {
                w.u8(127);
                w.u64(*heroe);
                origen_escribir(&mut w, *origen);
                w.u64(*asentamiento);
            }
            Comando::ComprarInformeRegion { heroe, asentamiento, tipo } => {
                w.u8(215);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u8(*tipo as u8);
            }
            Comando::TomarOrdenADistancia { asentamiento, orden, cantidad } => {
                w.u8(216);
                w.u64(*asentamiento);
                w.u64(*orden);
                w.i64(*cantidad);
            }
            Comando::GuardarEnAlmacenPersonal { heroe, recurso, cantidad } | Comando::SacarDelAlmacenPersonal { heroe, recurso, cantidad } => {
                w.u8(if matches!(self.comando, Comando::GuardarEnAlmacenPersonal { .. }) { 138 } else { 139 });
                w.u64(*heroe);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::CargarCaravana { ejercito, caravana, asentamiento, recurso, cantidad } => {
                w.u8(140);
                w.u64(*ejercito);
                w.u64(*caravana);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::ReclamarCaravana { heroe, caravana, politica } => {
                w.u8(141);
                w.u64(*heroe);
                w.u64(*caravana);
                w.u8(politica_a_u8(*politica));
            }
            Comando::SoltarCaravana { ejercito, caravana, heroe } => {
                w.u8(142);
                w.u64(*ejercito);
                w.u64(*caravana);
                w.u64(*heroe);
            }
            Comando::LlamarCaravanaACasa { heroe, caravana } => {
                w.u8(EXTENDIDO);
                w.u8(56);
                w.u64(*heroe);
                w.u64(*caravana);
            }
            Comando::ResponderLlamadaDeCaravana { heroe, caravana, entregar } => {
                w.u8(EXTENDIDO);
                w.u8(57);
                w.u64(*heroe);
                w.u64(*caravana);
                w.bool(*entregar);
            }
            Comando::CrearFaccion { heroe, nombre, sigilo } => {
                w.u8(128);
                w.u64(*heroe);
                w.texto(nombre);
                w.bool(sigilo.is_some());
                if let Some(s) = sigilo {
                    sigilo_escribir(&mut w, s);
                }
            }
            Comando::SolicitarIngreso { heroe, faccion } => {
                w.u8(129);
                w.u64(*heroe);
                w.u32(*faccion);
            }
            Comando::CancelarSolicitud { heroe, faccion } => {
                w.u8(238);
                w.u64(*heroe);
                w.u32(*faccion);
            }
            Comando::ResponderSolicitud { heroe, faccion, solicitante, aceptar } => {
                w.u8(130);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u64(*solicitante);
                w.bool(*aceptar);
            }
            Comando::DejarFaccion { heroe } => {
                w.u8(131);
                w.u64(*heroe);
            }
            Comando::AsignarRey { heroe, faccion, designado } => {
                w.u8(132);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u64(*designado);
            }
            Comando::AsignarEmbajador { heroe, faccion, designado } => {
                w.u8(133);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u64(*designado);
            }
            Comando::CambiarResidencia { heroe, asentamiento } => {
                w.u8(134);
                w.u64(*heroe);
                w.u64(*asentamiento);
            }
            Comando::ResidirEnCampamento { heroe, campamento } => {
                w.u8(135);
                w.u64(*heroe);
                w.u32(*campamento);
            }
            Comando::DejarResidencia { heroe } => {
                w.u8(136);
                w.u64(*heroe);
            }
            Comando::DesignarCapital { heroe, faccion, asentamiento } => {
                w.u8(137);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u64(*asentamiento);
            }
            Comando::RenombrarAsentamiento { heroe, asentamiento, nombre } => {
                w.u8(143);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.texto(nombre);
            }
            Comando::RenombrarPueblo { heroe, pueblo, nombre } => {
                w.u8(249);
                w.u64(*heroe);
                w.u64(*pueblo);
                w.texto(nombre);
            }
            Comando::ProponerRelacion { heroe, a, b, vasallaje, tributo } => {
                w.u8(144);
                w.u64(*heroe);
                w.u32(*a);
                w.u32(*b);
                w.bool(*vasallaje);
                w.bool(tributo.is_some());
                if let Some((r, n)) = tributo {
                    w.u8(recurso_a_u8(*r));
                    w.i64(*n);
                }
            }
            Comando::ResponderRelacion { heroe, propuesta, aceptar } => {
                w.u8(145);
                w.u64(*heroe);
                w.u64(*propuesta);
                w.bool(*aceptar);
            }
            Comando::RetirarRelacion { heroe, propuesta } => {
                w.u8(146);
                w.u64(*heroe);
                w.u64(*propuesta);
            }
            Comando::DeclararGuerra { heroe, a, b } => {
                w.u8(147);
                w.u64(*heroe);
                w.u32(*a);
                w.u32(*b);
            }
            Comando::ProponerPaz { heroe, relacion, faccion } => {
                w.u8(148);
                w.u64(*heroe);
                w.u64(*relacion);
                w.u32(*faccion);
            }
            Comando::RomperRelacion { heroe, relacion, iniciador } => {
                w.u8(149);
                w.u64(*heroe);
                w.u64(*relacion);
                w.u32(*iniciador);
            }
            Comando::ProponerAcuerdoComercial { heroe, a, b } => {
                w.u8(EXTENDIDO);
                w.u8(10);
                w.u64(*heroe);
                w.u32(*a);
                w.u32(*b);
            }
            Comando::RomperAcuerdoComercial { heroe, a, b } => {
                w.u8(EXTENDIDO);
                w.u8(11);
                w.u64(*heroe);
                w.u32(*a);
                w.u32(*b);
            }
            Comando::FijarMisionesUnicas { catalogo } => {
                w.u8(EXTENDIDO);
                w.u8(40);
                w.texto(catalogo);
            }
            Comando::RebelionVasallo { heroe, relacion } => {
                w.u8(150);
                w.u64(*heroe);
                w.u64(*relacion);
            }
            Comando::AdmitirOtrasFacciones { heroe, faccion, admitir } => {
                w.u8(151);
                w.u64(*heroe);
                w.u32(*faccion);
                w.bool(*admitir);
            }
            Comando::AlternarReabastecerAliados { asentamiento, permitido } => {
                w.u8(152);
                w.u64(*asentamiento);
                w.bool(*permitido);
            }
            Comando::AportarARefundacion { heroe, recurso, cantidad, lado } | Comando::RetirarDeRefundacion { heroe, recurso, cantidad, lado } => {
                w.u8(if matches!(self.comando, Comando::AportarARefundacion { .. }) { 153 } else { 154 });
                w.u64(*heroe);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
                w.u8(lado_a_u8(*lado));
            }
            Comando::ComprarCaravanaDeRefundacion { heroe } => {
                w.u8(155);
                w.u64(*heroe);
            }
            Comando::LanzarCaravanaFundacion { heroe, asentamiento } => {
                w.u8(156);
                w.u64(*heroe);
                w.u64(*asentamiento);
            }
            Comando::DesarmarCaravanaFundacion { heroe, caravana } => {
                w.u8(157);
                w.u64(*heroe);
                w.u64(*caravana);
            }
            Comando::AsignarCargoLocal { heroe, asentamiento, cargo, designado } => {
                w.u8(158);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u8(cargo_a_u8(*cargo));
                w.u64(*designado);
            }
            Comando::FijarPuerta { heroe, asentamiento, cerrada_a } => {
                w.u8(159);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u8(cerrada_a.bits());
            }
            Comando::VetarJugador { heroe, asentamiento, vetado, vetar } => {
                w.u8(160);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u64(*vetado);
                w.bool(*vetar);
            }
            Comando::ProponerAnexion { heroe, absorbente, absorbida } => {
                w.u8(168);
                w.u64(*heroe);
                w.u32(*absorbente);
                w.u32(*absorbida);
            }
            Comando::ResponderAnexion { heroe, propuesta, aceptar } | Comando::ResponderFusion { heroe, propuesta, aceptar } => {
                w.u8(if matches!(self.comando, Comando::ResponderAnexion { .. }) { 169 } else { 172 });
                w.u64(*heroe);
                w.u64(*propuesta);
                w.bool(*aceptar);
            }
            Comando::RetirarAnexion { heroe, propuesta } | Comando::RetirarFusion { heroe, propuesta } => {
                w.u8(if matches!(self.comando, Comando::RetirarAnexion { .. }) { 170 } else { 173 });
                w.u64(*heroe);
                w.u64(*propuesta);
            }
            Comando::ProponerFusion { heroe, a, b, nombre, rey } => {
                w.u8(171);
                w.u64(*heroe);
                w.u32(*a);
                w.u32(*b);
                w.texto(nombre);
                w.u64(*rey);
            }
        }
        w.0
    }

    pub(crate) fn decodificar(bytes: &[u8]) -> Result<Peticion, ErrorFormato> {
        let mut r = Lector::nuevo(bytes);
        let (actor, admin, peticion_id, version_esperada) = (r.texto()?, r.bool()?, r.texto()?, r.opt_u64()?);
        let codigo = r.u8()?;
        let comando = match codigo {
            1 => Comando::CrearEjercito { cuenta: r.texto()?, faccion: r.u32()?, posicion: r.punto()?, velocidad: r.i64()?, viveres: r.i64()? },
            2 => Comando::MarcharA { ejercito: r.u64()?, destino: r.punto()? },
            3 => Comando::Estacionar { ejercito: r.u64()? },
            4 => Comando::Reloj(match r.u8()? {
                0 => AccionReloj::Pausar,
                1 => AccionReloj::Reanudar,
                2 => AccionReloj::FijarFactor(r.u32()?),
                3 => AccionReloj::AvanzarHasta(r.i64()?),
                _ => return Err(ErrorFormato("acción de reloj desconocida")),
            }),
            5 => Comando::FijarNivelFaccion { faccion: r.u32()?, nivel: r.u32()? },
            6 => Comando::DarCaravanaFundacion { ejercito: r.u64()? },
            7 => Comando::Fundar { ejercito: r.u64()?, calle: calle_leer(&mut r)? },
            8 => Comando::FijarNivelAsentamiento { asentamiento: r.u64()?, nivel: r.u32()? },
            9 => Comando::AgrandarZona { asentamiento: r.u64()? },
            10 => Comando::ReclamarParcela { asentamiento: r.u64()? },
            11 => Comando::SoltarParcela { asentamiento: r.u64()?, parcela: r.u32()? },
            12 => Comando::AnadirEdificio { asentamiento: r.u64()?, tipo: tipo_de_u8(r.u8()?)? },
            13 => Comando::QuitarDeCola { asentamiento: r.u64()?, edificio: r.u32()? },
            14 => Comando::MoverEnCola { asentamiento: r.u64()?, edificio: r.u32()?, arriba: r.bool()? },
            15 => Comando::MejorarEdificio { asentamiento: r.u64()?, edificio: r.u32()? },
            16 => Comando::AlternarAutoConstruccion { asentamiento: r.u64()?, pausada: r.bool()? },
            17 => Comando::AlternarReceta { asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, pausada: r.bool()? },
            18 => Comando::CalibrarReserva { asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, valor: r.i64()? },
            19 => Comando::SolicitarAscenso { asentamiento: r.u64()? },
            24 => Comando::ColocarOrdenMercado { asentamiento: r.u64()?, venta: r.bool()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, precio: r.opt_i64()?, a_cambio: r.bool()?, duracion: r.opt_i64()? },
            25 => Comando::CancelarOrdenMercado { orden: r.u64()? },
            26 => Comando::ComerciarEnPlaza { ejercito: r.u64()?, orden: r.u64()?, cantidad: r.i64()? },
            27 => Comando::CrearCaravana { asentamiento: r.u64()? },
            28 => Comando::AnadirCarro { caravana: r.u64()?, tipo: tipo_carro_de_u8(r.u8()?)? },
            29 => Comando::AnadirAnimal { caravana: r.u64()?, carro: r.u32()?, animal: animal_de_u8(r.u8()?)? },
            30 => Comando::MoverCarro { de: r.u64()?, a: r.u64()?, carro: r.u32()? },
            32 => Comando::PrepararCaravana { caravana: r.u64()?, destino: r.u64()?, carga: leer_lineas(&mut r)?, salir_en: r.opt_i64()?, escolta: None },
            33 => Comando::CancelarCaravana { caravana: r.u64()? },
            34 => Comando::MoverCargaAparcada { caravana: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, cargar: r.bool()? },
            35 => Comando::EnviarCaravanaAlOrigen { caravana: r.u64()? },
            37 => Comando::DarRecursos { asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            38 => Comando::DarSuministro { ejercito: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            39 => Comando::AdjuntarCaravana { caravana: r.u64()?, ejercito: r.u64()? },
            40 => return Err(ErrorFormato("comando retirado: el 40 era `AparcarCaravana`, que hace `SoltarCaravana` (2026-12-02)")),
            41 => Comando::ComprarEnCampamento { heroe: r.u64()?, campamento: r.u32()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, pagar_con: None },
            42 => Comando::RepostarEnCampamento { heroe: r.u64()?, campamento: r.u32()? },
            43 => Comando::FijarResidencia { heroe: r.u64()?, residencia: residencia_leer(&mut r)? },
            44 => Comando::DarAlmacenPersonal { heroe: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            45 => Comando::MarcarPueblo { asentamiento: r.u64()?, nodo: r.u32()? },
            46 => Comando::EntregarMateriales { ejercito: r.u64()?, pueblo: r.u64()? },
            47 => Comando::DestruirPueblo { pueblo: r.u64()? },
            237 => Comando::CancelarObraDePueblo { pueblo: r.u64()? },
            48 => Comando::ReponerCarro { pueblo: r.u64()? },
            246 => Comando::MejorarCarro { pueblo: r.u64()? },
            49 => Comando::CrearHeroe { cuenta: r.texto()?, campamento: r.u32()?, controlador: controlador_de_u8(r.u8()?)?, nombre: None, clase: r.texto()?, aspecto: crate::codec_militar::aspecto_leer(&mut r)? },
            50 => Comando::ReclutarTropa { asentamiento: r.u64()?, heroe: r.u64()?, tropa: tropa_de_u8(r.u8()?)? },
            51 => Comando::ReclutarEnCampamento { heroe: r.u64()?, tropa: tropa_de_u8(r.u8()?)?, pagar_con: pagar_con_de_u8(r.u8()?)? },
            52 | 53 => return Err(ErrorFormato("comando retirado: el 52 y el 53 eran `PedirPrestamo` y `ReponerPrestamo`; el héroe nace con sus levas y las repone reclutando (2026-12-16)")),
            54 => Comando::GuardarLoadout {
                heroe: r.u64()?,
                loadout: r.opt_u64()?,
                nombre: r.texto()?,
                escuadras: r.lista_u64()?,
                activo: match r.u8()? {
                    0 => Some(false),
                    1 => Some(true),
                    2 => None,
                    _ => return Err(ErrorFormato("valor de «activo» desconocido")),
                },
            },
            55 => Comando::BorrarLoadout { heroe: r.u64()?, loadout: r.u64()? },
            56 => Comando::RepartirPuntos { heroe: r.u64()?, fuerza: r.i64()?, destreza: r.i64()?, armadura: r.i64()?, vitalidad: r.i64()? },
            57 => Comando::OrdenarEscuadras { heroe: r.u64()?, escuadras: r.lista_u64()? },
            58 => Comando::AsignarGuarnicion { heroe: r.u64()?, escuadra: r.u64()? },
            59 => Comando::RetirarGuarnicion { heroe: r.u64()?, escuadra: r.u64()? },
            60 => Comando::PasarAViveres { heroe: r.u64()?, cantidad: r.i64()? },
            61 => Comando::AsignarEscolta { caravana: r.u64()?, heroe: r.u64()?, escuadras: r.lista_u64()? },
            62 => {
                let (caravana, heroe, con_ids) = (r.u64()?, r.u64()?, r.bool()?);
                let ids = r.lista_u64()?;
                Comando::QuitarEscolta { caravana, heroe, escuadras: con_ids.then_some(ids) }
            }
            163 => Comando::AnadirMercenarioACaravana { heroe: r.u64()?, caravana: r.u64()?, mercenario: r.u64()? },
            166 => Comando::QuitarMercenarioDeCaravana { heroe: r.u64()?, caravana: r.u64()?, mercenario: r.u64()? },
            167 => Comando::EntrarEnCaravana { heroe: r.u64()?, caravana: r.u64()? },
            63 => Comando::Desconectarse { heroe: r.u64()? },
            64 => Comando::Conectarse { heroe: r.u64()? },
            65 => Comando::FijarTecnologias { faccion: r.u32()?, tecnologias: (0..r.cuenta()?).map(|_| r.texto()).collect::<Result<_, _>>()? },
            66 => Comando::FijarFaccionDeHeroe {
                heroe: r.u64()?,
                faccion: r.opt_u64()?.map(u32::try_from).transpose().map_err(|_| ErrorFormato("Facción fuera de rango"))?,
            },
            67 => Comando::ColocarHeroe { heroe: r.u64()?, ubicacion: ubicacion_leer(&mut r)? },
            68 => Comando::HerirHeroe { heroe: r.u64()? },
            69 => Comando::SalirAlMundo { asentamiento: r.u64()?, heroe: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)? },
            70 => Comando::MovilizarEjercito { asentamiento: r.u64()?, heroe: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)?, politica: politica_de_u8(r.u8()?)?, caravana_fundacion: r.opt_u64()? },
            71 => Comando::SalirDelCampamento { campamento: r.u32()?, heroe: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)?, politica: politica_de_u8(r.u8()?)?, caravana_fundacion: r.opt_u64()? },
            72 => Comando::EntrarEnAsentamiento { asentamiento: r.u64()?, heroe: r.u64()? },
            73 => Comando::SalirDeAsentamiento { asentamiento: r.u64()?, heroe: r.u64()? },
            74 => Comando::Guarnecer { asentamiento: r.u64()?, heroe: r.u64()? },
            75 => Comando::EntrarEnCampamento { campamento: r.u32()?, heroe: r.u64()? },
            76 => Comando::UnirseAEjercito { asentamiento: r.u64()?, heroe: r.u64()?, ejercito: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)? },
            77 => Comando::UnirseEnCampo { heroe: r.u64()?, ejercito: r.u64()? },
            78 => Comando::ResponderPeticionDeUnion { heroe: r.u64()?, ejercito: r.u64()?, solicitante: r.u64()?, aceptar: r.bool()? },
            79 => Comando::SepararseDelEjercito { heroe: r.u64()? },
            80 => Comando::CederLiderazgo { heroe: r.u64()?, sucesor: r.u64()? },
            81 => Comando::OrganizarEjercito { heroe: r.u64()?, politica: politica_de_u8(r.u8()?)? },
            82 => Comando::CancelarFormacion { heroe: r.u64()? },
            83 => Comando::Repostar { heroe: r.u64()?, asentamiento: r.u64()? },
            84 => Comando::ConvocarEjercito { heroe: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)?, politica: politica_de_u8(r.u8()?)? },
            85 => Comando::UnirseAConvocatoria { heroe: r.u64()?, convocatoria: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)? },
            86 => Comando::ResponderPeticionDeConvocatoria { heroe: r.u64()?, convocatoria: r.u64()?, solicitante: r.u64()?, aceptar: r.bool()? },
            87 => Comando::CambiarSeleccionDeConvocatoria { heroe: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)? },
            88 => Comando::SepararseDeConvocatoria { heroe: r.u64()? },
            89 => Comando::CancelarConvocatoria { heroe: r.u64()? },
            90 => Comando::PartirConvocatoria { heroe: r.u64()?, caravana_fundacion: r.opt_u64()?, caravanas: (0..r.cuenta()?).map(|_| Ok((r.u64()?, leer_lineas(&mut r)?))).collect::<Result<_, ErrorFormato>>()? },
            91 => Comando::Perseguir { heroe: r.u64()?, objetivo: objetivo_leer(&mut r)? },
            92 => Comando::DejarDePerseguir { heroe: r.u64()? },
            93 => Comando::Inspeccionar { heroe: r.u64()?, objetivo: objetivo_leer(&mut r)? },
            94 => {
                let (a, b, hay, relacion) = (r.u32()?, r.u32()?, r.bool()?, relacion_de_u8(r.u8()?)?);
                Comando::FijarRelacion { a, b, relacion: hay.then_some(relacion) }
            }
            95 => Comando::Atacar { heroe: r.u64()?, objetivo: objetivo_de_ataque_leer(&mut r)?, declara_guerra: r.bool()? },
            96 => Comando::ColocarBandidos { posicion: r.punto()?, nivel: r.u8()? },
            97 => Comando::DarEscuadra { heroe: r.u64()?, tropa: tropa_de_u8(r.u8()?)?, cantidad: r.i64()? },
            98 => Comando::FijarControlador { heroe: r.u64()?, controlador: controlador_de_u8(r.u8()?)? },
            n @ (99 | 231) => Comando::UnirseABatalla {
                heroe: r.u64()?,
                batalla: r.u64()?,
                lado: match r.u8()? {
                    0 => None,
                    1 => Some(Lado::Atacante),
                    2 => Some(Lado::Defensor),
                    _ => return Err(ErrorFormato("lado de batalla desconocido")),
                },
                escuadras: if n == 231 { r.lista_u64()? } else { Vec::new() },
            },
            100 => Comando::CancelarBatalla { heroe: r.u64()?, batalla: r.u64()? },
            101 => Comando::RegistrarAsignacion { batalla: r.u64()?, asignacion: asignacion_leer(&mut r)? },
            102 => Comando::ConfirmarInicio { batalla: r.u64()?, intento: r.texto()?, revision: r.u32()? },
            103 => Comando::RegistrarTokens { batalla: r.u64()?, intento: r.texto()?, tokens: tokens_leer(&mut r)? },
            104 => Comando::RegistrarSalida { batalla: r.u64()?, salida: salida_leer(&mut r)? },
            105 => Comando::AplicarResultado { batalla: r.u64()?, resultado: resultado_leer(&mut r)? },
            106 => Comando::ColocarAvanzada { asentamiento: r.u64()?, heroe: r.u64()?, posicion: r.punto()? },
            107 => Comando::EntregarMaterialesAAvanzada { ejercito: r.u64()?, avanzada: r.u64()? },
            108 => Comando::MejorarAvanzada { heroe: r.u64()?, avanzada: r.u64()? },
            109 => Comando::RepararAvanzada { heroe: r.u64()?, avanzada: r.u64()? },
            110 => Comando::DestruirAvanzada { heroe: r.u64()?, avanzada: r.u64()? },
            111 => Comando::ElegirTropaDeAvanzada { heroe: r.u64()?, avanzada: r.u64()?, tropa: tropa_de_u8(r.u8()?)? },
            112 => Comando::GuarnecerAvanzada { heroe: r.u64()?, avanzada: r.u64()?, escuadras: r.lista_u64()? },
            113 => Comando::RetirarDeAvanzada { heroe: r.u64()?, avanzada: r.u64()?, escuadras: r.lista_u64()? },
            114 => Comando::RepostarEnAvanzada { heroe: r.u64()?, avanzada: r.u64()? },
            115 => Comando::DepositarEnAvanzada { ejercito: r.u64()?, avanzada: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            116 => Comando::CancelarObraDeAvanzada { heroe: r.u64()?, avanzada: r.u64()? },
            117 => return Err(ErrorFormato("comando retirado: el 117 era `FijarAcceso`, el alias de `FijarPuerta` (5E-12, retirado en 5H)")),
            118 => Comando::VaciarCarro { heroe: r.u64()? },
            119 => Comando::EntrarEnPueblo { pueblo: r.u64()?, heroe: r.u64()? },
            120 => Comando::SalirDePueblo { pueblo: r.u64()?, heroe: r.u64()? },
            121 => Comando::EntrarEnAvanzada { avanzada: r.u64()?, heroe: r.u64()? },
            122 => Comando::SalirDeAvanzada { avanzada: r.u64()?, heroe: r.u64()? },
            123 => Comando::ComprometerRecinto { asentamiento: r.u64()?, cargo: cargo_de_u8(r.u8()?)?, nivel: r.u8()? },
            124 => Comando::MejorarRecinto { asentamiento: r.u64()?, cargo: cargo_de_u8(r.u8()?)?, recinto: r.u32()? },
            125 => Comando::AbandonarRecinto { asentamiento: r.u64()?, recinto: r.u32()? },
            126 => Comando::ComprarMirada { heroe: r.u64()?, origen: origen_leer(&mut r)?, centro: r.punto()? },
            127 => Comando::ComprarInformePlaza { heroe: r.u64()?, origen: origen_leer(&mut r)?, asentamiento: r.u64()? },
            215 => Comando::ComprarInformeRegion { heroe: r.u64()?, asentamiento: r.u64()?, tipo: tipo_informe_region_leer(&mut r)? },
            216 => Comando::TomarOrdenADistancia { asentamiento: r.u64()?, orden: r.u64()?, cantidad: r.i64()? },
            138 => Comando::GuardarEnAlmacenPersonal { heroe: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            139 => Comando::SacarDelAlmacenPersonal { heroe: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            140 => Comando::CargarCaravana { ejercito: r.u64()?, caravana: r.u64()?, asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            141 => Comando::ReclamarCaravana { heroe: r.u64()?, caravana: r.u64()?, politica: politica_de_u8(r.u8()?)? },
            142 => Comando::SoltarCaravana { ejercito: r.u64()?, caravana: r.u64()?, heroe: r.u64()? },
            128 => {
                let (heroe, nombre) = (r.u64()?, r.texto()?);
                Comando::CrearFaccion { heroe, nombre, sigilo: if r.bool()? { Some(sigilo_leer(&mut r)?) } else { None } }
            }
            129 => Comando::SolicitarIngreso { heroe: r.u64()?, faccion: r.u32()? },
            238 => Comando::CancelarSolicitud { heroe: r.u64()?, faccion: r.u32()? },
            239 => Comando::PriorizarSequito { heroe: r.u64()?, mercenarios: r.lista_u64()? },
            130 => Comando::ResponderSolicitud { heroe: r.u64()?, faccion: r.u32()?, solicitante: r.u64()?, aceptar: r.bool()? },
            131 => Comando::DejarFaccion { heroe: r.u64()? },
            132 => Comando::AsignarRey { heroe: r.u64()?, faccion: r.u32()?, designado: r.u64()? },
            133 => Comando::AsignarEmbajador { heroe: r.u64()?, faccion: r.u32()?, designado: r.u64()? },
            134 => Comando::CambiarResidencia { heroe: r.u64()?, asentamiento: r.u64()? },
            135 => Comando::ResidirEnCampamento { heroe: r.u64()?, campamento: r.u32()? },
            136 => Comando::DejarResidencia { heroe: r.u64()? },
            137 => Comando::DesignarCapital { heroe: r.u64()?, faccion: r.u32()?, asentamiento: r.u64()? },
            143 => Comando::RenombrarAsentamiento { heroe: r.u64()?, asentamiento: r.u64()?, nombre: r.texto()? },
            249 => Comando::RenombrarPueblo { heroe: r.u64()?, pueblo: r.u64()?, nombre: r.texto()? },
            144 => {
                let (heroe, a, b, vasallaje) = (r.u64()?, r.u32()?, r.u32()?, r.bool()?);
                let tributo = if r.bool()? { Some((recurso_de_u8(r.u8()?)?, r.i64()?)) } else { None };
                Comando::ProponerRelacion { heroe, a, b, vasallaje, tributo }
            }
            145 => Comando::ResponderRelacion { heroe: r.u64()?, propuesta: r.u64()?, aceptar: r.bool()? },
            146 => Comando::RetirarRelacion { heroe: r.u64()?, propuesta: r.u64()? },
            147 => Comando::DeclararGuerra { heroe: r.u64()?, a: r.u32()?, b: r.u32()? },
            148 => Comando::ProponerPaz { heroe: r.u64()?, relacion: r.u64()?, faccion: r.u32()? },
            149 => Comando::RomperRelacion { heroe: r.u64()?, relacion: r.u64()?, iniciador: r.u32()? },
            150 => Comando::RebelionVasallo { heroe: r.u64()?, relacion: r.u64()? },
            151 => Comando::AdmitirOtrasFacciones { heroe: r.u64()?, faccion: r.u32()?, admitir: r.bool()? },
            152 => Comando::AlternarReabastecerAliados { asentamiento: r.u64()?, permitido: r.bool()? },
            153 => Comando::AportarARefundacion { heroe: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, lado: lado_de_u8(r.u8()?)? },
            154 => Comando::RetirarDeRefundacion { heroe: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, lado: lado_de_u8(r.u8()?)? },
            155 => Comando::ComprarCaravanaDeRefundacion { heroe: r.u64()? },
            156 => Comando::LanzarCaravanaFundacion { heroe: r.u64()?, asentamiento: r.u64()? },
            157 => Comando::DesarmarCaravanaFundacion { heroe: r.u64()?, caravana: r.u64()? },
            158 => Comando::AsignarCargoLocal { heroe: r.u64()?, asentamiento: r.u64()?, cargo: cargo_de_u8(r.u8()?)?, designado: r.u64()? },
            159 => Comando::FijarPuerta { heroe: r.u64()?, asentamiento: r.u64()?, cerrada_a: Grupos::desde_bits(r.u8()?) },
            160 => Comando::VetarJugador { heroe: r.u64()?, asentamiento: r.u64()?, vetado: r.u64()?, vetar: r.bool()? },
            168 => Comando::ProponerAnexion { heroe: r.u64()?, absorbente: r.u32()?, absorbida: r.u32()? },
            169 => Comando::ResponderAnexion { heroe: r.u64()?, propuesta: r.u64()?, aceptar: r.bool()? },
            170 => Comando::RetirarAnexion { heroe: r.u64()?, propuesta: r.u64()? },
            171 => Comando::ProponerFusion { heroe: r.u64()?, a: r.u32()?, b: r.u32()?, nombre: r.texto()?, rey: r.u64()? },
            172 => Comando::ResponderFusion { heroe: r.u64()?, propuesta: r.u64()?, aceptar: r.bool()? },
            173 => Comando::RetirarFusion { heroe: r.u64()?, propuesta: r.u64()? },
            174 => Comando::AbrirAlijo { heroe: r.u64()?, alijo: r.u32()? },
            175 => Comando::AdoptarTecnologia { heroe: r.u64()?, faccion: r.u32()?, tecnologia: r.u8()? },
            176 => Comando::ComprarTecnologiaAeda { heroe: r.u64()?, asentamiento: r.u64()?, tecnologia: r.u8()? },
            177 => Comando::EmpezarEpica { heroe: r.u64()?, asentamiento: r.u64()?, aeda: r.u32()?, tecnologia: r.u8()? },
            178 => Comando::AbandonarEpica { heroe: r.u64()?, asentamiento: r.u64()?, aeda: r.u32()? },
            179 => Comando::PrepararCaravana { caravana: r.u64()?, destino: r.u64()?, carga: leer_lineas(&mut r)?, salir_en: r.opt_i64()?, escolta: Some((r.u64()?, r.lista_u64()?)) },
            180 => Comando::CrearHeroe { cuenta: r.texto()?, campamento: r.u32()?, controlador: controlador_de_u8(r.u8()?)?, nombre: Some(r.texto()?), clase: r.texto()?, aspecto: crate::codec_militar::aspecto_leer(&mut r)? },
            181 => Comando::MarchaForzada { ejercito: r.u64()?, activa: r.bool()? },
            182 => Comando::ReclamarRecompensa { heroe: r.u64()?, dueno: crate::misiones::leer_dueno(&mut r)?, mision: r.texto()? },
            183 => Comando::MarcarAldea { asentamiento: r.u64()?, punto: r.punto()?, cultivo: *Cultivo::TODOS.get(usize::from(r.u8()?)).ok_or(ErrorFormato("cultivo de aldea desconocido"))? },
            184 => Comando::MejorarAldea { pueblo: r.u64()? },
            188 => Comando::GuarnecerPueblo { heroe: r.u64()?, pueblo: r.u64()?, escuadras: r.lista_u64()? },
            189 => Comando::RetirarDePueblo { heroe: r.u64()?, pueblo: r.u64()?, escuadras: r.lista_u64()? },
            190 => Comando::CargarDePueblo { heroe: r.u64()?, pueblo: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            191 => Comando::DejarEnPueblo { heroe: r.u64()?, pueblo: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            192 => Comando::CargarDePlaza { heroe: r.u64()?, asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            193 => Comando::DejarEnPlaza { heroe: r.u64()?, asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            194 => Comando::CerrarAlmacenACiudadanos { asentamiento: r.u64()?, cerrado: r.bool()? },
            195 => Comando::EncargarCaravana { caravana: r.u64()?, destino: r.u64()?, modo: modo_de_u8(r.u8()?)?, salir_en: r.opt_i64()?, en_origen: parada_leer(&mut r)?, en_destino: parada_leer(&mut r)?, mas: mas_leer(&mut r)? },
            196 => Comando::CambiarEncargo { caravana: r.u64()?, destino: r.u64()?, salir_en: r.opt_i64()?, en_origen: parada_leer(&mut r)?, en_destino: parada_leer(&mut r)?, mas: mas_leer(&mut r)? },
            197 => Comando::CancelarEncargo { caravana: r.u64()? },
            212 => Comando::DetenerEncargo { caravana: r.u64()? },
            213 => Comando::CancelarConstruccion { asentamiento: r.u64()?, edificio: r.u32()? },
            214 => Comando::AsignarBuey { asentamiento: r.u64()?, edificio: r.u32()? },
            217 => Comando::ElegirReceta { asentamiento: r.u64()?, edificio: r.u32()?, insumo: recurso_de_u8(r.u8()?)? },
            218 => Comando::CerrarReclutamientoACiudadanos { asentamiento: r.u64()?, cerrado: r.bool()? },
            219 => Comando::PausarConsumo { asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, pausado: r.bool()? },
            255 => Comando::ElegirPoliticaAlimentaria {
                asentamiento: r.u64()?,
                politica: *PoliticaAlimentaria::TODAS.get(r.u8()? as usize).ok_or(ErrorFormato("política alimentaria desconocida"))?,
            },
            220 => Comando::ComprarRumor { heroe: r.u64()?, origen: origen_leer(&mut r)?, tipo: tipo_rumor_leer(&mut r)? },
            198 | 199 => return Err(ErrorFormato("comando retirado: el 198 y el 199 eran `OfrecerseComoMercenario` y `RetirarOferta`; los mercenarios ya no tienen cuenta (2026-12-03)")),
            200 | 210 => Comando::ContratarMercenario {
                heroe: r.u64()?,
                mercenario: r.u64()?,
                trabajo: codec_contratos::trabajo_de_u8(r.u8()?)?,
                plazo: r.opt_u64()?.map(|d| u8::try_from(d).map_err(|_| ErrorFormato("plazo de contrato fuera de rango"))).transpose()?,
                residencia: r.opt_u64()?,
                pagar_con: if codigo == 210 { Some(pagar_con_de_u8(r.u8()?)?) } else { None },
            },
            201 => Comando::ProrrogarContrato { heroe: r.u64()?, mercenario: r.u64()?, plazo: r.u8()?, pagar_con: None },
            211 => Comando::ProrrogarContrato { heroe: r.u64()?, mercenario: r.u64()?, plazo: r.u8()?, pagar_con: Some(pagar_con_de_u8(r.u8()?)?) },
            202 => Comando::OrdenarMercenario { heroe: r.u64()?, mercenarios: r.lista_u64()?, tipo: codec_contratos::tipo_orden_de_u8(r.u8()?)?, objetivo: codec_contratos::objetivo_leer(&mut r)? },
            203 => Comando::MudarMercenario { heroe: r.u64()?, mercenario: r.u64()?, plaza: r.u64()? },
            204 => Comando::DespedirMercenario { heroe: r.u64()?, mercenario: r.u64()? },
            205 => Comando::ValorarMercenario { heroe: r.u64()?, mercenario: r.u64()?, buena: r.bool()? },
            240 => Comando::ProponerCesion { heroe: r.u64()?, mercenario: r.u64()?, a: r.u64()? },
            241 => Comando::ResponderCesion { heroe: r.u64()?, mercenario: r.u64()?, acepta: r.bool()? },
            242 => Comando::AcabarCesion { heroe: r.u64()?, mercenario: r.u64()? },
            243 => Comando::ElegirPremioDeTropa { heroe: r.u64()?, mercenario: r.u64()?, tropa: tropa_de_u8(r.u8()?)? },
            244 => Comando::Juramentar { heroe: r.u64()?, mercenario: r.u64()?, pagar_con: if r.bool()? { Some(pagar_con_de_u8(r.u8()?)?) } else { None } },
            247 => Comando::ReponerMercenario { heroe: r.u64()?, mercenario: r.u64()?, escuadra: if r.bool()? { Some(r.u64()?) } else { None } },
            245 => Comando::ConfigurarRenovacion { heroe: r.u64()?, mercenario: r.u64()?, plazo: if r.bool()? { Some(r.u8()?) } else { None } },
            250 => Comando::EquiparAMercenario { heroe: r.u64()?, mercenario: r.u64()?, casilla: r.u32()? },
            251 => Comando::FijarLoadoutDeMercenario { heroe: r.u64()?, mercenario: r.u64()?, escuadras: r.lista_u64()? },
            252 => Comando::SoltarEquipoDeMercenario { heroe: r.u64()?, mercenario: r.u64()?, hueco: hueco_de_u8(r.u8()?)? },
            253 => Comando::SoltarLoadoutDeMercenario { heroe: r.u64()?, mercenario: r.u64()? },
            254 => Comando::RecogerDeLaConsigna { heroe: r.u64()?, casilla: r.u32()? },
            161 => Comando::AnadirAlEjercito { heroe: r.u64()?, mercenario: r.u64()? },
            162 => Comando::QuitarDelEjercito { heroe: r.u64()?, mercenario: r.u64()? },
            164 => Comando::ElegirPiezaDeMercenario { heroe: r.u64()?, mercenario: r.u64()?, hueco: hueco_de_u8(r.u8()?)? },
            165 => Comando::RepartirPuntosDeMercenario { heroe: r.u64()?, mercenario: r.u64()?, fuerza: r.i64()?, destreza: r.i64()?, armadura: r.i64()?, vitalidad: r.i64()? },
            207 => Comando::CerrarSesion { heroe: r.u64()? },
            208 => Comando::ComprarEnCampamento { heroe: r.u64()?, campamento: r.u32()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, pagar_con: Some(pagar_con_de_u8(r.u8()?)?) },
            209 => Comando::RenombrarCaravana { caravana: r.u64()?, nombre: r.texto()? },
            248 => Comando::ReponerCedida { heroe: r.u64()?, escuadra: r.u64()? },
            221 => Comando::ElegirFormacion { heroe: r.u64()?, escuadra: r.u64()?, formacion: r.texto()? },
            222 => Comando::EquiparObjeto { heroe: r.u64()?, casilla: r.u32()? },
            223 => Comando::DesequiparObjeto { heroe: r.u64()?, hueco: hueco_de_u8(r.u8()?)? },
            224 => Comando::GuardarObjeto { heroe: r.u64()?, casilla: r.u32()?, cantidad: r.u32()? },
            225 => Comando::SacarObjeto { heroe: r.u64()?, casilla: r.u32()?, cantidad: r.u32()? },
            226 => Comando::ComprarObjeto { heroe: r.u64()?, objeto: r.texto()? },
            227 => Comando::VenderObjeto { heroe: r.u64()?, casilla: r.u32()?, cantidad: r.u32()? },
            228 => Comando::ForjarObjeto { heroe: r.u64()?, objeto: r.texto()? },
            229 => Comando::UsarObjeto { heroe: r.u64()?, casilla: r.u32()?, escuadra: r.opt_u64()? },
            232 => Comando::BajarseDeBatalla { heroe: r.u64()?, batalla: r.u64()? },
            236 => Comando::ElegirEscuadrasDeBatalla { heroe: r.u64()?, batalla: r.u64()?, escuadras: r.lista_u64()? },
            233 => Comando::DarMonedas { heroe: r.u64()?, cantidad: r.i64()? },
            234 => Comando::DarFondoMonedas { asentamiento: r.u64()?, cantidad: r.i64()? },
            235 => Comando::ColocarAeda { asentamiento: r.u64()?, residente: r.bool()? },
            230 => Comando::ConfigurarForja { asentamiento: r.u64()?, grupo: grupo_de_forja_de_u8(r.u8()?)?, abierta: r.bool()?, recargo_pct: r.u32()? },
            EXTENDIDO => match r.u8()? {
                0 => Comando::QuitarCarro { caravana: r.u64()?, carro: r.u32()? },
                1 => Comando::AsignarCarroLibre { caravana: r.u64()?, carro: r.u32()? },
                2 => Comando::DestruirCarroLibre { asentamiento: r.u64()?, carro: r.u32()? },
                3 => Comando::DisolverCaravana { caravana: r.u64()? },
                10 => Comando::ProponerAcuerdoComercial { heroe: r.u64()?, a: r.u32()?, b: r.u32()? },
                11 => Comando::RomperAcuerdoComercial { heroe: r.u64()?, a: r.u32()?, b: r.u32()? },
                20 => Comando::VolverABase { heroe: r.u64()? },
                201 => Comando::ColgarEncargo { heroe: r.u64()?, dueno: leer_dueno_de_encargo(&mut r)?, objetivo: leer_objetivo_de_encargo(&mut r)?, cantidad: r.i64()?, puestos: r.u32()?, plazo: r.i64()?, paga: leer_paga(&mut r)?, texto: r.texto()? },
                202 => Comando::AceptarEncargo { heroe: r.u64()?, encargo: r.u64()? },
                203 => Comando::DejarEncargo { heroe: r.u64()?, encargo: r.u64()? },
                204 => Comando::RetirarEncargo { heroe: r.u64()?, encargo: r.u64()? },
                205 => Comando::CobrarEncargo { heroe: r.u64()?, encargo: r.u64()? },
                206 => Comando::PremiarEncargo { heroe: r.u64()?, encargo: r.u64()?, premio: leer_paga(&mut r)? },
                207 => Comando::ElegirRama { heroe: r.u64()?, rama: match r.u8()? { 0 => crate::misiones::Rama::Unirse, 1 => crate::misiones::Rama::Fundar, _ => return Err(ErrorFormato("rama de tutorial desconocida")) } },
                208 => Comando::SaltarCapitulo { heroe: r.u64()?, capitulo: r.u8()? },
                40 => Comando::FijarMisionesUnicas { catalogo: r.texto()? },
                56 => Comando::LlamarCaravanaACasa { heroe: r.u64()?, caravana: r.u64()? },
                57 => Comando::ResponderLlamadaDeCaravana { heroe: r.u64()?, caravana: r.u64()?, entregar: r.bool()? },
                58 => Comando::ResponderMudanzaAlFundar { heroe: r.u64()?, mudarse: r.bool()? },
                59 => Comando::CancelarFundacionPendiente { heroe: r.u64()? },
                60 => Comando::TerminarOrdenMercenario { heroe: r.u64()?, mercenarios: r.lista_u64()? },
                61 => Comando::LlevarCaravanaAlTaller { caravana: r.u64()? },
                62 => Comando::TerminarCaravana { caravana: r.u64()? },
                64 => Comando::RecuperarEstructura { heroe: r.u64()?, objetivo: objetivo_de_ataque_leer(&mut r)? },
                73 => Comando::PedirAmistad { heroe: r.u64()?, nombre: r.texto()? },
                74 => Comando::ResponderAmistad { heroe: r.u64()?, de: r.u64()?, si: r.bool()? },
                75 => Comando::QuitarAmistad { heroe: r.u64()?, otro: r.u64()? },
                76 => Comando::Bloquear { heroe: r.u64()?, nombre: r.texto()? },
                79 => Comando::SofocarLevantamiento { heroe: r.u64()?, asentamiento: r.u64()? },
                78 => Comando::Desechar { heroe: r.u64()?, caravana: r.opt_u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.opt_i64()? },
                77 => Comando::Desbloquear { heroe: r.u64()?, otro: r.u64()? },
                80 => Comando::DescargarCaravana { ejercito: r.u64()?, caravana: r.u64()?, asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
                82 => Comando::RecuperarEscolta { caravana: r.u64()?, heroe: r.u64()? },
                65 => Comando::CelebrarFiesta { asentamiento: r.u64()?, fiesta: *Fiesta::TODAS.get(r.u8()? as usize).ok_or(ErrorFormato("fiesta desconocida"))? },
                66 => Comando::InvitarAGrupo { heroe: r.u64()?, nombre: r.texto()? },
                67 => Comando::ResponderInvitacionGrupo { heroe: r.u64()?, grupo: r.u64()?, si: r.bool()? },
                68 => Comando::PedirEntrarEnGrupo { heroe: r.u64()?, nombre: r.texto()? },
                69 => Comando::ResponderSolicitudGrupo { heroe: r.u64()?, solicitante: r.u64()?, si: r.bool()? },
                70 => Comando::SalirDelGrupo { heroe: r.u64()? },
                71 => Comando::ExpulsarDelGrupo { heroe: r.u64()?, miembro: r.u64()? },
                72 => Comando::PasarMandoDelGrupo { heroe: r.u64()?, miembro: r.u64()? },
                83 => Comando::ComprarCabezas { asentamiento: r.u64()?, pueblo: r.u64()?, cantidad: r.i64()? },
                90 => Comando::PlantarCerco { heroe: r.u64()?, asentamiento: r.u64()?, declara_guerra: r.bool()? },
                91 => Comando::LevantarCerco { heroe: r.u64()?, cerco: r.u64()? },
                92 => Comando::EntrarEnCerco { cerco: r.u64()?, heroe: r.u64()? },
                93 => Comando::SalirDeCerco { cerco: r.u64()?, heroe: r.u64()? },
                94 => Comando::GuarnecerCerco { heroe: r.u64()?, cerco: r.u64()?, escuadras: r.lista_u64()? },
                95 => Comando::RetirarDeCerco { heroe: r.u64()?, cerco: r.u64()?, escuadras: r.lista_u64()? },
                96 => Comando::DepositarEnCerco { ejercito: r.u64()?, cerco: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
                97 => Comando::RepostarEnCerco { heroe: r.u64()?, cerco: r.u64()? },
                98 => Comando::FijarHoraDeAsalto { heroe: r.u64()?, faccion: r.u32()?, hora: r.u8()? },
                99 => Comando::ElegirFinDeCerco {
                    heroe: r.u64()?,
                    cerco: r.u64()?,
                    fin: match r.u8()? {
                        0 => FinDeAsalto::Quedarsela,
                        1 => FinDeAsalto::Arrasarla,
                        2 => FinDeAsalto::Vasalla,
                        _ => return Err(ErrorFormato("fin de asalto desconocido")),
                    },
                    tributo: if r.bool()? { Some((recurso_de_u8(r.u8()?)?, r.i64()?)) } else { None },
                },
                100 => Comando::RepararBrecha { asentamiento: r.u64()?, cargo: cargo_de_u8(r.u8()?)?, brecha: r.u32()? },
                101 => Comando::AbrirAsalto { heroe: r.u64()?, asentamiento: r.u64()? },
                102 => Comando::AjustarHora { desfase: r.i64()? },
                103 => Comando::AmpliarAlmacenDeCerco { heroe: r.u64()?, cerco: r.u64()? },
                104 => Comando::ArmarEnCerco { heroe: r.u64()?, cerco: r.u64()?, arma: arma_de_u8(r.u8()?)? },
                130 => Comando::ComerciarACambio { ejercito: r.u64()?, venta: r.u64()?, compra: r.u64()?, cantidad: r.i64()? },
                190 => Comando::AscenderRecluta { heroe: r.u64()?, faccion: r.u32()?, recluta: r.u64()? },
                191 => Comando::ExpulsarDeFaccion { heroe: r.u64()?, faccion: r.u32()?, expulsado: r.u64()? },
                192 => Comando::FijarPuertaDeFaccion { heroe: r.u64()?, faccion: r.u32()?, puerta: crate::codec_politica::admision_de_u8(r.u8()?)? },
                193 => Comando::FijarBuscaDeFaccion { heroe: r.u64()?, faccion: r.u32()?, texto: r.texto()? },
                195 => Comando::ElegirDecision { asentamiento: r.u64()?, decision: r.texto()? },
                196 => Comando::FijarViaRapida { asentamiento: r.u64()?, activa: r.bool()? },
                _ => return Err(ErrorFormato("comando extendido desconocido")),
            },
            _ => return Err(ErrorFormato("comando desconocido")),
        };
        r.fin()?;
        Ok(Peticion { actor, admin, peticion_id, version_esperada, comando })
    }
}

const EXTENDIDO: u8 = 206;
