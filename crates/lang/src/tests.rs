use super::*;
use std::{collections::BTreeSet, fs, path::Path};

#[test]
fn texts_follow_the_language_and_fall_back_to_english() {
    assert_eq!(tr("menu.play"), "play");
    with("fr", || assert_eq!(tr("menu.play"), "jouer"));
    with("unknown", || assert_eq!(tr("menu.play"), "play"));
    // A text of its own only in English.
    let partial = parse("xx", r#"{"language": {"name": "X", "plural": "none"}}"#).unwrap();
    assert_eq!(partial.text("menu.play"), None);
    assert_eq!(find(&partial, "menu.play"), Some("play"));
    assert_eq!(tr("no.such.text"), "no.such.text");
}

#[test]
fn a_change_inside_with_stays_there() {
    with("en", || {
        set("fr");
        assert_eq!(tr("menu.play"), "jouer");
    });
    assert_eq!(tr("menu.play"), "play");
}

#[test]
fn values_go_where_the_language_wants_them() {
    let failed = || fill("continue.failed_at", &[("percent", &43)]);
    assert_eq!(failed(), "Failed at 43%");
    assert_eq!(with("fr", failed), "Échoué à 43\u{a0}%");
    // A title that looks like a value is left alone.
    let next = fill("queue.next", &[("title", &"{title} {n}")]);
    assert_eq!(next, "Next: {title} {n}");
}

#[test]
fn numbers_choose_their_form() {
    let maps = |n| count("queue.beatmaps", n);
    assert_eq!(
        [maps(0), maps(1), maps(2)],
        ["0 beatmaps", "1 beatmap", "2 beatmaps"]
    );
    with("fr", || {
        assert_eq!(
            [maps(0), maps(1), maps(2)],
            ["0 beatmap", "1 beatmap", "2 beatmaps"]
        );
    });
    for (rule, forms) in [
        ("none", ["other"; 8]),
        (
            "east-slavic",
            ["many", "one", "few", "many", "many", "one", "few", "many"],
        ),
        (
            "polish",
            ["many", "one", "few", "many", "many", "many", "few", "many"],
        ),
        (
            "czech",
            [
                "other", "one", "few", "other", "other", "other", "other", "other",
            ],
        ),
    ] {
        let of = [0, 1, 2, 5, 12, 21, 22, 111].map(|n| form(rule, n).unwrap());
        assert_eq!(of, forms, "{rule}");
    }
    assert_eq!(form("typo", 1), None);
}

#[test]
fn english_comes_first_and_every_language_has_a_name() {
    let names: Vec<_> = all().collect();
    assert_eq!(names[0], ("en", "English"));
    assert!(names.contains(&("fr", "Français")));
    assert!(names.iter().all(|(_, name)| !name.is_empty()));
}

/// Names between braces.
fn values(text: &str) -> BTreeSet<&str> {
    let parts = text.split('{').skip(1);
    parts.map(|p| p.split_once('}').unwrap().0).collect()
}

#[test]
fn every_file_matches_the_english_one() {
    let english = &LANGUAGES[0];
    for language in LANGUAGES.iter() {
        let code = language.code;
        assert!(form(language.plural(), 1).is_some(), "{code}: plural rule");
        for (key, text) in &language.texts {
            let (parent, last) = key.rsplit_once('.').unwrap();
            let forms = ["one", "few", "many", "other"];
            let plural =
                forms.contains(&last) && english.text(&format!("{parent}.other")).is_some();
            let model = if plural {
                format!("{parent}.other")
            } else {
                key.clone()
            };
            let Some(model) = english.text(&model) else {
                panic!("{code}: {key} is not in en.json");
            };
            let (mine, wanted) = (values(text), values(model));
            // "This download" needs no number.
            let fits = if plural {
                mine.is_subset(&wanted)
            } else {
                mine == wanted
            };
            assert!(fits, "{code}: {key} has {mine:?} instead of {wanted:?}");
            if plural {
                for n in 0..200 {
                    let form = form(language.plural(), n).unwrap();
                    assert!(
                        language.text(&format!("{parent}.{form}")).is_some(),
                        "{code}: {parent} lacks {form}"
                    );
                }
            }
        }
    }
}

#[test]
fn french_speaks_to_the_player_as_tu() {
    let french = LANGUAGES.iter().find(|l| l.code == "fr").unwrap();
    for (key, text) in &french.texts {
        for word in text.split(|c: char| !c.is_alphabetic()) {
            let word = word.to_lowercase();
            let formal = ["vous", "votre", "vos", "vôtre"].contains(&word.as_str())
                || word.ends_with("ez") && !["chez", "assez", "nez"].contains(&word.as_str());
            assert!(!formal, "{key}: {word}");
        }
    }
}

/// Keys written in the code: `tr("…")`, `fill("…")` and `count("…")`.
fn keys(folder: &Path, found: &mut Vec<(bool, String)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            keys(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            asked(&fs::read_to_string(&path).unwrap(), found);
        }
    }
}
fn asked(code: &str, found: &mut Vec<(bool, String)>) {
    for (call, plural) in [("tr(", false), ("fill(", false), ("count(", true)] {
        for (at, _) in code.match_indices(call) {
            let part = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
            let key = code[at + call.len()..].trim_start().strip_prefix('"');
            if !code[..at].ends_with(part)
                && let Some((key, _)) = key.and_then(|k| k.split_once('"'))
                // Other functions share these names.
                && key.contains('.')
            {
                found.push((plural, key.into()));
            }
        }
    }
}

#[test]
fn keys_are_found_in_the_code() {
    let mut found = Vec::new();
    asked(
        r#"tr("a.b"); lang::count( "c.d", 2); str("n.o"); x.tr("n.o"); count("no")"#,
        &mut found,
    );
    assert_eq!(found, [(false, "a.b".into()), (true, "c.d".into())]);
}

#[test]
fn every_text_asked_by_the_code_exists() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut found = Vec::new();
    for name in ["framework", "client", "desktop"] {
        keys(&crates.join(name).join("src"), &mut found);
    }
    for (plural, key) in found {
        let key = if plural { format!("{key}.other") } else { key };
        assert!(LANGUAGES[0].text(&key).is_some(), "{key} is not in en.json");
    }
}

#[test]
fn a_message_is_said_in_the_language_of_the_player() {
    let failed = "Searches not saved · Nothing to undo";
    assert_eq!(said(failed), failed);
    with("fr", || {
        assert_eq!(said("Nothing to undo"), "Rien à annuler");
        assert_eq!(said(failed), "Recherches non enregistrées · Rien à annuler");
        assert_eq!(said("Access denied (5)"), "Access denied (5)");
        assert_eq!(said("Saved C:/a.osr"), "Enregistré\u{a0}: C:/a.osr");
    });
}

/// These are found by their English words: each must still be in the program.
#[test]
fn every_message_is_still_said_somewhere() {
    fn read(dir: &std::path::Path, all: &mut String) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                read(&path, all);
            } else if path.extension().is_some_and(|e| e == "rs") {
                all.push_str(&std::fs::read_to_string(path).unwrap());
            }
        }
    }
    let mut source = String::new();
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for name in ["client", "contracts", "core", "desktop"] {
        read(&crates.join(name).join("src"), &mut source);
    }
    let texts = LANGUAGES[0].texts.iter();
    let lost: Vec<_> = texts
        .filter(|(key, _)| key.starts_with("said."))
        .filter(|(_, text)| {
            let mut parts = text.split("{e}");
            !parts.all(|part| source.contains(part))
        })
        .collect();
    assert!(lost.is_empty(), "{lost:?}");
}
