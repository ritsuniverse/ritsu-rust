use rosu_map::section::general::GameMode;

use crate::{
    Difficulty, GameMods,
    any::CalculateError,
    model::{
        beatmap::Beatmap,
        mode::{ConvertError, IGameMode},
    },
};

pub use self::{
    attributes::{ManiaDifficultyAttributes, ManiaPerformanceAttributes},
    difficulty::gradual::ManiaGradualDifficulty,
    performance::{InspectManiaPerformance, ManiaPerformance, gradual::ManiaGradualPerformance},
    score_state::{ManiaHitResults, ManiaScoreState},
    strains::ManiaStrains,
};

mod attributes;
mod convert;
mod difficulty;
mod object;
mod performance;
mod score_state;
mod strains;

/// Marker type for [`GameMode::Mania`].
///
/// [`GameMode::Mania`]: rosu_map::section::general::GameMode::Mania
pub struct Mania;

impl Mania {
    /// Ritsu: expose the same columns and end times used by the difficulty calculator.
    /// The caller supplies an already converted mania map.
    pub fn notes(map: &Beatmap) -> impl Iterator<Item = (f64, f64, usize)> + '_ {
        let mut params = object::ObjectParams::new(map);
        let columns = map.cs.round_ties_even().max(1.0);

        map.hit_objects.iter().map(move |h| {
            let note = object::ManiaObject::new(h, columns, &mut params);

            (note.start_time, note.end_time, note.column)
        })
    }

    pub(crate) fn convert(map: &mut Beatmap, mods: &GameMods) {
        debug_assert!(!map.is_convert && map.mode == GameMode::Osu);
        convert::convert(map, mods);
    }
}

impl IGameMode for Mania {
    type DifficultyAttributes = ManiaDifficultyAttributes;
    type Strains = ManiaStrains;
    type Performance<'map> = ManiaPerformance<'map>;
    type HitResults = ManiaHitResults;
    type GradualDifficulty = ManiaGradualDifficulty;
    type GradualPerformance = ManiaGradualPerformance;

    fn difficulty(
        difficulty: &Difficulty,
        map: &Beatmap,
    ) -> Result<Self::DifficultyAttributes, ConvertError> {
        difficulty::difficulty(difficulty, map)
    }

    fn checked_difficulty(
        difficulty: &Difficulty,
        map: &Beatmap,
    ) -> Result<Self::DifficultyAttributes, CalculateError> {
        difficulty::checked_difficulty(difficulty, map)
    }

    fn strains(difficulty: &Difficulty, map: &Beatmap) -> Result<Self::Strains, ConvertError> {
        strains::strains(difficulty, map)
    }

    fn performance(map: &Beatmap) -> Self::Performance<'_> {
        ManiaPerformance::new(map)
    }

    fn gradual_difficulty(
        difficulty: Difficulty,
        map: &Beatmap,
    ) -> Result<Self::GradualDifficulty, ConvertError> {
        ManiaGradualDifficulty::new(difficulty, map)
    }

    fn gradual_performance(
        difficulty: Difficulty,
        map: &Beatmap,
    ) -> Result<Self::GradualPerformance, ConvertError> {
        ManiaGradualPerformance::new(difficulty, map)
    }
}
