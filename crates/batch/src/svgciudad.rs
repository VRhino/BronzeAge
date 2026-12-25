use crate::simpob::{Corrida, Villa};
use asentamiento::catalogo::Tipo;
use nucleo::urbanismo::PiezaVista;
use std::fmt::Write;
use trazado::{Categoria, Rol};

fn color(c: Categoria) -> &'static str {
    match c {
        Categoria::Afueras => "#a3b18a",
        Categoria::Generico => "#8d99ae",
        Categoria::Residencial => "#f4a261",
        Categoria::Industria => "#9d8189",
        Categoria::Militar => "#bc4749",
        Categoria::Mercado => "#2a9d8f",
        Categoria::Civico => "#e76f51",
    }
}

fn ejemplo(c: &Corrida) -> Option<&Villa> {
    let piezas = |v: &&Villa| v.urbe.ciudad().piezas().len();
    let vivas = || c.villas.iter().filter(|v| !v.a.destruido);
    vivas().filter(|v| v.a.nivel == 2).max_by_key(piezas).or_else(|| vivas().max_by_key(piezas))
}

pub fn ciudad_ejemplo(c: &Corrida, reglas: &asentamiento::Reglas) -> Option<String> {
    Some(dibujar(ejemplo(c)?, reglas, "Plaza de ejemplo"))
}

pub fn ciudad_bloqueada(c: &Corrida, reglas: &asentamiento::Reglas) -> Option<String> {
    let negadas = |v: &&Villa| v.reg.ciudad.denegadas.get(&Tipo::Vivienda).copied().unwrap_or(0);
    let v = c.villas.iter().filter(|v| !v.a.destruido && !v.a.recintos.is_empty() && negadas(v) > 0).max_by_key(negadas)?;
    Some(dibujar(v, reglas, "Plaza amurallada que ya no halla sitio para Viviendas"))
}

fn dibujar(v: &Villa, reglas: &asentamiento::Reglas, titulo: &str) -> String {
    let radio = v.urbe.radio_ul(&v.a.urbano(reglas));
    let vista = v.urbe.vista(radio, &v.a.recintos);
    let (mut x0, mut y0, mut x1, mut y1) = (-radio, -radio, radio, radio);
    for p in &vista.piezas {
        let r = p.rect;
        (x0, y0, x1, y1) = (x0.min(r.x), y0.min(r.y), x1.max(r.x + r.ancho), y1.max(r.y + r.alto));
    }
    let m = 12;
    let (x0, y0, w, h) = (x0 - m, y0 - m - 14, x1 - x0 + 2 * m, y1 - y0 + 2 * m + 14);
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{x0} {y0} {w} {h}\" width=\"900\" font-family=\"sans-serif\">\n<rect x=\"{x0}\" y=\"{y0}\" width=\"{w}\" height=\"{h}\" fill=\"#fafaf7\"/>\n");
    writeln!(s, "<text x=\"{}\" y=\"{}\" font-size=\"5\">{titulo}: nivel {}, {} piezas, radio de ciudad {} u.l., perfil {:?}. Contorno grueso = ancla. Gris = calles, beis = caminos, marrón = muro, blanco = puerta.</text>", x0 + 4, y0 + 8, v.a.nivel, vista.piezas.len(), radio, v.urbe.ciudad().perfil_por_tradicion()).ok();
    writeln!(s, "<circle cx=\"0\" cy=\"0\" r=\"{radio}\" fill=\"none\" stroke=\"#999\" stroke-width=\"0.4\" stroke-dasharray=\"2 2\"/>").ok();
    for (rs, relleno) in [(&vista.calles, "#cfcfcf"), (&vista.caminos, "#e3d5b0")] {
        for r in rs {
            writeln!(s, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{relleno}\"/>", r.x, r.y, r.ancho, r.alto).ok();
        }
    }
    for m in &vista.murallas {
        for (rs, relleno) in [(&m.muros, "#6b4f2a"), (&m.torres, "#3d2b14"), (&m.puertas, "#ffffff")] {
            for r in rs {
                writeln!(s, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{relleno}\" stroke=\"#3d2b14\" stroke-width=\"0.3\"/>", r.x, r.y, r.ancho, r.alto).ok();
            }
        }
    }
    for PiezaVista { id, tipo, categoria, rol, rect, .. } in &vista.piezas {
        let (trazo, grosor) = if *rol == Rol::Normal { ("#444", 0.3) } else { ("#000", 1.0) };
        let relleno = if *tipo == Tipo::CentroUrbano { "#e9c46a" } else { color(*categoria) };
        writeln!(s, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{relleno}\" stroke=\"{trazo}\" stroke-width=\"{grosor}\"><title>{} #{id}</title></rect>", rect.x, rect.y, rect.ancho, rect.alto, tipo.nombre()).ok();
    }
    s.push_str("</svg>\n");
    s
}
