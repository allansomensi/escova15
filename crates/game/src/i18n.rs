//! Translations: English (main), Brazilian Portuguese and Spanish.
//!
//! Every user-facing string goes through [`tr`] with a stable key. Keys and texts live in
//! `strings.rs` as `(key, en, pt, es)` tuples; a unit test checks that every key used in
//! the sources exists and that no translation is empty.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[path = "strings.rs"]
mod strings;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    En,
    Pt,
    Es,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::En, Lang::Pt, Lang::Es];

    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Pt => "Português",
            Lang::Es => "Español",
        }
    }

    /// Flag shown next to the language.
    pub fn flag(self) -> &'static str {
        match self {
            Lang::En => "US",
            Lang::Pt => "BR",
            Lang::Es => "ES",
        }
    }

    /// Best language for the system locale.
    pub fn from_system() -> Lang {
        let loc = sys_locale::get_locale().unwrap_or_default().to_lowercase();
        if loc.starts_with("pt") {
            Lang::Pt
        } else if loc.starts_with("es") || loc.starts_with("ca") || loc.starts_with("gl") {
            Lang::Es
        } else {
            Lang::En
        }
    }

    /// Country guessed from the system locale ("pt-BR" → "BR").
    pub fn system_country() -> String {
        let loc = sys_locale::get_locale().unwrap_or_default();
        let part = loc.split(['-', '_']).nth(1).unwrap_or("");
        let cc = escova_core::protocol::clean_country(part);
        if escova_art::COUNTRIES.contains(&cc.as_str()) { cc } else { String::new() }
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(l: Lang) {
    LANG.store(l as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::Pt,
        2 => Lang::Es,
        _ => Lang::En,
    }
}

fn table() -> &'static HashMap<&'static str, [&'static str; 3]> {
    static T: OnceLock<HashMap<&'static str, [&'static str; 3]>> = OnceLock::new();
    T.get_or_init(|| strings::S.iter().map(|&(k, en, pt, es)| (k, [en, pt, es])).collect())
}

/// Translated text for `key` (the key itself if missing, so gaps are visible).
pub fn tr(key: &'static str) -> &'static str {
    match table().get(key) {
        Some(v) => v[lang() as usize],
        None => {
            debug_assert!(false, "missing translation key: {key}");
            key
        }
    }
}

/// Translated text with `{0}`, `{1}`... replaced by `args`.
pub fn trf(key: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let mut s = tr(key).to_string();
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), &a.to_string());
    }
    s
}

/// Like [`trf`] for a count `n`: uses the `<key>_one` text when `n` is 1 and it exists.
pub fn trn(key: &'static str, n: u64, args: &[&dyn std::fmt::Display]) -> String {
    let one = format!("{key}_one");
    let k = if n == 1 { table().get_key_value(one.as_str()).map(|(k, _)| *k) } else { None };
    trf(k.unwrap_or(key), args)
}

/// Upper-cases for titles and buttons (handles accents).
pub fn up(s: &str) -> String {
    s.to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_empty_or_duplicate_keys() {
        let mut seen = std::collections::HashSet::new();
        for &(k, en, pt, es) in strings::S {
            assert!(seen.insert(k), "duplicate key {k}");
            assert!(!en.is_empty() && !pt.is_empty() && !es.is_empty(), "empty translation for {k}");
            for (l, s) in [("en", en), ("pt", pt), ("es", es)] {
                let want = en.matches('{').count();
                assert_eq!(s.matches('{').count(), want, "placeholder mismatch in {k} ({l})");
            }
        }
    }

    #[test]
    fn every_used_key_exists() {
        let t = table();
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut missing = vec![];
        let mut stack = vec![std::path::PathBuf::from(root)];
        while let Some(p) = stack.pop() {
            for e in std::fs::read_dir(&p).unwrap() {
                let e = e.unwrap().path();
                if e.is_dir() {
                    stack.push(e);
                } else if e.extension().is_some_and(|x| x == "rs") && !e.ends_with("strings.rs") {
                    let src = std::fs::read_to_string(&e).unwrap();
                    for pat in ["tr(\"", "trf(\"", "trn(\""] {
                        let mut rest = src.as_str();
                        while let Some(i) = rest.find(pat) {
                            // skip identifiers ending in tr( such as "str("
                            let before = rest[..i].chars().last();
                            rest = &rest[i + pat.len()..];
                            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                                continue;
                            }
                            if let Some(j) = rest.find('"') {
                                let key = &rest[..j];
                                if !t.contains_key(key) {
                                    missing.push(format!("{}: {key}", e.display()));
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(missing.is_empty(), "missing keys:\n{}", missing.join("\n"));
    }
}
