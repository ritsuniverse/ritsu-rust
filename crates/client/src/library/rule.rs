//! The conditions that fill a smart collection, in blocks: every condition of
//! a block has to be met, and one block is enough. They are saved as a search:
//! `mod=HR acc>=97 | favorite=yes`.
use super::search::{known, split, tokens, usual};
use ritsu_lang::{fill, tr};

/// A number, in the units the player reads.
#[derive(Debug)]
pub(crate) struct Scale {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub unit: &'static str,
    /// What a new condition asks for.
    pub first: (Op, f64),
    pub quick: &'static [f64],
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Kind {
    Text,
    Number(&'static Scale),
    /// Days since then.
    Days(&'static Scale),
    /// The key of the sentence that says the opposite.
    YesNo(&'static str),
    Mods,
    /// How each is searched for, and the key of its name when it has one.
    Any(&'static [(&'static str, &'static str)]),
    /// The same, one at a time.
    One(&'static [(&'static str, &'static str)]),
}
use Kind::*;

/// Where the player finds it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Part {
    Play,
    History,
    Beatmap,
    /// The beatmap too, once asked.
    More,
}
use Part::*;

pub(crate) struct Field {
    /// Empty for a word anywhere.
    pub key: &'static str,
    pub name: &'static str,
    pub part: Part,
    pub kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Op {
    Least,
    Most,
    Between,
    Is,
    Not,
    /// Only from a search typed by hand.
    Above,
    Below,
}

/// Those the player chooses from, for a number.
pub(crate) const OPS: &[(Op, &str)] = &[
    (Op::Least, "rule.least"),
    (Op::Most, "rule.most"),
    (Op::Between, "rule.between"),
    (Op::Is, "rule.exactly"),
];

const GRADES: Kind = Any(&[
    ("SS", ""),
    ("S", ""),
    ("A", ""),
    ("B", ""),
    ("C", ""),
    ("D", ""),
]);
const STATUS: Kind = Any(&[
    ("ranked", "rule.ranked"),
    ("approved", "rule.approved"),
    ("qualified", "rule.qualified"),
    ("loved", "rule.loved"),
    ("pending", "rule.pending"),
    ("wip", "rule.wip"),
    ("graveyard", "rule.graveyard"),
    ("modified", "rule.modified"),
]);
const MODES: Kind = One(&[
    ("osu", "rule.osu"),
    ("taiko", "rule.taiko"),
    ("catch", "rule.catch"),
    ("mania", "rule.mania"),
]);

const fn field(key: &'static str, name: &'static str, part: Part, kind: Kind) -> Field {
    Field {
        key,
        name,
        part,
        kind,
    }
}
macro_rules! scale {
    ($min:expr, $max:expr, $step:expr, $unit:expr, $op:ident $first:expr, [$($quick:expr),*]) => {
        &Scale {
            min: $min,
            max: $max,
            step: $step,
            unit: $unit,
            first: (Op::$op, $first),
            quick: &[$($quick),*],
        }
    };
}

#[rustfmt::skip]
pub(crate) const FIELDS: &[Field] = &[
    field("mod", "rule.mod", Play, Mods),
    field("acc", "rule.acc", Play, Number(scale!(50., 100., 0.1, " %", Least 97., [90., 95., 97., 98., 99., 100.]))),
    field("misses", "rule.misses", Play, Number(scale!(0., 100., 1., "", Most 5., [0., 1., 3., 5., 10.]))),
    field("grade", "rule.grade", Play, GRADES),
    field("playpp", "rule.playpp", Play, Number(scale!(0., 1000., 5., " pp", Least 200., [100., 200., 300., 400.]))),
    field("combo", "rule.combo", Play, Number(scale!(0., 3000., 10., "x", Least 500., [100., 500., 1000.]))),
    field("lastplayed", "rule.lastplayed", History, Days(scale!(0., 365., 1., "", Least 7., [1., 7., 30., 90., 365.]))),
    field("plays", "rule.plays", History, Number(scale!(0., 100., 1., "", Least 1., [0., 1., 5., 10.]))),
    field("score", "rule.score", History, Number(scale!(0., 1_500_000., 10_000., "", Least 900_000., [500_000., 800_000., 900_000., 1_000_000.]))),
    field("played", "rule.played", History, YesNo("rule.not_played")),
    field("stars", "rule.stars", Beatmap, Number(scale!(0., 12., 0.1, " ★", Least 5., [2., 3., 4., 5., 6., 7.]))),
    field("length", "rule.length", Beatmap, Number(scale!(0., 600., 5., "", Most 120., [60., 90., 120., 180., 300.]))),
    field("bpm", "rule.bpm", Beatmap, Number(scale!(60., 300., 1., "", Least 180., [140., 160., 180., 200., 220.]))),
    field("status", "rule.status", Beatmap, STATUS),
    field("favorite", "rule.favorite", Beatmap, YesNo("rule.not_favorite")),
    field("ar", "rule.ar", More, Number(scale!(0., 11., 0.1, "", Least 9., [8., 9., 9.5, 10.]))),
    field("od", "rule.od", More, Number(scale!(0., 11., 0.1, "", Least 8., [7., 8., 9., 10.]))),
    field("cs", "rule.cs", More, Number(scale!(0., 10., 0.1, "", Least 4., [3., 4., 5.]))),
    field("hp", "rule.hp", More, Number(scale!(0., 10., 0.1, "", Least 5., [4., 5., 6., 8.]))),
    field("pp", "rule.pp", More, Number(scale!(0., 1000., 5., " pp", Least 200., [100., 200., 300., 400.]))),
    field("farm", "rule.farm", More, Number(scale!(0., 300., 1., "", Least 100., [50., 100., 150.]))),
    field("objects", "rule.objects", More, Number(scale!(0., 5000., 10., "", Least 500., [100., 500., 1000., 2000.]))),
    field("circles", "rule.circles", More, Number(scale!(0., 5000., 10., "", Least 300., [100., 300., 500., 1000.]))),
    field("sliders", "rule.sliders", More, Number(scale!(0., 2000., 10., "", Least 200., [100., 200., 500.]))),
    field("spinners", "rule.spinners", More, Number(scale!(0., 20., 1., "", Is 0., [0., 1., 2., 3.]))),
    field("keys", "rule.keys", More, Number(scale!(1., 18., 1., "", Is 4., [4., 5., 6., 7.]))),
    field("title", "rule.title", More, Text),
    field("artist", "rule.artist", More, Text),
    field("mapper", "rule.mapper", More, Text),
    field("diff", "rule.diff", More, Text),
    field("tag", "rule.tag", More, Text),
    field("", "rule.text", More, Text),
    field("mode", "rule.mode", More, MODES),
    field("native", "rule.native", More, YesNo("rule.not_native")),
    field("converted", "rule.converted", More, YesNo("rule.not_converted")),
];

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Condition {
    pub field: usize,
    pub op: Op,
    /// Words, a mod, or choices with commas between them.
    pub words: String,
    /// The second one is the other end, for `Between`.
    pub number: [f64; 2],
}

pub(crate) type Block = Vec<Condition>;

impl Condition {
    pub fn of(field: usize) -> Self {
        let mut new = Self {
            field,
            op: Op::Is,
            words: String::new(),
            number: [0.; 2],
        };
        match &FIELDS[field].kind {
            Number(scale) | Days(scale) => {
                new.op = scale.first.0;
                new.number = [scale.first.1; 2];
            }
            One(all) => new.words = all[0].0.into(),
            _ => {}
        }
        new
    }
    pub fn a_mod(code: &str, without: bool) -> Self {
        Self {
            words: code.to_uppercase(),
            op: if without { Op::Not } else { Op::Is },
            ..Self::of(0)
        }
    }
    pub fn field(&self) -> &'static Field {
        &FIELDS[self.field]
    }
    pub fn scale(&self) -> Option<&'static Scale> {
        match self.field().kind {
            Number(scale) | Days(scale) => Some(scale),
            _ => None,
        }
    }
    /// Whether it says one thing or its opposite, with nothing to set.
    pub fn turns(&self) -> bool {
        matches!(self.field().kind, Mods | YesNo(_))
    }
    /// The other end starts a little further.
    pub fn compare(&mut self, op: Op) {
        if let Some(scale) = self.scale().filter(|_| op == Op::Between)
            && self.op != Op::Between
        {
            let far = self.number[0] + (scale.max - scale.min) / 10.;
            self.number[1] = clean(far).min(scale.max.max(self.number[0]));
        }
        self.op = op;
    }
    pub fn has(&self, choice: &str) -> bool {
        let mut all = self.words.split(',');
        all.any(|word| word.eq_ignore_ascii_case(choice))
    }
    /// Adds or takes away a choice. They keep their usual order.
    pub fn choose(&mut self, choice: &str) {
        match self.field().kind {
            One(_) => self.words = choice.into(),
            Any(all) => {
                let on = |c: &&(&str, &str)| self.has(c.0) != (c.0 == choice);
                let on: Vec<_> = all.iter().filter(on).map(|c| c.0).collect();
                self.words = on.join(",");
            }
            _ => {}
        }
    }

    /// Nothing while a word or a choice is missing.
    fn written(&self) -> Option<String> {
        let key = self.field().key;
        if self.scale().is_some() {
            let [a, b] = self.number;
            let end = |op: &str, value| format!("{key}{op}{}", self.value(value));
            return Some(match self.op {
                Op::Least => end(">=", a),
                Op::Most => end("<=", a),
                Op::Between => format!("{} {}", end(">=", a.min(b)), end("<=", a.max(b))),
                Op::Is => end("=", a),
                Op::Not => end("!=", a),
                Op::Above => end(">", a),
                Op::Below => end("<", a),
            });
        }
        let no = self.op == Op::Not;
        if let YesNo(_) = self.field().kind {
            return Some(format!("{key}={}", if no { "no" } else { "yes" }));
        }
        let words = self.words.replace(['"', '\n', '\r', '\t'], " ");
        let words = words.trim();
        if words.is_empty() {
            return None;
        }
        if key.is_empty() {
            return Some(format!("\"{words}\""));
        }
        let op = if no { "!=" } else { "=" };
        Some(if words.contains(char::is_whitespace) {
            format!("{key}{op}\"{words}\"")
        } else {
            format!("{key}{op}{words}")
        })
    }
    /// A number as the search wants it.
    fn value(&self, value: f64) -> String {
        match (self.field().key, self.field().kind) {
            ("length", _) => clock(value),
            (_, Days(_)) => format!("{}d", clean(value)),
            _ => clean(value).to_string(),
        }
    }

    fn read(token: &str) -> Self {
        let any = |text: &str| {
            let field = FIELDS.iter().position(|f| f.key.is_empty());
            Self {
                words: text.trim_matches('"').into(),
                ..Self::of(field.unwrap_or(0))
            }
        };
        if !known(&token.to_lowercase()) {
            return any(token);
        }
        let Some((key, op, value)) = split(token) else {
            return any(token);
        };
        let key = usual(&key.to_lowercase()).to_owned();
        let Some(field) = FIELDS.iter().position(|f| f.key == key) else {
            return any(token);
        };
        let value = value.trim_matches('"');
        let mut found = Self::of(field);
        found.op = match op {
            ">=" => Op::Least,
            "<=" => Op::Most,
            ">" => Op::Above,
            "<" => Op::Below,
            "!=" => Op::Not,
            _ => Op::Is,
        };
        match FIELDS[field].kind {
            Number(_) if key == "length" => found.number = [seconds(value); 2],
            Number(_) => {
                let number = value.trim_end_matches('%').parse();
                found.number = [number.unwrap_or_default(); 2];
            }
            Days(_) => found.number = [days(value); 2],
            // One way to say it.
            YesNo(_) => {
                let yes = matches!(&value.to_lowercase()[..], "yes" | "true" | "1");
                let yes = yes == (found.op == Op::Is);
                found.op = if yes { Op::Is } else { Op::Not };
            }
            Mods => found.words = value.to_uppercase(),
            Any(all) | One(all) => {
                let usual = |word: &str| {
                    let same = |c: &&(&'static str, &str)| c.0.eq_ignore_ascii_case(word);
                    all.iter()
                        .find(same)
                        .map_or(word.to_owned(), |c| c.0.into())
                };
                let words: Vec<_> = value.split(',').map(usual).collect();
                found.words = words.join(",");
            }
            Text => found.words = value.into(),
        }
        found
    }

    /// One of its values, without the unit.
    pub fn shown(&self, value: f64) -> String {
        match self.field().key {
            "length" => clock(value),
            _ => clean(value).to_string(),
        }
    }
    /// For its button, where the look says that a mod is excluded.
    pub fn short(&self) -> String {
        match self.field().kind {
            Mods => self.words.clone(),
            _ => self.said(),
        }
    }
    /// In a few words.
    pub fn said(&self) -> String {
        let name = tr(self.field().name);
        let no = self.op == Op::Not;
        if let Some(scale) = self.scale() {
            let unit = match self.field().kind {
                Days(_) => format!(" {}", tr("rule.days")),
                _ => scale.unit.to_owned(),
            };
            let shown = |value| self.shown(value);
            let [a, b] = self.number;
            let sign = match self.op {
                Op::Between => {
                    let (from, to) = (shown(a.min(b)), shown(a.max(b)));
                    let range = fill("rule.range", &[("from", &from), ("to", &to)]);
                    return format!("{name} {range}{unit}");
                }
                Op::Least => "≥",
                Op::Most => "≤",
                Op::Is => "=",
                Op::Not => "≠",
                Op::Above => ">",
                Op::Below => "<",
            };
            return format!("{name} {sign} {}{unit}", shown(a));
        }
        match self.field().kind {
            YesNo(opposite) => tr(if no { opposite } else { self.field().name }).into(),
            Mods if no => fill("rule.without", &[("mod", &self.words)]),
            Mods => self.words.clone(),
            Any(all) | One(all) => {
                let word = |word: &str| {
                    let known = all.iter().find(|c| c.0 == word && !c.1.is_empty());
                    known.map_or(word.to_owned(), |c| tr(c.1).to_owned())
                };
                let words: Vec<_> = self.words.split(',').map(word).collect();
                let values = words.join(", ");
                if self.words.is_empty() {
                    name.into()
                } else if no {
                    fill("rule.not", &[("name", &name), ("values", &values)])
                } else {
                    format!("{name} {values}")
                }
            }
            _ => {
                let key = if no { "rule.lacks" } else { "rule.has" };
                let text = if self.words.trim().is_empty() {
                    "…"
                } else {
                    &self.words
                };
                fill(key, &[("name", &name), ("text", &text)])
            }
        }
    }
}

/// Two decimals are enough, and the end of a slider is never exact.
fn clean(value: f64) -> f64 {
    (value * 100.).round() / 100.
}
fn clock(seconds: f64) -> String {
    let seconds = seconds.round().max(0.) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
/// "1:30", "90", "90s" or "1.5m", already known to be right.
fn seconds(text: &str) -> f64 {
    let number = |text: &str| text.parse::<f64>().unwrap_or_default();
    if let Some((minutes, rest)) = text.split_once(':') {
        number(minutes) * 60. + number(rest)
    } else if let Some(minutes) = text.strip_suffix(['m', 'M']) {
        number(minutes) * 60.
    } else {
        number(text.trim_end_matches(['s', 'S']))
    }
}
fn days(text: &str) -> f64 {
    let scale = match text.to_lowercase().chars().last() {
        Some('h') => 1. / 24.,
        Some('m') => 1. / 1440.,
        Some('s') => 1. / 86400.,
        _ => 1.,
    };
    let number = text.trim_end_matches(char::is_alphabetic).parse::<f64>();
    clean(number.unwrap_or_default() * scale)
}

/// The search. Blocks and conditions that say nothing yet are left out.
pub(crate) fn write(blocks: &[Block]) -> Option<String> {
    let block = |block: &Block| {
        let all: Vec<_> = block.iter().filter_map(Condition::written).collect();
        (!all.is_empty()).then(|| all.join(" "))
    };
    let all: Vec<_> = blocks.iter().filter_map(block).collect();
    (!all.is_empty()).then(|| all.join(" | "))
}

pub(crate) fn read(query: &str) -> Vec<Block> {
    let mut blocks = vec![Block::new()];
    for token in tokens(query) {
        if token == "|" {
            blocks.push(vec![]);
            continue;
        }
        let Some(block) = blocks.last_mut() else {
            break;
        };
        let one = Condition::read(token);
        // Both ends of the same number are a single condition.
        if let Some(last) = block.last_mut()
            && last.field == one.field
            && (last.op, one.op) == (Op::Least, Op::Most)
            && last.number[0] <= one.number[0]
        {
            last.op = Op::Between;
            last.number[1] = one.number[0];
        } else {
            block.push(one);
        }
    }
    blocks.retain(|block| !block.is_empty());
    blocks
}

pub(crate) fn said(query: &str) -> String {
    let block = |block: &Block| {
        let all: Vec<_> = block.iter().map(Condition::said).collect();
        all.join(", ")
    };
    let all: Vec<_> = read(query).iter().map(block).collect();
    all.join(tr("rule.or"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(key: &str) -> usize {
        FIELDS.iter().position(|f| f.key == key).unwrap()
    }

    #[test]
    fn conditions_come_back_as_they_were_saved() {
        for query in [
            "mod=HR acc>=97 misses<5",
            "stars>5 | favorite=yes",
            "mod=HR acc>=97 | mod!=DT stars>=4 stars<=6.5 | played=no",
            "title=\"freedom dive\" mapper!=nora \"any words\"",
            "lastplayed>=7d status=ranked,loved length>=1:30 grade=S,A",
        ] {
            assert_eq!(write(&read(query)).as_deref(), Some(query));
        }
        // Another way to write the same.
        let read = |query| write(&read(query)).unwrap();
        assert_eq!(
            read("SR>5 played!=yes creator:nora"),
            "stars>5 played=no mapper=nora"
        );
        assert_eq!(
            read("length<90 length>1.5m lastplayed<12h"),
            "length<1:30 length>1:30 lastplayed<0.5d"
        );
    }

    #[test]
    fn both_ends_of_a_number_are_one_condition() {
        let blocks = read("stars>=4 stars<=6 acc>=97 acc<=90");
        assert_eq!(blocks[0].len(), 3);
        assert_eq!(blocks[0][0].op, Op::Between);
        assert_eq!(blocks[0][0].number, [4., 6.]);
        // Set the other way round, it is the same.
        let mut one = Condition::of(at("stars"));
        one.compare(Op::Between);
        assert!(one.number[1] > one.number[0]);
        one.number = [6., 4.];
        assert_eq!(write(&[vec![one]]).as_deref(), Some("stars>=4 stars<=6"));
    }

    #[test]
    fn what_says_nothing_yet_is_left_out() {
        assert_eq!(write(&[]), None);
        assert_eq!(write(&[vec![], vec![Condition::of(at("title"))]]), None);
        let grade = Condition::of(at("grade"));
        let blocks = [vec![grade, Condition::a_mod("hr", true)], vec![]];
        assert_eq!(write(&blocks).as_deref(), Some("mod!=HR"));
    }

    #[test]
    fn several_grades_can_be_chosen() {
        let mut grade = Condition::of(at("grade"));
        for choice in ["A", "SS", "S", "SS"] {
            grade.choose(choice);
        }
        assert_eq!(write(&[vec![grade]]).as_deref(), Some("grade=S,A"));
        let mut mode = Condition::of(at("mode"));
        mode.choose("mania");
        assert_eq!(write(&[vec![mode]]).as_deref(), Some("mode=mania"));
    }

    #[test]
    fn words_never_become_something_else() {
        let field = at("");
        for text in ["stars>5", "|", "a \"b"] {
            let one = Condition {
                words: text.into(),
                ..Condition::of(field)
            };
            let query = write(&[vec![one.clone(), one]]).unwrap();
            let blocks = read(&query);
            assert!(blocks.len() == 1 && blocks[0].len() == 2, "{query}");
            assert_eq!(blocks[0][0].field, field, "{query}");
        }
    }

    #[test]
    fn every_field_is_known_to_the_search() {
        for (at, field) in FIELDS.iter().enumerate() {
            let mut one = Condition::of(at);
            if one.words.is_empty() && matches!(field.kind, Text | Mods) {
                one.words = "HR".into();
            }
            if let Any(all) = field.kind {
                one.choose(all[0].0);
                one.choose(all[1].0);
            }
            let ops: &[Op] = match field.kind {
                Days(_) => &[Op::Least, Op::Most, Op::Between],
                Number(_) => &[Op::Least, Op::Most, Op::Between, Op::Is],
                _ if field.key.is_empty() => &[Op::Is],
                _ => &[Op::Is, Op::Not],
            };
            for op in ops {
                one.compare(*op);
                let query = write(&[vec![one.clone()]]).expect(field.name);
                let back = read(&query);
                assert_eq!(back.len(), 1, "{query}");
                assert_eq!(write(&back), Some(query.clone()));
                assert_eq!((back[0].len(), back[0][0].op), (1, *op), "{query}");
                assert_eq!(back[0][0].field, at, "{query}");
                assert!(!one.said().contains("rule."), "{query}");
            }
        }
    }
}
