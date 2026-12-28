//! The four volumes of the game, in the order they are shown.
use crate::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meter {
    Master,
    Music,
    Effects,
    Hitsounds,
}
impl Meter {
    pub const ALL: [Self; 4] = [Self::Master, Self::Music, Self::Effects, Self::Hitsounds];
}

/// Which meters are muted, by their place in [`Meter::ALL`]. Never saved:
/// the game starts with its sound.
pub type Mutes = [bool; 4];

impl Settings {
    pub fn volume(&self, meter: Meter) -> f32 {
        match meter {
            Meter::Master => self.master,
            Meter::Music => self.music,
            Meter::Effects => self.effects,
            Meter::Hitsounds => self.hitsound_volume,
        }
    }
    pub fn volume_mut(&mut self, meter: Meter) -> &mut f32 {
        match meter {
            Meter::Master => &mut self.master,
            Meter::Music => &mut self.music,
            Meter::Effects => &mut self.effects,
            Meter::Hitsounds => &mut self.hitsound_volume,
        }
    }
}
