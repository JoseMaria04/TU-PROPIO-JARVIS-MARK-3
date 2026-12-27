//! Datos de quien usa Jarvis y ajustes del programa.
//!
//! Nombre, ciudad y pais estan en "PEGA AQUI TUS CLAVES/3 - TUS DATOS.txt"
//! (igual que la version en Python) y se leen en cada pedido, asi Jarvis puede
//! cambiarlos al vuelo. Los ajustes van en datos/ajustes.json.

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
    /// Pantalla en la que se abre, contando de izquierda a derecha (0 = la principal).
    pub monitor: u32,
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
            monitor: 0,
        }
    }
}

pub struct Config {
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

fn ruta_ajustes() -> PathBuf {
    datos().join("ajustes.json")
}

fn cargar() -> Config {
    let ajustes: Ajustes = std::fs::read_to_string(ruta_ajustes())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    // Se reescribe para que aparezcan los ajustes nuevos con su valor por defecto.
    let _ = std::fs::write(ruta_ajustes(), serde_json::to_string_pretty(&ajustes).unwrap_or_default());
    Config { ajustes }
}

/// Cambia un ajuste en el archivo (se aplica al volver a abrir Jarvis, salvo
/// los que se aplican al momento desde quien lo llama).
pub fn guardar_ajuste(clave: &str, valor: serde_json::Value) -> Result<(), String> {
    let mut v: serde_json::Value = std::fs::read_to_string(ruta_ajustes())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::to_value(Ajustes::default()).unwrap());
    if v.get(clave).is_none() {
        return Err(format!("no existe el ajuste '{clave}'"));
    }
    v[clave] = valor;
    // comprobar que sigue siendo valido antes de guardarlo
    serde_json::from_value::<Ajustes>(v.clone()).map_err(|e| e.to_string())?;
    std::fs::write(ruta_ajustes(), serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())
}

// ---------------- datos personales ----------------

pub struct Personales {
    pub nombre: String,
    pub ciudad: String,
    pub pais: String,
}

impl Personales {
    pub fn lugar(&self) -> String {
        format!("{},{}", self.ciudad, self.pais)
    }
    pub fn trato(&self) -> String {
        format!("señor {}", self.nombre).trim().to_string()
    }
    /// La ciudad sin provincia: "Pedrera,Sevilla" -> "Pedrera".
    pub fn ciudad_corta(&self) -> String {
        self.ciudad.split(',').next().unwrap_or("").trim().to_string()
    }
}

fn ruta_personales() -> PathBuf {
    base().join("PEGA AQUI TUS CLAVES").join("3 - TUS DATOS.txt")
}

pub fn personales() -> Personales {
    let mut p = Personales { nombre: String::new(), ciudad: String::new(), pais: String::new() };
    let texto = std::fs::read_to_string(ruta_personales()).unwrap_or_default();
    for linea in texto.trim_start_matches('\u{feff}').lines() {
        let Some((k, v)) = linea.split_once('=') else { continue };
        let v = v.trim().trim_matches(|c| c == '"' || c == '\'').to_string();
        match k.trim() {
            "NOMBRE" => p.nombre = v,
            "CIUDAD" => p.ciudad = v,
            "PAIS" => p.pais = v,
            _ => {}
        }
    }
    if p.ciudad.is_empty() {
        p.ciudad = "Madrid".into();
    }
    if p.pais.is_empty() {
        p.pais = "España".into();
    }
    p
}

/// campo: "nombre", "ciudad" o "pais".
pub fn cambiar_personal(campo: &str, valor: &str) -> Result<(), String> {
    let clave = match campo {
        "nombre" => "NOMBRE",
        "ciudad" => "CIUDAD",
        "pais" | "país" => "PAIS",
        otro => return Err(format!("no conozco el dato '{otro}'")),
    };
    let p = personales();
    let (mut n, mut c, mut pa) = (p.nombre, p.ciudad, p.pais);
    match clave {
        "NOMBRE" => n = valor.into(),
        "CIUDAD" => c = valor.into(),
        _ => pa = valor.into(),
    }
    let texto = format!("# TUS DATOS\r\n\r\nNOMBRE={n}\r\n\r\nCIUDAD={c}\r\n\r\nPAIS={pa}\r\n");
    std::fs::write(ruta_personales(), texto).map_err(|e| e.to_string())
}
