//! Memoria permanente: datos del usuario que sobreviven a los reinicios.

use serde::{Deserialize, Serialize};

const MAX_DATOS: usize = 120;

#[derive(Serialize, Deserialize, Clone)]
struct Dato {
    texto: String,
    fecha: String,
}

fn ruta() -> std::path::PathBuf {
    crate::config::datos().join("memoria.json")
}

fn cargar() -> Vec<Dato> {
    std::fs::read_to_string(ruta())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn escribir(d: &[Dato]) {
    let _ = std::fs::write(ruta(), serde_json::to_string_pretty(d).unwrap_or_default());
}

pub fn recordar(dato: &str) -> String {
    if dato.is_empty() {
        return "No había nada que anotar.".into();
    }
    let mut d = cargar();
    if d.iter().any(|x| x.texto.eq_ignore_ascii_case(dato)) {
        return "Eso ya lo tenía anotado, señor.".into();
    }
    d.push(Dato { texto: dato.to_string(), fecha: chrono::Local::now().format("%Y-%m-%d").to_string() });
    let inicio = d.len().saturating_sub(MAX_DATOS);
    escribir(&d[inicio..]);
    format!("Anotado en memoria: {dato}")
}

pub fn olvidar(busqueda: &str) -> String {
    let b = busqueda.to_lowercase();
    if b.is_empty() {
        return "Dígame qué debo olvidar.".into();
    }
    let d = cargar();
    let quedan: Vec<Dato> = d.iter().filter(|x| !x.texto.to_lowercase().contains(&b)).cloned().collect();
    let n = d.len() - quedan.len();
    if n == 0 {
        return "No encontré nada que coincida en mi memoria.".into();
    }
    escribir(&quedan);
    format!("Olvidado: {n} dato(s) que mencionaban '{busqueda}'.")
}

/// Para el contexto de cada pedido.
pub fn resumen() -> Option<String> {
    let d = cargar();
    if d.is_empty() {
        return None;
    }
    Some(d.iter().map(|x| format!("- {}", x.texto)).collect::<Vec<_>>().join("\n"))
}
