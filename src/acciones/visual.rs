//! Material visual para la pantalla de Jarvis: imagenes, galerias, tarjetas,
//! videos y paneles. Se busca en segundo plano: Jarvis habla ya y lo visual
//! aparece cuando llega.

use serde_json::{json, Value};
use std::time::Duration;

use crate::activacion::sin_tildes;
use crate::mcp::a_pantalla;

const NAVEGADOR: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";
const EXT_OK: &[&str] = &[".jpg", ".jpeg", ".png", ".webp"];
const IRRELEVANTES: &[&str] = &[
    "logo", "icon", "map of", "mapa de", "flag", "bandera", "coat of arms", "escudo",
    "diagram", "chart", "graph", "seal of", "location", "locator", "svg",
];

fn cliente(agente: &str) -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .user_agent(agente)
        .timeout(Duration::from_secs(12))
        .build()
        .unwrap()
}

fn mostrar(tipo: &str, datos: Value) {
    a_pantalla(json!({"orden": "visual", "tipo": tipo, "datos": datos}));
}

fn en_segundo_plano(f: impl FnOnce() + Send + 'static) {
    std::thread::spawn(f);
    // margen para que el hilo arranque antes de devolver la respuesta
    std::thread::sleep(Duration::from_millis(30));
}

// ---------------- busqueda de imagenes ----------------

fn wikipedia(consulta: &str) -> Option<Value> {
    let c = cliente(NAVEGADOR);
    let v: Value = c
        .get("https://es.wikipedia.org/w/api.php")
        .query(&[("action", "opensearch"), ("search", consulta), ("limit", "1"), ("format", "json")])
        .send()
        .ok()?
        .json()
        .ok()?;
    let titulo = v[1][0].as_str()?.to_string();
    let d: Value = c
        .get(format!("https://es.wikipedia.org/api/rest_v1/page/summary/{}", urlencoding::encode(&titulo)))
        .send()
        .ok()?
        .json()
        .ok()?;
    let url = d["originalimage"]["source"].as_str().or(d["thumbnail"]["source"].as_str())?;
    Some(json!({"url": url, "titulo": d["title"].as_str().unwrap_or(&titulo), "fuente": "Wikipedia"}))
}

fn openverse(consulta: &str, limite: usize) -> Vec<Value> {
    let r: Option<Value> = cliente(NAVEGADOR)
        .get("https://api.openverse.org/v1/images/")
        .query(&[("q", consulta), ("page_size", &limite.to_string())])
        .send()
        .ok()
        .and_then(|r| r.json().ok());
    r.and_then(|v| v["results"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|it| {
            let url = it["url"].as_str()?;
            let titulo: String = it["title"].as_str().unwrap_or(consulta).chars().take(60).collect();
            Some(json!({"url": url, "titulo": titulo, "fuente": it["source"].as_str().unwrap_or("Openverse")}))
        })
        .collect()
}

fn commons(consulta: &str, limite: usize) -> Vec<Value> {
    let r: Option<Value> = cliente("MARK3/1.0 (asistente personal)")
        .get("https://commons.wikimedia.org/w/api.php")
        .query(&[
            ("action", "query"),
            ("generator", "search"),
            ("gsrsearch", consulta),
            ("gsrnamespace", "6"),
            ("gsrlimit", &limite.to_string()),
            ("prop", "imageinfo"),
            ("iiprop", "url"),
            ("iiurlwidth", "1000"),
            ("format", "json"),
        ])
        .send()
        .ok()
        .and_then(|r| r.json().ok());
    let Some(paginas) = r.as_ref().and_then(|v| v["query"]["pages"].as_object()) else {
        return vec![];
    };
    let mut lista: Vec<&Value> = paginas.values().collect();
    lista.sort_by_key(|p| p["index"].as_i64().unwrap_or(99));
    lista
        .into_iter()
        .filter_map(|p| {
            let titulo = p["title"].as_str()?;
            if !EXT_OK.iter().any(|e| titulo.to_lowercase().ends_with(e)) {
                return None;
            }
            let info = &p["imageinfo"][0];
            let url = info["thumburl"].as_str().or(info["url"].as_str())?;
            let limpio: String = titulo
                .trim_start_matches("File:")
                .rsplit_once('.')
                .map(|(a, _)| a)
                .unwrap_or(titulo)
                .replace('_', " ")
                .chars()
                .take(60)
                .collect();
            Some(json!({"url": url, "titulo": limpio, "fuente": "Wikimedia Commons"}))
        })
        .collect()
}

/// Pone delante las que de verdad hablan del tema (fuera logos y banderas).
fn relevantes(consulta: &str, mut imagenes: Vec<Value>) -> Vec<Value> {
    let limpio = |t: &str| sin_tildes(&t.to_lowercase());
    let palabras: Vec<String> = limpio(consulta).split_whitespace().filter(|p| p.len() > 3).map(String::from).collect();
    imagenes.sort_by_key(|im| {
        let t = limpio(im["titulo"].as_str().unwrap_or(""));
        let mas = palabras.iter().filter(|w| t.contains(w.as_str())).count() as i32 * 6;
        let menos = IRRELEVANTES.iter().filter(|m| t.contains(*m)).count() as i32 * 14;
        -(mas - menos)
    });
    imagenes
}

pub fn buscar_imagen(consulta: &str) -> Option<Value> {
    wikipedia(consulta).or_else(|| openverse(consulta, 3).into_iter().next())
}

/// Imagenes de varios terminos, intercaladas y sin repetir.
pub fn buscar_varias(consultas: &[String], total: usize) -> Vec<Value> {
    let consultas: Vec<String> = consultas.iter().filter(|c| !c.trim().is_empty()).take(6).cloned().collect();
    let hilos: Vec<_> = consultas
        .iter()
        .map(|c| {
            let c = c.clone();
            std::thread::spawn(move || {
                let co = relevantes(&c, commons(&c, 6));
                let op = relevantes(&c, openverse(&c, 4));
                (co, op)
            })
        })
        .collect();
    let resultados: Vec<(Vec<Value>, Vec<Value>)> =
        hilos.into_iter().map(|h| h.join().unwrap_or_default()).collect();

    let mut vistas = std::collections::HashSet::new();
    let mut salida = Vec::new();
    // Commons primero: es mucho mas fiel al tema. Openverse solo rellena.
    for fuente in [0, 1] {
        for ronda in 0..8 {
            for r in &resultados {
                let lista = if fuente == 0 { &r.0 } else { &r.1 };
                if let Some(im) = lista.get(ronda) {
                    let url = im["url"].as_str().unwrap_or("").to_string();
                    if vistas.insert(url) {
                        salida.push(im.clone());
                        if salida.len() >= total {
                            return salida;
                        }
                    }
                }
            }
        }
    }
    salida
}

// ---------------- herramientas ----------------

pub fn mostrar_imagen(consulta: &str) -> String {
    if consulta.is_empty() {
        return "Dígame qué imagen mostrar.".into();
    }
    let c = consulta.to_string();
    en_segundo_plano(move || {
        if let Some(im) = buscar_imagen(&c) {
            mostrar("imagen", im);
        }
    });
    format!("Listo, mostrando '{consulta}' en pantalla. Sigue hablando.")
}

pub fn mostrar_galeria(consultas: Vec<String>, titulo: &str) -> String {
    if consultas.is_empty() {
        return "Dígame qué imágenes mostrar.".into();
    }
    let t = titulo.to_string();
    en_segundo_plano(move || {
        let items = buscar_varias(&consultas, 6);
        if !items.is_empty() {
            mostrar("galeria", json!({"titulo": t, "items": items}));
        }
    });
    "Listo, las imágenes van apareciendo en pantalla. Sigue con tu explicación.".into()
}

pub fn mostrar_tarjetas(titulo: &str, tarjetas: &Value) -> String {
    fn linea(l: &str) -> Option<Value> {
        let l = l.trim().trim_start_matches(|c| "-*• ".contains(c)).trim();
        if l.is_empty() {
            return None;
        }
        let (cab, cuerpo) = l.split_once('|').unwrap_or((l, ""));
        Some(json!({"titulo": cab.trim(), "texto": cuerpo.trim()}))
    }
    let mut items: Vec<Value> = match tarjetas {
        Value::String(s) => s.lines().filter_map(linea).collect(),
        Value::Array(a) => a
            .iter()
            .filter_map(|t| match t {
                Value::Object(o) => Some(json!({
                    "titulo": o.get("titulo").and_then(Value::as_str).unwrap_or(""),
                    "texto": o.get("texto").and_then(Value::as_str).unwrap_or("")
                })),
                otro => linea(otro.as_str().unwrap_or("")),
            })
            .collect(),
        _ => vec![],
    };
    items.truncate(8);
    if items.is_empty() {
        return "No había tarjetas que mostrar.".into();
    }
    let n = items.len();
    mostrar("tarjetas", json!({"titulo": titulo, "items": items}));
    format!("Listo, {n} tarjetas en pantalla. Sigue hablando.")
}

pub fn mostrar_video(busqueda: &str) -> String {
    if busqueda.is_empty() {
        return "Dígame qué vídeo poner.".into();
    }
    let b = busqueda.to_string();
    en_segundo_plano(move || {
        if let Some((id, titulo)) = super::web::primer_video(&b) {
            mostrar("video", json!({"id": id, "titulo": titulo}));
        }
    });
    format!("Listo, reproduciendo '{busqueda}' en pantalla. Sigue hablando.")
}

fn widget(nombre: &str) -> Option<(&'static str, &'static str)> {
    let n = sin_tildes(&nombre.to_lowercase());
    const W: &[(&str, &str, &str)] = &[
        ("principal", "principal", "el visor"),
        ("visor", "principal", "el visor"),
        ("chat", "chat", "la conversación"),
        ("conversacion", "chat", "la conversación"),
        ("clima", "clima", "el clima"),
        ("tiempo", "clima", "el clima"),
        ("musica", "musica", "la música"),
        ("reproductor", "musica", "la música"),
        ("todos", "todos", "todos los paneles"),
    ];
    W.iter().find(|(k, _, _)| n.contains(k)).map(|(_, w, d)| (*w, *d))
}

pub fn abrir_widget(nombre: &str) -> String {
    let Some((w, desc)) = widget(nombre) else {
        return format!("No tengo un panel llamado '{nombre}'. Tengo: visor, conversación, clima y música.");
    };
    if w == "todos" {
        for k in ["principal", "chat", "clima", "musica"] {
            mostrar("__abrir__", json!({"widget": k}));
        }
        return "Todos los paneles abiertos.".into();
    }
    mostrar("__abrir__", json!({"widget": w}));
    format!("Abriendo {desc}.")
}

pub fn cerrar_widget(nombre: &str) -> String {
    let Some((w, desc)) = widget(nombre) else {
        return format!("No tengo un panel llamado '{nombre}'. Tengo: visor, conversación, clima y música.");
    };
    mostrar("__cerrar__", json!({"widget": w}));
    format!("Cerrando {desc}.")
}
