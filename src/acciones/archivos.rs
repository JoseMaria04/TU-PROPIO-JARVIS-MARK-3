//! Buscar y abrir archivos y carpetas del usuario.

use std::path::{Path, PathBuf};

use super::abrir_con_windows;
use crate::activacion::sin_tildes;

const MAX_ENTRADAS: usize = 60_000;
const PROFUNDIDAD: usize = 5;
const SALTAR: &[&str] = &[
    "node_modules", ".git", "target", "__pycache__", ".venv", "venv", "appdata", ".cache",
    "$recycle.bin",
];

fn carpetas_base() -> Vec<(String, PathBuf)> {
    let home = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default());
    let mut v = Vec::new();
    for (nombre, sub) in [
        ("escritorio", "Desktop"),
        ("documentos", "Documents"),
        ("descargas", "Downloads"),
        ("imagenes", "Pictures"),
        ("videos", "Videos"),
        ("musica", "Music"),
    ] {
        for base in [home.join(sub), home.join("OneDrive").join(sub)] {
            if base.is_dir() {
                v.push((nombre.to_string(), base));
            }
        }
    }
    v
}

fn normalizar(s: &str) -> String {
    sin_tildes(&s.to_lowercase())
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

const RELLENO: &[&str] = &[
    "el", "la", "los", "las", "un", "una", "de", "del", "mi", "mis", "archivo", "documento",
    "carpeta", "fichero", "que", "se", "llama",
];

fn tokens(consulta: &str) -> Vec<String> {
    normalizar(consulta)
        .split(' ')
        .filter(|t| !t.is_empty() && !RELLENO.contains(t))
        .map(String::from)
        .collect()
}

fn puntaje(nombre: &str, tokens: &[String]) -> i32 {
    let n = normalizar(nombre);
    let palabras: Vec<&str> = n.split(' ').collect();
    let mut total = 0;
    for t in tokens {
        if palabras.contains(&t.as_str()) {
            total += 10;
        } else if palabras.iter().any(|p| p.starts_with(t.as_str())) {
            total += 7;
        } else if n.contains(t.as_str()) {
            total += 4;
        } else {
            return 0; // todas las palabras tienen que aparecer
        }
    }
    total - (palabras.len() as i32 - tokens.len() as i32).max(0)
}

/// Recorre las carpetas del usuario. `dirs` = buscar carpetas en vez de archivos.
fn buscar(tokens: &[String], dirs: bool) -> Vec<(i32, PathBuf)> {
    let mut encontrados = Vec::new();
    let mut vistos = 0usize;
    let mut pila: Vec<(PathBuf, usize)> = carpetas_base().into_iter().map(|(_, p)| (p, 0)).collect();
    while let Some((dir, nivel)) = pila.pop() {
        let Ok(entradas) = std::fs::read_dir(&dir) else { continue };
        for e in entradas.flatten() {
            vistos += 1;
            if vistos > MAX_ENTRADAS {
                break;
            }
            let p = e.path();
            let nombre = e.file_name().to_string_lossy().to_string();
            let es_dir = p.is_dir();
            if es_dir {
                if nombre.starts_with('.') || SALTAR.contains(&nombre.to_lowercase().as_str()) {
                    continue;
                }
                if nivel + 1 < PROFUNDIDAD {
                    pila.push((p.clone(), nivel + 1));
                }
            }
            if es_dir != dirs {
                continue;
            }
            let base = if dirs {
                nombre.clone()
            } else {
                Path::new(&nombre).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(nombre.clone())
            };
            let s = puntaje(&base, tokens);
            if s > 0 {
                encontrados.push((s, p));
            }
        }
    }
    encontrados.sort_by(|a, b| b.0.cmp(&a.0));
    encontrados
}

pub fn buscar_archivo(nombre: &str) -> String {
    let t = tokens(nombre);
    if t.is_empty() {
        return "Dígame cómo se llama el archivo.".into();
    }
    let r = buscar(&t, false);
    if r.is_empty() {
        return format!("No encontré archivos con '{nombre}' en sus carpetas.");
    }
    let lista: Vec<String> = r.iter().take(8).map(|(_, p)| p.to_string_lossy().to_string()).collect();
    format!("Encontré {} archivo(s). Los mejores:\n{}", r.len(), lista.join("\n"))
}

pub fn abrir_archivo(nombre: &str) -> String {
    // una ruta completa se abre tal cual
    if Path::new(nombre).is_file() {
        abrir_con_windows(nombre, None);
        return format!("Abriendo {nombre}.");
    }
    let t = tokens(nombre);
    match buscar(&t, false).first() {
        Some((_, p)) => {
            abrir_con_windows(&p.to_string_lossy(), None);
            format!("Abriendo {}.", p.file_name().unwrap_or_default().to_string_lossy())
        }
        None => format!("No encontré ningún archivo con '{nombre}'."),
    }
}

pub fn abrir_carpeta(nombre: &str) -> String {
    let n = normalizar(nombre);
    if Path::new(nombre).is_dir() {
        abrir_con_windows(nombre, None);
        return format!("Abriendo {nombre}.");
    }
    if let Some((_, p)) = carpetas_base().into_iter().find(|(k, _)| n.contains(k.as_str())) {
        abrir_con_windows(&p.to_string_lossy(), None);
        return format!("Abriendo {}.", p.to_string_lossy());
    }
    let t = tokens(nombre);
    match buscar(&t, true).first() {
        Some((_, p)) => {
            abrir_con_windows(&p.to_string_lossy(), None);
            format!("Abriendo la carpeta {}.", p.to_string_lossy())
        }
        None => format!("No encontré ninguna carpeta llamada '{nombre}'."),
    }
}
