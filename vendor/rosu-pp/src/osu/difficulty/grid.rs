//! Ritsu's osu!standard batch API. All shared state lives for a single call.
use std::collections::BTreeMap;

use rosu_mods::GameModsLegacy as Legacy;

use super::{
    Beatmap, CalculateError, Difficulty, DifficultyValues, NestedScorePerObject,
    OsuDifficultyAttributes, OsuDifficultyObject, OsuDifficultySetup, OsuLegacyScoreSimulator,
    OsuSkills, StrainSkill, convert_objects, prepare_map,
};

// All other bits (especially HR, EZ, and AP) partition the playable map.
const SHARED: u32 = Legacy::Hidden.bits()
    | Legacy::Flashlight.bits()
    | Legacy::DoubleTime.bits()
    | Legacy::Nightcore.bits()
    | Legacy::HalfTime.bits();

/// Calculate full-map standard attributes in input order for legacy mod bits
/// and explicit clock rates. Repeated entries are allowed.
///
/// # Errors
/// Returns the same mode conversion or suspicion errors as checked standard difficulty.
pub fn checked_difficulty_grid(
    map: &Beatmap,
    variants: &[(u32, f64)],
) -> Result<Vec<OsuDifficultyAttributes>, CalculateError> {
    let Some(&(bits, rate)) = variants.first() else {
        return Ok(Vec::new());
    };
    let map = prepare_map(&Difficulty::new().mods(bits).clock_rate(rate), map)?;
    map.check_suspicion()?;

    let mut groups = BTreeMap::new();
    for (index, &(bits, rate)) in variants.iter().enumerate() {
        let difficulty = Difficulty::new().mods(bits).clock_rate(rate);
        // Keep the exact preempt value in the key: it sets the stack threshold.
        let setup = OsuDifficultySetup::new(&difficulty, &map);
        let geometry = (bits & !SHARED, setup.time_preempt.to_bits());
        let rates = groups.entry(geometry).or_insert_with(BTreeMap::new);
        rates
            .entry(difficulty.get_clock_rate().to_bits())
            .or_insert_with(Vec::new)
            .push((index, difficulty, setup));
    }

    let mut result = vec![OsuDifficultyAttributes::default(); variants.len()];
    for rates in groups.values() {
        let Some((_, first, setup)) = rates.values().flatten().next() else {
            continue;
        };
        let mut shared = setup.attrs.clone();
        let take = first.get_passed_objects();
        let objects = convert_objects(
            &map,
            &setup.scaling_factor,
            first.get_mods().reflection(),
            setup.time_preempt,
            take,
            &mut shared,
        );

        shared.maximum_legacy_combo_score = OsuLegacyScoreSimulator::new(&objects, &map, take)
            .simulate()
            .combo_score as f64;
        shared.nested_score_per_object = NestedScorePerObject::calculate(&objects, take);
        shared.legacy_score_base_multiplier = f64::from(OsuLegacyScoreSimulator::score_multiplier(
            &map,
            &setup.map_attrs,
            take,
        ));

        let mut diff =
            DifficultyValues::create_from_refs(first, &setup.scaling_factor, objects.iter());

        for (rate_idx, entries) in rates.values().enumerate() {
            let (_, base, setup) = &entries[0];
            if rate_idx > 0 {
                retime(&mut diff, &objects, base.get_clock_rate());
            }
            shared.ar = setup.attrs.ar;
            shared.great_hit_window = setup.attrs.great_hit_window;
            shared.ok_hit_window = setup.attrs.ok_hit_window;
            shared.meh_hit_window = setup.attrs.meh_hit_window;

            let skills_for = |difficulty: &Difficulty| {
                OsuSkills::new(
                    difficulty.get_mods(),
                    &setup.scaling_factor,
                    setup.attrs.great_hit_window,
                    setup.time_preempt,
                    difficulty.get_clock_rate(),
                )
            };
            let mut skills = skills_for(base);
            for object in &diff {
                skills.process_motion(object, &diff);
            }
            let motion = DifficultyValues::eval_motion(&mut shared, &skills);

            // Objects at the same rate share density. Reading itself still depends on HD.
            let mut visibility = vec![super::evaluators::Visibility::default(); diff.len()];
            let mut reading = [None; 2];
            // Hidden changes opacity. Never carry the Flashlight strain from
            // one visibility configuration to the next.
            for (index, difficulty, _) in entries {
                let mods = difficulty.get_mods();
                let mut variant = skills_for(difficulty);
                let read = *reading[usize::from(mods.hd())].get_or_insert_with(|| {
                    for object in &diff {
                        variant
                            .reading
                            .process_shared(object, &diff, &mut visibility);
                    }
                    variant.reading.evaluate()
                });
                let mut flashlight = variant.flashlight;
                if mods.fl() {
                    for object in &diff {
                        flashlight.process(object, &diff);
                    }
                }
                let attrs = &mut result[*index];
                attrs.clone_from(&shared);
                DifficultyValues::eval_rating(attrs, mods, &motion, read, &flashlight);
            }
        }
    }

    Ok(result)
}

fn retime(diff: &mut [OsuDifficultyObject<'_>], objects: &[super::OsuObject], rate: f64) {
    for (idx, last) in objects.iter().take(diff.len()).enumerate() {
        let (prior, current) = diff.split_at_mut(idx);
        current[0].set_timing(last, prior.last(), rate);
    }
}
