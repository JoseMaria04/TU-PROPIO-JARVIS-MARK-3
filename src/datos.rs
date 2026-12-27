//! Alimenta los paneles de la pantalla con datos reales del equipo.

use serde_json::json;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

use crate::{config, ui};

pub static VOZ_NOMBRE: Mutex<String> = Mutex::new(String::new());
pub static VOZ_DETALLE: Mutex<String> = Mutex::new(String::new());
static PEDIR_CLIMA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// El clima se vuelve a pedir en el proximo segundo (p. ej. si cambio la ciudad).
pub fn pedir_clima() {
    PEDIR_CLIMA.store(true, std::sync::atomic::Ordering::SeqCst);
}

pub fn hilo() {
    let mut sys = System::new();
    let mut redes = Networks::new_with_refreshed_list();
    let mut discos = Disks::new_with_refreshed_list();
    let mut ultimo_clima: Option<Instant> = None;
    let mut ultimo_proc = Instant::now() - Duration::from_secs(60);
    let mut t_ant = Instant::now();
    sys.refresh_cpu_all();

    loop {
        std::thread::sleep(Duration::from_secs(1));
        sys.refresh_cpu_all();
        sys.refresh_memory();
        redes.refresh(true);
        if ultimo_proc.elapsed() > Duration::from_secs(5) {
            sys.refresh_processes(ProcessesToUpdate::All, true);
            discos.refresh(true);
            ultimo_proc = Instant::now();
        }

        let dt = t_ant.elapsed().as_secs_f64().max(0.001);
        t_ant = Instant::now();
        let bytes: u64 = redes.iter().map(|(_, d)| d.received() + d.transmitted()).sum();
        let kb = bytes as f64 / 1024.0 / dt;

        let cpu = sys.global_cpu_usage();
        let mem = if sys.total_memory() > 0 {
            sys.used_memory() as f64 * 100.0 / sys.total_memory() as f64
        } else {
            0.0
        };
        let disco = discos
            .iter()
            .find(|d| d.mount_point().to_string_lossy().starts_with("C:"))
            .map(|d| 100.0 - d.available_space() as f64 * 100.0 / d.total_space().max(1) as f64)
            .unwrap_or(0.0);
        ui::js("setStats", &[json!(cpu), json!(mem), json!(disco), json!((kb / 8.0).min(100.0))]);

        let frec = sys.cpus().first().map(|c| c.frequency()).unwrap_or(0) as f64 / 1000.0;
        ui::js(
            "setMonitor",
            &[
                json!((frec * 100.0).round() / 100.0),
                json!((frec * 100.0).round() / 100.0),
                json!(sys.cpus().len()),
                json!(sys.processes().len()),
                json!((kb * 10.0).round() / 10.0),
            ],
        );

        let seg = System::uptime();
        let uptime = format!(
            "{} días, {} horas, {} min",
            seg / 86400,
            (seg % 86400) / 3600,
            (seg % 3600) / 60
        );
        let conectado = redes.iter().any(|(_, d)| d.total_received() > 0);
        ui::js(
            "setInfo",
            &[
                json!(uptime),
                json!(VOZ_NOMBRE.lock().unwrap().clone()),
                json!(VOZ_DETALLE.lock().unwrap().clone()),
                json!(if conectado { "OPTIMA" } else { "SIN RED" }),
                json!("CORRIENTE"),
            ],
        );

        let forzar = PEDIR_CLIMA.swap(false, std::sync::atomic::Ordering::SeqCst);
        if forzar || ultimo_clima.map(|t| t.elapsed() > Duration::from_secs(600)).unwrap_or(true) {
            ultimo_clima = Some(Instant::now());
            let ciudad = config::personales().ciudad_corta();
            std::thread::spawn(move || match crate::acciones::clima::partes("") {
                Some(p) => {
                    crate::acciones::clima::guardar(&p);
                    let mut args: Vec<serde_json::Value> = p.iter().map(|x| json!(x)).collect();
                    args.push(json!(ciudad));
                    ui::js("setClima", &args);
                }
                None => ui::js(
                    "setClima",
                    &[json!("--"), json!("sin conexión"), json!("—"), json!("—"), json!("—"),
                      json!("—"), json!(ciudad)],
                ),
            });
        }
    }
}
