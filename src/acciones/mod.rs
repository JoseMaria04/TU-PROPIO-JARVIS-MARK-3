//! Las acciones (poderes) de Jarvis y su catalogo para Claude.
//!
//! Fase 1: programas, paginas, busquedas, musica, multimedia, hora, clima y
//! la propia pantalla de Jarvis.

pub mod agenda;
pub mod archivos;
pub mod clima;
pub mod mapa;
pub mod memoria;
pub mod programas;
pub mod teclado;
pub mod ventanas;
pub mod visual;
pub mod vista;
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
        herramienta("mostrar_imagen",
            "Muestra UNA imagen en la pantalla de Jarvis para ilustrar lo que dices: una \
             persona, un lugar, un animal, un objeto. Si hacen falta varias, mostrar_galeria.",
            json!({ "consulta": texto("Que imagen buscar") }), &["consulta"]),
        herramienta("mostrar_galeria",
            "Muestra VARIAS imagenes del tema, que van apareciendo mientras hablas. Manda entre \
             3 y 5 terminos DISTINTOS y ESPECIFICOS que cubran angulos del tema, alguno en \
             ingles (el catalogo es mayor). Ej. para una persona: ['Fernando Alonso piloto', \
             'Fernando Alonso Aston Martin', 'Fernando Alonso 2005 Renault'].",
            json!({ "consultas": { "type": "array", "items": { "type": "string" } },
                    "titulo": texto("Titulo del panel; opcional") }),
            &["consultas"]),
        herramienta("mostrar_tarjetas",
            "Muestra una cuadricula de tarjetas con titulo y texto corto. LA MEJOR OPCION para \
             listas, ejemplos, consejos, pasos o tipos de algo. Por voz di solo lo esencial.",
            json!({ "titulo": texto("Titulo del panel"),
                    "tarjetas": texto("Una por linea: 'ENCABEZADO | texto'. Maximo 8.") }),
            &["titulo", "tarjetas"]),
        herramienta("mostrar_video",
            "Reproduce un video de YouTube DENTRO de la pantalla de Jarvis (si el señor pide ver \
             un video aqui). Para musica normal usa poner_musica.",
            json!({ "busqueda": texto("Que video buscar") }), &["busqueda"]),
        herramienta("mostrar_mapa",
            "Muestra un MAPA DE RELIEVE 3D del lugar, girando, con etiquetas de los sitios \
             cercanos. Usalo cuando hablen de una ciudad, region, pais o montaña; puede ir junto \
             a una galeria.",
            json!({ "lugar": texto("Ciudad, pais o lugar geografico") }), &["lugar"]),
        herramienta("abrir_widget",
            "Abre un panel de la pantalla de Jarvis: 'visor', 'conversacion', 'clima', 'musica' \
             o 'todos'.",
            json!({ "nombre": texto("visor, conversacion, clima, musica o todos") }), &["nombre"]),
        herramienta("cerrar_widget",
            "Cierra un panel de la pantalla de Jarvis. 'todos' deja la pantalla limpia.",
            json!({ "nombre": texto("visor, conversacion, clima, musica o todos") }), &["nombre"]),
        herramienta("mirar_pantalla",
            "Captura la pantalla del señor y TE LA MUESTRA para que la veas: 'que ves', 'lee \
             esto', 'que error es este', 'mira mi pantalla'. Sin numero, mira la pantalla donde \
             esta la ventana con la que trabaja; con numero, esa pantalla (desde 1, de izquierda \
             a derecha).",
            json!({ "numero": { "type": "integer", "description": "Pantalla; opcional" } }), &[]),
        herramienta("mirar_camara",
            "Toma una foto con la camara y TE LA MUESTRA: 'mira por la camara', 'que tengo en la \
             mano'. 'indice' elige la camara si hay varias (0 = la primera).",
            json!({ "indice": { "type": "integer", "description": "Numero de camara; 0 por defecto" } }), &[]),
        herramienta("mostrar_datos",
            "Muestra un panel con un texto o una cifra en la pantalla de Jarvis.",
            json!({ "titulo": texto("Titulo corto"), "contenido": texto("Texto o cifra") }),
            &["titulo", "contenido"]),
        herramienta("pantalla_jarvis",
            "Controla la PROPIA pantalla de Jarvis: minimizar, ocultar, mostrar, o moverse a \
             otro monitor ('ponte en la pantalla tres' -> accion monitor, numero 3; se cuentan \
             de izquierda a derecha desde 1). Al moverse, la recuerda para la proxima vez.",
            json!({ "accion": { "type": "string", "enum": ["minimizar", "ocultar", "mostrar", "monitor"] },
                    "numero": { "type": "integer", "description": "Pantalla, para accion monitor" } }),
            &["accion"]),
        herramienta("control_ventana",
            "Minimiza, maximiza, restaura, trae al frente, CIERRA o mueve de pantalla una \
             ventana de Windows. 'objetivo' es el nombre de la app o parte del titulo de la \
             ventana ('chrome', 'github', 'word', 'la calculadora'). Vacio o 'esto' = la ventana \
             de delante; 'todo' con minimizar = mostrar el escritorio. 'todas' = true para \
             aplicarlo a todas las ventanas que coincidan. El cierre es el normal de Windows.",
            json!({ "accion": { "type": "string",
                        "enum": ["minimizar", "maximizar", "restaurar", "enfocar", "cerrar", "mover"] },
                    "objetivo": texto("App o titulo de la ventana; vacio = la de delante"),
                    "todas": { "type": "boolean", "description": "Todas las que coincidan" },
                    "monitor": { "type": "integer", "description": "Pantalla destino para mover (desde 1, de izquierda a derecha)" } }),
            &["accion"]),
        herramienta("cerrar_programa",
            "Cierra un programa ENTERO (todas sus ventanas): 'cierra spotify', 'cierra el \
             navegador'. Con forzar = true lo termina aunque no responda (se pierde lo no \
             guardado: usalo solo si el señor insiste o si el cierre normal no funciono).",
            json!({ "nombre": texto("Programa a cerrar"),
                    "forzar": { "type": "boolean", "description": "Terminarlo a la fuerza" } }),
            &["nombre"]),
        herramienta("minimizar_todo",
            "Minimiza TODAS las ventanas y deja el escritorio a la vista.", json!({}), &[]),
        herramienta("listar_ventanas",
            "Dice que ventanas o programas estan abiertos ahora mismo.", json!({}), &[]),
        herramienta("escribir_texto",
            "Escribe texto con el teclado, como si lo tecleara el señor. Si va en un programa \
             concreto, pasa 'ventana' para enfocarlo antes de escribir.",
            json!({ "texto": texto("Lo que hay que escribir"),
                    "ventana": texto("App o ventana donde escribir; opcional") }),
            &["texto"]),
        herramienta("pulsar_teclas",
            "Pulsa una tecla o combinacion en la ventana de trabajo: 'enter', 'ctrl+c', \
             'ctrl+v', 'ctrl+z', 'ctrl+s', 'alt+tab', 'alt+f4', 'win+d', 'flecha abajo', 'supr', \
             'f5'. Avisa antes si puede cerrar o borrar algo.",
            json!({ "teclas": texto("La tecla o combinacion, ej. 'ctrl+c'") }), &["teclas"]),
        herramienta("mouse",
            "Maneja el raton: 'clic', 'doble clic', 'clic derecho', 'clic central', 'scroll \
             arriba', 'scroll abajo', 'mover'. Opcional x,y para llevar el puntero antes.",
            json!({ "accion": texto("Que hacer con el raton"),
                    "x": { "type": "integer" }, "y": { "type": "integer" } }),
            &["accion"]),
        herramienta("buscar_archivo",
            "Busca archivos del señor por nombre (Escritorio, Documentos, Descargas, Imagenes, \
             Videos, Musica) y devuelve las rutas encontradas.",
            json!({ "nombre": texto("Palabras del nombre del archivo") }), &["nombre"]),
        herramienta("abrir_archivo",
            "Busca un archivo del señor y lo ABRE con su programa (Word, PDF, imagen, video...).",
            json!({ "nombre": texto("Palabras del nombre, o la ruta completa") }), &["nombre"]),
        herramienta("abrir_carpeta",
            "Abre una carpeta: escritorio, descargas, documentos, imagenes, videos, musica o \
             cualquier carpeta del señor por su nombre.",
            json!({ "nombre": texto("Nombre de la carpeta") }), &["nombre"]),
        herramienta("recordar",
            "Guarda un dato del señor en la memoria PERMANENTE (sobrevive a los reinicios). \
             Redactalo completo y claro.",
            json!({ "dato": texto("El dato a recordar, redactado completo") }), &["dato"]),
        herramienta("olvidar",
            "Borra de la memoria permanente los datos que contengan el texto indicado.",
            json!({ "busqueda": texto("Palabra o frase a buscar entre los datos guardados") }),
            &["busqueda"]),
        herramienta("agendar_tarea",
            "Agenda una tarea del señor. Convierte 'mañana' o 'el viernes' a fecha AAAA-MM-DD \
             con la fecha actual de DATOS DE AHORA. Con hora, Jarvis lo recordara por voz.",
            json!({ "texto": texto("Que hay que hacer"),
                    "fecha": texto("AAAA-MM-DD, opcional"),
                    "hora": texto("HH:MM en 24h, opcional") }),
            &["texto"]),
        herramienta("ver_agenda", "Lista las tareas y habitos pendientes.",
            json!({ "filtro": { "type": "string", "enum": ["hoy", "manana", "semana", "todo"] } }), &[]),
        herramienta("completar_tarea", "Marca una tarea como hecha (buscandola por su texto).",
            json!({ "busqueda": texto("Parte del texto de la tarea") }), &["busqueda"]),
        herramienta("eliminar_tarea", "Borra una tarea pendiente (buscandola por su texto).",
            json!({ "busqueda": texto("Parte del texto de la tarea") }), &["busqueda"]),
        herramienta("crear_habito",
            "Crea un habito DIARIO del señor. Con hora, Jarvis se lo recuerda cada dia hasta que \
             lo cumpla.",
            json!({ "texto": texto("El habito"), "hora": texto("HH:MM, opcional") }), &["texto"]),
        herramienta("marcar_habito", "Marca un habito como cumplido HOY y devuelve la racha.",
            json!({ "busqueda": texto("Parte del texto del habito") }), &["busqueda"]),
        herramienta("eliminar_habito", "Borra un habito por su texto.",
            json!({ "busqueda": texto("Parte del texto del habito") }), &["busqueda"]),
        herramienta("cambiar_mis_datos",
            "Cambia el nombre del señor, su ciudad o su pais (los usa el clima y el trato). \
             Para la ciudad, mejor 'Pueblo,Provincia' (ej. 'Pedrera,Sevilla').",
            json!({ "campo": { "type": "string", "enum": ["nombre", "ciudad", "pais"] },
                    "valor": texto("El dato nuevo") }),
            &["campo", "valor"]),
        herramienta("cambiar_ajuste",
            "Cambia un ajuste de Jarvis: velocidad_voz (-10 a 10, se aplica al momento), \
             conversacion_seg (segundos que sigue escuchando sin decir Jarvis), modelo \
             ('haiku' rapido, 'sonnet' mas listo), pantalla_completa (true/false), interrupcion \
             (true/false). Los tres ultimos se aplican al volver a abrir Jarvis.",
            json!({ "ajuste": { "type": "string",
                        "enum": ["velocidad_voz", "conversacion_seg", "modelo", "pantalla_completa", "interrupcion"] },
                    "valor": texto("Valor nuevo") }),
            &["ajuste", "valor"]),
    ])
}

/// Lo que se le devuelve a Claude: texto, o imagen + texto para los ojos.
pub fn contenido(nombre: &str, a: &Value) -> Value {
    match nombre {
        "mirar_pantalla" => vista::mirar_pantalla(a["numero"].as_i64().unwrap_or(0)),
        "mirar_camara" => vista::mirar_camara(a["indice"].as_i64().unwrap_or(0)),
        _ => json!([{ "type": "text", "text": ejecutar(nombre, a) }]),
    }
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
            let numero = a["numero"].as_i64().unwrap_or(0);
            if accion == "monitor" {
                let total = ventanas::monitores().len() as i64;
                if numero < 1 || numero > total {
                    return format!("Tiene {total} pantallas, señor: dígame un número del 1 al {total}.");
                }
            }
            if !crate::mcp::a_pantalla(json!({"orden": "pantalla", "accion": accion, "numero": numero})) {
                return "No pude cambiar mi pantalla.".into();
            }
            match accion.as_str() {
                "minimizar" => "Me minimizo, señor. Sigo escuchándole.".into(),
                "ocultar" => "Me quito de la vista. Aquí sigo, atento a su voz.".into(),
                "monitor" => format!("Ya estoy en la pantalla {numero}, y ahí me abriré la próxima vez."),
                _ => "Aquí estoy, señor.".into(),
            }
        }
        "control_ventana" => ventanas::control(
            &s("accion"),
            &s("objetivo"),
            a["todas"].as_bool().unwrap_or(false),
            a["monitor"].as_i64(),
        ),
        "cerrar_programa" => ventanas::cerrar_programa(&s("nombre"), a["forzar"].as_bool().unwrap_or(false)),
        "minimizar_todo" => ventanas::minimizar_todo(),
        "listar_ventanas" => ventanas::listar(),
        "escribir_texto" => teclado::escribir(a["texto"].as_str().unwrap_or(""), &s("ventana")),
        "pulsar_teclas" => teclado::pulsar(&s("teclas")),
        "mouse" => teclado::mouse(&s("accion"), a["x"].as_i64(), a["y"].as_i64()),
        "buscar_archivo" => archivos::buscar_archivo(&s("nombre")),
        "abrir_archivo" => archivos::abrir_archivo(&s("nombre")),
        "abrir_carpeta" => archivos::abrir_carpeta(&s("nombre")),
        "recordar" => memoria::recordar(&s("dato")),
        "olvidar" => memoria::olvidar(&s("busqueda")),
        "agendar_tarea" => agenda::agendar(&s("texto"), &s("fecha"), &s("hora")),
        "ver_agenda" => agenda::ver(&s("filtro")),
        "completar_tarea" => agenda::completar(&s("busqueda")),
        "eliminar_tarea" => agenda::eliminar(&s("busqueda")),
        "crear_habito" => agenda::crear_habito(&s("texto"), &s("hora")),
        "marcar_habito" => agenda::marcar_habito(&s("busqueda")),
        "eliminar_habito" => agenda::eliminar_habito(&s("busqueda")),
        "cambiar_mis_datos" => {
            let (campo, valor) = (s("campo"), s("valor"));
            match crate::config::cambiar_personal(&campo, &valor) {
                Ok(()) => {
                    crate::mcp::a_pantalla(json!({"orden": "recargar_clima"}));
                    format!("Guardado: su {campo} ahora es {valor}.")
                }
                Err(e) => format!("No pude guardarlo: {e}"),
            }
        }
        "cambiar_ajuste" => cambiar_ajuste(&s("ajuste"), &s("valor")),
        "mostrar_imagen" => visual::mostrar_imagen(&s("consulta")),
        "mostrar_galeria" => {
            let consultas: Vec<String> = match &a["consultas"] {
                Value::Array(l) => l.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
                Value::String(t) => t.split(',').map(|x| x.trim().to_string()).collect(),
                _ => vec![],
            };
            visual::mostrar_galeria(consultas, &s("titulo"))
        }
        "mostrar_tarjetas" => visual::mostrar_tarjetas(&s("titulo"), &a["tarjetas"]),
        "mostrar_video" => visual::mostrar_video(&s("busqueda")),
        "mostrar_mapa" => mapa::mostrar(&s("lugar")),
        "abrir_widget" => visual::abrir_widget(&s("nombre")),
        "cerrar_widget" => visual::cerrar_widget(&s("nombre")),
        otro => format!("No conozco la herramienta '{otro}'."),
    }
}

fn cambiar_ajuste(ajuste: &str, valor: &str) -> String {
    let v = valor.trim().to_lowercase();
    let json_valor = match ajuste {
        "velocidad_voz" => match v.parse::<i64>() {
            Ok(n) => json!(n.clamp(-10, 10)),
            Err(_) => return "La velocidad va de -10 a 10.".into(),
        },
        "conversacion_seg" => match v.parse::<u64>() {
            Ok(n) => json!(n),
            Err(_) => return "Dígame los segundos con un número.".into(),
        },
        "pantalla_completa" | "interrupcion" => {
            json!(matches!(v.as_str(), "true" | "si" | "sí" | "1" | "activar" | "activado"))
        }
        "modelo" => {
            if !["haiku", "sonnet", "opus"].contains(&v.as_str()) {
                return "Los modelos son haiku, sonnet u opus.".into();
            }
            json!(v)
        }
        otro => return format!("No conozco el ajuste '{otro}'."),
    };
    if let Err(e) = crate::config::guardar_ajuste(ajuste, json_valor.clone()) {
        return format!("No pude guardarlo: {e}");
    }
    if ajuste == "velocidad_voz" {
        crate::mcp::a_pantalla(json!({"orden": "velocidad", "valor": json_valor}));
        return format!("Velocidad de voz: {json_valor}.");
    }
    format!("Guardado {ajuste} = {json_valor}. Se aplicará la próxima vez que me abra.")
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
