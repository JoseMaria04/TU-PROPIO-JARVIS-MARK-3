//! Deteccion de la palabra de activacion ("Jarvis", "Mark tres"...).
//!
//! El reconocimiento de voz confunde la "J", asi que se compara por sonido.

use regex::Regex;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

const VARIANTES: &[&str] = &[
    "jarvis", "yarvis", "harvis", "charvis", "sharvis", "jarbis", "yarbis", "jervis",
    "yervis", "garvis", "darvis", "travis", "javis", "yavis", "jarvi", "yarvi", "arvis",
    "harbis", "chavis", "jarvys", "jarves", "yarves", "marvis", "narvis", "barbis",
    "salvis", "gervis", "guervis", "yerbis", "jerbis", "yarbi", "llarvis", "llavis",
    "sarvis", "zarvis",
];

const FRASES: &[&str] = &[
    "mark tres", "mark 3", "mark three", "marc tres", "marktres", "mark uno", "mark 1",
    "marc uno", "mark one", "marcuno", "markuno", "mar uno", "marca uno", "march uno",
    "mark unos", "marcos uno",
];

pub const DESPEDIDAS: &[&str] = &[
    "adios", "adiós", "apagate", "apágate", "hasta luego", "chau", "apaga te", "cierrate",
    "ciérrate", "cierra te", "cierra jarvis", "apaga jarvis",
];

const PARECIDO_MINIMO: f64 = 0.72;

pub fn sin_tildes(s: &str) -> String {
    s.nfd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect()
}

fn fonetico(palabra: &str) -> String {
    static GE: OnceLock<Regex> = OnceLock::new();
    static CE: OnceLock<Regex> = OnceLock::new();
    let mut p = sin_tildes(&palabra.to_lowercase());
    p = p.replace("ll", "j").replace('y', "j").replace('h', "");
    p = GE.get_or_init(|| Regex::new("g([ei])").unwrap()).replace_all(&p, "j$1").into();
    p = p.replace('b', "v").replace('z', "s");
    p = CE.get_or_init(|| Regex::new("c([ei])").unwrap()).replace_all(&p, "s$1").into();
    // colapsa letras repetidas
    let mut out = String::new();
    let mut ant = None;
    for c in p.chars() {
        if Some(c) != ant {
            out.push(c);
        }
        ant = Some(c);
    }
    out
}

/// Parecido entre 0 y 1 (como difflib.SequenceMatcher.ratio).
fn parecido(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 0..a.len() {
        for j in 0..b.len() {
            dp[i + 1][j + 1] = if a[i] == b[j] {
                dp[i][j] + 1
            } else {
                dp[i][j + 1].max(dp[i + 1][j])
            };
        }
    }
    2.0 * dp[a.len()][b.len()] as f64 / (a.len() + b.len()) as f64
}

/// Devuelve Some(resto_del_pedido) si la frase contiene la palabra de activacion.
pub fn detectar(texto: &str) -> Option<String> {
    let bajo = texto.to_lowercase();
    for f in FRASES {
        if let Some(i) = bajo.find(f) {
            // `bajo` y `texto` pueden diferir en bytes por mayusculas con tilde
            let resto = if bajo.len() == texto.len() {
                format!("{}{}", &texto[..i], &texto[i + f.len()..])
            } else {
                format!("{}{}", &bajo[..i], &bajo[i + f.len()..])
            };
            return Some(limpiar(&resto));
        }
    }

    let objetivo = fonetico("jarvis");
    let palabras: Vec<&str> = texto.split_whitespace().collect();
    for (i, palabra) in palabras.iter().enumerate() {
        let limpia = palabra
            .trim_matches(|c: char| " ,.;:!?¿¡".contains(c))
            .to_lowercase();
        if limpia.is_empty() {
            continue;
        }
        let fon = fonetico(&limpia);
        if VARIANTES.contains(&limpia.as_str())
            || fon == objetivo
            || parecido(&fon, &objetivo) >= PARECIDO_MINIMO
        {
            let resto: Vec<&str> = palabras[..i]
                .iter()
                .chain(palabras[i + 1..].iter())
                .copied()
                .collect();
            return Some(limpiar(&resto.join(" ")));
        }
    }
    None
}

fn limpiar(s: &str) -> String {
    s.trim_matches(|c: char| " ,.;:".contains(c)).to_string()
}

pub fn es_despedida(texto: &str) -> bool {
    let t = texto.to_lowercase();
    DESPEDIDAS.iter().any(|d| t.contains(d))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn activa() {
        assert_eq!(detectar("Jarvis qué hora es").as_deref(), Some("qué hora es"));
        assert_eq!(detectar("oye yarbis abre steam").as_deref(), Some("oye abre steam"));
        assert_eq!(detectar("mark tres, el clima").as_deref(), Some("el clima"));
        assert!(detectar("qué hora es").is_none());
    }
}
