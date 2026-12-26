//! The conditions that fill a smart collection. They are saved as a search:
//! `mod=HR acc>=97`, or `a | b` when one of them is enough.
use super::search::{known, tokens};
use ritsu_lang::tr;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Text,
    Number,
    /// Days since then.
    Days,
    YesNo,
    Mods,
    /// How it is searched for, and the key of its name when it has one.
    Choice(&'static [(&'static str, &'static str)]),
}
use Kind::*;

pub(crate) struct Field {
    /// Empty for a word anywhere.
    pub key: &'static str,
    pub name: &'static str,
    pub kind: Kind,
}

const GRADES: Kind = Choice(&[
    ("SS", ""),
    ("S", ""),
    ("A", ""),
    ("B", ""),
    ("C", ""),
    ("D", ""),
]);
const STATUS: Kind = Choice(&[
    ("ranked", "rule.ranked"),
    ("approved", "rule.approved"),
    ("qualified", "rule.qualified"),
    ("loved", "rule.loved"),
    ("pending", "rule.pending"),
    ("wip", "rule.wip"),
    ("graveyard", "rule.graveyard"),
    ("modified", "rule.modified"),
]);
const MODES: Kind = Choice(&[
    ("osu", "rule.osu"),
    ("taiko", "rule.taiko"),
    ("catch", "rule.catch"),
    ("mania", "rule.mania"),
]);

const fn field(key: &'static str, name: &'static str, kind: Kind) -> Field {
    Field { key, name, kind }
}

/// What the player did first, then the beatmap.
pub(crate) const FIELDS: &[Field] = &[
    field("mod", "rule.mod", Mods),
    field("acc", "rule.acc", Number),
    field("misses", "rule.misses", Number),
    field("grade", "rule.grade", GRADES),
    field("playpp", "rule.playpp", Number),
    field("combo", "rule.combo", Number),
    field("score", "rule.score", Number),
    field("plays", "rule.plays", Number),
    field("lastplayed", "rule.lastplayed", Days),
    field("played", "rule.played", YesNo),
    field("favorite", "rule.favorite", YesNo),
    field("stars", "rule.stars", Number),
    field("pp", "rule.pp", Number),
    field("length", "rule.length", Number),
    field("bpm", "rule.bpm", Number),
    field("ar", "rule.ar", Number),
    field("od", "rule.od", Number),
    field("cs", "rule.cs", Number),
    field("hp", "rule.hp", Number),
    field("objects", "rule.objects", Number),
    field("circles", "rule.circles", Number),
    field("sliders", "rule.sliders", Number),
    field("spinners", "rule.spinners", Number),
    field("keys", "rule.keys", Number),
    field("farm", "rule.farm", Number),
    field("status", "rule.status", STATUS),
    field("title", "rule.title", Text),
    field("artist", "rule.artist", Text),
    field("mapper", "rule.mapper", Text),
    field("diff", "rule.diff", Text),
    field("tag", "rule.tag", Text),
    field("", "rule.text", Text),
    field("mode", "rule.mode", MODES),
    field("native", "rule.native", YesNo),
    field("converted", "rule.converted", YesNo),
];

/// Stars, the most common one.
const FIRST: usize = 11;

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Condition {
    pub field: usize,
    /// Among those of its field.
    pub op: usize,
    pub value: String,
}

impl Default for Condition {
    fn default() -> Self {
        Self::of(FIRST)
    }
}

impl Condition {
    pub fn of(field: usize) -> Self {
        let value = match FIELDS[field].kind {
            YesNo => "yes",
            Mods => "HR",
            Choice(all) => all[0].0,
            Text | Number | Days => "",
        };
        Self {
            field,
            op: 0,
            value: value.into(),
        }
    }
    pub fn field(&self) -> &'static Field {
        &FIELDS[self.field]
    }
    /// How each is written, and the key of its name.
    pub fn ops(&self) -> &'static [(&'static str, &'static str)] {
        match self.field().kind {
            Number => &[
                (">=", "rule.least"),
                ("<=", "rule.most"),
                (">", "rule.more"),
                ("<", "rule.less"),
                ("=", "rule.equal"),
                ("!=", "rule.different"),
            ],
            Days => &[("<", "rule.since"), (">", "rule.before")],
            Text if self.field().key.is_empty() => &[("", "rule.contains")],
            Text => &[("=", "rule.contains"), ("!=", "rule.lacks")],
            Mods => &[("=", "rule.with"), ("!=", "rule.without")],
            Choice(_) => &[("=", "rule.is"), ("!=", "rule.is_not")],
            YesNo => &[("=", "rule.is")],
        }
    }
    /// Whether it is about a play, which then has to meet the others too.
    pub fn about_a_play(&self) -> bool {
        super::search::PLAY.contains(&self.field().key)
    }

    fn written(&self) -> Option<String> {
        let mut value = self.value.replace(['"', '\n', '\r', '\t'], " ");
        if matches!(self.field().kind, Number | Days) {
            value = value.replace(',', ".").replace(['%', ' '], "");
        }
        let value = value.trim();
        if value.is_empty() {
            return None;
        }
        let key = self.field().key;
        if key.is_empty() {
            return Some(format!("\"{value}\""));
        }
        let op = self.ops()[self.op].0;
        let token = if value.contains(char::is_whitespace) {
            format!("{key}{op}\"{value}\"")
        } else {
            format!("{key}{op}{value}")
        };
        known(&token.to_lowercase()).then_some(token)
    }

    fn read(token: &str) -> Self {
        let any = |text: &str| {
            let field = FIELDS.iter().position(|f| f.key.is_empty());
            Self {
                value: text.trim_matches('"').into(),
                ..Self::of(field.unwrap_or(FIRST))
            }
        };
        if !known(&token.to_lowercase()) {
            return any(token);
        }
        let Some((key, op, value)) = super::search::split(token) else {
            return any(token);
        };
        let key = super::search::usual(&key.to_lowercase()).to_owned();
        let Some(field) = FIELDS.iter().position(|f| f.key == key) else {
            return any(token);
        };
        let mut found = Self {
            value: value.trim_matches('"').into(),
            ..Self::of(field)
        };
        let mut op = if op == ":" { "=" } else { op };
        match FIELDS[field].kind {
            // One way to say it.
            YesNo => {
                let yes = matches!(&found.value.to_lowercase()[..], "yes" | "true" | "1");
                found.value = if yes == (op == "=") { "yes" } else { "no" }.into();
                op = "=";
            }
            Days => op = &op[..1],
            Choice(all) => {
                let same = |choice: &&(&str, &str)| choice.0.eq_ignore_ascii_case(&found.value);
                if let Some(choice) = all.iter().find(same) {
                    found.value = choice.0.into();
                }
            }
            Mods => found.value = found.value.to_uppercase(),
            Text | Number => {}
        }
        found.op = found.ops().iter().position(|o| o.0 == op).unwrap_or(0);
        found
    }

    /// In a few words.
    fn said(&self) -> String {
        let name = tr(self.field().name);
        let (op, word) = self.ops()[self.op];
        let value = &self.value;
        match self.field().kind {
            Number => {
                let sign = match op {
                    ">=" => "≥",
                    "<=" => "≤",
                    "!=" => "≠",
                    other => other,
                };
                format!("{name} {sign} {value}")
            }
            Days => format!("{name} {op} {value}"),
            Mods => format!("{} {value}", tr(word)),
            YesNo => {
                let answer = if value == "yes" {
                    "rule.yes"
                } else {
                    "rule.no"
                };
                format!("{name}: {}", tr(answer).to_lowercase())
            }
            Choice(all) => {
                let known = all.iter().find(|c| c.0 == value && !c.1.is_empty());
                let shown = known.map_or(&value[..], |c| tr(c.1));
                format!("{name} {} {shown}", tr(word))
            }
            Text => format!("{name} {} “{value}”", tr(word)),
        }
    }
}

/// The search, once every condition is complete.
pub(crate) fn write(any: bool, list: &[Condition]) -> Option<String> {
    let all: Option<Vec<_>> = list.iter().map(Condition::written).collect();
    let all = all.filter(|all| !all.is_empty())?;
    Some(all.join(if any { " | " } else { " " }))
}

/// Whether one is enough, and the conditions.
pub(crate) fn read(query: &str) -> (bool, Vec<Condition>) {
    let list = tokens(query).filter(|token| *token != "|");
    let any = tokens(query).any(|token| token == "|");
    (any, list.map(Condition::read).collect())
}

pub(crate) fn said(query: &str) -> String {
    let (any, list) = read(query);
    let list: Vec<_> = list.iter().map(Condition::said).collect();
    list.join(if any { tr("rule.or") } else { ", " })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditions_come_back_as_they_were_saved() {
        for query in [
            "mod=HR acc>=97 misses<5",
            "stars>5 | favorite=yes",
            "title=\"freedom dive\" mapper!=nora \"any words\"",
            "lastplayed<7d status=loved length>=1:30 played=no",
        ] {
            let (any, list) = read(query);
            assert_eq!(write(any, &list).as_deref(), Some(query));
        }
        // Another way to write the same.
        let (any, list) = read("SR>5 played!=yes creator:nora");
        assert_eq!(
            write(any, &list).as_deref(),
            Some("stars>5 played=no mapper=nora")
        );
    }

    #[test]
    fn a_number_is_typed_as_people_write_it() {
        let mut one = Condition::of(1);
        assert_eq!(FIELDS[one.field].key, "acc");
        assert_eq!(write(false, &[one.clone()]), None);
        one.value = "97,5 %".into();
        assert_eq!(write(false, &[one.clone()]).as_deref(), Some("acc>=97.5"));
        one.value = "many".into();
        assert_eq!(write(false, &[one]), None);
        assert_eq!(write(false, &[]), None);
    }

    #[test]
    fn words_never_become_something_else() {
        let field = FIELDS.iter().position(|f| f.key.is_empty()).unwrap();
        let mut one = Condition::of(field);
        for text in ["stars>5", "|", "a \"b"] {
            one.value = text.into();
            let query = write(false, &[one.clone(), one.clone()]).unwrap();
            let (any, list) = read(&query);
            assert!(!any && list.len() == 2, "{query}");
            assert_eq!(list[0].field, field, "{query}");
        }
    }

    #[test]
    fn every_field_is_known_to_the_search() {
        assert_eq!(FIELDS[FIRST].key, "stars");
        for (at, field) in FIELDS.iter().enumerate() {
            let mut one = Condition::of(at);
            if one.value.is_empty() {
                one.value = "5".into();
            }
            for op in 0..one.ops().len() {
                one.op = op;
                let query = write(false, &[one.clone()]).expect(field.name);
                assert_eq!(read(&query), (false, vec![one.clone()]), "{query}");
            }
        }
    }
}
