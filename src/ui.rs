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
pub fn pantalla_propia(accion: &str) -> bool {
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
        _ => false,
    }
}
