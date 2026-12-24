use std::{cmp, pin::Pin};

use rosu_map::section::general::GameMode;
use skills::{flashlight::Flashlight, strain::difficulty_to_performance};

use crate::{
    Beatmap,
    any::{
        CalculateError,
        difficulty::{Difficulty, skills::StrainSkill},
    },
    model::{beatmap::BeatmapAttributes, mode::ConvertError, mods::GameMods},
    osu::{
        convert::{convert_objects, prepare_map},
        difficulty::{
            object::OsuDifficultyObject, rating::OsuRatingCalculator, scaling_factor::ScalingFactor,
        },
        legacy_score_simulator::OsuLegacyScoreSimulator,
        object::OsuObject,
        performance::PERFORMANCE_BASE_MULTIPLIER,
        utils::legacy_score::NestedScorePerObject,
    },
};

use self::skills::OsuSkills;

use super::attributes::OsuDifficultyAttributes;

mod evaluators;
pub mod gradual;
pub mod grid;
mod object;
pub mod rating;
pub mod scaling_factor;
pub mod skills;

const HD_FADE_IN_DURATION_MULTIPLIER: f64 = 0.4;
const HD_FADE_OUT_DURATION_MULTIPLIER: f64 = 0.3;

pub fn difficulty(
    difficulty: &Difficulty,
    map: &Beatmap,
) -> Result<OsuDifficultyAttributes, ConvertError> {
    let map = prepare_map(difficulty, map)?;

    Ok(calculate_difficulty(difficulty, &map))
}

pub fn checked_difficulty(
    difficulty: &Difficulty,
    map: &Beatmap,
) -> Result<OsuDifficultyAttributes, CalculateError> {
    let map = prepare_map(difficulty, map)?;
    map.check_suspicion()?;

    Ok(calculate_difficulty(difficulty, &map))
}

fn calculate_difficulty(difficulty: &Difficulty, map: &Beatmap) -> OsuDifficultyAttributes {
    debug_assert_eq!(map.mode, GameMode::Osu);

    let DifficultyValues {
        osu_objects,
        skills,
        mut attrs,
    } = DifficultyValues::calculate(difficulty, map);

    let mods = difficulty.get_mods();
    let passed_objects = difficulty.get_passed_objects();

    DifficultyValues::eval(&mut attrs, mods, &skills);

    let mut simulator = OsuLegacyScoreSimulator::new(&osu_objects, map, passed_objects);

    let score_attrs = simulator.simulate();
    attrs.maximum_legacy_combo_score = score_attrs.combo_score as f64;

    let map_attrs = map.attributes().difficulty(difficulty).build();

    attrs.legacy_score_base_multiplier = f64::from(OsuLegacyScoreSimulator::score_multiplier(
        map,
        &map_attrs,
        passed_objects,
    ));

    let slider_nested_score_per_object =
        NestedScorePerObject::calculate(&osu_objects, passed_objects);
    attrs.nested_score_per_object = slider_nested_score_per_object;

    attrs
}

pub struct OsuDifficultySetup {
    scaling_factor: ScalingFactor,
    map_attrs: BeatmapAttributes,
    attrs: OsuDifficultyAttributes,
    time_preempt: f64,
}

impl OsuDifficultySetup {
    pub fn new(difficulty: &Difficulty, map: &Beatmap) -> Self {
        let map_attrs = map.attributes().difficulty(difficulty).build();
        let hit_windows = map_attrs.hit_windows();
        let scaling_factor = ScalingFactor::new(map_attrs.cs());

        let attrs = OsuDifficultyAttributes {
            ar: map_attrs.apply_clock_rate().ar,
            hp: f64::from(map_attrs.hp()),
            great_hit_window: hit_windows.od_great.unwrap_or(0.0),
            ok_hit_window: hit_windows.od_ok.unwrap_or(0.0),
            meh_hit_window: hit_windows.od_meh.unwrap_or(0.0),
            ..Default::default()
        };

        // OsuHitObject truncates the difficulty range before applying clock rate.
        let ar = f64::from(map_attrs.ar());
        let delta = if ar > 5.0 { -750.0 } else { -600.0 };
        let time_preempt = (1200.0 + delta * ((ar - 5.0) / 5.0)).trunc().max(1.0);

        Self {
            scaling_factor,
            map_attrs,
            attrs,
            time_preempt,
        }
    }
}

pub struct DifficultyValues {
    pub osu_objects: Box<[OsuObject]>,
    pub skills: OsuSkills,
    pub attrs: OsuDifficultyAttributes,
}

struct Motion {
    aim: f64,
    speed: f64,
}

impl DifficultyValues {
    pub fn calculate(difficulty: &Difficulty, map: &Beatmap) -> Self {
        let mods = difficulty.get_mods();
        let take = difficulty.get_passed_objects();

        let OsuDifficultySetup {
            scaling_factor,
            map_attrs,
            mut attrs,
            time_preempt,
        } = OsuDifficultySetup::new(difficulty, map);

        let mut osu_objects = convert_objects(
            map,
            &scaling_factor,
            mods.reflection(),
            time_preempt,
            take,
            &mut attrs,
        );

        let osu_object_iter = osu_objects.iter_mut().map(Pin::new);

        let diff_objects =
            Self::create_difficulty_objects(difficulty, &scaling_factor, osu_object_iter);

        let great_hit_window = map_attrs.hit_windows().od_great.unwrap_or(0.0);

        let mut skills = OsuSkills::new(
            mods,
            &scaling_factor,
            great_hit_window,
            time_preempt,
            difficulty.get_clock_rate(),
        );

        // The first hit object has no difficulty object
        let take_diff_objects = cmp::min(map.hit_objects.len(), take).saturating_sub(1);

        for hit_object in diff_objects.iter().take(take_diff_objects) {
            skills.process(hit_object, &diff_objects);
        }

        Self {
            osu_objects,
            skills,
            attrs,
        }
    }

    /// Process the difficulty values and store the results in `attrs`.
    pub fn eval(attrs: &mut OsuDifficultyAttributes, mods: &GameMods, skills: &OsuSkills) {
        let motion = Self::eval_motion(attrs, skills);
        Self::eval_rating(
            attrs,
            mods,
            &motion,
            skills.reading.evaluate(),
            &skills.flashlight,
        );
    }

    fn eval_motion(attrs: &mut OsuDifficultyAttributes, skills: &OsuSkills) -> Motion {
        let OsuSkills {
            aim,
            aim_no_sliders,
            speed,
            ..
        } = skills;

        let (aim_value, aim_strains, _) = aim.evaluate();
        let (no_sliders, no_slider_strains, slider_count) = aim_no_sliders.evaluate();
        let (speed_value, speed_strains, speed_sliders) = speed.evaluate();
        attrs.aim_difficult_slider_count = aim.get_difficult_sliders();
        attrs.slider_factor = if aim_value > 0. {
            OsuRatingCalculator::calculate_difficulty_rating(no_sliders)
                / OsuRatingCalculator::calculate_difficulty_rating(aim_value)
        } else {
            1.
        };
        attrs.aim_top_weighted_slider_factor =
            slider_count / (no_slider_strains - slider_count).max(1.);
        attrs.speed_top_weighted_slider_factor =
            speed_sliders / (speed_strains - speed_sliders).max(1.);
        attrs.aim_difficult_strain_count = aim_strains;
        attrs.speed_difficult_strain_count = speed_strains;
        attrs.speed_note_count = speed.relevant_note_count();
        Motion {
            aim: aim_value,
            speed: speed_value,
        }
    }

    fn eval_rating(
        attrs: &mut OsuDifficultyAttributes,
        mods: &GameMods,
        motion: &Motion,
        reading: (f64, f64),
        flashlight: &Flashlight,
    ) {
        let calc = OsuRatingCalculator::new(attrs.n_objects(), attrs.od());
        attrs.aim = calc.compute_aim_rating(motion.aim);
        attrs.speed = OsuRatingCalculator::calculate_difficulty_rating(motion.speed);
        attrs.reading = calc.compute_reading_rating(reading.0);
        attrs.reading_difficult_note_count = reading.1;
        attrs.flashlight = if mods.fl() {
            calc.compute_flashlight_rating(flashlight.cloned_difficulty_value())
        } else {
            0.
        };
        let cognition = sum_cognition_difficulty(
            difficulty_to_performance(attrs.reading),
            Flashlight::difficulty_to_performance(attrs.flashlight),
        );
        let base = (difficulty_to_performance(attrs.aim).powf(1.1)
            + difficulty_to_performance(attrs.speed).powf(1.1)
            + cognition.powf(1.1))
        .powf(1. / 1.1);
        attrs.stars = (base * PERFORMANCE_BASE_MULTIPLIER).cbrt();
    }

    pub fn create_difficulty_objects<'a>(
        difficulty: &Difficulty,
        scaling_factor: &ScalingFactor,
        osu_objects: impl ExactSizeIterator<Item = Pin<&'a mut OsuObject>>,
    ) -> Vec<OsuDifficultyObject<'a>> {
        Self::create_from_refs(
            difficulty,
            scaling_factor,
            osu_objects.map(|o| o.into_ref().get_ref()),
        )
    }

    fn create_from_refs<'a>(
        difficulty: &Difficulty,
        scaling_factor: &ScalingFactor,
        mut osu_objects_iter: impl ExactSizeIterator<Item = &'a OsuObject>,
    ) -> Vec<OsuDifficultyObject<'a>> {
        let take = difficulty.get_passed_objects();
        let clock_rate = difficulty.get_clock_rate();

        let Some(mut last) = osu_objects_iter.next().filter(|_| take > 0) else {
            return Vec::new();
        };

        let mut diff_objects = Vec::with_capacity(osu_objects_iter.len());

        for (idx, h) in osu_objects_iter.enumerate() {
            let last_diff = if idx > 0 {
                diff_objects.get(idx - 1)
            } else {
                None
            };

            let last_last_diff = if idx > 1 {
                diff_objects.get(idx - 2)
            } else {
                None
            };

            let diff_object = OsuDifficultyObject::new(
                h,
                last,
                last_diff,
                last_last_diff,
                clock_rate,
                idx,
                scaling_factor,
            );

            last = h;

            diff_objects.push(diff_object);
        }

        diff_objects
    }
}

pub(crate) fn sum_cognition_difficulty(reading: f64, flashlight: f64) -> f64 {
    if reading <= 0. {
        return flashlight;
    }
    if flashlight <= 0. {
        return reading;
    }
    let weighted = flashlight * (flashlight / reading).clamp(0.25, 1.);
    (reading.powf(1.1) + weighted.powf(1.1)).powf(1. / 1.1)
}
