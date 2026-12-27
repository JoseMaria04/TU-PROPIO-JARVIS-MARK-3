//! Servidor MCP: asi Claude Code ve las acciones de Jarvis como herramientas.
//!
//! Claude Code arranca `jarvis.exe --mcp` y habla con el por la entrada y la
//! salida estandar (JSON-RPC, un mensaje por linea). Las acciones que tocan la
//! pantalla de Jarvis se reenvian a la aplicacion principal por un puerto local.

use serde_json::{json, Value};
use std::io::{BufRead, Write};

pub fn servir() {
    let entrada = std::io::stdin();
    let mut salida = std::io::stdout();
    for linea in entrada.lock().lines().map_while(Result::ok) {
        let Ok(msg) = serde_json::from_str::<Value>(&linea) else { continue };
        let Some(id) = msg.get("id").cloned() else { continue }; // notificacion
        let metodo = msg["method"].as_str().unwrap_or("");
        let resultado = match metodo {
            "initialize" => json!({
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "jarvis", "version": env!("CARGO_PKG_VERSION") }
            }),
            "tools/list" => json!({ "tools": crate::acciones::catalogo() }),
            "tools/call" => {
                let nombre = msg["params"]["name"].as_str().unwrap_or("");
                let args = msg["params"]["arguments"].clone();
                let texto = crate::acciones::ejecutar(nombre, &args);
                json!({ "content": [{ "type": "text", "text": texto }] })
            }
            "ping" => json!({}),
            _ => {
                let r = json!({"jsonrpc": "2.0", "id": id,
                               "error": {"code": -32601, "message": "metodo desconocido"}});
                let _ = writeln!(salida, "{r}");
                let _ = salida.flush();
                continue;
            }
        };
        let r = json!({"jsonrpc": "2.0", "id": id, "result": resultado});
        let _ = writeln!(salida, "{r}");
        let _ = salida.flush();
    }
}

/// Lado de la aplicacion: recibe las ordenes de pantalla del servidor MCP.
pub fn escuchar_pantalla() -> u16 {
    let servidor = tiny_http::Server::http("127.0.0.1:0").expect("puerto local");
    let puerto = servidor.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    std::thread::spawn(move || {
        for mut peticion in servidor.incoming_requests() {
            let mut cuerpo = String::new();
            let _ = peticion.as_reader().read_to_string(&mut cuerpo);
            let v: Value = serde_json::from_str(&cuerpo).unwrap_or_default();
            let respuesta = match v["orden"].as_str().unwrap_or("") {
                "visual" => {
                    crate::ui::mostrar_visual(v["tipo"].as_str().unwrap_or(""), v["datos"].clone());
                    "ok"
                }
                "recargar_clima" => {
                    crate::datos::pedir_clima();
                    "ok"
                }
                "velocidad" => {
                    crate::voz::velocidad(v["valor"].as_i64().unwrap_or(1) as i32);
                    "ok"
                }
                "pantalla" => {
                    if crate::ui::pantalla_propia(
                        v["accion"].as_str().unwrap_or(""),
                        v["numero"].as_i64().unwrap_or(0),
                    ) {
                        "ok"
                    } else {
                        "error"
                    }
                }
                _ => "desconocido",
            };
            let _ = peticion.respond(tiny_http::Response::from_string(respuesta));
        }
    });
    puerto
}

/// Lado del servidor MCP: manda una orden de pantalla a la aplicacion.
pub fn a_pantalla(orden: Value) -> bool {
    let Ok(puerto) = std::env::var("JARVIS_PUERTO") else { return false };
    reqwest::blocking::Client::new()
        .post(format!("http://127.0.0.1:{puerto}/"))
        .timeout(std::time::Duration::from_secs(5))
        .body(orden.to_string())
        .send()
        .ok()
        .and_then(|r| r.text().ok())
        .map(|t| t == "ok")
        .unwrap_or(false)
}
