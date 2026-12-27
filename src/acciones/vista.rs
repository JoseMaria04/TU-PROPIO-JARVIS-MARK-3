//! Los OJOS de Jarvis: captura de pantalla y foto de la camara, en JPEG,
//! para que Claude las vea.

use base64::Engine;
use image::{imageops::FilterType, DynamicImage, RgbImage};
use serde_json::{json, Value};

use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect};

const MAX_LADO: u32 = 1280;
const CALIDAD: u8 = 70;

fn a_jpeg(img: DynamicImage) -> Result<String, String> {
    let img = if img.width().max(img.height()) > MAX_LADO {
        img.resize(MAX_LADO, MAX_LADO, FilterType::Triangle)
    } else {
        img
    };
    let mut buf = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, CALIDAD);
    enc.encode_image(&img.to_rgb8()).map_err(|e| e.to_string())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(buf))
}

/// Captura un rectangulo del escritorio (coordenadas de pantalla).
fn capturar(x: i32, y: i32, w: i32, h: i32) -> Result<RgbImage, String> {
    unsafe {
        let pantalla = GetDC(None);
        let mem = CreateCompatibleDC(pantalla);
        let bmp = CreateCompatibleBitmap(pantalla, w, h);
        let viejo = SelectObject(mem, bmp);
        let ok = BitBlt(mem, 0, 0, w, h, pantalla, x, y, SRCCOPY | CAPTUREBLT).is_ok();
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // de arriba abajo
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        let filas = GetDIBits(mem, bmp, 0, h as u32, Some(bgra.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        SelectObject(mem, viejo);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem);
        ReleaseDC(None, pantalla);
        if !ok || filas == 0 {
            return Err("Windows no dejó capturar la pantalla".into());
        }
        let rgb: Vec<u8> = bgra.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        RgbImage::from_raw(w as u32, h as u32, rgb).ok_or_else(|| "imagen vacía".into())
    }
}

/// numero = 0: la pantalla donde esta la ventana con la que trabaja el señor.
pub fn mirar_pantalla(numero: i64) -> Value {
    let monitores = super::ventanas::monitores();
    if monitores.is_empty() {
        return texto("No encuentro ninguna pantalla.");
    }
    let indice = if numero >= 1 {
        (numero - 1) as usize
    } else {
        // la ventana de trabajo (la primera que no es Jarvis)
        let centro = super::ventanas::listar_todas()
            .into_iter()
            .find(|v| !v.es_jarvis())
            .map(|v| unsafe {
                let mut r = windows::Win32::Foundation::RECT::default();
                let _ = GetWindowRect(windows::Win32::Foundation::HWND(v.hwnd as *mut _), &mut r);
                ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
            })
            .unwrap_or_else(|| unsafe {
                let mut r = windows::Win32::Foundation::RECT::default();
                let _ = GetWindowRect(GetForegroundWindow(), &mut r);
                ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
            });
        monitores
            .iter()
            .position(|&(x, y, w, h)| centro.0 >= x && centro.0 < x + w && centro.1 >= y && centro.1 < y + h)
            .unwrap_or(0)
    };
    let Some(&(x, y, w, h)) = monitores.get(indice) else {
        return texto(&format!("Solo tiene {} pantallas.", monitores.len()));
    };
    match capturar(x, y, w, h).and_then(|img| a_jpeg(DynamicImage::ImageRgb8(img))) {
        Ok(b64) => json!([
            { "type": "image", "data": b64, "mimeType": "image/jpeg" },
            { "type": "text", "text": format!(
                "Esto es lo que hay ahora mismo en la pantalla {} del señor (de {}). Responde su \
                 pregunta sobre lo que se ve, o descríbelo si no preguntó nada concreto. Sé breve.",
                indice + 1, monitores.len()) }
        ]),
        Err(e) => texto(&format!("No pude capturar la pantalla: {e}")),
    }
}

pub fn mirar_camara(indice: i64) -> Value {
    use nokhwa::pixel_format::RgbFormat;
    use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
    let formato = RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
    let resultado = (|| -> Result<String, String> {
        let mut cam = nokhwa::Camera::new(CameraIndex::Index(indice.max(0) as u32), formato)
            .map_err(|e| e.to_string())?;
        cam.open_stream().map_err(|e| e.to_string())?;
        // los primeros fotogramas salen negros: el sensor ajusta la exposicion
        let mut marco = None;
        for _ in 0..10 {
            if let Ok(f) = cam.frame() {
                marco = Some(f);
            }
        }
        let _ = cam.stop_stream();
        let img = marco
            .ok_or("la cámara no dio ninguna imagen")?
            .decode_image::<RgbFormat>()
            .map_err(|e| e.to_string())?;
        a_jpeg(DynamicImage::ImageRgb8(img))
    })();
    match resultado {
        Ok(b64) => json!([
            { "type": "image", "data": b64, "mimeType": "image/jpeg" },
            { "type": "text", "text": "Esto es lo que ve la cámara ahora mismo. Responde la \
               pregunta del señor sobre lo que aparece, o describe la escena. Sé breve." }
        ]),
        Err(e) => {
            let lista = camaras();
            let disponibles = if lista.is_empty() {
                "No veo ninguna cámara conectada.".to_string()
            } else {
                format!("Cámaras disponibles (índice desde 0): {}.", lista.join(", "))
            };
            texto(&format!(
                "No pude usar la cámara ({e}). {disponibles} Revise que esté conectada y que \
                 ninguna otra aplicación la esté usando."
            ))
        }
    }
}

pub fn camaras() -> Vec<String> {
    nokhwa::query(nokhwa::utils::ApiBackend::Auto)
        .map(|l| l.into_iter().map(|c| c.human_name()).collect())
        .unwrap_or_default()
}

fn texto(t: &str) -> Value {
    json!([{ "type": "text", "text": t }])
}
