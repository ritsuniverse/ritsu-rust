//! Where everything goes in the bar. Nothing is drawn here.
use egui::{Rect, pos2, vec2};
use ritsu_contracts::{Clock, interface::BarPart};

/// Height of the bar in units. One unit is ten pixels in 1080p.
pub(super) const HEIGHT: f32 = 4.;
/// The narrowest bar where everything still fits.
pub(super) const NARROWEST: f32 = 81.;

/// Widths of the texts as they are, before anything is shortened.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Texts {
    pub title: f32,
    pub time: f32,
    pub running: f32,
    pub name: f32,
}

/// What a narrow window hides, in this order: the title of the song, the
/// running time, the name of the profile. No button ever goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Level(u8);
impl Level {
    fn of(width: f32) -> Self {
        Self(
            [189., 167., 135., 116.]
                .iter()
                .filter(|&&w| width <= w)
                .count() as u8,
        )
    }
    fn title(self) -> f32 {
        [22., 14., 0., 0., 0.][self.0 as usize]
    }
    fn name(self) -> f32 {
        [14., 14., 14., 9., 0.][self.0 as usize]
    }
    fn find(self) -> f32 {
        [44., 36., 24., 4.7, 3.7][self.0 as usize]
    }
    fn pad(self) -> f32 {
        if self.0 < 4 { 1.3 } else { 0.8 }
    }
    pub fn find_text(self) -> bool {
        self.0 < 3
    }
    pub fn running(self) -> bool {
        self.0 < 3
    }
    /// The dial goes when there is a time to read next to it.
    pub fn dial(self, clock: Clock) -> bool {
        match clock {
            Clock::Analog => true,
            Clock::Full => self.0 < 4,
            Clock::Run | Clock::Digital => false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub level: Level,
    /// Settings, main menu, library, then the two workshops.
    pub left: [Rect; 5],
    /// Before the workshops, and before the modes.
    pub lines: [f32; 2],
    pub modes: [Rect; 4],
    pub find: Rect,
    /// Of the parts on the right, whose order the player chooses.
    pub right: f32,
    /// New beatmaps, next to the song.
    pub get: Rect,
    pub music: Rect,
    /// Left and right ends of the title inside the music button.
    pub title: Option<(f32, f32)>,
    pub clock: Rect,
    pub bell: Rect,
    /// The guide of the screen, next to the notifications.
    pub help: Rect,
    pub profile: Rect,
    pub name: Option<(f32, f32)>,
}

impl Frame {
    pub fn new(bar: Rect, clock: Clock, texts: Texts, order: [BarPart; 4]) -> Self {
        let u = bar.height() / HEIGHT;
        let mut level = Level::of(bar.width() / u);
        loop {
            let frame = Self::at(bar, u, level, clock, texts, order);
            let free =
                frame.modes[3].right() <= frame.find.left() && frame.find.right() <= frame.right;
            if free || level.0 == 4 {
                return frame;
            }
            level.0 += 1;
        }
    }

    fn at(
        bar: Rect,
        u: f32,
        level: Level,
        clock: Clock,
        texts: Texts,
        order: [BarPart; 4],
    ) -> Self {
        let pad = level.pad() * u;
        let button = 2.1 * u + 2. * pad;
        let cell =
            |x: f32, width: f32| Rect::from_min_size(pos2(x, bar.top()), vec2(width, bar.height()));
        let gap = if level.0 < 4 { 1. } else { 0.3 } * u;
        // A line between two groups of buttons, with its room.
        let apart = 2. * gap + 0.1 * u;
        let left: [Rect; 5] = std::array::from_fn(|i| {
            let groups = if i < 3 { 0. } else { apart };
            cell(bar.left() + i as f32 * button + groups, button)
        });
        let lines = [left[2].right() + gap, left[4].right() + gap];
        let first = left[4].right() + apart;
        let modes = std::array::from_fn(|i| cell(first + i as f32 * button, button));
        let size = vec2(level.find(), if level.find_text() { 3. } else { HEIGHT }) * u;
        let find = Rect::from_center_size(bar.center(), size);

        let shown = |width: f32, most: f32| {
            let width = width.min(most * u);
            (width > 0. && most > 0.).then_some(width)
        };
        let name = shown(texts.name, level.name());
        let side = level.pad().min(1.2) * u;
        let dial = level.dial(clock);
        let text = match clock {
            Clock::Analog => 0.,
            Clock::Digital => texts.time,
            Clock::Full | Clock::Run if level.running() => texts.time.max(texts.running),
            Clock::Full | Clock::Run => texts.time,
        };
        let between = if dial && text > 0. { 0.8 * u } else { 0. };
        let title = shown(texts.title, level.title());
        let width = |part| match part {
            BarPart::Music => {
                button + 2. * pad + 2.1 * u + 1.25 * u + title.map_or(0., |w| w + 0.9 * u)
            }
            BarPart::Clock => 2. * side + if dial { 2.6 * u } else { 0. } + between + text,
            BarPart::Profile => 2. * pad + 3. * u + name.map_or(0., |w| w + u),
            BarPart::Notices => 2. * button,
        };
        let mut right = bar.right();
        let mut parts = [Rect::NOTHING; 4];
        for part in order.into_iter().rev() {
            right -= width(part);
            parts[part as usize] = cell(right, width(part));
        }
        let [music, clock, profile, notices] = parts;
        let (get, music) = music.split_left_right_at_x(music.left() + button);
        let (help, bell) = notices.split_left_right_at_x(notices.center().x);
        let after = |x: f32, width: Option<f32>| width.map(|w| (x, x + w));
        Self {
            level,
            left,
            lines,
            modes,
            find,
            right,
            get,
            music,
            title: after(music.left() + pad + 3. * u, title),
            clock,
            bell,
            help,
            profile,
            name: after(profile.left() + pad, name),
        }
    }

    /// Every button from left to right.
    #[cfg(test)]
    pub fn all(&self) -> Vec<Rect> {
        let mut all = self.left.to_vec();
        all.extend(self.modes);
        let mut right = [
            self.get,
            self.music,
            self.clock,
            self.help,
            self.bell,
            self.profile,
        ];
        right.sort_by(|a, b| a.left().total_cmp(&b.left()));
        all.push(self.find);
        all.extend(right);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const U: f32 = 10.;
    fn bar(width: f32) -> Rect {
        Rect::from_min_size(pos2(0., 0.), vec2(width, HEIGHT) * U)
    }
    fn texts() -> Texts {
        Texts {
            title: 91.,
            time: 66.,
            running: 95.,
            name: 39.,
        }
    }

    #[test]
    fn full_hd_matches_the_approved_measures() {
        let frame = Frame::new(bar(192.), Clock::Full, texts(), BarPart::USUAL);
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1.5, "{a} is not {b}");
        for (i, x) in [23.5, 70.5, 117.5, 185.5, 232.5].into_iter().enumerate() {
            near(frame.left[i].center().x, x);
        }
        near(frame.lines[0], 151.);
        near(frame.lines[1], 266.);
        near(frame.get.right(), frame.music.left());
        for (i, x) in [300.5, 347.5, 394.5, 441.5].into_iter().enumerate() {
            near(frame.modes[i].center().x, x);
        }
        assert_eq!(frame.find.x_range(), egui::Rangef::new(740., 1180.));
        assert_eq!(frame.find.y_range(), egui::Rangef::new(5., 35.));
        // Nathan put the profile before the bell since the approved page.
        near(frame.bell.left(), 1873.);
        near(frame.bell.right(), 1920.);
        near(frame.name.unwrap().0, 1734.);
        near(frame.clock.right(), 1721.);
        near(frame.clock.left() + 12. + 26. + 8., 1613.);
        near(frame.title.unwrap().1 - frame.title.unwrap().0, 91.);
    }

    #[test]
    fn nothing_overlaps_or_leaves_the_bar_in_any_width() {
        let long = Texts {
            title: 900.,
            time: 82.,
            running: 130.,
            name: 700.,
        };
        let short = Texts {
            time: 40.,
            ..Default::default()
        };
        for clock in [Clock::Full, Clock::Run, Clock::Digital, Clock::Analog] {
            for text in [texts(), long, short] {
                for width in NARROWEST as u32..420 {
                    let bar = bar(width as f32);
                    let mut order = BarPart::USUAL;
                    order.rotate_left(width as usize % 4);
                    let frame = Frame::new(bar, clock, text, order);
                    assert_eq!(frame.find.center().x, bar.center().x);
                    let mut x = 0.;
                    for r in frame.all() {
                        assert!(r.left() >= x - 0.01, "{width} {clock:?} {r:?} before {x}");
                        assert!(r.width() >= 3.6 * U);
                        x = r.right();
                    }
                    assert!(x <= bar.right() + 0.01);
                }
            }
        }
    }

    #[test]
    fn the_player_orders_the_right_of_the_bar() {
        use BarPart::{Clock as Time, Music, Notices, Profile};
        let frame = Frame::new(
            bar(192.),
            Clock::Full,
            texts(),
            [Notices, Time, Music, Profile],
        );
        assert_eq!(frame.right, frame.help.left());
        assert_eq!(frame.bell.right(), frame.clock.left());
        assert_eq!(frame.clock.right(), frame.get.left());
        assert_eq!(frame.music.right(), frame.profile.left());
        assert_eq!(frame.profile.right(), 1920.);
        // What is inside a part follows it.
        assert!(frame.music.x_range().contains(frame.title.unwrap().0));
        assert!(frame.profile.x_range().contains(frame.name.unwrap().0));
    }

    #[test]
    fn a_narrow_window_hides_the_title_then_the_running_time_then_the_name() {
        let at = |width| Frame::new(bar(width), Clock::Full, texts(), BarPart::USUAL);
        assert!(at(168.).title.is_some() && at(166.).title.is_none());
        assert!(at(136.).level.running() && !at(134.).level.running());
        assert!(at(117.).name.is_some() && at(115.).name.is_none());
        assert!(at(115.).level.dial(Clock::Analog) && !at(115.).level.dial(Clock::Full));
    }
}
