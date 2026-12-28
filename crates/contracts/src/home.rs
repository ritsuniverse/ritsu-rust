//! What the main menu shows besides its own buttons.
use crate::profiles::PlayConfig;

/// Where the music is between two beats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    /// Counted from the timing point. Negative before the first one.
    pub index: i64,
    /// From 0 on the beat to 1 on the next one.
    pub phase: f32,
    pub length_ms: f32,
    pub kiai: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// Accuracy in percent.
    Finished(f64),
    /// How far the player got, in percent of the map.
    Failed(u8),
    Left,
}

/// The most recent play of the profile, finished or not.
#[derive(Clone, Debug, PartialEq)]
pub struct LastPlay {
    /// Position of the difficulty in the open library.
    pub row: usize,
    pub config: PlayConfig,
    pub outcome: Outcome,
    pub unix_seconds: u64,
}

/// What to do with the last play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resume {
    Play,
    Reveal,
    Queue,
}
