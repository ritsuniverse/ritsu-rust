//! Changes apply at once. This decides when they are handed over: once the
//! pointer is up and no text is being typed, never at each step of a slider.
use ritsu_contracts::Settings;

/// Seconds without a change before it is saved.
const REST: f64 = 0.25;

#[derive(Default)]
pub(super) struct Keep {
    /// What the game had with the last frame.
    seen: Option<Settings>,
    /// Handed over, and maybe refused: not asked twice.
    sent: Option<Settings>,
    last: Option<Settings>,
    at: f64,
    /// Another profile: its settings replace these.
    pub fresh: bool,
}

impl Keep {
    /// The game's settings may change from elsewhere: a volume, another profile.
    pub fn follow(&mut self, current: &Settings, now: &mut Settings) {
        if let Some(seen) = self.seen.as_ref().filter(|seen| *seen != current) {
            let mine = self.sent.as_ref() == Some(current);
            let pending = now != seen && self.sent.as_ref() != Some(now);
            if !mine && (!pending || self.fresh) {
                now.clone_from(current);
            }
            self.fresh = false;
        }
        if self.seen.as_ref() != Some(current) {
            self.seen = Some(current.clone());
        }
    }

    /// What is left to save. A chat that cannot be joined stays out of it.
    fn due(&self, current: &Settings, now: &Settings) -> Option<Settings> {
        if now == current {
            return None;
        }
        let mut next = now.clone();
        if next.twitch.validate().is_err() {
            next.twitch = current.twitch.clone();
        }
        (next != *current && self.sent.as_ref() != Some(&next)).then_some(next)
    }
    pub fn pending(&self, current: &Settings, now: &Settings) -> bool {
        self.due(current, now).is_some()
    }

    /// `quiet` says nothing is held or typed, `at_once` that it cannot wait.
    pub fn save(
        &mut self,
        current: &Settings,
        now: &Settings,
        time: f64,
        quiet: bool,
        at_once: bool,
    ) -> Option<Settings> {
        if self.last.as_ref() != Some(now) {
            self.last = Some(now.clone());
            self.at = time;
        }
        let ready = at_once || quiet && time - self.at >= REST;
        let next = self.due(current, now).filter(|_| ready)?;
        self.sent = Some(next.clone());
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(edit: impl FnOnce(&mut Settings)) -> Settings {
        let mut settings = Settings::default();
        edit(&mut settings);
        settings
    }

    #[test]
    fn a_change_waits_for_the_hand_then_is_asked_once() {
        let current = Settings::default();
        let next = with(|s| s.dim = 0.3);
        let mut keep = Keep::default();
        assert_eq!(keep.save(&current, &next, 1., true, false), None);
        assert_eq!(keep.save(&current, &next, 2., false, false), None, "held");
        let saved = keep.save(&current, &next, 2., true, false);
        assert_eq!(saved.as_ref(), Some(&next));
        // Refused: the game still has the old ones.
        assert_eq!(keep.save(&current, &next, 9., true, true), None);
        let other = with(|s| s.dim = 0.4);
        assert!(keep.save(&current, &other, 9., true, true).is_some());
    }

    #[test]
    fn a_chat_without_a_channel_does_not_hold_back_the_rest() {
        let current = Settings::default();
        let mut next = with(|s| s.twitch.enabled = true);
        let mut keep = Keep::default();
        assert!(!keep.pending(&current, &next));
        next.trail = !current.trail;
        let saved = keep.save(&current, &next, 0., true, true).unwrap();
        assert_eq!(saved.trail, next.trail);
        assert!(!saved.twitch.enabled);
    }

    #[test]
    fn another_profile_replaces_everything_but_a_volume_does_not() {
        let mut keep = Keep::default();
        let old = Settings::default();
        let mut now = old.clone();
        keep.follow(&old, &mut now);
        now.dim = 0.3;
        let louder = with(|s| s.master = 0.2);
        keep.follow(&louder, &mut now);
        assert_eq!(now.dim, 0.3);
        keep.fresh = true;
        let other = with(|s| s.dim = 0.9);
        keep.follow(&other, &mut now);
        assert_eq!(now, other);
    }
}
