//! Comunicacion con la pantalla de MARK 3 (web/mark1.html).

use serde_json::Value;
use std::sync::OnceLock;
use tauri::{AppHandle, Manager};

static APP: OnceLock<AppHandle> = OnceLock::new();

pub fn registrar(app: AppHandle) {
    let _ = APP.set(app);
}

pub fn app() -> Option<&'static AppHandle> {
    APP.get()
}

/// Llama una funcion JavaScript de la pagina: js("setEstado", &[json!("escuchando")]).
pub fn js(funcion: &str, args: &[Value]) {
    let Some(app) = APP.get() else { return };
    let Some(w) = app.get_webview_window("main") else { return };
    let params: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let codigo = format!(
        "try{{ if(typeof {f}==='function') {f}({p}); }}catch(e){{}}",
        f = funcion,
        p = params.join(",")
    );
    let _ = w.eval(&codigo);
}

pub fn estado(e: &str) {
    js("setEstado", &[e.into()]);
}

/// quien: "tu", "jarvis" o "sys".
pub fn log(quien: &str, texto: &str) {
    js("addLog", &[quien.into(), texto.into()]);
}

pub fn mostrar_visual(tipo: &str, datos: Value) {
    match tipo {
        "__abrir__" => js("abrirWidget", &[datos.get("widget").cloned().unwrap_or_default()]),
        "__cerrar__" => js("cerrarWidget", &[datos.get("widget").cloned().unwrap_or_default()]),
        _ => js("mostrarVisual", &[tipo.into(), datos]),
    }
}

pub fn limpiar_visual() {
    js("limpiarVisual", &[]);
}

/// Jarvis se minimiza, se oculta o vuelve a mostrarse.
pub fn pantalla_propia(accion: &str, numero: i64) -> bool {
    let Some(app) = APP.get() else { return false };
    let Some(w) = app.get_webview_window("main") else { return false };
    match accion {
        "minimizar" => w.minimize().is_ok(),
        "ocultar" => w.hide().is_ok(),
        "mostrar" => {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            true
        }
        "monitor" => {
            if mover_a_monitor(&w, numero) {
                let _ = crate::config::guardar_ajuste("monitor", serde_json::json!(numero));
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

/// Lleva la ventana de Jarvis a la pantalla N (de izquierda a derecha, desde 1).
pub fn mover_a_monitor(w: &tauri::WebviewWindow, numero: i64) -> bool {
    let Ok(mut lista) = w.available_monitors() else { return false };
    lista.sort_by_key(|m| (m.position().x, m.position().y));
    let Some(m) = lista.get((numero - 1).max(0) as usize) else { return false };
    let completa = w.is_fullscreen().unwrap_or(false);
    if completa {
        let _ = w.set_fullscreen(false);
    }
    let pos = *m.position();
    let _ = w.set_position(tauri::PhysicalPosition::new(pos.x + 40, pos.y + 40));
    if completa {
        let _ = w.set_fullscreen(true);
    }
    true
}
