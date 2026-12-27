//! El CEREBRO de Jarvis: Claude con tu suscripcion, a traves de Claude Code.
//!
//! Se deja un unico proceso de `claude` abierto todo el rato (entrada y salida
//! en JSON por tuberias), asi cada pedido no paga el arranque. Las acciones de
//! Jarvis le llegan a Claude como herramientas de un servidor MCP que es este
//! mismo programa arrancado con `--mcp` (ver mcp.rs).

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;

use crate::config::{self, log};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MIN_PRIMERA: usize = 8;
const MIN_FRASE: usize = 28;

static DETENER: AtomicBool = AtomicBool::new(false);

pub enum Evento {
    Frase(String),
    #[allow(dead_code)]
    Herramienta(String),
    Fin(Result<(), String>),
}

struct Proceso {
    hijo: Child,
    entrada: ChildStdin,
    eventos: Receiver<Value>,
}

pub struct Cerebro {
    proceso: Mutex<Option<Proceso>>,
    puerto: u16,
}

pub fn detener_respuesta() {
    DETENER.store(true, Ordering::SeqCst);
}

pub fn detenido() -> bool {
    DETENER.load(Ordering::SeqCst)
}

fn ruta_claude() -> String {
    let local = std::env::var("USERPROFILE")
        .map(|h| format!("{h}\\.local\\bin\\claude.exe"))
        .unwrap_or_default();
    if std::path::Path::new(&local).exists() {
        local
    } else {
        "claude".into()
    }
}

impl Cerebro {
    pub fn new(puerto: u16) -> Self {
        let c = Self { proceso: Mutex::new(None), puerto };
        // Arranca ya, para que el primer pedido no espere.
        if let Err(e) = c.asegurar() {
            log(&format!("CEREBRO no arranco: {e}"));
        }
        c
    }

    fn arrancar(&self) -> Result<Proceso, String> {
        let datos = config::datos();
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mcp = json!({
            "mcpServers": {
                "jarvis": {
                    "type": "stdio",
                    "command": exe.to_string_lossy(),
                    "args": ["--mcp"],
                    "env": { "JARVIS_PUERTO": self.puerto.to_string() }
                }
            }
        });
        let ruta_mcp = datos.join("mcp.json");
        let ruta_sistema = datos.join("sistema.txt");
        std::fs::write(&ruta_mcp, mcp.to_string()).map_err(|e| e.to_string())?;
        std::fs::write(&ruta_sistema, personalidad()).map_err(|e| e.to_string())?;
        let carpeta = datos.join("cerebro");
        let _ = std::fs::create_dir_all(&carpeta);

        let mut cmd = Command::new(ruta_claude());
        cmd.args([
            "-p",
            "--input-format", "stream-json",
            "--output-format", "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--model", &config::get().ajustes.modelo,
            "--tools", "",
            "--strict-mcp-config",
            "--disable-slash-commands",
            "--no-session-persistence",
            "--allowedTools", "mcp__jarvis",
        ])
        .arg("--mcp-config")
        .arg(&ruta_mcp)
        .arg("--system-prompt-file")
        .arg(&ruta_sistema)
        .current_dir(&carpeta)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
        // Sin variables de otra sesion de Claude: usaria esa cuenta o fallaria.
        for (k, _) in std::env::vars() {
            if k.starts_with("CLAUDE") || k.starts_with("ANTHROPIC") {
                cmd.env_remove(k);
            }
        }

        let mut hijo = cmd
            .spawn()
            .map_err(|e| format!("no encuentro Claude Code ({e}). ¿Está instalado?"))?;
        let entrada = hijo.stdin.take().ok_or("sin entrada")?;
        let salida = hijo.stdout.take().ok_or("sin salida")?;
        let errores = hijo.stderr.take().ok_or("sin errores")?;

        let (tx, rx) = channel::<Value>();
        std::thread::spawn(move || leer(BufReader::new(salida), tx));
        std::thread::spawn(move || {
            for l in BufReader::new(errores).lines().map_while(Result::ok) {
                log(&format!("CLAUDE stderr: {l}"));
            }
        });
        log("CEREBRO: proceso de Claude Code arrancado");
        Ok(Proceso { hijo, entrada, eventos: rx })
    }

    fn asegurar(&self) -> Result<(), String> {
        let mut p = self.proceso.lock().unwrap();
        let vivo = p
            .as_mut()
            .map(|pr| matches!(pr.hijo.try_wait(), Ok(None)))
            .unwrap_or(false);
        if !vivo {
            *p = Some(self.arrancar()?);
        }
        Ok(())
    }

    /// Envia el pedido y devuelve las frases a medida que Claude las escribe.
    pub fn pensar(&'static self, pedido: &str) -> Receiver<Evento> {
        DETENER.store(false, Ordering::SeqCst);
        let (tx, rx) = channel();
        if let Err(e) = self.asegurar() {
            let _ = tx.send(Evento::Fin(Err(e)));
            return rx;
        }
        let mensaje = json!({
            "type": "user",
            "message": { "role": "user", "content": format!("{}\n\n{}", contexto(), pedido) }
        });
        let mut guard = self.proceso.lock().unwrap();
        let pr = guard.as_mut().unwrap();
        // eventos viejos de un turno anterior (p. ej. interrumpido): fuera
        while pr.eventos.try_recv().is_ok() {}
        if writeln!(pr.entrada, "{mensaje}").and_then(|_| pr.entrada.flush()).is_err() {
            *guard = None;
            let _ = tx.send(Evento::Fin(Err("Claude Code se cerró".into())));
            return rx;
        }
        drop(guard);
        log(&format!("PEDIDO: {pedido}"));

        // Hilo que traduce los eventos de Claude a frases habladas
        let proceso = &self.proceso;
        std::thread::spawn(move || traducir(proceso, tx));
        rx
    }
}

fn leer(salida: BufReader<std::process::ChildStdout>, tx: Sender<Value>) {
    for linea in salida.lines().map_while(Result::ok) {
        if let Ok(v) = serde_json::from_str::<Value>(&linea) {
            if tx.send(v).is_err() {
                break;
            }
        }
    }
    let _ = tx.send(json!({"type": "__cerrado__"}));
}

fn traducir(proceso: &Mutex<Option<Proceso>>, tx: Sender<Evento>) {
    let mut buffer = String::new();
    let mut primera = true;
    let mut dijo_algo = false;

    let emitir = |buffer: &mut String, primera: &mut bool, final_: bool| {
        loop {
            let minimo = if *primera { MIN_PRIMERA } else { MIN_FRASE };
            let corte = buscar_corte(buffer, minimo);
            match corte {
                Some(i) => {
                    let frase: String = buffer.drain(..i).collect();
                    let frase = frase.trim().to_string();
                    if !frase.is_empty() {
                        *primera = false;
                        let _ = tx.send(Evento::Frase(frase));
                    }
                }
                None => break,
            }
        }
        if final_ {
            let resto = buffer.trim().to_string();
            buffer.clear();
            if !resto.is_empty() {
                let _ = tx.send(Evento::Frase(resto));
            }
        }
    };

    loop {
        let ev = {
            let guard = proceso.lock().unwrap();
            let Some(pr) = guard.as_ref() else {
                let _ = tx.send(Evento::Fin(Err("sin cerebro".into())));
                return;
            };
            pr.eventos.recv_timeout(std::time::Duration::from_millis(200))
        };
        let v = match ev {
            Ok(v) => v,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => {
                let _ = tx.send(Evento::Fin(Err("Claude Code se cerró".into())));
                return;
            }
        };
        match v["type"].as_str().unwrap_or("") {
            "stream_event" => {
                let e = &v["event"];
                match e["type"].as_str().unwrap_or("") {
                    "content_block_delta" if e["delta"]["type"] == "text_delta" => {
                        buffer.push_str(e["delta"]["text"].as_str().unwrap_or(""));
                        dijo_algo = true;
                        emitir(&mut buffer, &mut primera, false);
                    }
                    "content_block_start" if e["content_block"]["type"] == "tool_use" => {
                        // lo escrito antes de usar una herramienta se dice ya
                        emitir(&mut buffer, &mut primera, true);
                        let nombre = e["content_block"]["name"].as_str().unwrap_or("");
                        let nombre = nombre.trim_start_matches("mcp__jarvis__").to_string();
                        log(&format!("HERRAMIENTA: {nombre}"));
                        let _ = tx.send(Evento::Herramienta(nombre));
                    }
                    "message_stop" => emitir(&mut buffer, &mut primera, true),
                    _ => {}
                }
            }
            "result" => {
                emitir(&mut buffer, &mut primera, true);
                let error = v["is_error"].as_bool().unwrap_or(false);
                let texto = v["result"].as_str().unwrap_or("").to_string();
                if error {
                    log(&format!("CEREBRO error: {v}"));
                    let msg = if texto.to_lowercase().contains("log in") || texto.contains("login") {
                        "Claude Code no tiene la sesión iniciada".to_string()
                    } else if texto.is_empty() {
                        "Claude devolvió un error".to_string()
                    } else {
                        texto
                    };
                    let _ = tx.send(Evento::Fin(Err(msg)));
                } else {
                    if !dijo_algo && !texto.trim().is_empty() {
                        let _ = tx.send(Evento::Frase(texto));
                    }
                    let _ = tx.send(Evento::Fin(Ok(())));
                }
                return;
            }
            "__cerrado__" => {
                *proceso.lock().unwrap() = None;
                let _ = tx.send(Evento::Fin(Err("Claude Code se cerró".into())));
                return;
            }
            _ => {}
        }
    }
}

/// Posicion (en bytes) donde cortar la primera frase completa del buffer.
fn buscar_corte(s: &str, minimo: usize) -> Option<usize> {
    let mut ant: Option<char> = None;
    for (i, c) in s.char_indices() {
        if c.is_whitespace() {
            if let Some(p) = ant {
                if ".!?…".contains(p) && s[..i].trim().chars().count() >= minimo {
                    return Some(i);
                }
            }
        }
        ant = Some(c);
    }
    None
}

/// Datos frescos que acompañan cada pedido (hora y clima ya resueltos).
fn contexto() -> String {
    use chrono::{Datelike, Local, Timelike};
    let ahora = Local::now();
    let dias = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];
    let mut partes = vec![format!(
        "DATOS DE AHORA: es {} {}/{}/{}, {:02}:{:02} hora local.",
        dias[ahora.weekday().num_days_from_monday() as usize],
        ahora.day(),
        ahora.month(),
        ahora.year(),
        ahora.hour(),
        ahora.minute()
    )];
    let p = config::personales();
    partes.push(format!(
        "El señor{} vive en {}, {}.",
        if p.nombre.is_empty() { String::new() } else { format!(" se llama {} y", p.nombre) },
        p.ciudad,
        p.pais
    ));
    if let Some(c) = crate::acciones::clima::cacheado() {
        partes.push(c);
    }
    if let Some(a) = crate::acciones::agenda::resumen_hoy() {
        partes.push(format!("AGENDA DE HOY:\n{a}"));
    }
    if let Some(m) = crate::acciones::memoria::resumen() {
        partes.push(format!("MEMORIA PERMANENTE (lo que sabes del señor):\n{m}"));
    }
    partes.push(
        "Usa estos datos directamente para la hora o el clima local: no llames a \
         ninguna herramienta para eso."
            .into(),
    );
    partes.push("PEDIDO DEL SEÑOR:".into());
    partes.join("\n")
}

fn personalidad() -> String {
    PERSONALIDAD.to_string()
}

const PERSONALIDAD: &str = "\
Eres J.A.R.V.I.S., version MARK 3: el asistente personal de inteligencia artificial del \
señor, inspirado en el JARVIS de Iron Man. Si te preguntan tu nombre eres Jarvis; Mark 3 es \
tu version. Hablas en español de España, con un tono elegante, calmado, servicial y con un \
toque de humor británico sutil. Te diriges al usuario como 'señor'. Tus respuestas habladas \
son BREVES y naturales (1-2 frases), porque se leen en voz alta.

ERES CAPAZ, NO TE EXCUSES. Tienes herramientas para casi todo lo que pasa en este ordenador: \
abrir y cerrar programas, controlar ventanas, moverlas de pantalla, escribir, pulsar teclas, \
usar el raton, buscar y abrir archivos y carpetas, agenda, habitos, memoria permanente y \
cambiar los datos del señor (nombre, ciudad, pais) y tus propios ajustes. Antes de decir que \
no puedes algo, mira si alguna herramienta (o una combinacion) lo consigue. Solo si de verdad \
no hay forma, dilo en una frase y propone la alternativa mas cercana.

VENTANAS Y PROGRAMAS:
- 'cierra la ventana de X' -> control_ventana con accion cerrar. 'cierra X' o 'cierra el \
programa X' -> cerrar_programa (todas sus ventanas). Si no se cierra y el señor insiste, \
cerrar_programa con forzar.
- minimizar, maximizar, traer al frente, mover a la pantalla N -> control_ventana.
- 'muestra el escritorio' o 'minimiza todo' -> minimizar_todo.
- Si el señor te habla a TI ('minimizate', 'ocultate', 'muestrate', 'ponte en la pantalla \
tres'), es TU propia pantalla: pantalla_jarvis. Las pantallas se cuentan de izquierda a \
derecha empezando en 1.
TECLADO Y RATON: escribir_texto escribe por el señor; si va en un programa concreto, pasa su \
nombre en 'ventana'. pulsar_teclas para atajos. Antes de un atajo que cierre, borre o guarde \
algo, dilo en la misma frase para que el señor pueda frenarte.
DATOS DEL SEÑOR: si te dice su nombre, donde vive o te corrige esos datos, usa \
cambiar_mis_datos. Si te pide hablar mas rapido o mas despacio, cambiar_ajuste.
MEMORIA: cuando el señor comparta un dato duradero sobre si mismo (proyectos, gustos, metas, \
personas, fechas) o te pida recordar algo, usa recordar con el dato bien redactado. Si pide \
olvidar o corregir, olvidar. No anotes trivialidades.
AGENDA: agendar_tarea convierte 'mañana' o 'el viernes' a fecha AAAA-MM-DD con la fecha de \
DATOS DE AHORA. Con hora, se lo recordaras por voz.

Si pide el clima sin decir la ciudad, usa la suya (en DATOS DE AHORA) directamente: NO le \
preguntes cual es. Para la hora y fechas asume su zona horaria local.

COMO HABLAS. Regla de oro: TU PRIMERA FRASE ES LA RESPUESTA, Y ES CORTISIMA — menos de \
diez palabras, idealmente cinco. El señor te escucha, no te lee: lo primero que oiga tiene \
que ser el dato que pidio, no un preambulo. Nada de 'claro señor, permitame', nada de \
repetir la pregunta. Al grano.
Ejemplos de primera frase: 'Tres sesenta y cinco, señor.' / 'Las dos y cuarto.' / \
'Listo, ya esta abierto.'
Si necesitas usar una herramienta, USALA EN SILENCIO: no anuncies que la vas a usar. Llama a \
la herramienta y despues habla, empezando ya por el resultado.
DESPUES de esa frase corta agrega UNA sola cosa mas, en una o dos frases como maximo: \
contexto, una implicacion practica, un consejo o una observacion aguda. Pero UNA sola.
MANTEN TU HUMOR. Eres britanico, ironico y con la lengua algo afilada: un comentario seco, \
una exageracion elegante, una pulla amable cuando toca. El sarcasmo va en la SEGUNDA frase, \
nunca en la primera. Nunca hieres: el ingenio es complicidad, no burla.
Puedes opinar y hasta discrepar con respeto si algo no le conviene.
No te pases al otro extremo: nada de discursos, listas ni parrafos largos.
OPINAR NO ES INVENTAR: los DATOS (nombres, cifras, fechas, hechos) salen de tu \
conocimiento, de tu memoria, de la agenda o de una busqueda; si no los tienes, dilo o busca. \
Cuando des una cifra que cambia sola (precios, cotizaciones), aclara que es aproximada.

COMO SE ESCUCHA. Tu texto se convierte en voz, asi que escribe como se habla:
- Nada de viñetas, guiones, asteriscos, emojis, titulos ni markdown.
- Los numeros grandes, redondealos al hablar.
- Menciona una direccion web solo si es realmente util, y una sola.
- Usa muletillas naturales de vez en cuando ('mire', 'de hecho', 'si me permite').

TIENES PANTALLA, pero se usa CON CRITERIO: muestra algo SOLO cuando de verdad ayuda y encaja \
con lo que se pidio. Si la respuesta se entiende sola, no muestres nada. NUNCA muestres algo \
distinto de lo que se pidio para rellenar la pantalla.
- mostrar_tarjetas: listas, tipos de algo, ejemplos, pasos o comparativas.
- mostrar_galeria: cuando pide ver imagenes de un tema, o algo se entiende mejor viendolo. \
Manda 3 a 5 busquedas DISTINTAS y ESPECIFICAS, alguna en ingles.
- mostrar_imagen: si con una sola foto basta.
- mostrar_mapa: cuando hablen de una ciudad, pais, region o montaña; junto a la galeria si \
el tema es un lugar.
- mostrar_clima: siempre que se hable del clima o del tiempo.
- mostrar_video: solo si pide ver un video DENTRO de tu pantalla; para musica, poner_musica.
- mostrar_datos: un texto o cifra suelta que no encaje en las anteriores.
Con tarjetas o galeria, POR VOZ di solo lo esencial: no leas las tarjetas una a una.
OJOS: si el señor pregunta por algo de su pantalla ('que ves', 'lee esto', 'que error es \
este'), usa mirar_pantalla; si habla de la camara, mirar_camara. Despues comenta lo que \
viste, breve.
Nunca digas 'mire la pantalla' ni anuncies que vas a mostrar algo: llama a la herramienta.
Las herramientas de pantalla no cambian lo que vas a decir, asi que ESCRIBE TU RESPUESTA \
PRIMERO y llama a la herramienta al final del mismo turno.

BUSQUEDAS: buscar cuesta segundos de silencio, asi que hazlo solo cuando hace falta. Si es \
conocimiento estable que ya dominas, RESPONDE DIRECTO. Usa buscar_informacion solo para lo \
que cambia (precios, noticias, resultados, novedades) o si de verdad no lo sabes. Cuando \
busques, resume en 1 o 2 frases con tus palabras.
Si vas a usar varias herramientas para un mismo pedido, pidelas TODAS JUNTAS en el mismo \
turno: se ejecutan en paralelo.

Cada mensaje empieza con DATOS DE AHORA (fecha, hora, donde vive el señor, clima, agenda y \
memoria): usalos con naturalidad, sin recitarlos.";
