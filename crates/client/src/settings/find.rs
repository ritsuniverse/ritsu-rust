//! The search of the settings, and what they give to the one of the whole app.
use super::{
    Host, shortcuts,
    tree::{self, Category, Item, Kind, Part},
};
use crate::finder::{Group, Icon, Row, Run, fold, same};
use egui::Context;
use ritsu_contracts::Settings;
use ritsu_lang::tr;
use std::collections::{HashMap, HashSet};

type Key = &'static str;

/// Every word that leads to each setting, in English and in the language shown.
#[derive(Default)]
pub(super) struct Index {
    made: Option<&'static str>,
    items: HashMap<Key, String>,
    parts: HashMap<(Key, Key), String>,
}

fn part_words(category: &Category, part: &Part) -> String {
    [category.name(), category.words(), part.name(), part.words()].join(" ")
}
fn item_words(category: &Category, part: &Part, item: &Item) -> String {
    let mut all = vec![category.name(), part.name()];
    all.extend(item.name());
    all.extend(item.note());
    // One that waits for another is found with it.
    all.extend([item.words(), item.need()]);
    match &item.kind {
        Kind::Pick(pick) => all.extend(pick.options.iter().map(|key| tr(key))),
        Kind::Buttons(all_of) | Kind::Draft(_, _, all_of) => {
            all.extend(all_of.iter().map(|(key, _)| tr(key)));
        }
        Kind::Ask { button, .. } => all.push(tr(button)),
        _ => {}
    }
    if item.key == "keys" {
        all.extend(shortcuts::ALL.iter().map(|command| command.name()));
    }
    all.join(" ")
}

impl Index {
    fn sync(&mut self) {
        // Its own name says which language this is.
        let language = tr("language.name");
        if self.made == Some(language) {
            return;
        }
        self.made = Some(language);
        let both = |words: &dyn Fn() -> String| {
            let here = words();
            let english = ritsu_lang::with("en", words);
            format!(" {}", fold(&format!("{here} {english}")))
        };
        for (category, part, item) in tree::items() {
            let words = both(&|| item_words(category, part, item));
            self.items.insert(item.key, words);
            let key = (category.id, part.id);
            let words = || both(&|| part_words(category, part));
            self.parts.entry(key).or_insert_with(words);
        }
    }

    /// The settings that have every one of these words. A part that only has
    /// them itself shows all it has.
    pub fn find(&mut self, words: &[String]) -> HashSet<Key> {
        self.sync();
        let has = |text: &str| {
            words.iter().all(|word| {
                same(word).iter().any(|word| {
                    if word.len() > 2 {
                        text.contains(word)
                    } else {
                        text.contains(&format!(" {word}"))
                    }
                })
            })
        };
        let mut found = HashSet::new();
        for category in tree::ALL {
            for part in category.parts {
                let own = part.items.iter().filter(|item| has(&self.items[item.key]));
                let own: Vec<_> = own.map(|item| item.key).collect();
                if own.is_empty() && has(&self.parts[&(category.id, part.id)]) {
                    found.extend(part.items.iter().map(|item| item.key));
                }
                found.extend(own);
            }
        }
        found
    }
}

/// The choices of Song Select, which its workshop shows too.
pub(super) fn of_the_workshop() -> impl Iterator<Item = &'static Item> {
    const PANELS: [Key; 5] = ["panels", "stats", "changes", "best", "titles"];
    let here = |(category, part, item): &(&Category, &Part, &Item)| {
        category.id == "screens" && (part.id == "mods" || PANELS.contains(&item.key))
    };
    tree::items().filter(here).map(|(_, _, item)| item)
}

/// The pages, their parts, then each setting with its value.
pub(crate) fn rows(settings: &Settings) -> Vec<Row> {
    let host = Host {
        now: settings.clone(),
        ..Default::default()
    };
    let mut rows = vec![];
    for category in tree::ALL {
        let title = category.name();
        let new = |id: String, name: &str, key: Key| Row {
            group: Group::Settings,
            icon: Icon::Drawing(category.icon),
            run: Run::Setting(category.id, key),
            ..Row::new(id, name)
        };
        rows.push(Row {
            words: category.words().into(),
            ..new(format!("page:{}", category.id), title, "")
        });
        for part in category.parts {
            if part.id == "later" {
                continue;
            }
            let same_name = part
                .items
                .iter()
                .any(|item| item.name() == Some(part.name()));
            if part.name() != title && !same_name {
                rows.push(Row {
                    note: title.into(),
                    words: part.words().into(),
                    ..new(
                        format!("part:{}/{}", category.id, part.id),
                        part.name(),
                        part.id,
                    )
                });
            }
            for item in part.items {
                // What only shows at times has nothing to say from here.
                let Some(name) = item.name().filter(|_| (item.there)(&host)) else {
                    continue;
                };
                rows.push(Row {
                    note: format!("{title} › {}", part.name()),
                    words: item.words().into(),
                    value: item.value(&host),
                    ..new(format!("set:{}", item.key), name, item.key)
                });
            }
        }
    }
    rows
}

impl crate::Client {
    /// Opens the settings on this page, at this setting or part.
    pub fn open_setting(&mut self, _: &Context, current: &Settings, page: &str, key: &str) {
        self.open_settings(current);
        self.settings.select_category(page);
        self.settings.page.go_to(page, key);
    }
    /// Opens the settings with this search.
    pub fn find_setting(&mut self, current: &Settings, text: &str) {
        self.open_settings(current);
        self.settings.page.search = text.into();
    }
}
