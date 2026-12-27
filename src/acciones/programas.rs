//! Lanzador de programas y juegos.
//!
//! Resuelve el nombre hablado buscando, en este orden: atajos del sistema,
//! juegos de Steam, accesos directos del Menu Inicio y 'App Paths' del registro.

use std::path::{Path, PathBuf};

use super::abrir_con_windows;
use super::web::expandir;
use crate::activacion::sin_tildes;

const ATAJOS: &[(&str, &str)] = &[
    ("calculadora", "calc"), ("calc", "calc"),
    ("bloc de notas", "notepad"), ("notas", "notepad"), ("notepad", "notepad"),
    ("paint", "mspaint"), ("cmd", "cmd"), ("consola", "cmd"),
    ("simbolo del sistema", "cmd"), ("powershell", "powershell"),
    ("terminal", "wt"), ("explorador", "explorer"),
    ("explorador de archivos", "explorer"), ("administrador de tareas", "taskmgr"),
    ("panel de control", "control"), ("configuracion", "ms-settings:"),
    ("ajustes", "ms-settings:"), ("registro", "regedit"),
];

const IGNORAR: &[&str] = &[
    "uninstall", "desinstalar", "help", "manual", "documentation", "documentacion",
    "release notes", "readme", "website", "sitio web", "what's new", "eula", "licencia",
    "changelog",
];

const RELLENO: &[&str] = &[
    "programa", "programas", "aplicacion", "app", "juego", "el", "la", "los", "las", "de",
    "del", "mi", "abre", "abrir", "ejecuta", "ejecutar", "lanza", "lanzar", "inicia",
    "iniciar", "arranca", "corre",
];

enum Destino {
    Ruta(PathBuf),
    Steam(String),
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

fn sin_relleno(s: &str) -> String {
    normalizar(s)
        .split(' ')
        .filter(|p| !RELLENO.contains(p))
        .collect::<Vec<_>>()
        .join(" ")
}

fn indice_lnk() -> Vec<(String, Destino)> {
    let mut items = Vec::new();
    for base in [
        expandir(r"%APPDATA%\Microsoft\Windows\Start Menu\Programs"),
        expandir(r"%ProgramData%\Microsoft\Windows\Start Menu\Programs"),
    ] {
        recorrer(Path::new(&base), &mut items);
    }
    items
}

fn recorrer(dir: &Path, items: &mut Vec<(String, Destino)>) {
    let Ok(entradas) = std::fs::read_dir(dir) else { return };
    for e in entradas.flatten() {
        let p = e.path();
        if p.is_dir() {
            recorrer(&p, items);
        } else if p.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("lnk")) == Some(true) {
            let nombre = p.file_stem().and_then(|x| x.to_str()).unwrap_or("").to_string();
            let bajo = nombre.to_lowercase();
            if !IGNORAR.iter().any(|x| bajo.contains(x)) {
                items.push((nombre, Destino::Ruta(p)));
            }
        }
    }
}

fn juegos_steam() -> Vec<(String, Destino)> {
    let mut bibliotecas: Vec<PathBuf> = Vec::new();
    for raiz in [
        r"C:\Program Files (x86)\Steam".to_string(),
        r"C:\Program Files\Steam".to_string(),
        expandir(r"%LOCALAPPDATA%\Steam"),
    ] {
        let apps = Path::new(&raiz).join("steamapps");
        if !apps.is_dir() {
            continue;
        }
        bibliotecas.push(apps.clone());
        // otras bibliotecas en otros discos
        if let Ok(vdf) = std::fs::read_to_string(apps.join("libraryfolders.vdf")) {
            let re = regex::Regex::new(r#""path"\s+"([^"]+)""#).unwrap();
            for c in re.captures_iter(&vdf) {
                let p = PathBuf::from(c[1].replace("\\\\", "\\")).join("steamapps");
                if p.is_dir() && !bibliotecas.contains(&p) {
                    bibliotecas.push(p);
                }
            }
        }
    }
    let re_id = regex::Regex::new(r#""appid"\s+"(\d+)""#).unwrap();
    let re_nombre = regex::Regex::new(r#""name"\s+"([^"]+)""#).unwrap();
    let mut juegos = Vec::new();
    for b in bibliotecas {
        let Ok(entradas) = std::fs::read_dir(&b) else { continue };
        for e in entradas.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) {
                continue;
            }
            let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
            if let (Some(id), Some(nombre)) = (re_id.captures(&t), re_nombre.captures(&t)) {
                let nombre = nombre[1].to_string();
                if !nombre.to_lowercase().contains("redistributable") && !nombre.contains("Steamworks") {
                    juegos.push((nombre, Destino::Steam(id[1].to_string())));
                }
            }
        }
    }
    juegos
}

fn app_paths() -> Vec<(String, Destino)> {
    use winreg::enums::*;
    use winreg::RegKey;
    let mut items = Vec::new();
    for raiz in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Ok(k) = RegKey::predef(raiz)
            .open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths")
        else {
            continue;
        };
        for nombre in k.enum_keys().flatten() {
            if let Ok(sub) = k.open_subkey(&nombre) {
                if let Ok(ruta) = sub.get_value::<String, _>("") {
                    let ruta = expandir(ruta.trim_matches('"'));
                    let base = nombre.trim_end_matches(".exe").trim_end_matches(".EXE").to_string();
                    items.push((base, Destino::Ruta(PathBuf::from(ruta))));
                }
            }
        }
    }
    items
}

fn todos() -> Vec<(String, Destino)> {
    let mut v = juegos_steam();
    v.extend(indice_lnk());
    v.extend(app_paths());
    v
}

/// Puntua lo bien que encaja un nombre instalado con lo pedido (0 = nada).
fn puntaje(pedido: &str, nombre: &str) -> f32 {
    let n = normalizar(nombre);
    if n.is_empty() || pedido.is_empty() {
        return 0.0;
    }
    if n == pedido {
        return 100.0;
    }
    if n.replace(' ', "") == pedido.replace(' ', "") {
        return 95.0;
    }
    if n.starts_with(&format!("{pedido} ")) {
        return 85.0 - (n.len() as f32 * 0.1);
    }
    let palabras: Vec<&str> = n.split(' ').collect();
    let pedidas: Vec<&str> = pedido.split(' ').collect();
    if pedidas.iter().all(|p| palabras.contains(p)) {
        return 75.0 - (palabras.len() as f32);
    }
    if n.contains(pedido) && pedido.len() >= 3 {
        return 60.0 - (n.len() as f32 * 0.1);
    }
    // iniciales: "gta" -> "grand theft auto"
    let iniciales: String = palabras.iter().filter_map(|p| p.chars().next()).collect();
    if iniciales.len() >= 2 && iniciales == pedido.replace(' ', "") {
        return 55.0;
    }
    // parecido letra a letra, para errores del reconocimiento de voz
    let p = parecido(pedido, &n);
    if p >= 0.8 {
        return 50.0 * p;
    }
    0.0
}

fn parecido(a: &str, b: &str) -> f32 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 0..a.len() {
        for j in 0..b.len() {
            dp[i + 1][j + 1] = if a[i] == b[j] { dp[i][j] + 1 } else { dp[i][j + 1].max(dp[i + 1][j]) };
        }
    }
    2.0 * dp[a.len()][b.len()] as f32 / (a.len() + b.len()).max(1) as f32
}

pub fn abrir(nombre: &str) -> String {
    if nombre.is_empty() {
        return "Dígame qué programa abrir.".into();
    }
    let pedido = sin_relleno(nombre);
    let bajo = normalizar(nombre);

    for (k, cmd) in ATAJOS {
        if bajo == *k || pedido == *k || bajo.replace(' ', "") == k.replace(' ', "") {
            return if abrir_con_windows(cmd, None) {
                format!("Abriendo {nombre}.")
            } else {
                format!("No pude abrir {nombre}.")
            };
        }
    }

    let candidatos = todos();
    let mejor = candidatos
        .iter()
        .map(|(n, d)| (puntaje(&pedido, n), n, d))
        .filter(|(p, _, _)| *p > 0.0)
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

    match mejor {
        Some((_, n, Destino::Steam(id))) => {
            abrir_con_windows(&format!("steam://rungameid/{id}"), None);
            format!("Lanzando {n} desde Steam.")
        }
        Some((_, n, Destino::Ruta(r))) => {
            if abrir_con_windows(&r.to_string_lossy(), None) {
                format!("Abriendo {n}.")
            } else {
                format!("Encontré {n} pero no pude abrirlo.")
            }
        }
        None => {
            if abrir_con_windows(nombre, None) {
                format!("Abriendo {nombre}.")
            } else {
                format!("No encontré ningún programa llamado {nombre}.")
            }
        }
    }
}

pub fn listar(filtro: &str) -> String {
    let f = normalizar(filtro);
    let mut nombres: Vec<String> = todos()
        .into_iter()
        .map(|(n, _)| n)
        .filter(|n| f.is_empty() || normalizar(n).contains(&f))
        .collect();
    nombres.sort_by_key(|n| n.to_lowercase());
    nombres.dedup_by_key(|n| n.to_lowercase());
    if nombres.is_empty() {
        return "No encontré programas con ese filtro.".into();
    }
    let total = nombres.len();
    let muestra: Vec<String> = nombres.into_iter().take(60).collect();
    format!("{total} programas y juegos. Algunos: {}", muestra.join(", "))
}
