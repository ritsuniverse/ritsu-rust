//! How the short visits of the screens are shown.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    /// One thing at a time, the screen waits.
    #[default]
    Steps,
    /// The whole screen annotated at once, any key closes it.
    All,
    /// Nothing waits: each step asks for a gesture and goes on once it is done.
    Try,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guides {
    /// Each new screen shows its guide once.
    pub open: bool,
    pub style: Style,
}
impl Default for Guides {
    fn default() -> Self {
        Self {
            open: true,
            style: Style::default(),
        }
    }
}
