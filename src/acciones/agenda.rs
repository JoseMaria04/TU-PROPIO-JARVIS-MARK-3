//! Agenda y habitos: tareas con fecha y hora, habitos diarios con racha y
//! recordatorios hablados.

use chrono::{Duration, Local, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
struct Agenda {
    #[serde(default)]
    tareas: Vec<Tarea>,
    #[serde(default)]
    habitos: Vec<Habito>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Tarea {
    texto: String,
    #[serde(default)]
    fecha: String,
    #[serde(default)]
    hora: String,
    #[serde(default)]
    hecha: bool,
    #[serde(default)]
    avisada: bool,
    #[serde(default)]
    creada: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Habito {
    texto: String,
    #[serde(default)]
    hora: String,
    #[serde(default)]
    dias_hechos: Vec<String>,
    #[serde(default)]
    avisado: String,
}

fn ruta() -> std::path::PathBuf {
    crate::config::datos().join("agenda.json")
}

fn cargar() -> Agenda {
    std::fs::read_to_string(ruta())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn guardar(a: &Agenda) {
    let _ = std::fs::write(ruta(), serde_json::to_string_pretty(a).unwrap_or_default());
}

fn hoy() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn agendar(texto: &str, fecha: &str, hora: &str) -> String {
    if texto.is_empty() {
        return "No había tarea que agendar.".into();
    }
    let mut a = cargar();
    a.tareas.push(Tarea {
        texto: texto.into(),
        fecha: fecha.into(),
        hora: hora.into(),
        hecha: false,
        avisada: false,
        creada: hoy(),
    });
    guardar(&a);
    let mut cuando = String::new();
    if !fecha.is_empty() {
        cuando += &format!(" para el {fecha}");
    }
    if !hora.is_empty() {
        cuando += &format!(" a las {hora}");
    }
    format!("Agendado{cuando}: {texto}")
}

pub fn ver(filtro: &str) -> String {
    let a = cargar();
    let hoy_d = Local::now().date_naive();
    let f = if filtro.is_empty() { "hoy" } else { filtro };
    let entra = |t: &Tarea| -> bool {
        if t.hecha {
            return false;
        }
        let Ok(fecha) = NaiveDate::parse_from_str(&t.fecha, "%Y-%m-%d") else {
            return matches!(f, "todo" | "hoy");
        };
        match f {
            "hoy" => fecha <= hoy_d,
            "manana" | "mañana" => fecha == hoy_d + Duration::days(1),
            "semana" => fecha >= hoy_d && fecha <= hoy_d + Duration::days(7),
            _ => true,
        }
    };
    let mut tareas: Vec<&Tarea> = a.tareas.iter().filter(|t| entra(t)).collect();
    tareas.sort_by_key(|t| (if t.fecha.is_empty() { "9999".into() } else { t.fecha.clone() }, t.hora.clone()));
    let mut lineas: Vec<String> = tareas
        .iter()
        .map(|t| {
            let mut d = String::new();
            if !t.fecha.is_empty() {
                d += &format!(" el {}", t.fecha);
            }
            if !t.hora.is_empty() {
                d += &format!(" a las {}", t.hora);
            }
            format!("- {}{d}", t.texto)
        })
        .collect();
    if f == "hoy" {
        for h in &a.habitos {
            let marca = if h.dias_hechos.contains(&hoy()) { "ya cumplido hoy" } else { "pendiente hoy" };
            let hora = if h.hora.is_empty() { String::new() } else { format!(" ({})", h.hora) };
            lineas.push(format!("- Hábito: {}{hora} [{marca}]", h.texto));
        }
    }
    if lineas.is_empty() {
        "No hay nada pendiente en ese periodo.".into()
    } else {
        lineas.join("\n")
    }
}

fn posicion_tarea(a: &Agenda, b: &str) -> Option<usize> {
    let b = b.to_lowercase();
    a.tareas.iter().position(|t| !t.hecha && !b.is_empty() && t.texto.to_lowercase().contains(&b))
}

pub fn completar(b: &str) -> String {
    let mut a = cargar();
    let Some(i) = posicion_tarea(&a, b) else { return "No encontré esa tarea pendiente.".into() };
    a.tareas[i].hecha = true;
    let t = a.tareas[i].texto.clone();
    guardar(&a);
    format!("Tarea completada: {t}")
}

pub fn eliminar(b: &str) -> String {
    let mut a = cargar();
    let Some(i) = posicion_tarea(&a, b) else { return "No encontré esa tarea pendiente.".into() };
    let t = a.tareas.remove(i).texto;
    guardar(&a);
    format!("Tarea eliminada: {t}")
}

pub fn crear_habito(texto: &str, hora: &str) -> String {
    if texto.is_empty() {
        return "No había hábito que crear.".into();
    }
    let mut a = cargar();
    if a.habitos.iter().any(|h| h.texto.eq_ignore_ascii_case(texto)) {
        return "Ese hábito ya existe.".into();
    }
    a.habitos.push(Habito { texto: texto.into(), hora: hora.into(), dias_hechos: vec![], avisado: String::new() });
    guardar(&a);
    let extra = if hora.is_empty() { String::new() } else { format!(" (recordatorio a las {hora})") };
    format!("Hábito creado: {texto}{extra}")
}

fn racha(dias: &[String]) -> u32 {
    let mut r = 0;
    let mut d = Local::now().date_naive();
    while dias.contains(&d.format("%Y-%m-%d").to_string()) {
        r += 1;
        d -= Duration::days(1);
    }
    r
}

pub fn marcar_habito(b: &str) -> String {
    let mut a = cargar();
    let b = b.to_lowercase();
    let Some(h) = a.habitos.iter_mut().find(|h| !b.is_empty() && h.texto.to_lowercase().contains(&b)) else {
        return "No encontré ese hábito.".into();
    };
    if h.dias_hechos.contains(&hoy()) {
        return format!("Ya había cumplido '{}' hoy. Racha: {} días.", h.texto, racha(&h.dias_hechos));
    }
    h.dias_hechos.push(hoy());
    let msg = format!("Cumplido: {}. Racha actual: {} día(s) seguidos.", h.texto, racha(&h.dias_hechos));
    guardar(&a);
    msg
}

pub fn eliminar_habito(b: &str) -> String {
    let mut a = cargar();
    let b = b.to_lowercase();
    let Some(i) = a.habitos.iter().position(|h| !b.is_empty() && h.texto.to_lowercase().contains(&b)) else {
        return "No encontré ese hábito.".into();
    };
    let t = a.habitos.remove(i).texto;
    guardar(&a);
    format!("Hábito eliminado: {t}")
}

/// Avisos que ya vencieron y no se anunciaron (los marca como avisados).
pub fn recordatorios_pendientes() -> Vec<String> {
    let mut a = cargar();
    let ahora = Local::now().format("%H:%M").to_string();
    let hoy = hoy();
    let mut avisos = Vec::new();
    for t in a.tareas.iter_mut() {
        if t.hecha || t.avisada || t.hora.is_empty() {
            continue;
        }
        let fecha = if t.fecha.is_empty() { hoy.clone() } else { t.fecha.clone() };
        if fecha <= hoy && t.hora <= ahora {
            avisos.push(format!("Señor, le recuerdo: {}, programado para las {}.", t.texto, t.hora));
            t.avisada = true;
        }
    }
    for h in a.habitos.iter_mut() {
        if h.hora.is_empty() || h.dias_hechos.contains(&hoy) || h.avisado == hoy {
            continue;
        }
        if h.hora <= ahora {
            avisos.push(format!("Señor, es hora de su hábito: {}.", h.texto));
            h.avisado = hoy.clone();
        }
    }
    if !avisos.is_empty() {
        guardar(&a);
    }
    avisos
}

pub fn resumen_hoy() -> Option<String> {
    let t = ver("hoy");
    (!t.starts_with("No hay nada")).then_some(t)
}
