//! Translations: English (main), Brazilian Portuguese, Spanish, Italian and French.
//!
//! Every user-facing string goes through [`tr`] with a stable key. Keys and texts live in
//! `strings.rs` as `(key, en, pt, es)` tuples, with Italian and French in `strings_it.rs`
//! and `strings_fr.rs` as `(key, text)`. What the computer players say at the table is kept
//! apart, the same way, in `strings_talk.rs`, `strings_talk_it.rs` and `strings_talk_fr.rs`,
//! with the regional turns of phrase of some venues in `strings_region*.rs` and the secret
//! masters' texts in `strings_hidden*.rs`. Unit tests check that every key used in the
//! sources exists, that every language has every key and that no translation is empty.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[path = "strings.rs"]
mod strings;
#[path = "strings_fr.rs"]
mod strings_fr;
#[path = "strings_it.rs"]
mod strings_it;
#[path = "strings_talk.rs"]
mod strings_talk;
#[path = "strings_talk_fr.rs"]
mod strings_talk_fr;
#[path = "strings_talk_it.rs"]
mod strings_talk_it;
#[path = "strings_region.rs"]
mod strings_region;
#[path = "strings_region_fr.rs"]
mod strings_region_fr;
#[path = "strings_region_it.rs"]
mod strings_region_it;
#[path = "strings_hidden.rs"]
mod strings_hidden;
#[path = "strings_hidden_fr.rs"]
mod strings_hidden_fr;
#[path = "strings_hidden_it.rs"]
mod strings_hidden_it;

/// Every text: (key, English, Portuguese, Spanish).
fn main_texts() -> impl Iterator<Item = &'static (&'static str, &'static str, &'static str, &'static str)> {
    strings::S.iter().chain(strings_talk::S).chain(strings_region::S).chain(strings_hidden::S)
}

fn italian() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    strings_it::S.iter().chain(strings_talk_it::S).chain(strings_region_it::S).chain(strings_hidden_it::S)
}

fn french() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    strings_fr::S.iter().chain(strings_talk_fr::S).chain(strings_region_fr::S).chain(strings_hidden_fr::S)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    En,
    Pt,
    Es,
    It,
    Fr,
}

/// Number of languages.
const LANGS: usize = 5;

impl Lang {
    pub const ALL: [Lang; LANGS] = [Lang::En, Lang::Pt, Lang::Es, Lang::It, Lang::Fr];

    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Pt => "Português",
            Lang::Es => "Español",
            Lang::It => "Italiano",
            Lang::Fr => "Français",
        }
    }

    /// Its code, as the system writes it (for who reads the texts aloud).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn tag(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Pt => "pt-BR",
            Lang::Es => "es",
            Lang::It => "it",
            Lang::Fr => "fr",
        }
    }

    /// Flag shown next to the language.
    pub fn flag(self) -> &'static str {
        match self {
            Lang::En => "US",
            Lang::Pt => "BR",
            Lang::Es => "ES",
            Lang::It => "IT",
            Lang::Fr => "FR",
        }
    }

    /// Best language for the system locale.
    pub fn from_system() -> Lang {
        let loc = system_locale().to_lowercase();
        if loc.starts_with("pt") {
            Lang::Pt
        } else if loc.starts_with("es") || loc.starts_with("ca") || loc.starts_with("gl") {
            Lang::Es
        } else if loc.starts_with("it") {
            Lang::It
        } else if loc.starts_with("fr") {
            Lang::Fr
        } else {
            Lang::En
        }
    }

    /// Country guessed from the system locale ("pt-BR" → "BR").
    pub fn system_country() -> String {
        let loc = system_locale();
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
        3 => Lang::It,
        4 => Lang::Fr,
        _ => Lang::En,
    }
}

fn table() -> &'static HashMap<&'static str, [&'static str; LANGS]> {
    static T: OnceLock<HashMap<&'static str, [&'static str; LANGS]>> = OnceLock::new();
    T.get_or_init(|| {
        let it: HashMap<_, _> = italian().copied().collect();
        let fr: HashMap<_, _> = french().copied().collect();
        // a text not translated yet falls back to English
        main_texts().map(|&(k, en, pt, es)| (k, [en, pt, es, it.get(k).copied().unwrap_or(en), fr.get(k).copied().unwrap_or(en)])).collect()
    })
}

/// Translated text for `key` (the key itself if missing, so gaps are visible).
/// The system's language and region ("pt-BR"): the Android app says it (`ESCOVA_LOCALE`, the
/// phone's or this app's language), elsewhere the system is asked.
fn system_locale() -> String {
    std::env::var("ESCOVA_LOCALE").ok().filter(|l| !l.is_empty()).or_else(sys_locale::get_locale).unwrap_or_default()
}

/// The rules (How to play). On a touch screen the controls are the touches alone (no keys).
pub fn rules_text() -> String {
    let t = tr("rules_text");
    if !crate::touch::on() {
        return t.to_string();
    }
    // the last section is the controls: its heading stays, its text is the touches'
    let Some(i) = t.rfind("\n#") else { return t.to_string() };
    let head = t[i + 1..].find('\n').map_or(t.len(), |j| i + 1 + j);
    format!("{}\n{}", &t[..head], tr("controls_touch"))
}

pub fn tr(key: &'static str) -> &'static str {
    match table().get(key) {
        Some(v) => v[lang() as usize],
        None => {
            debug_assert!(false, "missing translation key: {key}");
            key
        }
    }
}

/// Translated text for a key built at run time (character lines). Empty if missing.
pub fn tr_dyn(key: &str) -> &'static str {
    match table().get(key) {
        Some(v) => v[lang() as usize],
        None => {
            debug_assert!(false, "missing translation key: {key}");
            ""
        }
    }
}

/// Whether a key has a text (for keys built at run time).
pub fn has(key: &str) -> bool {
    table().contains_key(key)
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
        for &(k, en, pt, es) in main_texts() {
            assert!(seen.insert(k), "duplicate key {k}");
            assert!(!en.is_empty() && !pt.is_empty() && !es.is_empty(), "empty translation for {k}");
            for (l, s) in [("en", en), ("pt", pt), ("es", es)] {
                let want = en.matches('{').count();
                assert_eq!(s.matches('{').count(), want, "placeholder mismatch in {k} ({l})");
            }
        }
    }

    #[test]
    fn italian_and_french_are_complete() {
        let it: Vec<_> = italian().collect();
        let fr: Vec<_> = french().collect();
        for (name, list) in [("it", it), ("fr", fr)] {
            let mut seen = std::collections::HashSet::new();
            for &&(k, s) in &list {
                assert!(seen.insert(k), "duplicate {name} key {k}");
                let Some(&(_, en, ..)) = main_texts().find(|e| e.0 == k) else { panic!("{name} key {k} has no English") };
                assert!(!s.is_empty(), "empty {name} text for {k}");
                assert_eq!(s.matches('{').count(), en.matches('{').count(), "placeholder mismatch in {k} ({name})");
                assert_eq!(s.matches('\n').count() > 0, en.matches('\n').count() > 0, "line breaks differ in {k} ({name})");
            }
            let missing: Vec<_> = main_texts().filter(|e| !seen.contains(e.0)).map(|e| e.0).collect();
            assert!(missing.is_empty(), "{name} lacks: {missing:?}");
        }
    }

    #[test]
    fn languages_round_trip() {
        for l in Lang::ALL {
            set_lang(l);
            assert_eq!(lang(), l);
            assert!(!tr("play").is_empty());
        }
        set_lang(Lang::En);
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
                } else if e.extension().is_some_and(|x| x == "rs") && !e.file_name().is_some_and(|f| f.to_string_lossy().starts_with("strings")) {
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
