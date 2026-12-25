//! Words as they are compared: small letters, without accents or signs.

/// A French word typed, and the English one it stands for. What most screens
/// and every setting are called is still in English.
const FRENCH: &[(&str, &str)] = &[
    ("curseur", "cursor"),
    ("souris", "mouse"),
    ("molette", "wheel"),
    ("fond", "background"),
    ("flou", "blur"),
    ("touche", "key"),
    ("raccourci", "shortcut"),
    ("clavier", "keyboard"),
    ("sons", "hitsound"),
    ("decalage", "offset"),
    ("ecran", "screen"),
    ("fenetre", "window"),
    ("recommencer", "retry"),
    ("quitter", "quit"),
    ("langue", "language"),
    ("couleur", "colour"),
    ("vitesse", "speed"),
    ("tablette", "tablet"),
    ("supprimer", "delete"),
    ("exporter", "export"),
    ("importer", "import"),
    ("bibliotheque", "library"),
    ("classement", "ranked"),
    ("profil", "profile"),
    ("mouvement", "motion"),
    ("manette", "joystick"),
    ("latence", "latency"),
    ("images", "fps"),
    ("teinte", "hue"),
    ("resultat", "results"),
    ("grille", "grid"),
    ("voix", "voice"),
    ("astuce", "tips"),
    ("heure", "time"),
    ("etoile", "star"),
    ("taille", "size"),
    ("pression", "pressure"),
    ("police", "font"),
];

/// One letter without its accent, in small. Some letters become two.
fn plain(letter: char) -> impl Iterator<Item = char> {
    let text = match letter.to_lowercase().next().unwrap_or(letter) {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'ç' | 'ć' | 'č' | 'ĉ' => "c",
        'ď' | 'đ' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
        'ğ' | 'ĝ' => "g",
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' => "i",
        'ł' => "l",
        'ñ' | 'ń' | 'ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => "o",
        'ř' => "r",
        'ś' | 'š' | 'ş' | 'ș' => "s",
        'ť' | 'ţ' | 'ț' => "t",
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => "u",
        'ý' | 'ÿ' => "y",
        'ź' | 'ž' | 'ż' => "z",
        'œ' => "oe",
        'æ' => "ae",
        'ß' => "ss",
        other => return Plain(Some(other), ""),
    };
    Plain(None, text)
}
struct Plain(Option<char>, &'static str);
impl Iterator for Plain {
    type Item = char;
    fn next(&mut self) -> Option<char> {
        self.0.take().or_else(|| {
            let mut letters = self.1.chars();
            let next = letters.next();
            self.1 = letters.as_str();
            next
        })
    }
}

/// Words separated by one space.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for letter in text.chars() {
        if letter.is_alphanumeric() {
            if std::mem::take(&mut gap) && !out.is_empty() {
                out.push(' ');
            }
            out.extend(plain(letter));
        } else {
            gap = true;
        }
    }
    out
}

/// The word itself first, then what it means in English.
pub(crate) fn same(word: &str) -> Vec<&str> {
    let mut all = vec![word];
    if word.chars().count() > 3 {
        let meant = |key: &str| {
            key.starts_with(word) || word.strip_suffix('s').is_some_and(|word| word == key)
        };
        let english = FRENCH.iter().filter(|(key, _)| meant(key));
        all.extend(english.map(|(_, english)| *english));
    }
    all
}

/// Parts of the text that match what was typed, in bytes, in order.
pub(super) fn matched(text: &str, words: &[String]) -> Vec<std::ops::Range<usize>> {
    // Folded letters with where each came from.
    let mut folded: Vec<(char, usize, usize)> = vec![];
    for (at, letter) in text.char_indices() {
        let end = at + letter.len_utf8();
        if letter.is_alphanumeric() {
            folded.extend(plain(letter).map(|c| (c, at, end)));
        } else {
            folded.push((' ', at, end));
        }
    }
    let mut on = vec![false; folded.len()];
    for word in words {
        let word: Vec<_> = word.chars().collect();
        if word.is_empty() || word.len() > folded.len() {
            continue;
        }
        let here = |at: &usize| {
            let part = &folded[*at..at + word.len()];
            part.iter().map(|(c, ..)| c).eq(word.iter())
        };
        let begins = |at: &usize| *at == 0 || folded[at - 1].0 == ' ';
        let mut places = 0..=folded.len() - word.len();
        let found = places.clone().filter(begins).find(here).or_else(|| {
            let long = word.len() > 2;
            long.then(|| places.find(here)).flatten()
        });
        if let Some(at) = found {
            on[at..at + word.len()].fill(true);
        }
    }
    let mut parts: Vec<std::ops::Range<usize>> = vec![];
    for (&(_, start, end), _) in folded.iter().zip(on).filter(|(_, on)| *on) {
        match parts.last_mut() {
            Some(last) if last.end >= start => last.end = end,
            _ => parts.push(start..end),
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_capitals_and_signs_do_not_matter() {
        assert_eq!(fold("  Déjà-vu: ÉTÉ (TV Size)"), "deja vu ete tv size");
        assert_eq!(fold("cœur ß"), "coeur ss");
        assert_eq!(fold("紅蓮 / 花"), "紅蓮 花");
        assert_eq!(fold("—"), "");
    }

    #[test]
    fn a_french_word_finds_the_english_one() {
        assert_eq!(same("curseur"), ["curseur", "cursor"]);
        assert_eq!(same("raccourcis"), ["raccourcis", "shortcut"]);
        // From its first letters, once they say enough.
        assert_eq!(same("curs"), ["curs", "cursor"]);
        assert_eq!(same("cur"), ["cur"]);
        assert_eq!(same("blur"), ["blur"]);
    }

    #[test]
    fn what_matched_is_marked_in_the_text_as_written() {
        let find = |text: &str, typed: &[&str]| {
            let typed: Vec<_> = typed.iter().map(|w| w.to_string()).collect();
            matched(text, &typed)
                .into_iter()
                .map(|part| text[part].to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(find("Déjà vu", &["deja"]), ["Déjà"]);
        // The start of a word before the middle of another.
        assert_eq!(find("Assist, sister", &["sis"]), ["sis"]);
        let found = matched("Assist, sister", &["sis".into()]);
        assert!(found.len() == 1 && found[0] == (8..11));
        assert_eq!(find("Background", &["ground", "back"]), ["Background"]);
        // Two letters in the middle of a word say nothing.
        assert_eq!(find("Background", &["ro"]), [""; 0]);
        assert_eq!(find("Go", &["going"]), [""; 0]);
    }
}
