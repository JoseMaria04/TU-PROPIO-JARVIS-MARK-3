//! JARVIS MARK 3 en Rust.
//!
//!   jarvis.exe          -> la aplicacion (pantalla, oido, voz y cerebro)
//!   jarvis.exe --mcp    -> servidor de herramientas que usa Claude Code

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod acciones;
mod activacion;
mod cerebro;
mod config;
mod datos;
mod hablar;
mod mcp;
mod oido;
mod ui;
mod voz;

use rand::seq::SliceRandom;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tauri::{WebviewUrl, WebviewWindowBuilder};

use config::log;

static ESCUCHAR_YA: AtomicBool = AtomicBool::new(false);
static CEREBRO: OnceLock<cerebro::Cerebro> = OnceLock::new();

/// Lo que la pagina espera de pywebview, hecho con Tauri.
const PUENTE: &str = r#"
window.pywebview = { api: {
  escuchar_ya: () => window.__TAURI__.core.invoke('escuchar_ya'),
  salir: () => window.__TAURI__.core.invoke('salir'),
  abrir: (que) => window.__TAURI__.core.invoke('abrir', { que }),
}};
"#;

#[tauri::command]
fn escuchar_ya() -> bool {
    ESCUCHAR_YA.store(true, Ordering::SeqCst);
    true
}

#[tauri::command]
fn salir(app: tauri::AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn abrir(que: String) -> bool {
    let destino = match que.as_str() {
        "sistema" => "taskmgr",
        "archivos" => "explorer",
        "red" => "ms-settings:network",
        "dispositivos" => "devmgmt.msc",
        "seguridad" => "windowsdefender:",
        "config" => "ms-settings:",
        "audio" => "ms-settings:sound",
        _ => return false,
    };
    acciones::abrir_con_windows(destino, None)
}

fn main() {
    if std::env::args().any(|a| a == "--camaras") {
        println!("{:?}", acciones::vista::camaras());
        return;
    }
    if std::env::args().any(|a| a == "--mcp") {
        mcp::servir();
        return;
    }

    let _ = std::fs::write(config::datos().join("jarvis.log"), "");
    log("JARVIS MARK 3 (Rust) arrancando");
    let cfg = config::get();
    let puerto = mcp::escuchar_pantalla();

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![escuchar_ya, salir, abrir])
        .setup(move |app| {
            ui::registrar(app.handle().clone());
            let mut ventana = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("mark1.html".into()))
                .title("J.A.R.V.I.S — MARK 3")
                .decorations(false)
                .background_color(tauri::window::Color(1, 3, 10, 255))
                .initialization_script(PUENTE);
            ventana = if cfg.ajustes.pantalla_completa {
                ventana.fullscreen(true)
            } else {
                ventana.inner_size(1180.0, 720.0).always_on_top(true)
            };
            let w = ventana.build()?;
            if cfg.ajustes.monitor > 0 {
                ui::mover_a_monitor(&w, cfg.ajustes.monitor as i64);
            }
            let _ = w.set_focus();

            std::thread::spawn(datos::hilo);
            std::thread::spawn(move || {
                // deja que la pagina termine de cargar
                std::thread::sleep(Duration::from_millis(800));
                hilo_jarvis(puerto);
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("no se pudo abrir la ventana de Jarvis");
}

// ---------------- saludos ----------------

const FRASES_MOTIVADORAS: &[&str] = &[
    "Cada día es una nueva oportunidad para construir su imperio.",
    "La constancia de hoy es el éxito de mañana.",
    "Los grandes logros empiezan con pequeñas acciones.",
    "Mientras otros esperan, usted construye.",
    "El único límite es el que usted decida aceptar.",
    "Hoy es un excelente día para avanzar hacia sus metas.",
    "La disciplina lo está llevando exactamente a donde quiere llegar.",
    "Un paso más hoy, una meta menos mañana.",
];
const PREGUNTAS_FINALES: &[&str] = &[
    "¿En qué puedo ayudarle?",
    "¿En qué le asisto hoy?",
    "¿Qué necesita de mí?",
];

fn saludo_completo() -> Vec<String> {
    use chrono::Timelike;
    let h = chrono::Local::now().hour();
    let trato = config::personales().trato();
    let saludo = match h {
        5..=11 => format!("Buenos días, {trato}."),
        12..=19 => format!("Buenas tardes, {trato}."),
        _ => format!("Buenas noches, {trato}."),
    };
    let mut r = rand::thread_rng();
    vec![
        saludo,
        FRASES_MOTIVADORAS.choose(&mut r).unwrap().to_string(),
        PREGUNTAS_FINALES.choose(&mut r).unwrap().to_string(),
    ]
}

fn decir_saludo() {
    ui::estado("saludando");
    let partes = saludo_completo();
    ui::log("jarvis", &partes.join(" "));
    for p in partes {
        voz::decir(&p);
    }
}

// ---------------- bucle principal ----------------

fn hilo_jarvis(puerto: u16) {
    let cfg = config::get();
    ui::estado("iniciando");
    ui::log("sys", "Inicializando sistemas...");

    // El cerebro arranca en paralelo mientras el microfono calibra
    std::thread::spawn(move || {
        let _ = CEREBRO.set(cerebro::Cerebro::new(puerto));
    });

    voz::iniciar(cfg.ajustes.velocidad_voz);
    let micro = match oido::iniciar(&cfg.ajustes.microfono) {
        Ok(m) => m,
        Err(e) => {
            ui::log("sys", &format!("Error al abrir el micrófono: {e}"));
            *datos::VOZ_DETALLE.lock().unwrap() = "Error — ver notificaciones".into();
            ui::estado("dormido");
            return;
        }
    };
    let umbral = oido::calibrar(cfg.ajustes.umbral_voz);

    let espera = Instant::now();
    while CEREBRO.get().is_none() && espera.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let Some(cerebro) = CEREBRO.get() else {
        ui::log("sys", "El cerebro tardó demasiado en iniciar.");
        ui::estado("dormido");
        return;
    };

    *datos::VOZ_NOMBRE.lock().unwrap() = "SISTEMA".into();
    *datos::VOZ_DETALLE.lock().unwrap() =
        format!("Voz de Windows · cerebro Claude {}", cfg.ajustes.modelo);
    ui::log(
        "sys",
        &format!("Sistema iniciado — voz {}, micrófono {micro}, cerebro Claude {}", voz::nombre(), cfg.ajustes.modelo),
    );
    ui::log("sys", "Di 'Jarvis' o 'Mark tres' para activarme.");

    ui::estado("saludando");
    voz::decir("Sistemas en línea. A sus órdenes, señor.");

    let conversacion = Duration::from_secs(cfg.ajustes.conversacion_seg);
    let mut conversacion_hasta = Instant::now();
    let mut ultimo_nivel = Instant::now();

    loop {
        // Recordatorios vencidos: se anuncian entre escuchas
        for aviso in acciones::agenda::recordatorios_pendientes() {
            log(&format!("RECORDATORIO: {aviso}"));
            ui::estado("saludando");
            ui::log("jarvis", &aviso);
            voz::decir(&aviso);
        }

        ui::estado("escuchando");
        oido::vaciar(); // fuera lo que se oyo mientras Jarvis hablaba
        let nivel = |v: f32| {
            if ultimo_nivel.elapsed() >= Duration::from_millis(80) {
                ui::js("setNivel", &[json!((v * 1000.0).round() / 1000.0)]);
            }
        };
        let escucha = oido::escuchar(umbral, &nivel);
        ultimo_nivel = Instant::now();

        let texto = match escucha {
            oido::Escucha::Nada => continue,
            oido::Escucha::Palmada => {
                decir_saludo();
                conversacion_hasta = Instant::now() + conversacion;
                continue;
            }
            oido::Escucha::Texto(t) => t,
        };

        ui::log("tu", &texto);

        if activacion::es_despedida(&texto) {
            ui::estado("saludando");
            ui::log("jarvis", "Hasta pronto, señor.");
            voz::decir("Hasta pronto, señor.");
            std::thread::sleep(Duration::from_millis(600));
            if let Some(app) = ui::app() {
                app.exit(0);
            }
            return;
        }

        let por_boton = ESCUCHAR_YA.swap(false, Ordering::SeqCst);
        let en_conversacion = Instant::now() < conversacion_hasta || por_boton;
        let pedido = match activacion::detectar(&texto) {
            Some(resto) => resto,
            None if en_conversacion => texto.trim().to_string(),
            None => {
                ui::log("sys", "(ignorado: falta la palabra de activación)");
                continue;
            }
        };

        if pedido.is_empty() {
            if Instant::now() < conversacion_hasta {
                ui::estado("saludando");
                voz::decir("¿Sí, señor?");
            } else {
                decir_saludo();
            }
            conversacion_hasta = Instant::now() + conversacion;
            continue;
        }

        responder(cerebro, &pedido, umbral);
        conversacion_hasta = Instant::now() + conversacion;
    }
}

fn responder(cerebro: &'static cerebro::Cerebro, pedido: &str, umbral: f32) {
    ui::limpiar_visual();
    ui::estado("pensando");
    voz::reanudar();
    let t0 = Instant::now();

    // Mientras habla, otro hilo escucha por si lo interrumpes
    let parar = Arc::new(AtomicBool::new(false));
    if config::get().ajustes.interrupcion {
        let p = parar.clone();
        std::thread::spawn(move || oido::vigilar_interrupcion(umbral, &p));
    }

    let mut primera = true;
    for ev in cerebro.pensar(pedido) {
        match ev {
            cerebro::Evento::Frase(f) => {
                if voz::interrumpido() || cerebro::detenido() {
                    continue; // lo cortaste: se descarta el resto
                }
                if primera {
                    primera = false;
                    log(&format!("PRIMERA VOZ en {:.2}s", t0.elapsed().as_secs_f32()));
                    ui::estado("hablando");
                }
                ui::log("jarvis", &f);
                voz::decir(&f);
            }
            cerebro::Evento::Herramienta(_) => {
                if primera {
                    ui::estado("pensando");
                }
            }
            cerebro::Evento::Fin(Ok(())) => break,
            cerebro::Evento::Fin(Err(e)) => {
                log(&format!("ERROR: {e}"));
                ui::log("sys", &format!("Error: {e}"));
                ui::estado("saludando");
                voz::decir("Disculpe señor, tuve un problema al procesar eso.");
                break;
            }
        }
    }
    parar.store(true, Ordering::SeqCst);
    voz::reanudar();
    log(&format!("RESPUESTA COMPLETA en {:.2}s", t0.elapsed().as_secs_f32()));
}
