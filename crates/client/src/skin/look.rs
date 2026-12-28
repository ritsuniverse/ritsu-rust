//! What a player changes in a skin without touching its files: its colours,
//! its sizes, and what is not shown. The rest still comes from the skin.
use egui::{Color32, Vec2, ecolor::Rgba};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    f32::consts::TAU,
};

pub const MOST_COMBOS: usize = 8;
pub const MOST_STOPS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Hue {
    Approach,
    Great,
    Ok,
    Meh,
    Miss,
    Track,
    Border,
    Ball,
    Spinner,
    Cursor,
    Pressed,
    Trail,
}
impl Hue {
    /// Of a circle that was hit.
    pub fn of(result: u32) -> Self {
        match result {
            300 => Self::Great,
            100 => Self::Ok,
            50 => Self::Meh,
            _ => Self::Miss,
        }
    }
    /// The kinds of gradient that can be drawn there.
    pub fn ways(self) -> &'static [Way] {
        match self {
            Self::Trail => &[Way::Along],
            Self::Track | Self::Border => &[Way::Linear, Way::Along],
            _ => &[Way::Linear, Way::Radial, Way::Conic],
        }
    }
    /// The track is drawn once, and what was hit is too short to turn.
    pub fn turns(self) -> bool {
        !matches!(
            self,
            Self::Track
                | Self::Border
                | Self::Trail
                | Self::Great
                | Self::Ok
                | Self::Meh
                | Self::Miss
        )
    }
}

/// A multiple of what the skin has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Size {
    Circle,
    Approach,
    Slider,
    Body,
    Border,
    Spinner,
    Cursor,
    Pressed,
    TrailLength,
    TrailDensity,
    TrailWidth,
}
impl Size {
    pub fn range(self) -> [f32; 2] {
        match self {
            Self::Circle | Self::Approach | Self::Slider | Self::Spinner => [0.25, 3.],
            Self::Body => [0.1, 1.5],
            Self::Border => [0., 3.],
            Self::Cursor => [0.1, 10.],
            Self::Pressed => [0.5, 3.],
            Self::TrailLength => [0.25, 10.],
            Self::TrailDensity => [0.25, 100.],
            Self::TrailWidth => [0.1, 5.],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Piece {
    Trail,
    Numbers,
    Approach,
    Lighting,
    Follow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    #[default]
    Linear,
    Radial,
    Conic,
    Along,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spin {
    #[default]
    Still,
    Beat,
    Free,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gradient {
    pub way: Way,
    /// From 0 to 1, in the order the player made them.
    pub stops: Vec<(f32, [u8; 3])>,
    /// In degrees.
    pub angle: f32,
    pub spin: Spin,
    /// Per beat or per second.
    pub turns: f32,
}
impl Gradient {
    pub fn at(&self, t: f32) -> Color32 {
        let mut below: Option<(f32, [u8; 3])> = None;
        let mut above: Option<(f32, [u8; 3])> = None;
        for &(at, color) in &self.stops {
            if at <= t && below.is_none_or(|(b, _)| at >= b) {
                below = Some((at, color));
            }
            if at >= t && above.is_none_or(|(a, _)| at < a) {
                above = Some((at, color));
            }
        }
        let rgb = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
        match (below, above) {
            (Some((a, from)), Some((b, to))) if b > a => {
                rgb(from).lerp_to_gamma(rgb(to), (t - a) / (b - a))
            }
            (Some((_, color)), _) | (_, Some((_, color))) => rgb(color),
            _ => Color32::WHITE,
        }
    }
    /// `at` goes from -1 to 1 on both sides of the middle.
    pub fn color(&self, at: Vec2, turn: f32) -> Color32 {
        let angle = self.angle / 360. + turn;
        self.at(match self.way {
            Way::Radial => at.length().min(1.),
            Way::Conic => (at.angle() / TAU - angle).rem_euclid(1.),
            Way::Linear | Way::Along => {
                (0.5 + 0.5 * at.dot(Vec2::angled(angle * TAU))).clamp(0., 1.)
            }
        })
    }
    pub fn turn(&self, ms: f64, bpm: f64) -> f32 {
        let turns = match self.spin {
            Spin::Still => 0.,
            Spin::Beat => ms / 60_000. * bpm,
            Spin::Free => ms / 1000.,
        };
        (turns * f64::from(self.turns)).rem_euclid(1.) as f32
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Paint {
    Fixed([u8; 3]),
    Gradient(Gradient),
}
impl Paint {
    pub fn fixed(color: Color32) -> Self {
        Self::Fixed([color.r(), color.g(), color.b()])
    }
    /// The only colour, or the first one.
    pub fn flat(&self) -> Color32 {
        let [r, g, b] = match self {
            Self::Fixed(color) => *color,
            Self::Gradient(g) => g.stops.first().map_or([255; 3], |stop| stop.1),
        };
        Color32::from_rgb(r, g, b)
    }
    pub fn gradient(&self) -> Option<&Gradient> {
        match self {
            Self::Fixed(_) => None,
            Self::Gradient(gradient) => Some(gradient),
        }
    }
    /// The same colour, then a lighter or darker one.
    pub fn graded(&self, way: Way) -> Gradient {
        let first = self.flat();
        let light = Rgba::from(first).intensity() > 0.35;
        let next = first.lerp_to_gamma(
            if light {
                Color32::BLACK
            } else {
                Color32::WHITE
            },
            0.5,
        );
        let rgb = |c: Color32| [c.r(), c.g(), c.b()];
        Gradient {
            way,
            stops: vec![(0., rgb(first)), (1., rgb(next))],
            angle: 0.,
            spin: Spin::Still,
            turns: 0.25,
        }
    }
    fn valid(&self) -> bool {
        self.gradient().is_none_or(|g| {
            (2..=MOST_STOPS).contains(&g.stops.len())
                && g.stops.iter().all(|(at, _)| (0. ..=1.).contains(at))
                && (0. ..=360.).contains(&g.angle)
                && (0. ..=4.).contains(&g.turns)
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub combos: Option<Vec<Paint>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub paints: BTreeMap<Hue, Paint>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sizes: BTreeMap<Size, f32>,
    /// Shown or not, where the player decided.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub hidden: BTreeSet<Piece>,
}
impl Look {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn size(&self, size: Size) -> f32 {
        self.sizes.get(&size).copied().unwrap_or(1.)
    }
    pub fn shows(&self, piece: Piece) -> bool {
        !self.hidden.contains(&piece)
    }
    pub fn paint(&self, hue: Hue) -> Option<&Paint> {
        self.paints.get(&hue)
    }
    pub fn flat(&self, hue: Hue) -> Option<Color32> {
        self.paint(hue).map(Paint::flat)
    }
    pub fn validate(&self) -> Result<(), String> {
        let combos = self.combos.iter().flatten();
        let sizes = self.sizes.iter().all(|(size, value)| {
            let [least, most] = size.range();
            (least..=most).contains(value)
        });
        if self
            .combos
            .as_ref()
            .is_some_and(|all| !(1..=MOST_COMBOS).contains(&all.len()))
            || !combos.chain(self.paints.values()).all(Paint::valid)
            || !sizes
        {
            return Err("Invalid skin colours or sizes".into());
        }
        Ok(())
    }
    /// Colours that `skin.ini` can hold. The rest only exists in Ritsu.
    pub fn split(&self) -> (BTreeMap<String, String>, Self) {
        let mut rest = self.clone();
        let mut written = BTreeMap::new();
        let text = |paint: &Paint| {
            let c = paint.flat();
            format!("{},{},{}", c.r(), c.g(), c.b())
        };
        let fixed = |paint: &Paint| paint.gradient().is_none();
        if let Some(all) = self.combos.as_ref().filter(|all| all.iter().all(fixed)) {
            // Without these, the ones left over would still be read.
            for i in 0..MOST_COMBOS {
                let value = all.get(i).map(text).unwrap_or_default();
                written.insert(format!("Combo{}", i + 1), value);
            }
            rest.combos = None;
        }
        for (hue, key) in [
            (Hue::Track, "SliderTrackOverride"),
            (Hue::Border, "SliderBorder"),
            (Hue::Ball, "SliderBall"),
        ] {
            if let Some(paint) = self.paint(hue).filter(|paint| fixed(paint)) {
                written.insert(key.into(), text(paint));
                rest.paints.remove(&hue);
            }
        }
        (written, rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    fn gradient(way: Way) -> Gradient {
        Gradient {
            way,
            stops: vec![(1., [0, 0, 200]), (0., [200, 0, 0]), (0.5, [0, 200, 0])],
            angle: 0.,
            spin: Spin::Beat,
            turns: 0.5,
        }
    }

    #[test]
    fn a_gradient_goes_through_its_stops_whatever_their_order() {
        let linear = gradient(Way::Linear);
        assert_eq!(linear.at(0.), Color32::from_rgb(200, 0, 0));
        assert_eq!(linear.at(0.5), Color32::from_rgb(0, 200, 0));
        assert_eq!(linear.at(2.), Color32::from_rgb(0, 0, 200));
        let mixed = linear.at(0.25);
        assert!(mixed.r() == mixed.g() && mixed.r() > 80, "{mixed:?}");
        assert_eq!(linear.color(vec2(-1., 0.3), 0.), linear.at(0.));
        assert_eq!(
            linear.color(vec2(-1., 0.), 0.5),
            linear.at(1.),
            "half a turn"
        );
        assert_eq!(
            gradient(Way::Radial).color(vec2(0., 1.), 0.2),
            linear.at(1.)
        );
        assert_eq!(
            gradient(Way::Conic).color(vec2(0., 1.), 0.),
            linear.at(0.25)
        );
        assert_eq!(linear.turn(1000., 120.), 0., "two beats are one turn");
        assert_eq!(linear.turn(500., 120.), 0.5);
    }

    #[test]
    fn a_look_survives_its_file_and_refuses_nonsense() {
        let mut look = Look::default();
        assert_eq!(serde_json::to_string(&look).unwrap(), "{}");
        look.combos = Some(vec![Paint::Fixed([1, 2, 3])]);
        look.paints
            .insert(Hue::Cursor, Paint::Gradient(gradient(Way::Conic)));
        look.sizes.insert(Size::Circle, 1.5);
        look.hidden.insert(Piece::Numbers);
        let text = serde_json::to_string(&look).unwrap();
        assert_eq!(serde_json::from_str::<Look>(&text).unwrap(), look);
        look.validate().unwrap();
        for wrong in [f32::NAN, 0., 9.] {
            let mut look = look.clone();
            look.sizes.insert(Size::Circle, wrong);
            assert!(look.validate().is_err());
        }
        look.combos = Some(vec![]);
        assert!(look.validate().is_err());
    }

    #[test]
    fn a_skin_file_takes_the_plain_colours_only() {
        let mut look = Look {
            combos: Some(vec![Paint::Fixed([1, 2, 3]), Paint::Fixed([4, 5, 6])]),
            ..Default::default()
        };
        look.paints.insert(Hue::Track, Paint::Fixed([7, 8, 9]));
        look.paints
            .insert(Hue::Border, Paint::Gradient(gradient(Way::Linear)));
        look.sizes.insert(Size::Slider, 2.);
        let (written, rest) = look.split();
        assert_eq!(written["Combo2"], "4,5,6");
        assert_eq!(written["Combo3"], "", "the skin had more");
        assert_eq!(written["SliderTrackOverride"], "7,8,9");
        assert!(rest.combos.is_none() && !rest.paints.contains_key(&Hue::Track));
        assert!(rest.paints.contains_key(&Hue::Border) && rest.size(Size::Slider) == 2.);
    }
}
