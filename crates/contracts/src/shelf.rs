//! How the library shows its beatmaps. Remembered per profile.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rows {
    #[default]
    Comfortable,
    Compact,
    Cards,
}
/// The difficulties of a beatmap on one line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spread {
    /// One mark each.
    #[default]
    Marks,
    /// The easiest and the hardest.
    Range,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Catalogue {
    #[default]
    Cards,
    List,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Details {
    /// In a column on the right.
    #[default]
    Side,
    /// Under the selected row.
    Under,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub rows: Rows,
    pub spread: Spread,
    pub catalogue: Catalogue,
    /// The difficulties of a collection under their beatmap.
    pub grouped: bool,
    pub details: Details,
}
