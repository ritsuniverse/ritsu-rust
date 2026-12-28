use egui::{Color32, Painter, Rect};
use ritsu_contracts::View;

// osu.Game/Graphics/OsuColour.cs, STAR_DIFFICULTY_SPECTRUM
pub(crate) const STARS: &[(f64, u32)] = &[
    (0.1, 0x4290fb),
    (1.25, 0x4fc0ff),
    (2., 0x4fffd5),
    (2.5, 0x7cff4f),
    (3.3, 0xf6f05c),
    (4.2, 0xff8068),
    (4.9, 0xff4e6f),
    (5.8, 0xc645b8),
    (6.7, 0x6563de),
    (7.7, 0x18158e),
    (9., 0),
];

pub(crate) fn star_color(stars: f64) -> Color32 {
    let stars = (stars * 100.).round() / 100.;
    if stars < 0.1 || !stars.is_finite() {
        return Color32::from_gray(170);
    }
    let color = |hex: u32| Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    for pair in STARS.windows(2) {
        let (a, c) = pair[0];
        let (b, d) = pair[1];
        if stars <= b {
            return mix(color(c), color(d), ((stars - a) / (b - a)) as f32);
        }
    }
    Color32::BLACK
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| (x as f32 * (1. - t) + y as f32 * t).round() as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

#[derive(Clone, Copy)]
pub(super) enum Row<'a> {
    Set(usize, &'a [usize]),
    Difficulty(usize),
    /// Name and number of maps.
    Group(&'a str, usize),
}
impl Row<'_> {
    pub fn map_id(self) -> Option<usize> {
        match self {
            Self::Set(id, _) | Self::Difficulty(id) => Some(id),
            _ => None,
        }
    }
    pub fn panel_id(self) -> Option<usize> {
        match self {
            Self::Set(_, ids) => ids.first().copied(),
            _ => self.map_id(),
        }
    }
    pub fn is_set(self) -> bool {
        matches!(self, Self::Set(..))
    }
    /// `motion` is absent for headings, which have no state.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_stable(
        self,
        p: &Painter,
        kind: &crate::presentation::lazer::Type,
        view: &View<'_>,
        r: Rect,
        s: f32,
        cover: Option<crate::presentation::lazer::Cover>,
        background: Option<&crate::select_skin::Image>,
        motion: Option<crate::presentation::lazer::Motion>,
    ) {
        use crate::presentation::stable;
        match (self, motion) {
            (Self::Set(id, ids), Some(motion)) => {
                let played = ids.iter().any(|&i| view.maps[i].best > 0);
                let map = &view.maps[id];
                stable::set_panel(p, kind, r, s, map, played, cover, background, motion);
            }
            (Self::Difficulty(id), Some(motion)) => {
                stable::difficulty_panel(p, kind, r, s, &view.maps[id], background, motion, cover);
            }
            (Self::Group(name, maps), _) => {
                stable::group_panel(p, kind, r, s, name, maps, background);
            }
            _ => {}
        }
    }
}
