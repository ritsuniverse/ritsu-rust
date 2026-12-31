//! Context-specific keyboard commands. Only overrides are saved, by stable name.
use super::keys::Bind;
use egui::{Context, Event, InputState, Key, Modifiers};
use ritsu_contracts::Settings;
use ritsu_framework::keyboard;
use ritsu_lang::tr;

macro_rules! commands {
    ($($id:ident,$section:literal,$label:literal,$scope:literal,$key:ident,$mods:literal;)*) => {
        #[derive(Clone,Copy,Debug,PartialEq,Eq)]
        pub enum Command { $($id,)* }
        pub(super) const ALL:&[Command]=&[$(Command::$id,)*];
        impl Command {
            /// In the language of the player.
            pub fn name(self)->&'static str{
                match self { $(Self::$id=>tr(concat!("keys.",stringify!($id))),)* }
            }
            fn spec(self)->(&'static str,&'static str,&'static str,u8,Chord){
                match self { $(Self::$id=>(stringify!($id),$section,$label,$scope,Chord(Key::$key,$mods)),)* }
            }
        }
    };
}
// Scope bits: main, selection, launch, playing, workshop, pause, settings, replay.
commands! {
Stats, "GENERAL", "Statistics", 255, F11, 1;
Record, "GENERAL", "Performance capture", 255, F11, 3;
Settings, "GENERAL", "Open settings", 119, O, 1;
FindSettings, "GENERAL", "Search settings", 64, F, 1;
Profile, "GENERAL", "Local profile", 23, P, 1;
Music, "GENERAL", "Current track", 23, F6, 0;
Notifications, "GENERAL", "Notifications", 3, N, 1;
Find, "GENERAL", "Search or run a command", 35, K, 1;
MainMenu, "GENERAL", "Main menu", 3, Home, 4;
GetBeatmaps, "GENERAL", "Get beatmaps", 3, B, 1;
Standard, "GENERAL", "osu!standard", 3, Num1, 1;
Taiko, "GENERAL", "osu!taiko", 3, Num2, 1;
Catch, "GENERAL", "osu!catch", 3, Num3, 1;
Mania, "GENERAL", "osu!mania", 3, Num4, 1;
Guide, "GENERAL", "Show the guide", 199, F7, 0;
ToggleBar, "GENERAL", "Show or hide the top bar", 3, T, 1;
PreviousSkin, "GENERAL", "Previous skin", 239, E, 3;
RandomSkin, "GENERAL", "Random skin", 239, R, 3;
NextSkin, "GENERAL", "Next skin", 239, T, 3;
VolumeUp, "GENERAL", "Volume up", 255, ArrowUp, 4;
VolumeDown, "GENERAL", "Volume down", 255, ArrowDown, 4;
Mute, "GENERAL", "Mute", 255, F4, 1;
PreviousMeter, "GENERAL", "Previous volume meter", 255, ArrowLeft, 4;
NextMeter, "GENERAL", "Next volume meter", 255, ArrowRight, 4;
Primary, "MAIN MENU", "Confirm", 1, Enter, 0;
PrimaryAlt, "MAIN MENU", "Confirm (alternate)", 1, Space, 0;
Options, "MAIN MENU", "Settings", 1, O, 0;
OptionsAlt, "MAIN MENU", "Settings (alternate)", 1, S, 0;
Play, "MAIN MENU", "Play", 1, P, 0;
OpenLibrary, "MAIN MENU", "Library", 1, L, 0;
Create, "MAIN MENU", "Create", 1, C, 0;
EditBeatmap, "MAIN MENU", "Beatmap editor", 1, E, 0;
Continue, "MAIN MENU", "Continue the last play", 1, R, 0;
Exit, "MAIN MENU", "Exit", 1, Q, 0;
PreviousTrack, "MAIN MENU", "Previous song", 1, F1, 0;
PauseTrack, "MAIN MENU", "Pause / resume the song", 1, F3, 0;
NextTrack, "MAIN MENU", "Next song", 1, F5, 0;
Search, "SONG SELECT", "Search", 2, F, 1;
Mods, "SONG SELECT", "Mods", 2, F1, 0;
IncreaseModSpeed, "SONG SELECT", "Increase beatmap speed (+0.05×)", 2, ArrowUp, 1;
DecreaseModSpeed, "SONG SELECT", "Decrease beatmap speed (−0.05×)", 2, ArrowDown, 1;
Random, "SONG SELECT", "Random", 2, F2, 0;
PreviousRandom, "SONG SELECT", "Previous random beatmap", 2, F2, 2;
MapOptions, "SONG SELECT", "Options", 2, F3, 0;
RefreshMaps, "SONG SELECT", "Refresh library", 2, F5, 0;
LimitFrames, "SONG SELECT", "Cycle frame limit", 2, F7, 1;
ChatInfo, "SONG SELECT", "Chat availability", 2, F8, 0;
BeatmapStats, "SONG SELECT", "Beatmap stats", 2, F9, 0;
ModChanges, "SONG SELECT", "Mod changes", 2, F9, 2;
QueueAdd, "SONG SELECT", "Add to the queue", 2, Q, 1;
QueueNext, "SONG SELECT", "Play next in the queue", 2, Q, 3;
EditInterface, "GENERAL", "Edit this screen", 47, S, 3;
Start, "SONG SELECT", "Play", 2, Enter, 0;
Prev, "SONG SELECT", "Previous difficulty", 2, ArrowUp, 0;
Next, "SONG SELECT", "Next difficulty", 2, ArrowDown, 0;
PrevSet, "SONG SELECT", "Previous set", 2, ArrowLeft, 0;
NextSet, "SONG SELECT", "Next set", 2, ArrowRight, 0;
First, "SONG SELECT", "First", 2, Home, 0;
Last, "SONG SELECT", "Last", 2, End, 0;
PrevPage, "SONG SELECT", "Previous page", 2, PageUp, 0;
NextPage, "SONG SELECT", "Next page", 2, PageDown, 0;
Decrease, "LAUNCH", "Decrease value", 4, ArrowLeft, 0;
Increase, "LAUNCH", "Increase value", 4, ArrowRight, 0;
Pause, "GAMEPLAY", "Pause / resume", 40, Escape, 0;
Retry, "GAMEPLAY", "Retry", 40, R, 0;
PreviousSkinAlt, "GAMEPLAY", "Previous skin (alternate)", 168, E, 1;
RandomSkinAlt, "GAMEPLAY", "Random skin (alternate)", 168, R, 1;
NextSkinAlt, "GAMEPLAY", "Next skin (alternate)", 168, T, 1;
Leaderboard, "GAMEPLAY", "Show or hide the leaderboard", 8, Tab, 0;
Above, "PAUSE MENU", "Previous", 32, ArrowUp, 0;
Below, "PAUSE MENU", "Next", 32, ArrowDown, 0;
Choose, "PAUSE MENU", "Confirm", 32, Enter, 0;
Toggle, "REPLAY", "Play / pause", 128, Space, 0;
StepBack, "REPLAY", "Previous frame", 128, Comma, 0;
Step, "REPLAY", "Next frame", 128, Period, 0;
Rewind, "REPLAY", "Seek back", 128, ArrowLeft, 0;
Forward, "REPLAY", "Seek forward", 128, ArrowRight, 0;
Faster, "REPLAY", "Speed up", 128, ArrowUp, 0;
Slower, "REPLAY", "Slow down", 128, ArrowDown, 0;
Restart, "REPLAY", "Restart", 128, Home, 0;
RestartAlt, "REPLAY", "Restart (alternate)", 128, R, 0;
Finish, "REPLAY", "Jump to end", 128, End, 0;
Hud, "REPLAY", "Toggle HUD", 128, H, 1;
Library, "SKIN WORKSHOP", "Switch view", 16, Tab, 0;
Preview, "SKIN WORKSHOP", "Play / pause preview", 16, Space, 0;
Full, "SKIN WORKSHOP", "Full preview", 16, F4, 0;
Compare, "SKIN WORKSHOP", "Compare", 16, F3, 0;
Reset, "SKIN WORKSHOP", "Reset", 16, F2, 0;
Save, "SKIN WORKSHOP", "Save", 16, S, 1;
Undo, "SKIN WORKSHOP", "Undo", 16, Z, 1;
Redo, "SKIN WORKSHOP", "Redo", 16, Y, 1;
RedoAlt, "SKIN WORKSHOP", "Redo (alternate)", 16, Z, 3;
Group, "SKIN WORKSHOP", "Group", 16, G, 1;
Ungroup, "SKIN WORKSHOP", "Ungroup", 16, G, 3;
Left, "SKIN WORKSHOP", "Move left", 16, ArrowLeft, 0;
Right, "SKIN WORKSHOP", "Move right", 16, ArrowRight, 0;
Up, "SKIN WORKSHOP", "Move up", 16, ArrowUp, 0;
Down, "SKIN WORKSHOP", "Move down", 16, ArrowDown, 0;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord(Key, u8);
fn flags(m: Modifiers) -> u8 {
    u8::from(m.ctrl || m.command) | (u8::from(m.shift) << 1) | (u8::from(m.alt) << 2)
}

/// Why a key cannot be used here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Clash {
    /// Ritsu keeps it. A text says for what.
    Never(&'static str),
    Command(Command, Chord),
    /// A hit or a column of a mode.
    Key(Bind, u16),
}

impl Chord {
    pub(super) fn new(key: Key, modifiers: Modifiers) -> Self {
        Self(key, flags(modifiers))
    }
    pub fn conflicts_with(self, keys: &[u16]) -> bool {
        keyboard::fallback(self.0).is_some_and(|k| keys.contains(&k))
    }
    pub fn label(self) -> String {
        let mut s = String::new();
        for (flag, prefix) in [(1, "Ctrl+"), (2, "Shift+"), (4, "Alt+")] {
            if self.1 & flag != 0 {
                s.push_str(prefix);
            }
        }
        match keyboard::spare_name(self.0).and(keyboard::fallback(self.0)) {
            Some(code) => s.push_str(&keyboard::label(code)),
            None => s.push_str(self.0.name()),
        }
        s
    }
    /// The same on every keyboard and in every language.
    fn saved(self) -> String {
        match keyboard::spare_name(self.0) {
            Some(name) => {
                Self(Key::A, self.1)
                    .label()
                    .trim_end_matches('A')
                    .to_owned()
                    + name
            }
            None => self.label(),
        }
    }
    /// What is held with it. A key such as Shift does not go with itself.
    fn with(self, i: &InputState) -> u8 {
        let own = match keyboard::spare_name(self.0) {
            Some("LeftCtrl" | "RightCtrl") => 1,
            Some("LeftShift" | "RightShift") => 2,
            Some("LeftAlt") => 4,
            // AltGr holds Ctrl too.
            Some("RightAlt") => 5,
            _ => 0,
        };
        flags(i.modifiers) & !own
    }
    fn parse(value: &str) -> Option<Self> {
        let mut s = value;
        let mut bits = 0;
        for (flag, prefix) in [(1, "Ctrl+"), (2, "Shift+"), (4, "Alt+")] {
            if let Some(rest) = s.strip_prefix(prefix) {
                bits |= flag;
                s = rest;
            }
        }
        Some(Self(
            keyboard::spare_named(s).or_else(|| Key::from_name(s))?,
            bits,
        ))
    }
    pub fn pressed(self, i: &InputState) -> bool {
        self.with(i) == self.1 && i.key_pressed(self.0)
    }
    pub fn held(self, i: &InputState) -> bool {
        self.with(i) == self.1 && i.key_down(self.0)
    }
    pub fn once(self, i: &InputState) -> bool {
        self.with(i) == self.1
            && i.events
                .iter()
                .any(|e| matches!(e,Event::Key{key,pressed:true,repeat:false,..} if *key==self.0))
    }
    pub(crate) fn nudge(self, i: &InputState) -> bool {
        flags(i.modifiers) & !2 == self.1 && i.key_pressed(self.0)
    }
}

impl Command {
    pub(super) fn section(self) -> &'static str {
        self.spec().1
    }
    pub(super) fn changed(self, s: &Settings) -> bool {
        s.shortcuts.contains_key(self.spec().0)
    }
    pub(crate) fn original_key(self) -> Key {
        self.spec().4.0
    }
    fn default_for(self, s: &Settings) -> Chord {
        let mut chord = self.spec().4;
        chord.0 = match self {
            Self::Pause => crate::pause_key(s),
            Self::Retry => crate::retry_key(s),
            _ => chord.0,
        };
        // Older profiles may already use the keys of newly added commands.
        if matches!(
            self,
            Self::RefreshMaps
                | Self::LimitFrames
                | Self::ChatInfo
                | Self::PreviousRandom
                | Self::BeatmapStats
                | Self::ModChanges
                | Self::IncreaseModSpeed
                | Self::DecreaseModSpeed
                | Self::EditInterface
                | Self::OpenLibrary
                | Self::Create
                | Self::EditBeatmap
                | Self::Continue
                | Self::Notifications
                | Self::Find
                | Self::MainMenu
                | Self::GetBeatmaps
                | Self::Standard
                | Self::Taiko
                | Self::Catch
                | Self::Mania
                | Self::ToggleBar
                | Self::PreviousSkin
                | Self::RandomSkin
                | Self::NextSkin
                | Self::PreviousSkinAlt
                | Self::RandomSkinAlt
                | Self::NextSkinAlt
                | Self::VolumeUp
                | Self::VolumeDown
                | Self::Mute
                | Self::PreviousMeter
                | Self::NextMeter
                | Self::PreviousTrack
                | Self::PauseTrack
                | Self::NextTrack
                | Self::Leaderboard
                | Self::Guide
        ) {
            for flags in [chord.1, 2, 1, 3, 4, 5, 6, 7] {
                chord.1 = flags;
                if !ALL.iter().any(|other| {
                    self.overlap(*other)
                        && s.shortcuts
                            .get(other.spec().0)
                            .and_then(|v| Chord::parse(v))
                            == Some(chord)
                }) {
                    break;
                }
            }
        }
        chord
    }
    pub fn binding(self, s: &Settings) -> Chord {
        s.shortcuts
            .get(self.spec().0)
            .and_then(|v| Chord::parse(v))
            .unwrap_or_else(|| self.default_for(s))
    }
    pub fn active(self, ctx: &Context) -> Chord {
        ctx.data(|d| d.get_temp::<Chord>(egui::Id::new(("shortcut", self as usize))))
            .unwrap_or(self.spec().4)
    }
    pub fn pressed(self, ctx: &Context) -> bool {
        let chord = self.active(ctx);
        ctx.input(|i| chord.pressed(i))
    }
    pub fn once(self, ctx: &Context) -> bool {
        let chord = self.active(ctx);
        ctx.input(|i| chord.once(i))
    }
    fn overlap(self, other: Self) -> bool {
        self.spec().3 & other.spec().3 != 0
    }
    fn nudges(self) -> bool {
        matches!(self, Self::Left | Self::Right | Self::Up | Self::Down)
    }
}
pub fn consume(ctx: &Context, command: Command) -> bool {
    let chord = command.active(ctx);
    if ctx.wants_keyboard_input() && chord.1 & 5 == 0 && chord.0 != Key::Tab {
        return false;
    }
    ctx.input_mut(|i| chord.once(i) && i.consume_key(i.modifiers, chord.0))
}

/// The same for a key that goes on while it is held.
pub fn repeat(ctx: &Context, command: Command) -> bool {
    let chord = command.active(ctx);
    ctx.input_mut(|i| chord.pressed(i) && i.consume_key(i.modifiers, chord.0))
}

pub fn install(ctx: &Context, s: &Settings) {
    ctx.data_mut(|data| {
        let old = data.get_temp_mut_or_insert_with(egui::Id::new("shortcut-cache"), || {
            ([0u16; 2], std::collections::BTreeMap::new())
        });
        if old.0 == s.keys && old.1 == s.shortcuts {
            return;
        }
        old.0 = s.keys;
        old.1.clone_from(&s.shortcuts);
        for &cmd in ALL {
            data.insert_temp(egui::Id::new(("shortcut", cmd as usize)), cmd.binding(s));
        }
    });
}

fn check(s: &Settings, cmd: Command, chord: Chord) -> Result<(), Clash> {
    if (chord.0 == Key::Escape && cmd != Command::Pause) || (chord.0 == Key::F4 && chord.1 & 4 != 0)
    {
        return Err(Clash::Never("set.keys.for_back"));
    }
    let shift = chord.1 & 2 != 0
        || matches!(
            keyboard::spare_name(chord.0),
            Some("LeftShift" | "RightShift")
        );
    if cmd.spec().3 == 128 && shift {
        return Err(Clash::Never("set.keys.for_speed"));
    }
    if cmd.nudges() && shift {
        return Err(Clash::Never("set.keys.for_steps"));
    }
    if cmd.spec().3 & 8 != 0 && keyboard::fallback(chord.0).is_some_and(|k| s.keys.contains(&k)) {
        return Err(Clash::Never("set.keys.for_hits"));
    }
    for &other in ALL {
        if other == cmd || !other.overlap(cmd) {
            continue;
        }
        let existing = other.binding(s);
        if chord == existing
            || (cmd.nudges() || other.nudges())
                && existing.0 == chord.0
                && existing.1 ^ chord.1 == 2
        {
            return Err(Clash::Command(other, chord));
        }
    }
    Ok(())
}
pub fn validate(s: &Settings) -> Result<(), String> {
    for &cmd in ALL {
        let id = cmd.spec().0;
        if let Some(value) = s.shortcuts.get(id) {
            let chord = Chord::parse(value).ok_or_else(|| format!("Invalid shortcut for {id}"))?;
            check(s, cmd, chord).map_err(|why| {
                let why = match why {
                    Clash::Never(text) => tr(text),
                    Clash::Command(other, _) => other.name(),
                    Clash::Key(..) => "",
                };
                format!("Shortcut conflict for {id} · {why}")
            })?;
        }
    }
    Ok(())
}

fn put(s: &mut Settings, cmd: Command, chord: Chord) {
    if chord == cmd.default_for(s) {
        s.shortcuts.remove(cmd.spec().0);
    } else {
        s.shortcuts.insert(cmd.spec().0.into(), chord.saved());
    }
}
pub(super) fn bind(s: &mut Settings, cmd: Command, chord: Chord) -> Result<(), Clash> {
    check(s, cmd, chord)?;
    put(s, cmd, chord);
    Ok(())
}
pub(super) fn reset(s: &mut Settings, cmd: Command) -> Result<(), Clash> {
    let mut next = s.clone();
    next.shortcuts.remove(cmd.spec().0);
    check(&next, cmd, cmd.binding(&next))?;
    *s = next;
    Ok(())
}
/// Each command takes the key of the other, unless one of them cannot.
pub(super) fn swap(
    s: &mut Settings,
    cmd: Command,
    other: Command,
    chord: Chord,
) -> Result<(), Clash> {
    let mine = cmd.binding(s);
    let mut next = s.clone();
    put(&mut next, other, mine);
    put(&mut next, cmd, chord);
    check(&next, cmd, chord)?;
    check(&next, other, mine)?;
    *s = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_do_not_conflict_and_round_trip() {
        let s = Settings::default();
        for &cmd in ALL {
            let chord = cmd.binding(&s);
            assert_eq!(Chord::parse(&chord.label()), Some(chord));
            assert_eq!(check(&s, cmd, chord), Ok(()), "{cmd:?}");
        }
    }
    #[test]
    fn a_key_such_as_shift_can_be_a_shortcut_of_its_own() {
        let mut s = Settings::default();
        let keys = ["LeftShift", "RightAlt", "CapsLock", "Oem102", "PrintScreen"];
        for name in keys {
            let key = keyboard::spare_named(name).unwrap();
            for bits in [0, 1] {
                let chord = Chord(key, bits);
                bind(&mut s, Command::Retry, chord).unwrap();
                assert!(s.shortcuts["Retry"].ends_with(name));
                assert_eq!(Command::Retry.binding(&s), chord, "{name}");
                validate(&s).unwrap();
            }
        }
        let shift = Chord(keyboard::spare_named("LeftShift").unwrap(), 0);
        assert_eq!(shift.label(), "Left Shift");
        // Held, it counts as its own modifier for egui.
        let modifiers = Modifiers::SHIFT;
        let events = vec![Event::Key {
            key: shift.0,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }];
        let ctx = Context::default();
        let input = egui::RawInput {
            events,
            modifiers,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            assert!(ctx.input(|i| shift.once(i) && shift.held(i)));
            assert!(ctx.input_mut(|i| i.consume_key(i.modifiers, shift.0)));
        });
        // In a replay it is the speed, and it cannot also be a hit.
        assert_eq!(
            check(&s, Command::Hud, shift),
            Err(Clash::Never("set.keys.for_speed"))
        );
        s.keys = [160, 88];
        assert_eq!(
            check(&s, Command::Retry, shift),
            Err(Clash::Never("set.keys.for_hits"))
        );
    }
    #[test]
    fn keys_chosen_before_the_new_menu_commands_keep_working() {
        let mut s = Settings::default();
        s.shortcuts.insert("Options".into(), "C".into());
        s.shortcuts.insert("Exit".into(), "R".into());
        // Commands that no longer exist are ignored.
        s.shortcuts.insert("PlayAlt".into(), "L".into());
        assert_eq!(validate(&s), Ok(()));
        assert_eq!(Command::Options.binding(&s), Chord(Key::C, 0));
        assert_ne!(Command::Create.binding(&s), Chord(Key::C, 0));
        assert_ne!(Command::Continue.binding(&s), Chord(Key::R, 0));
        assert_eq!(Command::OpenLibrary.binding(&s), Chord(Key::L, 0));
    }
    #[test]
    fn contexts_overlap_only_on_shared_screens() {
        let mut s = Settings::default();
        let f2 = Command::Random.binding(&s);
        assert!(check(&s, Command::Mods, f2).is_err());
        assert!(check(&s, Command::Play, f2).is_ok());
        assert!(check(&s, Command::Pause, Chord(Key::X, 1)).is_err());
        assert!(check(&s, Command::Stats, Chord(Key::F4, 4)).is_err());
        assert!(check(&s, Command::Save, Chord(Key::ArrowUp, 2)).is_err());
        s.shortcuts.insert("Pause".into(), "Ctrl+U".into());
        let next: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(Command::Pause.binding(&next), Chord(Key::U, 1));
    }
    #[test]
    fn two_commands_swap_their_keys() {
        let mut s = Settings::default();
        let (mods, random) = (Command::Mods.binding(&s), Command::Random.binding(&s));
        let clash = bind(&mut s, Command::Mods, random);
        assert_eq!(clash, Err(Clash::Command(Command::Random, random)));
        swap(&mut s, Command::Mods, Command::Random, random).unwrap();
        assert_eq!(Command::Mods.binding(&s), random);
        assert_eq!(Command::Random.binding(&s), mods);
        assert_eq!(validate(&s), Ok(()));
        // Its usual key belongs to the other one for now.
        assert!(reset(&mut s, Command::Mods).is_err());
        swap(&mut s, Command::Mods, Command::Random, mods).unwrap();
        assert!(s.shortcuts.is_empty());
    }
}
