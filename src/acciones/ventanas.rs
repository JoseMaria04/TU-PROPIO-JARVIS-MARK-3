//! Ventanas de Windows: listar, enfocar, minimizar, maximizar, cerrar,
//! moverlas de monitor y cerrar programas enteros.

use windows::Win32::Foundation::BOOL;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::activacion::sin_tildes;

/// Nunca se cierran a la fuerza: Windows, Jarvis y Claude.
const PROTEGIDOS: &[&str] = &[
    "explorer", "jarvis", "claude", "csrss", "winlogon", "dwm", "svchost", "lsass",
    "services", "system", "smss", "wininit", "fontdrvhost", "sihost", "taskhostw",
    "searchhost", "startmenuexperiencehost", "shellexperiencehost", "textinputhost",
];

/// Procesos que alojan ventanas de muchas apps distintas.
const COMPARTIDOS: &[&str] = &["applicationframehost", "wwahost"];

#[derive(Clone)]
pub struct Ventana {
    pub hwnd: isize,
    pub titulo: String,
    pub programa: String, // nombre del exe sin ".exe"
    #[allow(dead_code)]
    pub pid: u32,
}

impl Ventana {
    fn h(&self) -> HWND {
        HWND(self.hwnd as *mut _)
    }
    pub fn es_jarvis(&self) -> bool {
        self.titulo.starts_with("J.A.R.V.I.S") || self.programa.eq_ignore_ascii_case("jarvis")
    }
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

fn programa_de(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 512];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return String::new();
        }
        let ruta = String::from_utf16_lossy(&buf[..n as usize]);
        std::path::Path::new(&ruta)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default()
    }
}

/// Ventanas visibles de verdad, en orden de delante hacia atras.
pub fn listar_todas() -> Vec<Ventana> {
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
        let lista = &mut *(l.0 as *mut Vec<Ventana>);
        if !IsWindowVisible(h).as_bool() {
            return true.into();
        }
        let estilo_ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        if estilo_ex & WS_EX_TOOLWINDOW.0 != 0 {
            return true.into();
        }
        if !GetWindow(h, GW_OWNER).unwrap_or_default().is_invalid() {
            return true.into();
        }
        let mut oculta: u32 = 0;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut oculta as *mut _ as *mut _, 4);
        if oculta != 0 {
            return true.into();
        }
        let largo = GetWindowTextLengthW(h);
        if largo == 0 {
            return true.into();
        }
        let mut buf = vec![0u16; largo as usize + 1];
        let n = GetWindowTextW(h, &mut buf);
        let titulo = String::from_utf16_lossy(&buf[..n as usize]);
        if titulo == "Program Manager" {
            return true.into();
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        lista.push(Ventana { hwnd: h.0 as isize, titulo, programa: programa_de(pid), pid });
        true.into()
    }
    let mut lista: Vec<Ventana> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(cada), LPARAM(&mut lista as *mut _ as isize));
    }
    lista
}

fn puntaje(objetivo: &str, v: &Ventana) -> f32 {
    let o = normalizar(objetivo);
    let o = o
        .split(' ')
        .filter(|p| !["la", "el", "ventana", "de", "del", "app", "aplicacion", "programa"].contains(p))
        .collect::<Vec<_>>()
        .join(" ");
    if o.is_empty() {
        return 0.0;
    }
    let prog = if COMPARTIDOS.iter().any(|p| v.programa.eq_ignore_ascii_case(p)) {
        String::new()
    } else {
        normalizar(&v.programa)
    };
    let tit = normalizar(&v.titulo);
    if !prog.is_empty() && prog == o {
        return 100.0;
    }
    if tit == o {
        return 95.0;
    }
    if !prog.is_empty() && (prog.contains(&o) || (o.contains(&prog) && prog.len() >= 3)) {
        return 80.0;
    }
    if tit.contains(&o) {
        return 70.0;
    }
    let palabras: Vec<&str> = o.split(' ').collect();
    if palabras.iter().all(|p| tit.contains(p) || prog.contains(p)) {
        return 60.0;
    }
    0.0
}

/// La ventana que mejor coincide (o todas las que coinciden).
pub fn buscar(objetivo: &str) -> Vec<Ventana> {
    let o = objetivo.trim().to_lowercase();
    let todas: Vec<Ventana> = listar_todas().into_iter().filter(|v| !v.es_jarvis()).collect();
    if o.is_empty() || o == "esto" || o == "esta" || o == "la de delante" || o == "actual" {
        return todas.into_iter().take(1).collect();
    }
    let mut puntuadas: Vec<(f32, Ventana)> = todas
        .into_iter()
        .map(|v| (puntaje(objetivo, &v), v))
        .filter(|(p, _)| *p > 0.0)
        .collect();
    puntuadas.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let mejor = puntuadas.first().map(|p| p.0).unwrap_or(0.0);
    puntuadas.into_iter().filter(|(p, _)| *p == mejor).map(|(_, v)| v).collect()
}

pub fn enfocar_hwnd(h: HWND) {
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        // Windows solo deja robar el foco si "se acaba de pulsar una tecla"
        keybd_event(VK_MENU.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        let _ = SetForegroundWindow(h);
    }
}

pub fn enfocar(objetivo: &str) -> Option<Ventana> {
    let v = buscar(objetivo).into_iter().next()?;
    enfocar_hwnd(v.h());
    std::thread::sleep(std::time::Duration::from_millis(250));
    Some(v)
}

/// Si la ventana de delante es Jarvis, pone delante la siguiente.
pub fn soltar_foco_de_jarvis() {
    unsafe {
        let h = GetForegroundWindow();
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if programa_de(pid).eq_ignore_ascii_case("jarvis") {
            if let Some(v) = listar_todas().into_iter().find(|v| !v.es_jarvis()) {
                enfocar_hwnd(v.h());
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
    }
}

fn describir(v: &Ventana) -> String {
    let t: String = v.titulo.chars().take(60).collect();
    if v.programa.is_empty() { t } else { format!("{t} ({})", v.programa) }
}

pub fn control(accion: &str, objetivo: &str, todas: bool, monitor: Option<i64>) -> String {
    let o = objetivo.trim().to_lowercase();
    if o == "todo" || o == "todas" {
        return match accion {
            "minimizar" => minimizar_todo(),
            "cerrar" => "No cierro todas las ventanas de golpe, señor: dígame cuál.".into(),
            _ => format!("No puedo {accion} todas a la vez."),
        };
    }
    let encontradas = buscar(objetivo);
    if encontradas.is_empty() {
        return format!("No encontré ninguna ventana que coincida con '{objetivo}'.");
    }
    let afectadas: Vec<Ventana> = if todas { encontradas } else { encontradas.into_iter().take(1).collect() };
    for v in &afectadas {
        let h = v.h();
        unsafe {
            match accion {
                "minimizar" => {
                    let _ = ShowWindow(h, SW_MINIMIZE);
                }
                "maximizar" => {
                    let _ = ShowWindow(h, SW_MAXIMIZE);
                    enfocar_hwnd(h);
                }
                "restaurar" => {
                    let _ = ShowWindow(h, SW_RESTORE);
                }
                "enfocar" => enfocar_hwnd(h),
                "cerrar" => {
                    let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                "mover" => {
                    let Some(n) = monitor else { return "¿A qué pantalla la muevo, señor?".into() };
                    if let Err(e) = mover_a_monitor(h, n) {
                        return e;
                    }
                }
                otro => return format!("No sé hacer '{otro}' con una ventana."),
            }
        }
    }
    let nombres: Vec<String> = afectadas.iter().map(describir).collect();
    let verbo = match accion {
        "minimizar" => "Minimizada",
        "maximizar" => "Maximizada",
        "restaurar" => "Restaurada",
        "enfocar" => "Al frente",
        "cerrar" => "Cerrada (si tenía algo sin guardar, preguntará)",
        "mover" => "Movida",
        _ => "Hecho",
    };
    format!("{verbo}: {}", nombres.join("; "))
}

pub fn minimizar_todo() -> String {
    let mut n = 0;
    for v in listar_todas() {
        if !v.es_jarvis() {
            unsafe {
                let _ = ShowWindow(v.h(), SW_MINIMIZE);
            }
            n += 1;
        }
    }
    format!("Minimizadas {n} ventanas. Escritorio a la vista.")
}

pub fn listar() -> String {
    let lista: Vec<String> = listar_todas()
        .iter()
        .filter(|v| !v.es_jarvis())
        .map(describir)
        .collect();
    if lista.is_empty() {
        "No hay ventanas abiertas.".into()
    } else {
        format!("Ventanas abiertas, de delante hacia atrás:\n{}", lista.join("\n"))
    }
}

/// Cierra un programa entero: primero pide a sus ventanas que se cierren y,
/// si se pide forzar, termina sus procesos.
pub fn cerrar_programa(nombre: &str, forzar: bool) -> String {
    let objetivo = normalizar(nombre);
    if objetivo.is_empty() {
        return "Dígame qué programa cerrar.".into();
    }
    let ventanas: Vec<Ventana> = buscar(nombre);
    let Some(primera) = ventanas.first() else {
        return format!("No veo abierto ningún programa que coincida con '{nombre}'.");
    };
    let programa = primera.programa.clone();
    // Las apps de la Tienda (Calculadora, Configuracion...) viven todas dentro
    // de ApplicationFrameHost: ahi solo se cierran las ventanas que coinciden.
    if COMPARTIDOS.iter().any(|p| programa.eq_ignore_ascii_case(p)) {
        for v in &ventanas {
            unsafe {
                let _ = PostMessageW(v.h(), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        let nombres: Vec<String> = ventanas.iter().map(|v| v.titulo.clone()).collect();
        return format!("Cerrado: {}.", nombres.join(", "));
    }
    if PROTEGIDOS.iter().any(|p| programa.eq_ignore_ascii_case(p)) {
        return format!("{programa} es parte de Windows o de mí mismo: no lo cierro.");
    }
    // todas las ventanas de ese mismo programa
    let suyas: Vec<Ventana> = listar_todas()
        .into_iter()
        .filter(|v| v.programa.eq_ignore_ascii_case(&programa))
        .collect();
    for v in &suyas {
        unsafe {
            let _ = PostMessageW(v.h(), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    if forzar {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let _ = std::process::Command::new("taskkill")
            .args(["/IM", &format!("{programa}.exe"), "/T", "/F"])
            .creation_flags_sin_ventana()
            // nada a la salida estandar: es el canal con Claude Code
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        return format!("{programa} cerrado a la fuerza.");
    }
    format!(
        "Pedí cerrar {programa} ({} ventana(s)). Si tenía algo sin guardar, preguntará.",
        suyas.len()
    )
}

trait SinVentana {
    fn creation_flags_sin_ventana(&mut self) -> &mut Self;
}
impl SinVentana for std::process::Command {
    fn creation_flags_sin_ventana(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(0x0800_0000)
    }
}

// ---------------- monitores ----------------

/// Monitores ordenados de izquierda a derecha (y de arriba abajo): (x, y, ancho, alto).
pub fn monitores() -> Vec<(i32, i32, i32, i32)> {
    unsafe extern "system" fn cada(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let lista = &mut *(l.0 as *mut Vec<(i32, i32, i32, i32)>);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut info).as_bool() {
            let r = info.rcWork;
            lista.push((r.left, r.top, r.right - r.left, r.bottom - r.top));
        }
        true.into()
    }
    let mut lista = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cada), LPARAM(&mut lista as *mut _ as isize));
    }
    lista.sort_by_key(|m: &(i32, i32, i32, i32)| (m.0, m.1));
    lista
}

fn mover_a_monitor(h: HWND, n: i64) -> Result<(), String> {
    let lista = monitores();
    let Some(&(x, y, w, alto)) = lista.get((n - 1).max(0) as usize) else {
        return Err(format!("Solo tiene {} pantallas, señor.", lista.len()));
    };
    unsafe {
        let estaba_max = IsZoomed(h).as_bool();
        let _ = ShowWindow(h, SW_RESTORE);
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        let (vw, vh) = ((r.right - r.left).min(w), (r.bottom - r.top).min(alto));
        let _ = SetWindowPos(h, None, x + (w - vw) / 2, y + (alto - vh) / 2, vw, vh, SWP_NOZORDER);
        if estaba_max {
            let _ = ShowWindow(h, SW_MAXIMIZE);
        }
    }
    Ok(())
}
