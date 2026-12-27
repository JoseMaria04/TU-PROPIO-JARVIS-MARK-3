//! Convierte el texto a como se DICE en español antes de leerlo en voz alta.
//!   "18°C" -> "dieciocho grados", "65%" -> "sesenta y cinco por ciento",
//!   "14:35" -> "catorce treinta y cinco", "www.x.com" -> "triple doble ve punto x punto com"

use regex::{Captures, Regex};
use std::sync::OnceLock;

const UNIDADES: [&str; 30] = [
    "cero", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve",
    "diez", "once", "doce", "trece", "catorce", "quince", "dieciséis", "diecisiete",
    "dieciocho", "diecinueve", "veinte", "veintiuno", "veintidós", "veintitrés",
    "veinticuatro", "veinticinco", "veintiséis", "veintisiete", "veintiocho", "veintinueve",
];
const DECENAS: [&str; 10] = [
    "", "", "", "treinta", "cuarenta", "cincuenta", "sesenta", "setenta", "ochenta", "noventa",
];
const CENTENAS: [&str; 10] = [
    "", "ciento", "doscientos", "trescientos", "cuatrocientos", "quinientos", "seiscientos",
    "setecientos", "ochocientos", "novecientos",
];

pub fn numero_a_palabras(n: u64) -> String {
    let con = |base: String, r: u64| {
        if r == 0 { base } else { format!("{} {}", base, numero_a_palabras(r)) }
    };
    match n {
        0..=29 => UNIDADES[n as usize].to_string(),
        30..=99 => {
            let (d, r) = (n / 10, n % 10);
            if r == 0 {
                DECENAS[d as usize].to_string()
            } else {
                format!("{} y {}", DECENAS[d as usize], UNIDADES[r as usize])
            }
        }
        100 => "cien".to_string(),
        101..=999 => con(CENTENAS[(n / 100) as usize].to_string(), n % 100),
        1_000..=999_999 => {
            let m = n / 1000;
            let base = if m == 1 { "mil".to_string() } else { format!("{} mil", numero_a_palabras(m)) };
            con(base, n % 1000)
        }
        1_000_000..=999_999_999 => {
            let m = n / 1_000_000;
            let base = if m == 1 {
                "un millón".to_string()
            } else {
                format!("{} millones", numero_a_palabras(m))
            };
            con(base, n % 1_000_000)
        }
        _ => {
            let m = n / 1_000_000_000;
            let base = if m == 1 {
                "mil millones".to_string()
            } else {
                format!("{} mil millones", numero_a_palabras(m))
            };
            con(base, n % 1_000_000_000)
        }
    }
}

fn decimal(entero: &str, dec: &str) -> String {
    let txt = numero_a_palabras(entero.parse().unwrap_or(0));
    let d = dec.trim_end_matches('0');
    let d = if d.is_empty() { "0" } else { d };
    match d.len() {
        1 | 2 => format!("{} punto {}", txt, numero_a_palabras(d.parse().unwrap_or(0))),
        _ => format!(
            "{} punto {}",
            txt,
            d.chars()
                .map(|c| numero_a_palabras(c.to_digit(10).unwrap_or(0) as u64))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    }
}

fn url_a_palabras(url: &str) -> String {
    let u = url
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches(|c| "/.,;:".contains(c));
    let mut partes: Vec<String> = Vec::new();
    for trozo in u.split('/').filter(|t| !t.is_empty()) {
        if !partes.is_empty() {
            partes.push("barra".into());
        }
        for (i, seg) in trozo.split('.').enumerate() {
            if i > 0 {
                partes.push("punto".into());
            }
            if seg.eq_ignore_ascii_case("www") {
                partes.push("triple doble ve".into());
            } else {
                partes.push(seg.to_string());
            }
        }
    }
    partes.join(" ")
}

macro_rules! re {
    ($nombre:ident, $patron:expr) => {
        fn $nombre() -> &'static Regex {
            static R: OnceLock<Regex> = OnceLock::new();
            R.get_or_init(|| Regex::new($patron).unwrap())
        }
    };
}

re!(re_url, r"\b(?:https?://)?(?:www\.)?[\w-]+(?:\.[\w-]+)+(?:/[\w\-./?%&=#]*)?");
re!(re_hora, r"\b(\d{1,2}):(\d{2})\b");
re!(re_temp, r"(\d+(?:[.,]\d+)?)\s*°\s*[CcFf]?");
re!(re_pct, r"(\d+(?:[.,]\d+)?)\s*%");
re!(re_moneda, r"(US\$|S/\.|S/|\$|€|USD|EUR|PEN)\s*(\d[\d.,]*)");
re!(re_miles, r"(\d)[,.](\d{3})\b");
re!(re_dec, r"\b(\d+)[.,](\d+)\b");
re!(re_ent, r"\b\d+\b");
re!(re_rango, r"(\d)\s*[-–]\s*(\d)");
re!(re_espacios, r"\s{2,}");
re!(re_antes_punt, r"\s+([,.;:!?])");
re!(re_marcas, r"[*_#`>]+");

pub fn normalizar(texto: &str) -> String {
    let mut t = re_marcas().replace_all(texto, "").into_owned();

    // 1) Direcciones web (solo si tienen letras: "3.65" no es una web)
    t = re_url()
        .replace_all(&t, |c: &Captures| {
            let m = &c[0];
            if m.chars().any(|ch| ch.is_alphabetic()) && !m.chars().all(|ch| ch.is_numeric() || ch == '.') {
                url_a_palabras(m)
            } else {
                m.to_string()
            }
        })
        .into_owned();

    // 2) Horas
    t = re_hora()
        .replace_all(&t, |c: &Captures| {
            let h: u64 = c[1].parse().unwrap_or(0);
            let mi: u64 = c[2].parse().unwrap_or(0);
            if mi == 0 {
                format!("{} en punto", numero_a_palabras(h))
            } else {
                format!("{} {}", numero_a_palabras(h), numero_a_palabras(mi))
            }
        })
        .into_owned();

    // 3) Temperatura y 4) porcentajes
    t = re_temp().replace_all(&t, "$1 grados ").into_owned();
    t = re_pct().replace_all(&t, "$1 por ciento").into_owned();

    // 5) Monedas antepuestas: $26,450 -> 26450 dólares
    t = re_moneda()
        .replace_all(&t, |c: &Captures| {
            let palabra = match &c[1] {
                "S/" | "S/." | "PEN" => "soles",
                "€" | "EUR" => "euros",
                _ => "dólares",
            };
            format!("{} {}", &c[2], palabra)
        })
        .into_owned();

    // 6) Separador de miles
    loop {
        let n = re_miles().replace_all(&t, "$1$2").into_owned();
        if n == t {
            break;
        }
        t = n;
    }

    // 7) Decimales y 8) enteros
    t = re_dec()
        .replace_all(&t, |c: &Captures| decimal(&c[1], &c[2]))
        .into_owned();
    t = re_ent()
        .replace_all(&t, |c: &Captures| match c[0].parse::<u64>() {
            Ok(n) if n < 1_000_000_000_000 => numero_a_palabras(n),
            _ => c[0].to_string(),
        })
        .into_owned();

    // 9) Simbolos sueltos
    t = re_rango().replace_all(&t, "$1 a $2").into_owned();
    t = t.replace('&', " y ").replace('+', " más ").replace('@', " arroba ");

    // 10) Espacios
    t = re_espacios().replace_all(&t, " ").into_owned();
    re_antes_punt().replace_all(t.trim(), "$1").into_owned()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn casos() {
        assert_eq!(normalizar("18°C"), "dieciocho grados");
        assert_eq!(normalizar("Son las 14:35."), "Son las catorce treinta y cinco.");
        assert_eq!(normalizar("65%"), "sesenta y cinco por ciento");
        assert_eq!(normalizar("$26,450"), "veintiséis mil cuatrocientos cincuenta dólares");
        assert_eq!(normalizar("3.65"), "tres punto sesenta y cinco");
        assert_eq!(normalizar("www.google.com"), "triple doble ve punto google punto com");
    }
}
