//! Mapa de relieve 3D: coordenadas (Nominatim), elevacion real (AWS Terrarium)
//! y textura (OpenStreetMap). Las imagenes se mandan incrustadas para que la
//! pantalla pueda leerlas en WebGL.

use base64::Engine;
use serde_json::{json, Value};
use std::time::Duration;

const AGENTE: &str = "MARK3-asistente/1.0 (proyecto personal)";
const ZOOM: i32 = 10;
const LADO: i32 = 2;

fn cliente() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .user_agent(AGENTE)
        .timeout(Duration::from_secs(20))
        .build()
        .unwrap()
}

fn tile_xy(lat: f64, lon: f64, z: i32) -> (f64, f64) {
    let n = 2f64.powi(z);
    let x = (lon + 180.0) / 360.0 * n;
    let la = lat.to_radians();
    let y = (1.0 - (la.tan() + 1.0 / la.cos()).ln() / std::f64::consts::PI) / 2.0 * n;
    (x, y)
}

fn buscar_lugar(nombre: &str) -> Option<(String, String, f64, f64)> {
    let r: Value = cliente()
        .get("https://nominatim.openstreetmap.org/search")
        .query(&[("q", nombre), ("format", "json"), ("limit", "1")])
        .send()
        .ok()?
        .json()
        .ok()?;
    let d = r.get(0)?;
    let completo = d["display_name"].as_str().unwrap_or(nombre).to_string();
    let corto = completo.split(',').next().unwrap_or(nombre).trim().to_string();
    Some((corto, completo, d["lat"].as_str()?.parse().ok()?, d["lon"].as_str()?.parse().ok()?))
}

fn bajar(url: String) -> Option<String> {
    let r = cliente().get(&url).send().ok()?;
    if !r.status().is_success() {
        return None;
    }
    let bytes = r.bytes().ok()?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

fn bloque(x0: i32, y0: i32, plantilla: &'static str) -> Vec<Value> {
    let hilos: Vec<_> = (0..LADO)
        .flat_map(|j| (0..LADO).map(move |i| (i, j)))
        .map(|(i, j)| {
            let url = plantilla
                .replace("{z}", &ZOOM.to_string())
                .replace("{x}", &(x0 + i).to_string())
                .replace("{y}", &(y0 + j).to_string());
            std::thread::spawn(move || bajar(url).map(|img| json!({"i": i, "j": j, "img": img})))
        })
        .collect();
    hilos.into_iter().filter_map(|h| h.join().ok().flatten()).collect()
}

/// Ciudades y pueblos alrededor (Overpass), para las etiquetas flotantes.
fn cercanos(lat: f64, lon: f64) -> Vec<(String, f64, f64, bool)> {
    let consulta = format!(
        "[out:json][timeout:20];(node[place~'^(city|town)$'](around:45000,{lat},{lon}););out body 14;"
    );
    let r: Option<Value> = cliente()
        .post("https://overpass-api.de/api/interpreter")
        .form(&[("data", consulta)])
        .send()
        .ok()
        .and_then(|r| r.json().ok());
    let mut sitios: Vec<(String, f64, f64, bool)> = r
        .and_then(|v| v["elements"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|e| {
            Some((
                e["tags"]["name"].as_str()?.to_string(),
                e["lat"].as_f64()?,
                e["lon"].as_f64()?,
                e["tags"]["place"] == "city",
            ))
        })
        .collect();
    sitios.sort_by_key(|s| !s.3);
    sitios
}

fn preparar(lugar: &str) -> Option<Value> {
    let (corto, completo, lat, lon) = buscar_lugar(lugar)?;
    let (fx, fy) = tile_xy(lat, lon, ZOOM);
    let (x0, y0) = (fx as i32 - LADO / 2, fy as i32 - LADO / 2);

    let l1 = lugar.to_string();
    let fotos = std::thread::spawn(move || {
        super::visual::buscar_varias(&[l1.clone(), format!("{l1} paisaje"), format!("{l1} landscape")], 4)
    });
    let cerca = std::thread::spawn(move || cercanos(lat, lon));
    let elev = std::thread::spawn(move || {
        bloque(x0, y0, "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png")
    });
    let textura = bloque(x0, y0, "https://tile.openstreetmap.org/{z}/{x}/{y}.png");
    let elevacion = elev.join().ok()?;
    if elevacion.is_empty() {
        return None;
    }
    let fotos: Vec<Value> = fotos
        .join()
        .unwrap_or_default()
        .into_iter()
        .map(|f| {
            let t: String = f["titulo"].as_str().unwrap_or("").chars().take(34).collect();
            json!({"url": f["url"], "titulo": t})
        })
        .collect();
    let nombre = corto.to_uppercase();
    let marcadores: Vec<Value> = cerca
        .join()
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.0.to_uppercase() != nombre)
        .filter_map(|(n, la, lo, _)| {
            let (tx, ty) = tile_xy(la, lo, ZOOM);
            let (u, v) = ((tx - x0 as f64) / LADO as f64, (ty - y0 as f64) / LADO as f64);
            (0.04 < u && u < 0.96 && 0.04 < v && v < 0.96).then(|| json!({"nombre": n, "u": u, "v": v}))
        })
        .take(4)
        .collect();

    Some(json!({
        "nombre": nombre,
        "completo": completo,
        "lat": (lat * 10000.0).round() / 10000.0,
        "lon": (lon * 10000.0).round() / 10000.0,
        "lado": LADO,
        "px": (fx - x0 as f64) / LADO as f64,
        "py": (fy - y0 as f64) / LADO as f64,
        "elevacion": elevacion,
        "textura": textura,
        "fotos": fotos,
        "marcadores": marcadores,
    }))
}

pub fn mostrar(lugar: &str) -> String {
    if lugar.is_empty() {
        return "Dígame qué lugar mostrar.".into();
    }
    let l = lugar.to_string();
    std::thread::spawn(move || {
        if let Some(d) = preparar(&l) {
            crate::mcp::a_pantalla(json!({"orden": "visual", "tipo": "mapa", "datos": d}));
        }
    });
    std::thread::sleep(Duration::from_millis(30));
    format!("Listo, el mapa de relieve de {lugar} se está armando en pantalla. Sigue con tu explicación.")
}
