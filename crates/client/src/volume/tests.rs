use super::{
    Turn, VolumePanel, Volumes,
    draw::{button, discs, unit},
};
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use ritsu_contracts::volume::Meter;

const UP: Turn = Turn {
    amount: 1.,
    precise: false,
};
const DOWN: Turn = Turn {
    amount: -1.,
    precise: false,
};

#[derive(Default)]
struct Player {
    ctx: Context,
    panel: VolumePanel,
    volumes: Volumes,
    time: f64,
}
impl Player {
    fn new() -> Self {
        Self {
            volumes: [0.5; 4],
            ..Default::default()
        }
    }
    fn screen() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.))
    }
    fn frame(&mut self, events: Vec<Event>) -> bool {
        self.time += 0.02;
        let modifiers = events
            .iter()
            .find_map(|e| match e {
                Event::Key { modifiers, .. } => Some(*modifiers),
                _ => None,
            })
            .unwrap_or_default();
        let input = RawInput {
            screen_rect: Some(Self::screen()),
            max_texture_side: Some(8192),
            time: Some(self.time),
            modifiers,
            events,
            ..Default::default()
        };
        let mut changed = false;
        let ctx = self.ctx.clone();
        let _ = ctx.run(input, |ctx| {
            self.panel.keys(ctx, &mut self.volumes);
            changed = self.panel.show(ctx, &mut self.volumes);
        });
        changed
    }
    fn wait(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.02).round() as usize {
            self.frame(vec![]);
        }
    }
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]);
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers,
        }]);
    }
    fn turn(&mut self, turn: Turn) {
        self.panel.turn(&mut self.volumes, turn, self.time);
        self.frame(vec![]);
    }
    fn at(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![]);
    }
    fn press(&mut self, pos: Pos2, pressed: bool) {
        self.frame(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
}

#[test]
fn the_first_turn_only_shows_the_meters() {
    let mut p = Player::new();
    p.turn(UP);
    assert!(p.panel.visible());
    assert_eq!(p.volumes, [0.5; 4]);
    p.turn(UP);
    assert_eq!(p.volumes, [0.51, 0.5, 0.5, 0.5]);
    p.wait(0.9);
    assert!(p.panel.visible());
    p.wait(0.2);
    assert!(!p.panel.visible());
    p.turn(DOWN);
    assert_eq!(p.volumes[0], 0.51);
}

#[test]
fn turning_on_goes_faster_until_a_pause() {
    let mut p = Player::new();
    p.turn(UP);
    let mut seen = Vec::new();
    for _ in 0..5 {
        p.turn(DOWN);
        seen.push((p.volumes[0] * 100.).round() as i32);
    }
    // 1, 1.8, 3.24, then never more than 5.
    assert_eq!(seen, [49, 47, 44, 39, 34]);
    p.wait(0.16);
    p.turn(DOWN);
    assert_eq!((p.volumes[0] * 100.).round(), 33.);
    for _ in 0..12 {
        p.turn(DOWN);
    }
    assert_eq!(p.volumes[0], 0.);
}

#[test]
fn small_steps_of_a_touchpad_add_up() {
    let mut p = Player::new();
    p.turn(UP);
    let turn = Turn {
        amount: 0.25,
        precise: true,
    };
    for _ in 0..3 {
        p.wait(0.16);
        p.turn(turn);
        assert_eq!(p.volumes[0], 0.5);
    }
    p.wait(0.16);
    p.turn(turn);
    assert_eq!(p.volumes[0], 0.51);
}

#[test]
fn keys_choose_a_meter_only_while_they_show() {
    let mut p = Player::new();
    let alt = Modifiers::ALT;
    p.key(Key::ArrowRight, alt);
    assert!(!p.panel.visible());
    p.key(Key::ArrowUp, alt);
    assert_eq!((p.panel.selected(), p.volumes[0]), (Meter::Master, 0.5));
    for meter in [
        Meter::Music,
        Meter::Effects,
        Meter::Hitsounds,
        Meter::Master,
    ] {
        p.key(Key::ArrowRight, alt);
        assert_eq!(p.panel.selected(), meter);
    }
    p.key(Key::ArrowLeft, alt);
    p.key(Key::ArrowUp, alt);
    assert_eq!(p.volumes, [0.5, 0.5, 0.5, 0.51]);
    // Hidden, they start again from the master.
    p.wait(1.2);
    p.key(Key::ArrowUp, alt);
    assert_eq!(p.panel.selected(), Meter::Master);
    p.key(Key::F4, Modifiers::CTRL);
    assert_eq!(p.panel.mutes, [true, false, false, false]);
    assert_eq!(p.volumes[0], 0.5);
}

#[test]
fn the_pointer_chooses_turns_and_mutes_a_meter() {
    let mut p = Player::new();
    p.turn(UP);
    let discs = discs(Player::screen());
    let music = discs[1].center() - vec2(0., 30.);
    p.at(music);
    assert_eq!(p.panel.selected(), Meter::Music);
    p.turn(UP);
    assert_eq!(p.volumes, [0.5, 0.51, 0.5, 0.5]);
    // They stay for as long as the pointer is there.
    p.wait(3.);
    assert!(p.panel.visible());
    // Up by 40 of the 200 pixels of a whole turn.
    p.press(music, true);
    p.at(music - vec2(0., 20.));
    p.at(music - vec2(0., 40.));
    assert!((p.volumes[1] - 0.71).abs() < 0.011, "{}", p.volumes[1]);
    p.press(music - vec2(0., 40.), false);

    let (mute, _) = button(discs[3], unit(Player::screen()));
    p.at(mute);
    p.press(mute, true);
    p.press(mute, false);
    assert_eq!(p.panel.mutes, [false, false, false, true]);
    assert_eq!(p.volumes[3], 0.5);
    p.at(pos2(900., 400.));
    p.wait(1.2);
    assert!(!p.panel.visible());
}

#[test]
fn ticks_follow_what_is_shown() {
    let mut p = Player::new();
    p.turn(UP);
    p.wait(0.5);
    p.panel.take_ticks();
    p.turn(UP);
    p.wait(0.5);
    assert_eq!(p.panel.take_ticks().len(), 1);
    // Changed elsewhere while they are away: silent.
    p.wait(1.);
    p.volumes[2] = 0.1;
    p.wait(0.5);
    assert!(p.panel.take_ticks().is_empty());
}

#[test]
fn they_fit_every_window() {
    for size in [vec2(800., 600.), vec2(1024., 768.), vec2(3840., 1080.)] {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        for disc in discs(screen) {
            assert!(screen.contains_rect(disc), "{size:?}");
        }
    }
}
