//! Paginas, busquedas y musica.

use regex::Regex;
use std::time::Duration;

use super::abrir_con_windows;

const NAVEGADOR: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                         (KHTML, like Gecko) Chrome/131.0 Safari/537.36";

fn cliente() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .user_agent(NAVEGADOR)
        .timeout(Duration::from_secs(12))
        .build()
        .unwrap()
}

pub fn buscar_en_internet(consulta: &str) -> String {
    let url = format!("https://www.google.com/search?q={}", urlencoding::encode(consulta));
    abrir_con_windows(&url, None);
    format!("Buscando '{consulta}' en internet.")
}

const SITIOS: &[(&str, &str)] = &[
    ("youtube", "https://www.youtube.com"),
    ("facebook", "https://www.facebook.com"),
    ("tiktok", "https://www.tiktok.com"),
    ("instagram", "https://www.instagram.com"),
    ("gmail", "https://mail.google.com"),
    ("correo", "https://mail.google.com"),
    ("google", "https://www.google.com"),
    ("whatsapp", "https://web.whatsapp.com"),
    ("netflix", "https://www.netflix.com"),
    ("spotify", "https://open.spotify.com"),
    ("wikipedia", "https://es.wikipedia.org"),
    ("drive", "https://drive.google.com"),
    ("canva", "https://www.canva.com"),
    ("capcut", "https://www.capcut.com"),
    ("github", "https://github.com"),
    ("twitch", "https://www.twitch.tv"),
];

pub fn abrir_pagina(sitio: &str) -> String {
    let s = sitio.trim().to_lowercase();
    if s.is_empty() {
        return "Dígame qué página abrir.".into();
    }
    let compacto = s.replace(' ', "");
    let url = SITIOS
        .iter()
        .find(|(k, _)| *k == compacto)
        .map(|(_, u)| u.to_string())
        .unwrap_or_else(|| {
            if s.starts_with("http") {
                s.clone()
            } else if s.contains('.') {
                format!("https://{s}")
            } else {
                format!("https://{compacto}.com")
            }
        });
    abrir_con_windows(&url, None);
    format!("Abriendo {s}.")
}

/// Primer video de YouTube para la busqueda: (id, titulo).
pub fn primer_video(consulta: &str) -> Option<(String, String)> {
    let html = cliente()
        .get(format!(
            "https://www.youtube.com/results?search_query={}",
            urlencoding::encode(consulta)
        ))
        .header("Accept-Language", "es")
        .send()
        .ok()?
        .text()
        .ok()?;
    let id = Regex::new(r#""videoId":"([\w-]{11})""#).ok()?.captures(&html)?[1].to_string();
    let patron = format!(r#"(?s)"videoId":"{id}".{{0,900}}?"title":\{{"runs":\[\{{"text":"(.*?)""#);
    let titulo = Regex::new(&patron)
        .ok()
        .and_then(|r| r.captures(&html).map(|c| c[1].to_string()))
        .unwrap_or_else(|| consulta.to_string());
    Some((id, titulo))
}

/// Abre la direccion en una ventana propia del navegador (sin pestañas).
fn ventana_aparte(url: &str) -> bool {
    let candidatos = [
        r"%LOCALAPPDATA%\Vivaldi\Application\vivaldi.exe",
        r"%ProgramFiles%\Vivaldi\Application\vivaldi.exe",
        r"%ProgramFiles%\Google\Chrome\Application\chrome.exe",
        r"%ProgramFiles(x86)%\Google\Chrome\Application\chrome.exe",
        r"%LOCALAPPDATA%\Google\Chrome\Application\chrome.exe",
        r"%ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe",
        r"%ProgramFiles%\Microsoft\Edge\Application\msedge.exe",
    ];
    for c in candidatos {
        let ruta = expandir(c);
        if std::path::Path::new(&ruta).exists()
            && std::process::Command::new(&ruta)
                .args(["--new-window", &format!("--app={url}")])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .is_ok()
        {
            return true;
        }
    }
    false
}

pub fn expandir(ruta: &str) -> String {
    let re = Regex::new(r"%([^%]+)%").unwrap();
    re.replace_all(ruta, |c: &regex::Captures| std::env::var(&c[1]).unwrap_or_default())
        .into_owned()
}

pub fn poner_musica(busqueda: &str) -> String {
    if busqueda.is_empty() {
        return "Dígame qué música quiere escuchar.".into();
    }
    let video = primer_video(busqueda);
    let url = match &video {
        Some((id, _)) => format!("https://www.youtube.com/watch?v={id}"),
        None => format!(
            "https://www.youtube.com/results?search_query={}",
            urlencoding::encode(busqueda)
        ),
    };
    let destino = if ventana_aparte(&url) {
        "en una ventana aparte"
    } else {
        abrir_con_windows(&url, None);
        "en el navegador"
    };
    match video {
        Some((_, titulo)) => format!("Reproduciendo {titulo} {destino}."),
        None => format!("Abrí la búsqueda de {busqueda} en YouTube {destino}."),
    }
}

// ---------------- buscar_informacion ----------------

const ARRANQUES: &[&str] = &[
    "quien es", "quién es", "quien fue", "quién fue", "quienes son", "que es", "qué es",
    "que fue", "qué fue", "que son", "qué son", "cuentame sobre", "cuéntame sobre",
    "cuentame de", "cuéntame de", "hablame de", "háblame de", "informacion sobre",
    "información sobre", "buscame", "búscame", "busca sobre", "busca", "dime quien es",
    "dime que es", "dime sobre", "explicame", "explícame",
];

fn tema(consulta: &str) -> String {
    let limpio = |s: &str| s.trim_matches(|c| "¿?¡!.,".contains(c)).trim().to_string();
    let mut t = limpio(&consulta.split_whitespace().collect::<Vec<_>>().join(" "));
    let mut ordenados: Vec<&&str> = ARRANQUES.iter().collect();
    ordenados.sort_by_key(|a| std::cmp::Reverse(a.len()));
    for a in ordenados {
        if t.to_lowercase().starts_with(&format!("{a} ")) {
            t = t[a.len()..].trim().to_string();
            break;
        }
    }
    for art in ["el ", "la ", "los ", "las ", "un ", "una "] {
        if t.to_lowercase().starts_with(art) {
            t = t[art.len()..].to_string();
            break;
        }
    }
    let t = limpio(&t);
    if t.is_empty() { consulta.to_string() } else { t }
}

fn wikipedia(c: &str) -> Option<String> {
    let v: serde_json::Value = cliente()
        .get("https://es.wikipedia.org/w/api.php")
        .query(&[("action", "opensearch"), ("search", c), ("limit", "1"), ("format", "json")])
        .send()
        .ok()?
        .json()
        .ok()?;
    let titulo = v[1][0].as_str()?.to_string();
    let r: serde_json::Value = cliente()
        .get(format!(
            "https://es.wikipedia.org/api/rest_v1/page/summary/{}",
            urlencoding::encode(&titulo)
        ))
        .send()
        .ok()?
        .json()
        .ok()?;
    let ext = r["extract"].as_str()?.trim();
    (!ext.is_empty()).then(|| format!("[Wikipedia — {titulo}] {}", corto(ext, 900)))
}

fn respuesta_rapida(c: &str) -> Option<String> {
    let j: serde_json::Value = cliente()
        .get("https://api.duckduckgo.com/")
        .query(&[("q", c), ("format", "json"), ("no_html", "1"), ("skip_disambig", "1")])
        .send()
        .ok()?
        .json()
        .ok()?;
    let t = j["AbstractText"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or(j["Answer"].as_str().filter(|s| !s.is_empty()))?;
    Some(format!("[{}] {}", j["AbstractSource"].as_str().unwrap_or("DuckDuckGo"), corto(t, 600)))
}

fn resultados_web(c: &str) -> Option<String> {
    let html = cliente()
        .post("https://html.duckduckgo.com/html/")
        .form(&[("q", c)])
        .send()
        .ok()?
        .text()
        .ok()?;
    let re = Regex::new(r#"(?s)result__snippet[^>]*>(.*?)</a>"#).ok()?;
    let etiquetas = Regex::new(r"<[^>]+>").ok()?;
    let mut limpios = Vec::new();
    for cap in re.captures_iter(&html) {
        let t = etiquetas.replace_all(&cap[1], "");
        let t = t
            .replace("&quot;", "\"")
            .replace("&#x27;", "'")
            .replace("&amp;", "&")
            .replace("&nbsp;", " ")
            .replace("&lt;", "<")
            .replace("&gt;", ">");
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.chars().count() > 40 {
            limpios.push(format!("- {}", corto(&t, 320)));
        }
        if limpios.len() == 4 {
            break;
        }
    }
    (!limpios.is_empty()).then(|| format!("[Resultados web actuales]\n{}", limpios.join("\n")))
}

fn corto(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

pub fn buscar_informacion(consulta: &str) -> String {
    if consulta.is_empty() {
        return "Dígame qué información buscar.".into();
    }
    let t = tema(consulta);
    // las tres fuentes a la vez: tarda lo que la mas lenta
    let (t1, t2, c3) = (t.clone(), t.clone(), consulta.to_string());
    let h1 = std::thread::spawn(move || respuesta_rapida(&t1));
    let h2 = std::thread::spawn(move || wikipedia(&t2));
    let h3 = std::thread::spawn(move || resultados_web(&c3));
    let partes: Vec<String> = [h1, h2, h3]
        .into_iter()
        .filter_map(|h| h.join().ok().flatten())
        .collect();
    if partes.is_empty() {
        format!("No encontré información sobre '{consulta}'. Puede intentar con otras palabras.")
    } else {
        partes.join("\n\n")
    }
}
