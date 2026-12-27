//! Los OIDOS de Jarvis: microfono -> texto con el reconocimiento de Google.
//!
//! Mismo funcionamiento que MARK 3: detecta cuando empiezas y terminas de
//! hablar por la energia del audio, reconoce el doble aplauso y vigila si lo
//! interrumpes mientras habla.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::config::log;

pub const RATE: u32 = 16_000;
const BLOQUE: usize = 1600; // 0.1 s
const SILENCIO_FIN: f32 = 0.75;
const MAX_FRASE: f32 = 15.0;
const ESPERA_INICIO: f32 = 8.0;
const UMBRAL_MINIMO: f32 = 45.0;

const INTERRUPCION_FACTOR: f32 = 6.0;
const INTERRUPCION_BLOQUES: u32 = 5;
const INTERRUPCION_GRACIA: f32 = 1.8;

static BLOQUES: OnceLock<Mutex<Receiver<Vec<i16>>>> = OnceLock::new();
static MICRO: OnceLock<String> = OnceLock::new();

pub enum Escucha {
    Texto(String),
    Palmada,
    Nada,
}

/// Abre el microfono por defecto de Windows y lo deja grabando en un hilo.
pub fn iniciar(preferido: &str) -> Result<String, String> {
    let preferido = preferido.to_lowercase();
    let (tx, rx) = channel::<Vec<i16>>();
    let (listo_tx, listo_rx) = channel::<Result<String, String>>();
    std::thread::spawn(move || {
        let host = cpal::default_host();
        let buscado = (!preferido.is_empty())
            .then(|| {
                host.input_devices().ok()?.find(|d| {
                    d.name().map(|n| n.to_lowercase().contains(&preferido)).unwrap_or(false)
                })
            })
            .flatten();
        if buscado.is_none() && !preferido.is_empty() {
            log(&format!("MICROFONO: no encuentro '{preferido}', uso el predeterminado"));
        }
        let Some(disp) = buscado.or_else(|| host.default_input_device()) else {
            let _ = listo_tx.send(Err("no hay microfono".into()));
            return;
        };
        let nombre = disp.name().unwrap_or_else(|_| "micrófono".into());
        let conf = match disp.default_input_config() {
            Ok(c) => c,
            Err(e) => {
                let _ = listo_tx.send(Err(e.to_string()));
                return;
            }
        };
        let canales = conf.channels() as usize;
        let paso = conf.sample_rate().0 as f64 / RATE as f64;
        let mut pos = 0.0f64;
        let mut acumulado: Vec<i16> = Vec::with_capacity(BLOQUE * 2);

        let mut procesar = move |mono: &mut dyn Iterator<Item = f32>| {
            // remuestreo simple a 16 kHz
            for m in mono {
                pos += 1.0;
                while pos >= paso {
                    pos -= paso;
                    acumulado.push((m.clamp(-1.0, 1.0) * 32767.0) as i16);
                    if acumulado.len() == BLOQUE {
                        let _ = tx.send(std::mem::replace(&mut acumulado, Vec::with_capacity(BLOQUE)));
                    }
                }
            }
        };

        let error = |e| log(&format!("MICROFONO error: {e}"));
        let stream = match conf.sample_format() {
            cpal::SampleFormat::F32 => disp.build_input_stream(
                &conf.config(),
                move |d: &[f32], _: &_| {
                    procesar(&mut d.chunks(canales).map(|f| f.iter().sum::<f32>() / canales as f32))
                },
                error,
                None,
            ),
            cpal::SampleFormat::I16 => disp.build_input_stream(
                &conf.config(),
                move |d: &[i16], _: &_| {
                    procesar(&mut d.chunks(canales).map(|f| {
                        f.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / canales as f32
                    }))
                },
                error,
                None,
            ),
            otro => {
                let _ = listo_tx.send(Err(format!("formato no soportado: {otro:?}")));
                return;
            }
        };
        let stream = match stream {
            Ok(s) => s,
            Err(e) => {
                let _ = listo_tx.send(Err(e.to_string()));
                return;
            }
        };
        if let Err(e) = stream.play() {
            let _ = listo_tx.send(Err(e.to_string()));
            return;
        }
        let _ = listo_tx.send(Ok(nombre));
        // el stream tiene que seguir vivo: este hilo se queda con el
        loop {
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
    let nombre = listo_rx.recv().map_err(|e| e.to_string())??;
    let _ = BLOQUES.set(Mutex::new(rx));
    let _ = MICRO.set(nombre.clone());
    log(&format!("MICROFONO: {nombre}"));
    Ok(nombre)
}

fn rms(b: &[i16]) -> f32 {
    if b.is_empty() {
        return 0.0;
    }
    (b.iter().map(|&s| (s as f64).powi(2)).sum::<f64>() / b.len() as f64).sqrt() as f32
}

fn siguiente(espera: Duration) -> Option<Vec<i16>> {
    let rx = BLOQUES.get()?.lock().unwrap();
    match rx.recv_timeout(espera) {
        Ok(b) => Some(b),
        Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => None,
    }
}

/// Descarta el audio viejo (lo que sono mientras Jarvis hablaba o pensaba).
pub fn vaciar() {
    if let Some(rx) = BLOQUES.get() {
        let rx = rx.lock().unwrap();
        while rx.try_recv().is_ok() {}
    }
}

/// Mide el ruido de fondo durante 1 segundo y fija el umbral de voz.
pub fn calibrar(fijo: f32) -> f32 {
    if fijo > 0.0 {
        log(&format!("CALIBRACION: umbral fijo {fijo}"));
        return fijo;
    }
    vaciar();
    let mut energias = Vec::new();
    let mut todas: Vec<i16> = Vec::new();
    for _ in 0..10 {
        if let Some(b) = siguiente(Duration::from_secs(2)) {
            energias.push(rms(&b));
            todas.extend(b);
        }
    }
    let ruido = rms(&todas);
    let pico = energias.iter().cloned().fold(ruido, f32::max);
    let umbral = (ruido * 3.5).max(pico * 1.6).max(UMBRAL_MINIMO);
    log(&format!("CALIBRACION: ambiente rms={ruido:.0} pico={pico:.0} -> umbral={umbral:.0}"));
    umbral
}

/// Escucha una frase completa. `nivel` recibe el volumen (0 a 1) para la pantalla.
pub fn escuchar(umbral: f32, nivel: &dyn Fn(f32)) -> Escucha {
    let mut frames: Vec<i16> = Vec::new();
    let mut energias: Vec<f32> = Vec::new();
    let mut hablando = false;
    let mut silencio = 0.0f32;
    let mut total = 0.0f32;
    let mut pico_max = 0.0f32;

    loop {
        let Some(b) = siguiente(Duration::from_secs(2)) else {
            return Escucha::Nada;
        };
        let e = rms(&b);
        pico_max = pico_max.max(e);
        nivel((e / (umbral * 5.0)).min(1.0));
        total += 0.1;

        if e > umbral {
            hablando = true;
            silencio = 0.0;
            frames.extend_from_slice(&b);
            energias.push(e);
        } else if hablando {
            silencio += 0.1;
            frames.extend_from_slice(&b);
            energias.push(e);
            if silencio >= SILENCIO_FIN {
                break;
            }
        }
        if !hablando && total >= ESPERA_INICIO {
            return Escucha::Nada;
        }
        if hablando && total >= MAX_FRASE {
            break;
        }
    }
    nivel(0.0);

    let (es_palmada, detalle) = analizar_palmada(&energias, umbral);
    if es_palmada {
        log(&format!("PALMADA doble detectada — {detalle}"));
        return Escucha::Palmada;
    }

    log(&format!(
        "ESCUCHA: voz de {:.1}s (pico {pico_max:.0})",
        frames.len() as f32 / RATE as f32
    ));
    match reconocer(&frames) {
        Ok(Some(t)) => {
            log(&format!("RECONOCIDO: {t:?}"));
            Escucha::Texto(t)
        }
        Ok(None) => {
            log("RECONOCIMIENTO: no se entendio el audio");
            Escucha::Nada
        }
        Err(e) => {
            log(&format!("RECONOCIMIENTO: error de conexion: {e}"));
            crate::ui::log("sys", &format!("Error de conexión al reconocer la voz: {e}"));
            Escucha::Nada
        }
    }
}

/// Un aplauso es una rafaga muy corta (1-2 bloques) y fuerte; una palabra dura mas.
fn analizar_palmada(energias: &[f32], umbral: f32) -> (bool, String) {
    let alto = (umbral * 2.0).max(250.0);
    let pico_req = (umbral * 3.0).max(500.0);
    let mut grupos: Vec<(u32, f32)> = Vec::new();
    let mut actual: Option<(u32, f32)> = None;
    for &e in energias {
        if e > alto {
            let a = actual.get_or_insert((0, 0.0));
            a.0 += 1;
            a.1 = a.1.max(e);
        } else if let Some(a) = actual.take() {
            grupos.push(a);
        }
    }
    if let Some(a) = actual {
        grupos.push(a);
    }
    let fuertes = grupos.iter().filter(|g| g.1 > pico_req).count();
    let es = (2..=6).contains(&grupos.len()) && grupos.iter().all(|g| g.0 <= 2) && fuertes >= 2;
    (es, format!("rafagas={grupos:?}"))
}

/// Google Speech (el mismo servicio gratuito que usaba MARK 3).
fn reconocer(muestras: &[i16]) -> Result<Option<String>, String> {
    let cuerpo: Vec<u8> = muestras.iter().flat_map(|s| s.to_le_bytes()).collect();
    let url = "http://www.google.com/speech-api/v2/recognize?client=chromium&lang=es-ES\
               &key=AIzaSyBOti4mM-6x9WDnZIjIeyEU21OpBXqWBgw&pFilter=0";
    let resp = reqwest::blocking::Client::new()
        .post(url)
        .header("Content-Type", format!("audio/l16; rate={RATE}"))
        .timeout(Duration::from_secs(15))
        .body(cuerpo)
        .send()
        .map_err(|e| e.to_string())?
        .text()
        .map_err(|e| e.to_string())?;
    for linea in resp.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(linea) else { continue };
        let Some(alts) = v["result"][0]["alternative"].as_array() else { continue };
        let mejor = alts
            .iter()
            .max_by(|a, b| {
                let ca = a["confidence"].as_f64().unwrap_or(0.0);
                let cb = b["confidence"].as_f64().unwrap_or(0.0);
                ca.partial_cmp(&cb).unwrap()
            })
            .or(alts.first());
        if let Some(t) = mejor.and_then(|a| a["transcript"].as_str()) {
            if !t.trim().is_empty() {
                return Ok(Some(t.trim().to_string()));
            }
        }
    }
    Ok(None)
}

/// Mientras Jarvis habla, escucha por si el usuario lo interrumpe.
pub fn vigilar_interrupcion(umbral: f32, parar: &AtomicBool) {
    let limite = umbral * INTERRUPCION_FACTOR;
    let inicio = Instant::now();
    let mut seguidos = 0;
    while !parar.load(Ordering::SeqCst) {
        let Some(b) = siguiente(Duration::from_millis(300)) else { continue };
        if inicio.elapsed().as_secs_f32() < INTERRUPCION_GRACIA {
            continue;
        }
        let e = rms(&b);
        if e > limite {
            seguidos += 1;
            if seguidos >= INTERRUPCION_BLOQUES {
                log(&format!("INTERRUPCION: voz sostenida (nivel {e:.0} > {limite:.0})"));
                crate::voz::callar();
                crate::cerebro::detener_respuesta();
                return;
            }
        } else {
            seguidos = 0;
        }
    }
}
