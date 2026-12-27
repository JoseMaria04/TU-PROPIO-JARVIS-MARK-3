//! Teclado y raton: escribir texto, pulsar atajos y usar el raton.

use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;

use super::ventanas;
use crate::activacion::sin_tildes;

fn enviar(entradas: &[INPUT]) {
    unsafe {
        SendInput(entradas, std::mem::size_of::<INPUT>() as i32);
    }
}

fn tecla(vk: VIRTUAL_KEY, soltar: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: if soltar { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                ..Default::default()
            },
        },
    }
}

fn unicode(c: u16, soltar: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wScan: c,
                dwFlags: if soltar { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE },
                ..Default::default()
            },
        },
    }
}

pub fn escribir(texto: &str, ventana: &str) -> String {
    if texto.is_empty() {
        return "No había nada que escribir.".into();
    }
    let destino = if ventana.is_empty() {
        ventanas::soltar_foco_de_jarvis();
        None
    } else {
        match ventanas::enfocar(ventana) {
            Some(v) => Some(v.titulo),
            None => return format!("No encontré la ventana '{ventana}' para escribir."),
        }
    };
    for linea_o_salto in texto.split_inclusive('\n') {
        for c in linea_o_salto.chars() {
            if c == '\n' {
                enviar(&[tecla(VK_RETURN, false), tecla(VK_RETURN, true)]);
                continue;
            }
            let mut buf = [0u16; 2];
            for u in c.encode_utf16(&mut buf).iter() {
                enviar(&[unicode(*u, false), unicode(*u, true)]);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    match destino {
        Some(t) => format!("Escrito en {}.", t.chars().take(50).collect::<String>()),
        None => "Escrito donde estaba el cursor.".into(),
    }
}

fn nombre_a_tecla(n: &str) -> Option<VIRTUAL_KEY> {
    let n = sin_tildes(&n.trim().to_lowercase());
    let vk = match n.as_str() {
        "ctrl" | "control" | "contro" => VK_CONTROL,
        "shift" | "mayus" | "mayusculas" => VK_SHIFT,
        "alt" => VK_MENU,
        "altgr" => VK_RMENU,
        "win" | "windows" | "inicio de windows" => VK_LWIN,
        "enter" | "intro" | "entrar" | "return" => VK_RETURN,
        "tab" | "tabulador" => VK_TAB,
        "esc" | "escape" | "escapar" => VK_ESCAPE,
        "supr" | "suprimir" | "delete" | "borrar" => VK_DELETE,
        "retroceso" | "backspace" => VK_BACK,
        "espacio" | "space" => VK_SPACE,
        "arriba" | "flecha arriba" => VK_UP,
        "abajo" | "flecha abajo" => VK_DOWN,
        "izquierda" | "flecha izquierda" => VK_LEFT,
        "derecha" | "flecha derecha" => VK_RIGHT,
        "inicio" | "home" => VK_HOME,
        "fin" | "end" => VK_END,
        "re pag" | "repag" | "pageup" | "pagina arriba" => VK_PRIOR,
        "av pag" | "avpag" | "pagedown" | "pagina abajo" => VK_NEXT,
        "insert" | "insertar" => VK_INSERT,
        "imprimir pantalla" | "impr pant" | "printscreen" => VK_SNAPSHOT,
        _ => {
            if let Some(num) = n.strip_prefix('f').and_then(|x| x.parse::<u16>().ok()) {
                if (1..=12).contains(&num) {
                    return Some(VIRTUAL_KEY(VK_F1.0 + num - 1));
                }
            }
            let cs: Vec<char> = n.chars().collect();
            if cs.len() == 1 && cs[0].is_ascii_alphanumeric() {
                return Some(VIRTUAL_KEY(cs[0].to_ascii_uppercase() as u16));
            }
            return None;
        }
    };
    Some(vk)
}

pub fn pulsar(teclas: &str) -> String {
    let partes: Vec<&str> = teclas.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    let mut vks = Vec::new();
    for p in &partes {
        match nombre_a_tecla(p) {
            Some(v) => vks.push(v),
            None => return format!("No conozco la tecla '{p}'."),
        }
    }
    if vks.is_empty() {
        return "Dígame qué tecla pulsar.".into();
    }
    // los atajos son para la ventana de trabajo, no para Jarvis
    ventanas::soltar_foco_de_jarvis();
    let mut entradas: Vec<INPUT> = vks.iter().map(|v| tecla(*v, false)).collect();
    entradas.extend(vks.iter().rev().map(|v| tecla(*v, true)));
    enviar(&entradas);
    format!("Pulsado: {teclas}.")
}

fn raton(flags: MOUSE_EVENT_FLAGS, datos: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dwFlags: flags, mouseData: datos as u32, ..Default::default() },
        },
    }
}

pub fn mouse(accion: &str, x: Option<i64>, y: Option<i64>) -> String {
    if let (Some(x), Some(y)) = (x, y) {
        unsafe {
            let _ = SetCursorPos(x as i32, y as i32);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let a = sin_tildes(&accion.to_lowercase());
    let clic = |abajo, arriba| [raton(abajo, 0), raton(arriba, 0)];
    match a.as_str() {
        "clic" | "click" | "clic izquierdo" => enviar(&clic(MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)),
        "doble clic" | "doble click" => {
            enviar(&clic(MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP));
            std::thread::sleep(Duration::from_millis(60));
            enviar(&clic(MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP));
        }
        "clic derecho" | "click derecho" => enviar(&clic(MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)),
        "clic central" | "click central" => enviar(&clic(MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP)),
        "scroll arriba" | "rueda arriba" | "subir" => enviar(&[raton(MOUSEEVENTF_WHEEL, 360)]),
        "scroll abajo" | "rueda abajo" | "bajar" => enviar(&[raton(MOUSEEVENTF_WHEEL, -360)]),
        "mover" => {}
        _ => return format!("No sé hacer '{accion}' con el ratón."),
    }
    format!("Ratón: {accion}.")
}
