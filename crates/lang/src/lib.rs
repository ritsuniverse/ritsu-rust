//! Every text the player reads, one file per language in `texts`.
//!
//! English is the reference: a text missing elsewhere is shown in English.
//! To add a language, drop `texts/<code>.json` next to the others.
//!
//! ```
//! use ritsu_lang::{count, fill, tr, with};
//! assert_eq!(tr("menu.play"), "play");
//! assert_eq!(count("queue.beatmaps", 3), "3 beatmaps");
//! with("fr", || assert_eq!(fill("continue.failed_at", &[("percent", &43)]), "Échoué à 43\u{a0}%"));
//! ```
use serde_json::Value;
use std::{
    cell::Cell,
    collections::HashMap,
    fmt::{Display, Write},
    sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering},
    },
};

const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/files.rs"));

struct Language {
    code: &'static str,
    /// By full key: "queue.beatmaps.one".
    texts: HashMap<String, String>,
}

/// English, then the others by code.
static LANGUAGES: LazyLock<Vec<Language>> = LazyLock::new(|| {
    let mut all: Vec<_> = FILES
        .iter()
        .map(|(code, json)| parse(code, json).unwrap_or_else(|e| panic!("{code}.json: {e}")))
        .collect();
    all.sort_by_key(|language| (language.code != "en", language.code));
    all
});

static CURRENT: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static HERE: Cell<Option<usize>> = const { Cell::new(None) };
}

impl Language {
    fn text(&self, key: &str) -> Option<&str> {
        self.texts.get(key).map(String::as_str)
    }
    fn plural(&self) -> &str {
        self.text("language.plural").unwrap_or("one")
    }
}

fn parse(code: &'static str, json: &str) -> Result<Language, String> {
    fn add(texts: &mut HashMap<String, String>, key: &str, value: Value) -> Result<(), String> {
        match value {
            Value::String(text) => {
                texts.insert(key.into(), text);
                Ok(())
            }
            Value::Object(entries) => entries.into_iter().try_for_each(|(name, value)| {
                let dot = if key.is_empty() { "" } else { "." };
                add(texts, &format!("{key}{dot}{name}"), value)
            }),
            _ => Err(format!("{key} is not a text")),
        }
    }
    let mut texts = HashMap::new();
    let value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    add(&mut texts, "", value)?;
    Ok(Language { code, texts })
}

fn index(code: &str) -> usize {
    let found = LANGUAGES.iter().position(|l| l.code == code);
    found.unwrap_or(0)
}

fn current() -> &'static Language {
    let index = HERE
        .get()
        .unwrap_or_else(|| CURRENT.load(Ordering::Relaxed));
    &LANGUAGES[index]
}

fn find<'a>(language: &'a Language, key: &str) -> Option<&'a str> {
    language.text(key).or_else(|| LANGUAGES[0].text(key))
}

/// Code and own name of each language, English first.
pub fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    LANGUAGES
        .iter()
        .map(|l| (l.code, l.text("language.name").unwrap_or(l.code)))
}

/// The player's language, for the whole program. An unknown code gives English.
pub fn set(code: &str) {
    let index = index(code);
    if HERE.get().is_some() {
        HERE.set(Some(index));
    } else {
        CURRENT.store(index, Ordering::Relaxed);
    }
}

/// Another language for this call only, on this thread. Meant for tests, which
/// run side by side.
pub fn with<T>(code: &str, run: impl FnOnce() -> T) -> T {
    struct Back(Option<usize>);
    impl Drop for Back {
        fn drop(&mut self) {
            HERE.set(self.0);
        }
    }
    let _back = Back(HERE.replace(Some(index(code))));
    run()
}

/// A fixed text. An unknown key is shown as it is.
pub fn tr(key: &'static str) -> &'static str {
    find(current(), key).unwrap_or(key)
}

/// A text with values, written `{name}` in the files.
pub fn fill(key: &'static str, values: &[(&str, &dyn Display)]) -> String {
    insert(tr(key), values)
}

/// A text that depends on a number, written `{n}` in the files.
pub fn count(key: &'static str, n: usize) -> String {
    // A text missing here follows the English rule along with the English words.
    let text = [current(), &LANGUAGES[0]].into_iter().find_map(|l| {
        let form = form(l.plural(), n).unwrap_or("other");
        l.text(&format!("{key}.{form}"))
            .or_else(|| l.text(&format!("{key}.other")))
    });
    insert(text.unwrap_or(key), &[("n", &n)])
}

/// A message written in English where it happens, in the player's language when
/// `said` has it. What follows, such as the reason, is looked for too.
pub fn said(message: &str) -> String {
    let language = current();
    if language.code == "en" {
        return message.into();
    }
    static KNOWN: LazyLock<Vec<(&str, &str, &str)>> = LazyLock::new(|| {
        let texts = LANGUAGES[0].texts.iter();
        let known = texts.filter(|(key, _)| key.starts_with("said."));
        let mut known: Vec<_> = known
            .map(|(key, text)| {
                let (before, after) = text.split_once("{e}").unwrap_or((text, ""));
                (key.as_str(), before, after)
            })
            .collect();
        // The longest beginning says the most.
        known.sort_by_key(|(key, before, _)| (std::cmp::Reverse(before.len()), *key));
        known
    });
    for (key, before, after) in KNOWN.iter() {
        let rest = message.strip_prefix(before);
        let Some(rest) = rest.and_then(|rest| rest.strip_suffix(after)) else {
            continue;
        };
        let text = find(language, key).unwrap_or(message);
        if text.contains("{e}") {
            return insert(text, &[("e", &said(rest))]);
        } else if rest.is_empty() {
            return text.into();
        }
    }
    message.into()
}

fn insert(text: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let value = after.split_once('}').and_then(|(name, after)| {
            let value = values.iter().find(|(n, _)| *n == name)?;
            Some((value.1, after))
        });
        if let Some((value, after)) = value {
            let _ = write!(out, "{value}");
            rest = after;
        } else {
            out.push('{');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// The form a number takes, by the rule named in the file. These are the
/// Unicode CLDR rules for whole numbers.
fn form(rule: &str, n: usize) -> Option<&'static str> {
    let (ten, hundred) = (n % 10, n % 100);
    let few = (2..=4).contains(&ten) && !(12..=14).contains(&hundred);
    Some(match rule {
        // Japanese, Korean, Chinese, Indonesian…
        "none" => "other",
        // English, German, Spanish, Italian…
        "one" if n == 1 => "one",
        // French, Brazilian Portuguese.
        "zero-one" if n < 2 => "one",
        "one" | "zero-one" => "other",
        // Russian, Ukrainian, Belarusian.
        "east-slavic" if ten == 1 && hundred != 11 => "one",
        "polish" if n == 1 => "one",
        "east-slavic" | "polish" if few => "few",
        "east-slavic" | "polish" => "many",
        // Czech, Slovak.
        "czech" if n == 1 => "one",
        "czech" if (2..=4).contains(&n) => "few",
        "czech" => "other",
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
