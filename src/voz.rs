//! La VOZ de Jarvis: voz de Windows (SAPI), igual que MARK 3 en Python.
//!
//! Corre en su propio hilo. `decir` bloquea hasta terminar la frase o hasta
//! que alguien llame a `callar` (interrupcion).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use windows::core::PCWSTR;
use windows::Win32::Media::Speech::*;
use windows::Win32::System::Com::*;

static CALLAR: AtomicBool = AtomicBool::new(false);
pub static HABLANDO: AtomicBool = AtomicBool::new(false);
static CANAL: OnceLock<Mutex<Sender<(String, Sender<()>)>>> = OnceLock::new();
static NOMBRE_VOZ: OnceLock<String> = OnceLock::new();
static VELOCIDAD: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);

/// Cambia la velocidad de la voz (-10 a 10) para las proximas frases.
pub fn velocidad(v: i32) {
    VELOCIDAD.store(v.clamp(-10, 10), Ordering::SeqCst);
}

const PREFERIDAS: &[&str] = &["pablo", "raul", "jorge", "diego", "male"];

pub fn iniciar(vel: i32) {
    velocidad(vel);
    let (tx, rx) = channel::<(String, Sender<()>)>();
    let (listo_tx, listo_rx) = channel::<String>();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let voz: ISpVoice = match CoCreateInstance(&SpVoice, None, CLSCTX_ALL) {
            Ok(v) => v,
            Err(e) => {
                let _ = listo_tx.send(format!("sin voz ({e})"));
                return;
            }
        };
        let nombre = elegir_voz(&voz).unwrap_or_else(|| "voz por defecto".into());

        let _ = voz.SetVolume(100);
        let _ = listo_tx.send(nombre);

        for (texto, hecho) in rx {
            let ancho: Vec<u16> = texto.encode_utf16().chain(Some(0)).collect();
            let banderas = (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0 | SPF_IS_NOT_XML.0) as u32;
            let _ = voz.SetRate(VELOCIDAD.load(Ordering::SeqCst));
            if voz.Speak(PCWSTR(ancho.as_ptr()), banderas, None).is_ok() {
                loop {
                    if CALLAR.load(Ordering::SeqCst) {
                        let vacio: [u16; 1] = [0];
                        let _ = voz.Speak(PCWSTR(vacio.as_ptr()), banderas, None);
                        break;
                    }
                    let mut estado = SPVOICESTATUS::default();
                    if voz.GetStatus(&mut estado, std::ptr::null_mut()).is_err()
                        || estado.dwRunningState == SPRS_DONE.0 as u32
                    {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(30));
                }
            }
            let _ = hecho.send(());
        }
    });
    let nombre = listo_rx.recv().unwrap_or_default();
    crate::config::log(&format!("VOZ: {nombre}"));
    let _ = NOMBRE_VOZ.set(nombre);
    let _ = CANAL.set(Mutex::new(tx));
}

unsafe fn elegir_voz(voz: &ISpVoice) -> Option<String> {
    let cat: ISpObjectTokenCategory =
        CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL).ok()?;
    cat.SetId(SPCAT_VOICES, false).ok()?;
    let lista = cat.EnumTokens(PCWSTR::null(), PCWSTR::null()).ok()?;
    let mut n = 0u32;
    lista.GetCount(&mut n).ok()?;

    let mut voces: Vec<(String, ISpObjectToken)> = Vec::new();
    for i in 0..n {
        if let Ok(tok) = lista.Item(i) {
            if let Ok(d) = tok.GetStringValue(PCWSTR::null()) {
                let desc = d.to_string().unwrap_or_default();
                CoTaskMemFree(Some(d.0 as _));
                voces.push((desc, tok));
            }
        }
    }
    let es = |d: &str| d.to_lowercase().contains("spanish");
    let elegida = voces
        .iter()
        .find(|(d, _)| es(d) && PREFERIDAS.iter().any(|p| d.to_lowercase().contains(p)))
        .or_else(|| voces.iter().find(|(d, _)| es(d)))
        .or_else(|| voces.first())?;
    voz.SetVoice(&elegida.1).ok()?;
    Some(elegida.0.clone())
}

pub fn nombre() -> String {
    NOMBRE_VOZ.get().cloned().unwrap_or_default()
}

/// Dice el texto y espera a que termine (o a que lo corten).
pub fn decir(texto: &str) {
    let limpio = crate::hablar::normalizar(texto);
    if limpio.trim().is_empty() {
        return;
    }
    let Some(canal) = CANAL.get() else { return };
    let (tx, rx) = channel();
    if canal.lock().unwrap().send((limpio, tx)).is_ok() {
        HABLANDO.store(true, Ordering::SeqCst);
        let _ = rx.recv();
        HABLANDO.store(false, Ordering::SeqCst);
    }
}

/// Corta lo que se este diciendo.
pub fn callar() {
    CALLAR.store(true, Ordering::SeqCst);
}

/// Limpia la marca de interrupcion antes de una respuesta nueva.
pub fn reanudar() {
    CALLAR.store(false, Ordering::SeqCst);
}

pub fn interrumpido() -> bool {
    CALLAR.load(Ordering::SeqCst)
}
