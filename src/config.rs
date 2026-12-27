//! Datos de quien usa Jarvis y ajustes del programa.
//!
//! Nombre, ciudad y pais se leen de "PEGA AQUI TUS CLAVES/3 - TUS DATOS.txt"
//! (igual que la version en Python). El resto va en datos/ajustes.json.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    /// Modelo de Claude: "haiku" (rapido), "sonnet" u "opus".
    pub modelo: String,
    /// Segundos que sigue escuchando sin decir "Jarvis" tras responder.
    pub conversacion_seg: u64,
    /// Umbral fijo de voz (0 = calibrar al arrancar).
    pub umbral_voz: f32,
    /// Velocidad de la voz de Windows, de -10 a 10.
    pub velocidad_voz: i32,
    /// Abrir en pantalla completa (false = ventana flotante).
    pub pantalla_completa: bool,
    /// Se puede cortar a Jarvis hablando por encima.
    pub interrupcion: bool,
    /// Parte del nombre del microfono a usar ("" = el predeterminado de Windows).
    pub microfono: String,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            modelo: "haiku".into(),
            conversacion_seg: 45,
            umbral_voz: 0.0,
            velocidad_voz: 1,
            pantalla_completa: true,
            interrupcion: true,
            microfono: "Wave:3".into(),
        }
    }
}

pub struct Config {
    pub nombre: String,
    pub ciudad: String,
    pub pais: String,
    pub ajustes: Ajustes,
}

static CONFIG: OnceLock<Config> = OnceLock::new();

pub fn get() -> &'static Config {
    CONFIG.get_or_init(cargar)
}

/// Carpeta del proyecto: la que contiene "web". Sube desde el exe
/// (target/release/jarvis.exe -> raiz del repositorio).
pub fn base() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let mut d = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    for _ in 0..5 {
        if d.join("web").join("mark1.html").exists() {
            return d;
        }
        match d.parent() {
            Some(p) => d = p.to_path_buf(),
            None => break,
        }
    }
    exe.parent().map(Path::to_path_buf).unwrap_or_default()
}

pub fn datos() -> PathBuf {
    let d = base().join("datos");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn log(msg: &str) {
    use std::io::Write;
    let linea = format!("{} {}\n", chrono::Local::now().format("%H:%M:%S%.3f"), msg);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(datos().join("jarvis.log"))
    {
        let _ = f.write_all(linea.as_bytes());
    }
}

fn cargar() -> Config {
    let mut nombre = String::new();
    let mut ciudad = String::new();
    let mut pais = String::new();

    let carpeta = base().join("PEGA AQUI TUS CLAVES");
    if let Ok(entradas) = std::fs::read_dir(&carpeta) {
        for e in entradas.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("txt") {
                continue;
            }
            let texto = std::fs::read_to_string(&p).unwrap_or_default();
            for linea in texto.trim_start_matches('\u{feff}').lines() {
                let Some((k, v)) = linea.split_once('=') else { continue };
                let v = v.trim().trim_matches(|c| c == '"' || c == '\'').to_string();
                if v.is_empty() {
                    continue;
                }
                match k.trim() {
                    "NOMBRE" => nombre = v,
                    "CIUDAD" => ciudad = v,
                    "PAIS" => pais = v,
                    _ => {}
                }
            }
        }
    }

    let ruta = datos().join("ajustes.json");
    let ajustes: Ajustes = std::fs::read_to_string(&ruta)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    // Se reescribe para que aparezcan los ajustes nuevos con su valor por defecto.
    let _ = std::fs::write(&ruta, serde_json::to_string_pretty(&ajustes).unwrap_or_default());

    Config {
        nombre,
        ciudad: if ciudad.is_empty() { "Madrid".into() } else { ciudad },
        pais: if pais.is_empty() { "España".into() } else { pais },
        ajustes,
    }
}

impl Config {
    pub fn lugar(&self) -> String {
        format!("{},{}", self.ciudad, self.pais)
    }
    pub fn trato(&self) -> String {
        format!("señor {}", self.nombre).trim().to_string()
    }
}
