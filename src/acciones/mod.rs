//! Las acciones (poderes) de Jarvis y su catalogo para Claude.
//!
//! Fase 1: programas, paginas, busquedas, musica, multimedia, hora, clima y
//! la propia pantalla de Jarvis.

pub mod clima;
pub mod programas;
pub mod web;

use serde_json::{json, Value};

fn herramienta(nombre: &str, descripcion: &str, props: Value, requeridos: &[&str]) -> Value {
    json!({
        "name": nombre,
        "description": descripcion,
        "inputSchema": { "type": "object", "properties": props, "required": requeridos }
    })
}

fn texto(desc: &str) -> Value {
    json!({ "type": "string", "description": desc })
}

pub fn catalogo() -> Value {
    json!([
        herramienta("abrir_programa",
            "Abre un programa, aplicacion o JUEGO por su nombre hablado: 'steam', 'photoshop', \
             'discord', 'chrome', 'calculadora'. Tambien lanza juegos de Steam: 'abre el dota'. \
             Lo busca en el Menu Inicio, en los juegos de Steam instalados y en el registro de \
             Windows, asi que casi cualquier cosa instalada sirve.",
            json!({ "nombre": texto("Nombre del programa o juego") }), &["nombre"]),
        herramienta("listar_programas",
            "Dice que programas y juegos puede abrir Jarvis. Opcional 'filtro' para acotar.",
            json!({ "filtro": texto("Palabra para filtrar; opcional") }), &[]),
        herramienta("buscar_en_internet",
            "Abre el navegador con resultados de Google (para que el usuario VEA la busqueda). \
             Si lo que quiere es que le CUENTES la informacion, usa buscar_informacion.",
            json!({ "consulta": texto("Que buscar") }), &["consulta"]),
        herramienta("buscar_informacion",
            "Busca en internet (Wikipedia + buscadores web) y devuelve material en bruto de \
             varias fuentes. Usalo para lo que no sepas o pueda haber cambiado: precios de hoy, \
             noticias, resultados, novedades. Despues RESUME con tus palabras en 1-2 frases.",
            json!({ "consulta": texto("Que buscar, en palabras naturales") }), &["consulta"]),
        herramienta("abrir_pagina",
            "Abre una pagina web en el navegador: un nombre conocido ('youtube', 'gmail', \
             'whatsapp', 'netflix'), un dominio o una direccion completa.",
            json!({ "sitio": texto("Nombre, dominio o URL") }), &["sitio"]),
        herramienta("poner_musica",
            "Pone musica de YouTube en una ventana aparte y la deja sonando. Usalo para \
             cualquier pedido de musica, canciones, artistas o listas.",
            json!({ "busqueda": texto("Cancion, artista o estilo") }), &["busqueda"]),
        herramienta("control_multimedia",
            "Controla la reproduccion y el volumen del sistema.",
            json!({ "accion": { "type": "string",
                "enum": ["play", "pausa", "siguiente", "anterior", "subir volumen",
                         "bajar volumen", "silenciar"] } }), &["accion"]),
        herramienta("obtener_hora", "Devuelve la fecha y hora actual.", json!({}), &[]),
        herramienta("obtener_clima",
            "Consulta el clima actual de una ciudad. Sin ciudad usa la del usuario.",
            json!({ "ciudad": texto("Ciudad; opcional") }), &[]),
        herramienta("mostrar_clima",
            "Muestra el panel del clima en la pantalla de Jarvis. Usalo siempre que se hable \
             del tiempo.",
            json!({ "ciudad": texto("Ciudad; opcional") }), &[]),
        herramienta("mostrar_datos",
            "Muestra un panel con un texto o una cifra en la pantalla de Jarvis.",
            json!({ "titulo": texto("Titulo corto"), "contenido": texto("Texto o cifra") }),
            &["titulo", "contenido"]),
        herramienta("pantalla_jarvis",
            "Minimiza, oculta o vuelve a mostrar la PROPIA pantalla de Jarvis (cuando el \
             señor le dice 'minimizate', 'ocultate', 'muestrate').",
            json!({ "accion": { "type": "string", "enum": ["minimizar", "ocultar", "mostrar"] } }),
            &["accion"]),
    ])
}

pub fn ejecutar(nombre: &str, a: &Value) -> String {
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    match nombre {
        "abrir_programa" => programas::abrir(&s("nombre")),
        "listar_programas" => programas::listar(&s("filtro")),
        "buscar_en_internet" => web::buscar_en_internet(&s("consulta")),
        "buscar_informacion" => web::buscar_informacion(&s("consulta")),
        "abrir_pagina" => web::abrir_pagina(&s("sitio")),
        "poner_musica" => web::poner_musica(&s("busqueda")),
        "control_multimedia" => multimedia(&s("accion")),
        "obtener_hora" => chrono::Local::now()
            .format("Son las %H:%M del %d/%m/%Y.")
            .to_string(),
        "obtener_clima" => clima::obtener(&s("ciudad")),
        "mostrar_clima" => clima::mostrar(&s("ciudad")),
        "mostrar_datos" => {
            let titulo = s("titulo");
            crate::mcp::a_pantalla(json!({"orden": "visual", "tipo": "datos",
                "datos": {"titulo": if titulo.is_empty() { "DATOS".into() } else { titulo },
                          "contenido": s("contenido")}}));
            "Panel mostrado en pantalla.".into()
        }
        "pantalla_jarvis" => {
            let accion = s("accion");
            if !crate::mcp::a_pantalla(json!({"orden": "pantalla", "accion": accion})) {
                return "No pude cambiar mi pantalla.".into();
            }
            match accion.as_str() {
                "minimizar" => "Me minimizo, señor. Sigo escuchándole.",
                "ocultar" => "Me quito de la vista. Aquí sigo, atento a su voz.",
                _ => "Aquí estoy, señor.",
            }
            .into()
        }
        otro => format!("No conozco la herramienta '{otro}'."),
    }
}

fn multimedia(accion: &str) -> String {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let vk = match accion.to_lowercase().as_str() {
        "play" | "pausa" | "pause" => VK_MEDIA_PLAY_PAUSE,
        "siguiente" => VK_MEDIA_NEXT_TRACK,
        "anterior" => VK_MEDIA_PREV_TRACK,
        "subir volumen" => VK_VOLUME_UP,
        "bajar volumen" => VK_VOLUME_DOWN,
        "silenciar" => VK_VOLUME_MUTE,
        _ => return format!("No conozco la acción '{accion}'."),
    };
    // el volumen sube y baja de 2 en 2: se pulsa varias veces para que se note
    let veces = if accion.contains("volumen") { 5 } else { 1 };
    for _ in 0..veces {
        unsafe {
            keybd_event(vk.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(vk.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        }
    }
    format!("Hecho: {accion}.")
}

/// Abre una ruta, programa o direccion con lo que Windows tenga asociado.
pub fn abrir_con_windows(destino: &str, argumentos: Option<&str>) -> bool {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let d = HSTRING::from(destino);
    let args = argumentos.map(HSTRING::from);
    let r = unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &d,
            args.as_ref().map(|a| PCWSTR(a.as_ptr())).unwrap_or(PCWSTR::null()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    r.0 as isize > 32
}
