//! What the interface says when the player touches it. Screens and controls ask
//! for a sound here, whoever owns the audio device takes them once a frame.
//!
//! Every control answers without asking: `take` sees what is under the pointer
//! and what is clicked. `voice` gives a control other sounds than the usual
//! ones, and `play` says something of its own. When each sound is heard follows
//! Ritsu's C# client (osu!, ppy Pty Ltd, MIT). The sounds are Ritsu's own.
use egui::{Context, Event, Id, Key, TextEdit, WidgetRect};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    /// The pointer reaches a row, a card, a link.
    Hover,
    /// The same for a button.
    HoverButton,
    /// The button of the mouse itself, down then up.
    Tap,
    Click,
    Press,
    Tab,
    Refused,
    On,
    Off,
    /// A list or a menu.
    Open,
    Close,
    PanelIn,
    PanelOut,
    ScreenIn,
    /// To the screen before.
    Back,
    DialogIn,
    DialogOut,
    Confirm,
    Cancel,
    /// While a key is held to confirm, higher and higher.
    Hold,
    /// A slider or a volume that moves.
    Tick,
    Letter,
    Erase,
    Caret,
    Submit,
    /// A short message, then the news behind the bell.
    Toast,
    Notice,
    Done,
    Problem,
    Set,
    Difficulty,
    Group,
    Random,
    Start,
    Logo,
    Menu,
    /// The main menu folds.
    Fold,
    Beat,
    Downbeat,
    Osu,
    Taiko,
    Catch,
    Mania,
    /// Ritsu opens, then closes.
    Welcome,
    Goodbye,
    /// How a play ended, by its grade: SS, then S and A, B and C, and the rest.
    Perfect,
    Great,
    Fair,
    Poor,
    /// Better than every play before it.
    Record,
    /// A picture of the screen is taken.
    Shutter,
    /// Temporary: one of the sounds a miss could have, tried in the settings.
    Miss(u8),
}

impl Cue {
    pub const ALL: [Self; 51] = [
        Self::Hover,
        Self::HoverButton,
        Self::Tap,
        Self::Click,
        Self::Press,
        Self::Tab,
        Self::Refused,
        Self::On,
        Self::Off,
        Self::Open,
        Self::Close,
        Self::PanelIn,
        Self::PanelOut,
        Self::ScreenIn,
        Self::Back,
        Self::DialogIn,
        Self::DialogOut,
        Self::Confirm,
        Self::Cancel,
        Self::Hold,
        Self::Tick,
        Self::Letter,
        Self::Erase,
        Self::Caret,
        Self::Submit,
        Self::Toast,
        Self::Notice,
        Self::Done,
        Self::Problem,
        Self::Set,
        Self::Difficulty,
        Self::Group,
        Self::Random,
        Self::Start,
        Self::Logo,
        Self::Menu,
        Self::Fold,
        Self::Beat,
        Self::Downbeat,
        Self::Osu,
        Self::Taiko,
        Self::Catch,
        Self::Mania,
        Self::Welcome,
        Self::Goodbye,
        Self::Perfect,
        Self::Great,
        Self::Fair,
        Self::Poor,
        Self::Record,
        Self::Shutter,
    ];

    /// It says what the click did, so the usual click stays silent.
    fn answers(self) -> bool {
        use Cue::*;
        matches!(
            self,
            Click
                | Press
                | Tab
                | Refused
                | On
                | Off
                | Open
                | Close
                | Confirm
                | Cancel
                | Set
                | Difficulty
                | Group
                | Random
                | Start
                | Logo
                | Menu
                | Fold
                | Osu
                | Taiko
                | Catch
                | Mania
                | Goodbye
                | Miss(_)
        )
    }

    /// Rings for a while: the next one of these takes its place.
    pub(crate) fn alone(self) -> bool {
        use Cue::*;
        matches!(
            self,
            Start
                | Logo
                | Menu
                | Fold
                | Back
                | Osu
                | Taiko
                | Catch
                | Mania
                | Welcome
                | Goodbye
                | Perfect
                | Great
                | Fair
                | Poor
        )
    }
}

/// A sound to play now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Said {
    pub cue: Cue,
    /// 1 is the sound as it was made, 2 an octave higher.
    pub pitch: f32,
    pub volume: f32,
}

/// What a control says when it is reached, then clicked. None: nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voice(pub Option<Cue>, pub Option<Cue>);
impl Voice {
    pub const PLAIN: Self = Self(Some(Cue::Hover), Some(Cue::Click));
    pub const BUTTON: Self = Self(Some(Cue::HoverButton), Some(Cue::Press));
    pub const SILENT: Self = Self(None, None);
}

/// Two hovers closer than this are heard as one.
const APART: f64 = 0.02;
const TICKS_APART: f64 = 0.03;
const HOLDS_APART: f64 = 0.04;

#[derive(Clone, Default)]
struct State {
    said: Vec<Said>,
    voices: HashMap<Id, Voice>,
    /// Clicked with the keyboard.
    pressed: Option<Id>,
    over: Option<Id>,
    hovered_at: Option<f64>,
    ticked_at: Option<f64>,
    held_at: Option<f64>,
    random: u32,
}
impl State {
    fn say(&mut self, cue: Cue, pitch: f32, volume: f32) {
        if self.said.iter().all(|said| said.cue != cue) {
            self.said.push(Said { cue, pitch, volume });
        }
    }
    /// The same sound again is never exactly the same.
    fn vary(&mut self, by: f32) -> f32 {
        let r = &mut self.random;
        *r = (*r | 1).wrapping_mul(0x7f4a_7c15).rotate_left(13) ^ 0x9e37_79b9;
        1. + by * ((*r >> 8) as f32 / (1 << 23) as f32 - 1.)
    }
}

fn state<T>(ctx: &Context, with: impl FnOnce(&mut State) -> T) -> T {
    ctx.data_mut(|d| with(d.get_temp_mut_or_default(Id::new("ritsu-cues"))))
}
fn after(last: &mut Option<f64>, now: f64, wait: f64) -> bool {
    let due = last.is_none_or(|last| !(0. ..wait).contains(&(now - last)));
    if due {
        *last = Some(now);
    }
    due
}

pub fn play(ctx: &Context, cue: Cue) {
    state(ctx, |s| s.say(cue, 1., 1.));
}

/// Something already says what the click of this frame did.
pub fn answered(ctx: &Context) -> bool {
    state(ctx, |s| s.said.iter().any(|said| said.cue.answers()))
}

/// For this frame, `id` says this instead of the usual hover and click. The
/// first to ask is heard, so a screen can speak before the control it shows.
pub fn voice(ctx: &Context, id: Id, voice: Voice) {
    state(ctx, |s| _ = s.voices.entry(id).or_insert(voice));
}

/// A key did the same as a click on `id`.
pub(super) fn pressed(ctx: &Context, id: Id) {
    state(ctx, |s| s.pressed = Some(id));
}

/// A value moved to `level`, from 0 to 1. Higher as it rises, low at both ends.
pub fn tick(ctx: &Context, level: f32) {
    let now = ctx.input(|i| i.time);
    let level = level.clamp(0., 1.);
    state(ctx, |s| {
        if after(&mut s.ticked_at, now, TICKS_APART) {
            let mut pitch = 1. + 0.2 * level;
            if level < 0.005 || level >= 0.995 {
                pitch -= 0.5;
            }
            s.say(Cue::Tick, pitch, 1.);
        }
    });
}

/// Held for `done` of the time it takes, from 0 to 1.
pub fn hold(ctx: &Context, done: f32) {
    let now = ctx.input(|i| i.time);
    let done = done.clamp(0., 1.);
    state(ctx, |s| {
        if after(&mut s.held_at, now, HOLDS_APART) {
            s.say(Cue::Hold, 1. + done, 0.1 + 0.5 * done);
        }
    });
}

/// Panels of egui, screens and what can be dragged: not something to answer for.
fn mute(widget: &WidgetRect, screen: egui::Rect) -> bool {
    !widget.enabled
        || widget.sense.senses_drag()
        || widget.id == widget.layer_id.id.with("move")
        || widget.interact_rect.area() > 0.4 * screen.area()
}

/// Once a frame, after everything is drawn: the sounds to play.
pub fn take(ctx: &Context) -> Vec<Said> {
    let (over, clicked) = ctx.viewport(|v| {
        let seen = &v.interact_widgets;
        let hit = v.hits.click;
        let clicked = seen.clicked;
        (
            hit.filter(|w| seen.hovered.contains(&w.id)),
            hit.filter(|w| clicked == Some(w.id)),
        )
    });
    let screen = ctx.screen_rect();
    let over = over.filter(|w| !mute(w, screen)).map(|w| w.id);
    let clicked = clicked.filter(|w| !mute(w, screen)).map(|w| w.id);
    let (now, down, taps, primary) = ctx.input(|i| {
        let tap = |event: &Event| match event {
            Event::PointerButton { pressed, .. } => Some(*pressed),
            _ => None,
        };
        let taps: Vec<bool> = i.events.iter().filter_map(tap).collect();
        (
            i.time,
            i.pointer.any_down(),
            taps,
            i.pointer.primary_clicked(),
        )
    });
    let letters = typed(ctx);

    state(ctx, |s| {
        let voices = std::mem::take(&mut s.voices);
        let voice = |id: Id| voices.get(&id).copied().unwrap_or(Voice::PLAIN);
        // Outside the corners of a slanted button is not on the button.
        let over = over.filter(|id| voice(*id) != Voice::SILENT);
        if s.over != over {
            s.over = over;
            if let Some(Voice(Some(cue), _)) = over.map(voice)
                && !down
                && after(&mut s.hovered_at, now, APART)
            {
                let pitch = s.vary(0.02);
                s.say(cue, pitch, 1.);
            }
        }
        for down in taps {
            let pitch = s.vary(0.01) * if down { 1. } else { 0.8 };
            s.say(Cue::Tap, pitch, if down { 1. } else { 0.8 });
        }
        let clicked = s.pressed.take().or(clicked.filter(|_| primary));
        let answered = s.said.iter().any(|said| said.cue.answers());
        if let Some(Voice(_, Some(cue))) = clicked.map(voice)
            && !answered
        {
            let pitch = s.vary(0.01);
            s.say(cue, pitch, 1.);
        }
        if let Some(cue) = letters {
            let pitch = s.vary(0.05);
            s.say(cue, pitch, 1.);
        }
        std::mem::take(&mut s.said)
    })
}

/// What the player did in the field that has the keyboard.
fn typed(ctx: &Context) -> Option<Cue> {
    let field = ctx.memory(|m| m.focused())?;
    TextEdit::load_state(ctx, field)?;
    ctx.input(|i| i.events.iter().rev().find_map(heard))
}
/// The sound of a key in a field.
pub(super) fn heard(event: &Event) -> Option<Cue> {
    match event {
        Event::Text(_) | Event::Paste(_) => Some(Cue::Letter),
        Event::Key {
            key, pressed: true, ..
        } => match key {
            Key::Backspace | Key::Delete => Some(Cue::Erase),
            Key::Enter => Some(Cue::Submit),
            Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End => Some(Cue::Caret),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests;
