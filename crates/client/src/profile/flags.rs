//! Flags of the countries that have simple stripes. The others show their code.
use super::*;
use egui::{Align2, Painter};

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
const WHITE: Color32 = rgb(0xffffff);

/// Side by side, or one above the other.
struct Flag {
    code: &'static str,
    across: bool,
    stripes: [Color32; 3],
}
const fn flag(code: &'static str, across: bool, stripes: [Color32; 3]) -> Flag {
    Flag {
        code,
        across,
        stripes,
    }
}
const FLAGS: [Flag; 16] = [
    flag("FR", true, [rgb(0x2b4fa3), WHITE, rgb(0xe23b45)]),
    flag("BE", true, [rgb(0x1a1a1a), rgb(0xf7d117), rgb(0xe23b45)]),
    flag("IT", true, [rgb(0x2f9a57), WHITE, rgb(0xd8333c)]),
    flag("IE", true, [rgb(0x2f9a57), WHITE, rgb(0xf28a30)]),
    flag("RO", true, [rgb(0x2b4fa3), rgb(0xf7d117), rgb(0xd8333c)]),
    flag("PE", true, [rgb(0xd8333c), WHITE, rgb(0xd8333c)]),
    flag("NG", true, [rgb(0x2f9a57), WHITE, rgb(0x2f9a57)]),
    flag("DE", false, [rgb(0x1a1a1a), rgb(0xd8333c), rgb(0xf7c717)]),
    flag("NL", false, [rgb(0xc1343f), WHITE, rgb(0x2b4fa3)]),
    flag("LU", false, [rgb(0xe23b45), WHITE, rgb(0x4aa8e0)]),
    flag("AT", false, [rgb(0xd8333c), WHITE, rgb(0xd8333c)]),
    flag("HU", false, [rgb(0xc1343f), WHITE, rgb(0x2f7a4a)]),
    flag("BG", false, [WHITE, rgb(0x2f9a57), rgb(0xd8333c)]),
    flag("EE", false, [rgb(0x3f8fd0), rgb(0x1a1a1a), WHITE]),
    flag("LT", false, [rgb(0xf7c717), rgb(0x2f7a4a), rgb(0xc1343f)]),
    flag("RU", false, [WHITE, rgb(0x2b4fa3), rgb(0xd8333c)]),
];

/// Two letters, as the player writes them.
pub(super) fn code(text: &str) -> String {
    let letters = text.chars().filter(char::is_ascii_alphabetic);
    letters.take(2).collect::<String>().to_ascii_uppercase()
}

pub(super) fn paint(p: &Painter, rect: Rect, country: &str) {
    let round = rect.height() * 0.18;
    let known = code(country);
    if let Some(flag) = FLAGS.iter().find(|flag| flag.code == known) {
        for (i, ink) in flag.stripes.into_iter().enumerate() {
            let (from, to) = (i as f32 / 3., (i + 1) as f32 / 3.);
            let stripe = if flag.across {
                let x = |part| egui::lerp(rect.x_range(), part);
                rect.with_min_x(x(from)).with_max_x(x(to))
            } else {
                let y = |part| egui::lerp(rect.y_range(), part);
                rect.with_min_y(y(from)).with_max_y(y(to))
            };
            // Only the corners of the whole flag are round.
            let corners = match (flag.across, i) {
                (true, 0) => [round, 0., 0., round],
                (true, 2) => [0., round, round, 0.],
                (false, 0) => [round, round, 0., 0.],
                (false, 2) => [0., 0., round, round],
                _ => [0.; 4],
            };
            Panel::new(ink)
                .corners(corners)
                .paint(p, Region::new(stripe));
        }
        return;
    }
    let shape = Panel::new(super::veil(super::BACK, 18)).rounded(round);
    shape
        .border(rect.height() * 0.07, super::veil(super::BACK, 80))
        .paint(p, Region::new(rect));
    if !known.is_empty() {
        let label = Label::new(rect.height() * 0.62, TEXT).bold();
        label.at(p, rect.center(), Align2::CENTER_CENTER, &known);
    }
}

#[cfg(test)]
mod tests {
    use super::code;
    #[test]
    fn a_country_is_two_letters() {
        assert_eq!(code(" fr"), "FR");
        assert_eq!(code("Germany"), "GE");
        assert_eq!(code("1"), "");
    }
}
