//! Settings for local beatmap variants. Numeric enums follow the osu! mod declaration order.
use crate::{
    advanced::{Setting, Spec},
    profiles::PlayConfig,
};
pub(crate) const fn parameter(
    key: &'static str,
    label: &'static str,
    min: f64,
    max: f64,
    step: f64,
    default: f64,
) -> Setting {
    Setting {
        key,
        label,
        min,
        max,
        step,
        default,
    }
}
const EXCLUSIVE: &[&str] = &["CG", "TP", "NL", "RD", "RDV2", "MR", "SA", "SOT"];
pub const ALL: &[Spec] = &[
    Spec {
        code: "TP",
        name: "Target Practice",
        description: "Aim once per beat. A miss ends the run.",
        settings: &[parameter("metronome", "Metronome ticks", 0., 1., 1., 1.)],
        conflicts: &[
            "AD", "TC", "GR", "DF", "SI", "DCY", "CG", "NL", "RD", "RDV2", "DA", "SO", "ST", "SD",
            "PF", "NF", "DP", "SA", "SOT", "CN",
        ],
    },
    Spec {
        code: "CG",
        name: "Circle Generation",
        description: "Replace the map with square patterns on the beat.",
        settings: &[
            parameter("Divisor", "Beat divisor", 1., 16., 1., 2.),
            parameter("Distance", "Square side", 1., 200., 1., 50.),
            parameter("BreakDistance", "Shift after break", 1., 200., 1., 50.),
            parameter("Break", "Include breaks", 0., 1., 1., 0.),
            parameter("BreakInterval", "Circles per run", 1., 500., 1., 100.),
            parameter("BreakObjects", "Break length in circles", 1., 100., 1., 25.),
            parameter("FullMap", "Full map", 0., 1., 1., 1.),
            parameter("Offset", "Skip initial circles", 0., 5000., 1., 0.),
            parameter("Count", "Circle count (0 unlimited)", 0., 5000., 1., 0.),
            parameter("Increasing", "Increase run length from 3", 0., 1., 1., 0.),
            parameter("Kickslider", "Fill breaks with sliders", 0., 1., 1., 0.),
        ],
        conflicts: &["HR"],
    },
    Spec {
        code: "RD",
        name: "Random",
        description: "Change angles and flow on the beat with a replayable local seed.",
        settings: &[parameter(
            "AngleSharpness",
            "Angle sharpness",
            1.,
            10.,
            0.1,
            7.,
        )],
        conflicts: &["TP", "RDV2"],
    },
    Spec {
        code: "DA",
        name: "Difficulty Adjust",
        description: "Override difficulty. Negative values keep the map setting.",
        settings: &[
            parameter("CS", "Circle size", -1., 10., 0.1, -1.),
            parameter("AR", "Approach rate", -1., 10., 0.1, -1.),
            parameter("OD", "Overall difficulty", -1., 10., 0.1, -1.),
            parameter("HP", "Drain rate", -1., 10., 0.1, -1.),
        ],
        conflicts: &["EZ", "HR", "TP"],
    },
    Spec {
        code: "MR",
        name: "Mirror",
        description: "Flip objects on the chosen axes.",
        settings: &[parameter(
            "Reflection",
            "0 Horizontal, 1 Vertical, 2 Both",
            0.,
            2.,
            1.,
            0.,
        )],
        conflicts: &[],
    },
    Spec {
        code: "HST",
        name: "Streamline",
        description: "Thin out long streams.",
        settings: &[parameter(
            "MinimumStreamLength",
            "Minimum run (0 auto)",
            0.,
            64.,
            1.,
            0.,
        )],
        conflicts: EXCLUSIVE,
    },
    Spec {
        code: "RSL",
        name: "Reversed Sliders",
        description: "Reverse non-repeating sliders.",
        settings: &[],
        conflicts: EXCLUSIVE,
    },
    Spec {
        code: "NL",
        name: "No Sliding",
        description: "Turn sliders into circles.",
        settings: &[
            parameter(
                "Target",
                "0 All, 1 Short, 2 Long, 3 Repeats",
                0.,
                3.,
                1.,
                0.,
            ),
            parameter(
                "Conversion",
                "0 Stream, 1 Head, 2 Head and tail",
                0.,
                2.,
                1.,
                0.,
            ),
            parameter(
                "ShortSliderThreshold",
                "Short slider threshold (ms)",
                50.,
                5000.,
                10.,
                400.,
            ),
            parameter("BeatDivisor", "Beat divisor", 1., 8., 1., 4.),
            parameter(
                "DeathstreamsSlowingDown",
                "Slow down long streams",
                0.,
                1.,
                1.,
                1.,
            ),
            parameter(
                "FastPartsSlowingDown",
                "Slow down fast parts",
                0.,
                1.,
                1.,
                1.,
            ),
        ],
        conflicts: &["TP", "ST"],
    },
    Spec {
        code: "SA",
        name: "Spacing Adjust",
        description: "Adjust spacing and cap large jumps.",
        settings: &[
            parameter("ObjectSpacing", "Object spacing", 0.01, 3., 0.01, 1.),
            parameter(
                "MaximumJumpDistance",
                "Maximum jump (0 off)",
                0.,
                640.,
                1.,
                0.,
            ),
        ],
        conflicts: &["SOT"],
    },
    Spec {
        code: "SOT",
        name: "Spacing Overtime",
        description: "Change spacing throughout the map.",
        settings: &[
            parameter("StartSpacing", "Starting spacing", 0.1, 3., 0.01, 1.),
            parameter("EndSpacing", "Ending spacing", 0.1, 3., 0.01, 2.),
        ],
        conflicts: &["SA"],
    },
    Spec {
        code: "RDV2",
        name: "Random V2",
        description: "Rearrange jumps and streams with a replayable local seed.",
        settings: &[
            parameter("AimDistanceMultiplier", "Jump spacing", 0.1, 10., 0.01, 1.),
            parameter(
                "StreamDistanceMultiplier",
                "Stream spacing",
                0.1,
                10.,
                0.01,
                1.,
            ),
            parameter("Divisor", "Beat divisor", 1., 16., 1., 2.),
            parameter("RemoveStacks", "Remove stacks", 0., 1., 1., 0.),
            parameter("AngleSharpness", "Jump sharpness", 1., 10., 0.1, 7.),
            parameter("StreamAngleSharpness", "Stream sharpness", 1., 10., 0.1, 7.),
        ],
        conflicts: &["TP", "RD"],
    },
];
pub fn validate(config: &PlayConfig) -> Result<(), String> {
    if config.active("TP") && config.seed.is_none() {
        return Err("Target Practice requires a seed".into());
    }
    if config.active("RD") && config.seed.is_none() {
        return Err("Random requires a seed".into());
    }
    if config.active("RDV2") && config.seed.is_none() {
        return Err("Random V2 requires a seed".into());
    }
    Ok(())
}
