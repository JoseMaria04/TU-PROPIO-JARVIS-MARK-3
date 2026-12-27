//! Clima con wttr.in (gratis, sin clave).

use serde_json::json;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static CACHE: Mutex<Option<(Instant, String)>> = Mutex::new(None);
const VIGENCIA: Duration = Duration::from_secs(600);

fn lugar(ciudad: &str) -> String {
    if ciudad.trim().is_empty() {
        crate::config::personales().lugar()
    } else {
        ciudad.trim().to_string()
    }
}

fn pedir(lugar: &str, formato: &str) -> Result<String, String> {
    reqwest::blocking::Client::new()
        .get(format!(
            "https://wttr.in/{}?format={}&lang=es",
            urlencoding::encode(lugar),
            formato
        ))
        .timeout(Duration::from_secs(10))
        .send()
        .and_then(|r| r.text())
        .map(|t| t.trim().to_string())
        .map_err(|e| e.to_string())
}

pub fn obtener(ciudad: &str) -> String {
    let l = lugar(ciudad);
    let nombre = l.split(',').next().unwrap_or(&l).to_string();
    match pedir(&l, "%C,+%t,+sensacion+%f,+humedad+%h") {
        Ok(t) => format!("Clima en {nombre}: {t}"),
        Err(e) => format!("No pude consultar el clima: {e}"),
    }
}

/// Las seis piezas que usan los paneles: temp, desc, humedad, viento, lluvia, sensacion.
pub fn partes(ciudad: &str) -> Option<Vec<String>> {
    let t = pedir(&lugar(ciudad), "%t|%C|%h|%w|%p|%f").ok()?;
    if t.starts_with('<') || t.to_lowercase().contains("unknown") {
        return None;
    }
    let mut p: Vec<String> = t.split('|').map(|x| x.trim().replace('+', "")).collect();
    while p.len() < 6 {
        p.push("—".into());
    }
    Some(p)
}

pub fn mostrar(ciudad: &str) -> String {
    let l = lugar(ciudad);
    let nombre = l.split(',').next().unwrap_or(&l).to_string();
    let ciudad = ciudad.to_string();
    let n = nombre.clone();
    std::thread::spawn(move || {
        if let Some(p) = partes(&ciudad) {
            crate::mcp::a_pantalla(json!({"orden": "visual", "tipo": "clima", "datos": {
                "ciudad": n.to_uppercase(), "temp": p[0], "desc": p[1], "humedad": p[2],
                "viento": p[3], "lluvia": p[4], "sensacion": p[5]
            }}));
        }
    });
    // la herramienta devuelve enseguida: el panel aparece cuando llegan los datos
    std::thread::sleep(Duration::from_millis(50));
    format!("Listo, clima de {nombre} en pantalla. Sigue hablando.")
}

/// Lo guarda el hilo de datos de la aplicacion (para el contexto del cerebro).
pub fn guardar(p: &[String]) {
    let texto = format!(
        "Clima en {}: {}, {}, sensación {}, humedad {}.",
        crate::config::personales().ciudad_corta(), p[1], p[0], p[5], p[2]
    );
    *CACHE.lock().unwrap() = Some((Instant::now(), texto));
}

pub fn cacheado() -> Option<String> {
    CACHE
        .lock()
        .unwrap()
        .as_ref()
        .filter(|(t, _)| t.elapsed() < VIGENCIA * 2)
        .map(|(_, s)| s.clone())
}
