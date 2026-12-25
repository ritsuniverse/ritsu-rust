//! How well something fits what was typed.
use super::{Group, Row, words::same};

/// What was typed, ready to compare.
pub(super) struct Query {
    text: String,
    pub words: Vec<String>,
}
impl Query {
    pub fn new(typed: &str) -> Self {
        let text = super::fold(typed);
        let words = text.split(' ').filter(|w| !w.is_empty());
        Self {
            words: words.map(Into::into).collect(),
            text,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
}

/// What a row is compared by, folded. Words follow a space each, so the start
/// of a word is a space and its letters.
#[derive(Clone, Debug, Default)]
pub struct Folded {
    name: String,
    note: String,
    more: String,
}
impl Folded {
    pub fn of(row: &Row) -> Self {
        let line = |parts: &[&str]| {
            let mut line = String::new();
            for part in parts {
                let part = super::fold(part);
                if !part.is_empty() {
                    line.push(' ');
                    line.push_str(&part);
                }
            }
            line
        };
        let command = row.command.unwrap_or_default();
        Self {
            name: line(&[&row.name]),
            note: line(&[command, &row.note]),
            more: line(&[&row.words, command]),
        }
    }
}

/// How far to go when nothing fits exactly.
#[derive(Clone, Copy, PartialEq)]
enum Loose {
    No,
    Name,
    All,
}

/// The rows where every word fits, best first.
pub(super) fn find<'a>(rows: impl Iterator<Item = &'a Row> + Clone, query: &Query) -> Vec<&'a Row> {
    let meant: Vec<_> = query.words.iter().map(|word| same(word)).collect();
    for loose in [Loose::No, Loose::Name, Loose::All] {
        let rate = |row| rate(row, query, &meant, loose).map(|value| (value, row));
        let mut found: Vec<_> = rows.clone().filter_map(rate).collect();
        if !found.is_empty() {
            found.sort_by(|(a, _), (b, _)| b.total_cmp(a));
            return found.into_iter().map(|(_, row)| row).collect();
        }
    }
    vec![]
}

fn rate(row: &Row, query: &Query, meant: &[Vec<&str>], loose: Loose) -> Option<f32> {
    let Folded { name, note, more } = &row.folded;
    let mut sum = 0.;
    for (word, meant) in query.words.iter().zip(meant) {
        let mut best: f32 = 0.;
        for (at, meant) in meant.iter().enumerate() {
            let value = fits(row, meant);
            best = best.max(if at == 0 { value } else { value * 0.9 });
        }
        if best == 0. && loose != Loose::No && word.chars().count() > 3 {
            let near = |text: &str| {
                let mut words = text.split(' ').filter(|w| w.chars().count() > 3);
                words.any(|w| mistyped(word, w))
            };
            if near(name) || loose == Loose::All && (near(note) || near(more)) {
                best = 15.;
            }
        }
        if best == 0. {
            return None;
        }
        sum += best;
    }
    sum /= query.words.len().max(1) as f32;
    let title = name.strip_prefix(' ').unwrap_or(name);
    let command = row.command.is_some_and(|c| super::fold(c) == query.text);
    let whole = if title == query.text || command {
        40.
    } else if title.starts_with(&query.text) {
        20.
    } else {
        0.
    };
    let rank = row.lift.unwrap_or(match row.group {
        Group::Places => 55.,
        Group::Maps => 15.,
        Group::Commands => 5.,
        _ => 0.,
    });
    let rank = if sum > 34. { rank } else { rank * 0.3 };
    Some(sum + whole + rank - (name.chars().count() as f32 * 0.15).min(12.))
}

/// One word against one row: the start of the title, then of one of its words,
/// then its middle. The rest counts for less.
fn fits(row: &Row, word: &str) -> f32 {
    let Folded { name, note, more } = &row.folded;
    let long = word.chars().count() > 2;
    let begins = |text: &str| {
        text.match_indices(word)
            .any(|(at, _)| at > 0 && text.as_bytes()[at - 1] == b' ')
    };
    let whole = || more.split(' ').any(|w| w == word);
    if name.get(1..).is_some_and(|n| n.starts_with(word)) {
        100.
    } else if !matches!(row.group, Group::Settings | Group::Maps) && whole() {
        95.
    } else if begins(name) {
        70.
    } else if long && name.contains(word) {
        35.
    } else if begins(note) {
        30.
    } else if begins(more) {
        25.
    } else if long && note.contains(word) {
        12.
    } else {
        0.
    }
}

/// One wrong letter, or two in a long word. The end of `word` may be missing.
fn mistyped(typed: &str, word: &str) -> bool {
    let typed: Vec<_> = typed.chars().collect();
    let most = if typed.len() < 7 { 1 } else { 2 };
    let word: Vec<_> = word.chars().take(typed.len() + most).collect();
    let mut line: Vec<usize> = (0..=word.len()).collect();
    for (i, a) in typed.iter().enumerate() {
        let mut corner = i;
        line[0] = i + 1;
        for (j, b) in word.iter().enumerate() {
            let above = line[j + 1];
            line[j + 1] = (above + 1)
                .min(line[j] + 1)
                .min(corner + usize::from(a != b));
            corner = above;
        }
    }
    line.iter().any(|&changes| changes <= most)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(group: Group, name: &str, note: &str, words: &str) -> Row {
        Row {
            group,
            note: note.into(),
            words: words.into(),
            ..Row::new(name, name)
        }
        .ready()
    }
    fn names(rows: &[Row], typed: &str) -> Vec<String> {
        let found = find(rows.iter(), &Query::new(typed));
        found.into_iter().map(|row| row.name.clone()).collect()
    }
    fn everything() -> Vec<Row> {
        vec![
            row(Group::Settings, "Song select background blur", "Menus", ""),
            row(Group::Settings, "Cursor size", "Gameplay", ""),
            row(Group::Settings, "Background blur", "Gameplay", ""),
            row(Group::Maps, "Setting Sun", "Ritsu · mapper", "Insane"),
            row(Group::Maps, "Last Select", "Someone · else", "Hard Insane"),
            row(Group::Places, "Settings", "", "reglages options"),
            row(Group::Places, "Song Select", "", "play solo jouer"),
        ]
    }

    #[test]
    fn a_screen_comes_before_a_beatmap_and_a_setting() {
        assert_eq!(names(&everything(), "sett"), ["Settings", "Setting Sun"]);
        assert_eq!(
            names(&everything(), "select"),
            ["Song Select", "Last Select", "Song select background blur"]
        );
        assert_eq!(names(&everything(), "jouer"), ["Song Select"]);
    }

    #[test]
    fn every_word_must_fit_somewhere() {
        let rows = everything();
        assert_eq!(names(&rows, "blur menus"), ["Song select background blur"]);
        assert_eq!(
            names(&rows, "blur"),
            ["Background blur", "Song select background blur"]
        );
        assert_eq!(names(&rows, "select hard"), ["Last Select"]);
        assert!(names(&rows, "blur nowhere").is_empty());
    }

    #[test]
    fn french_and_mistyped_words_still_find() {
        let rows = everything();
        assert_eq!(names(&rows, "curseur"), ["Cursor size"]);
        assert_eq!(names(&rows, "taille curseur"), ["Cursor size"]);
        assert_eq!(names(&rows, "settigns"), ["Settings", "Setting Sun"]);
        assert_eq!(names(&rows, "backgruond")[0], "Background blur");
        // A short word is not guessed.
        assert!(names(&rows, "blr").is_empty());
    }

    #[test]
    fn a_correct_word_hides_what_is_only_close() {
        let rows = [
            row(Group::Maps, "Violet", "", ""),
            row(Group::Maps, "Violent", "", ""),
        ];
        assert_eq!(names(&rows, "violet"), ["Violet"]);
        assert_eq!(names(&rows, "violett"), ["Violet", "Violent"]);
    }

    #[test]
    fn the_exact_title_wins_over_a_longer_one() {
        let rows = [
            row(Group::Maps, "Sun Rise", "", ""),
            row(Group::Maps, "Sun", "", ""),
        ];
        assert_eq!(names(&rows, "sun"), ["Sun", "Sun Rise"]);
    }
}
