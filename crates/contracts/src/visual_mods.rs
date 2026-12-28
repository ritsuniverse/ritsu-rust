//! Standard visual mods from Ritsu and osu! (ppy Pty Ltd, MIT).
use crate::advanced::{Setting, Spec};

use crate::{profiles::PlayConfig, variants::parameter as p, Kind, Object};
pub const HIDDEN: Spec = Spec {
    code: "HD",
    name: "Hidden",
    description: "Hide approach circles and fade objects",
    settings: &[p(
        "only_fade_approach_circles",
        "Keep circles and sliders visible",
        0.,
        1.,
        1.,
        0.,
    )],
    conflicts: &[],
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flick {
    pub direction: [f32; 2],
    pub rejected_at: Option<f64>,
}
pub const ALL: &[Spec] = &[
    Spec {
        code: "DFK",
        name: "Directional Flicks",
        description: "Flick along the arrow as you tap. Experimental.",
        settings: &[],
        conflicts: &[
            "CG", "TP", "NL", "RD", "RDV2", "MR", "SA", "SOT", "AT", "CN", "AP", "RX", "DCY",
        ],
    },
    Spec {
        code: "BU",
        name: "Bubbles",
        description: "Judgements leave expanding bubbles on the field",
        settings: &[],
        conflicts: &["BR", "MG", "RP"],
    },
    Spec {
        code: "BR",
        name: "Barrel Roll",
        description: "Rotate the playfield around its centre",
        settings: &[
            p("spin_speed", "Roll speed (rpm)", 0.02, 12., 0.01, 0.5),
            p(
                "direction",
                "0 Clockwise, 1 Counterclockwise",
                0.,
                1.,
                1.,
                0.,
            ),
        ],
        conflicts: &["BU", "MG", "RP"],
    },
    Spec {
        code: "FR",
        name: "Freeze Frame",
        description: "Reveal each combo all at once",
        settings: &[],
        conflicts: &["AD", "TR", "DP", "HD"],
    },
    Spec {
        code: "SY",
        name: "Synesthesia",
        description: "Colour notes by their beat subdivision",
        settings: &[],
        conflicts: &[],
    },
    Spec {
        code: "ME",
        name: "Metronome",
        description: "Play a beat at the selected subdivision",
        settings: &[p("tempo_scale", "Tempo scale", 1., 16., 1., 4.)],
        conflicts: &[],
    },
    Spec {
        code: "MU",
        name: "Muted",
        description: "Adjust music volume with combo",
        settings: &[
            p("inverse_muting", "Inverse muting", 0., 1., 1., 0.),
            p("enable_metronome", "Enable metronome", 0., 1., 1., 1.),
            p("mute_combo_count", "Mute at combo", 0., 500., 1., 100.),
            p("affects_hit_sounds", "Affects hit sounds", 0., 1., 1., 1.),
        ],
        conflicts: &[],
    },
    Spec {
        code: "AD",
        name: "Approach Different",
        description: "Change the motion of approach circles",
        settings: &[
            p("scale", "Starting scale", 1.5, 10., 0.1, 4.),
            p(
                "style",
                "0 Linear, 1 Gravity, 2–3 In/out, 4–6 In, 7–9 Out",
                0.,
                9.,
                1.,
                1.,
            ),
        ],
        conflicts: &["HD", "SI", "GR", "DF"],
    },
    Spec {
        code: "SI",
        name: "Spin In",
        description: "Circles spin into place without approach rings",
        settings: &[],
        conflicts: &["HD", "TC", "GR", "DF"],
    },
    Spec {
        code: "WG",
        name: "Wiggle",
        description: "Objects shake throughout their lifetime",
        settings: &[p("strength", "Strength", 0.1, 2., 0.1, 1.)],
        conflicts: &["AT", "CN", "AP"],
    },
    Spec {
        code: "TR",
        name: "Transform",
        description: "Objects fly in from rotating directions",
        settings: &[],
        conflicts: &["WG"],
    },
    Spec {
        code: "BM",
        name: "Bloom",
        description: "Grow the cursor with combo",
        settings: &[
            p(
                "max_size_combo_count",
                "Full size at combo",
                5.,
                100.,
                1.,
                50.,
            ),
            p("max_cursor_size", "Maximum size", 5., 15., 0.1, 10.),
        ],
        conflicts: &["FL", "NS"],
    },
    Spec {
        code: "DP",
        name: "Depth",
        description: "Objects advance toward the player",
        settings: &[
            p("max_depth", "Depth", 50., 200., 10., 100.),
            p(
                "show_approach_circles",
                "Show approach circles",
                0.,
                1.,
                1.,
                1.,
            ),
        ],
        conflicts: &["HD", "TC", "SI", "GR", "DF", "TR", "WG", "AT", "CN", "AP"],
    },
    Spec {
        code: "MG",
        name: "Magnetised",
        description: "Attract objects towards your cursor",
        settings: &[p("attraction_strength", "Attraction", 0.05, 1., 0.05, 0.5)],
        conflicts: &["WG", "TR", "DP", "AP", "RX", "AT", "CN", "RP"],
    },
    Spec {
        code: "RP",
        name: "Repel",
        description: "Push objects away from your cursor",
        settings: &[p("repulsion_strength", "Repulsion", 0.05, 1., 0.05, 0.5)],
        conflicts: &["WG", "TR", "DP", "AP", "AT", "CN", "MG"],
    },
    Spec {
        code: "DCY",
        name: "Decoy Circles",
        description: "Avoid the fake circles",
        settings: &[
            p(
                "interval_beats",
                "Minimum interval (beats)",
                2.,
                32.,
                1.,
                8.,
            ),
            p(
                "minimum_note_spacing",
                "Note spacing (beats)",
                0.25,
                1.,
                0.25,
                0.5,
            ),
            p("style", "0 Colour, 1 Grayscale", 0., 1., 1., 0.),
            p("number", "Number (-1 cross)", -1., 99., 1., -1.),
        ],
        conflicts: &[
            "CG", "NL", "RD", "RDV2", "MR", "SA", "SOT", "RX", "CL", "MG", "RP", "DP", "WG", "TR",
        ],
    },
    Spec {
        code: "BL",
        name: "Blinds",
        description: "Close the blinds as your health increases",
        settings: &[],
        conflicts: &["FL"],
    },
    Spec {
        code: "HFR",
        name: "One Eye",
        description: "Halve the final approach rate",
        settings: &[],
        conflicts: &[],
    },
    Spec {
        code: "NS",
        name: "No Scope",
        description: "Fade the cursor as your combo increases",
        settings: &[Setting {
            key: "hidden_combo_count",
            label: "Hidden at combo",
            min: 0.,
            max: 50.,
            step: 1.,
            default: 10.,
        }],
        conflicts: &[],
    },
];

pub fn slider_position(o: &Object, time: f64) -> [f32; 2] {
    let Kind::Slider { path, repeats, .. } = &o.kind else {
        return o.pos;
    };
    let traversal = ((time - o.start) / (o.end - o.start)).clamp(0., 1.) * *repeats as f64;
    let pct = 1. - (traversal % 2. - 1.).abs();
    let n = pct * (path.len() - 1) as f64;
    let a = path[n as usize];
    let b = path[n.ceil() as usize];
    [
        a[0] + (b[0] - a[0]) * n.fract() as f32,
        a[1] + (b[1] - a[1]) * n.fract() as f32,
    ]
}
/// Map-time projection shared by drawing, hit testing and slider tracking.
/// Cursor attraction uses the current sample over the elapsed approach time,
/// avoiding dependence on display refresh rate or replay frame interpolation.
#[derive(Clone, Copy, Debug)]
pub struct Projection {
    pub offset: [f32; 2],
    pub scale: f32,
}
impl Projection {
    pub fn point(self, pos: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|i| pos[i] * self.scale + self.offset[i])
    }
    pub fn at(c: &PlayConfig, o: &Object, ms: f64, preempt: f64, cursor: [f32; 2]) -> Self {
        let mut result = Self {
            offset: [0.; 2],
            scale: 1.,
        };
        if c.parameters.is_empty() || matches!(o.kind, Kind::Spinner) {
            return result;
        }
        let remaining = (o.start - ms).min(preempt);
        let elapsed = preempt - remaining;
        if c.active("WG") {
            let n = elapsed / 100.;
            let sample = |k: u32| {
                if k == 0 {
                    return [0.; 2];
                }
                let mut s = (o.start as u32).wrapping_add(k.wrapping_mul(2654435761));
                s = (s ^ (s >> 16)).wrapping_mul(2246822519);
                s = (s ^ (s >> 13)).wrapping_mul(3266489917);
                let (sn, cs) = (std::f32::consts::TAU * (s & 65535) as f32 / 65536.).sin_cos();
                let r = (s >> 16) as f32 / 65536. * 7.;
                [cs * r, sn * r]
            };
            let a = sample(n as u32);
            let b = sample(n as u32 + 1);
            let strength = c.value("WG", "strength") as f32;
            result.offset =
                std::array::from_fn(|i| strength * (a[i] + (b[i] - a[i]) * n.fract() as f32));
        } else if c.active("TR") && remaining > 0. {
            let fade = 400. * (preempt / 450.).min(1.);
            let (sn, cs) = (o.index as f64 * fade / 1000.).sin_cos();
            let r = (preempt - fade)
                * 0.25
                * (1. - (std::f64::consts::PI * remaining / (preempt + 1.)).cos());
            result.offset = [(r * cs) as f32, (r * sn) as f32];
        } else if c.active("DP") {
            let speed = c.value("DP", "max_depth") / preempt.max(1.);
            let duration = o.end - o.start;
            let z = if duration * speed > 200. / 3. {
                let slow = 200. / 3. / (duration + 500.);
                let dt = preempt * 0.2;
                let t = remaining.clamp(0., dt);
                slow * remaining + (speed - slow) * (t * t / (2. * dt) + (remaining - dt).max(0.))
            } else {
                speed * remaining
            };
            result.scale = (200. / (200. + z).max(1.)) as f32;
            result.offset = [256. * (1. - result.scale), 192. * (1. - result.scale)];
        } else if c.active("MG") || c.active("RP") {
            let anchor = slider_position(o, ms);
            let strength = if c.active("MG") {
                let half = 3000. - 2960. * c.value("MG", "attraction_strength");
                1. - (-elapsed / half).exp2()
            } else {
                let d = (cursor[0] - anchor[0]).hypot(cursor[1] - anchor[1]).max(1.);
                (-elapsed * (0.04 + 0.04 * c.value("RP", "repulsion_strength")) / f64::from(d))
                    .exp2()
                    - 1.
            };
            result.offset = std::array::from_fn(|i| {
                (strength as f32 * (cursor[i] - anchor[i]))
                    .clamp(-o.pos[i], [512., 384.][i] - o.pos[i])
            });
        }
        result
    }
}

/// ModBarrelRoll (ppy, MIT). Keep the recorded cursor in screen-aligned
/// coordinates, and invert the same field transform when judging each sample.
#[derive(Clone, Copy)]
pub struct Roll {
    pub angle: f32,
}
impl Roll {
    pub const SCALE: f32 = 384. / 512.;
    pub fn at(config: &PlayConfig, ms: f64) -> Option<Self> {
        if !config.active("BR") {
            return None;
        }
        let direction = if config.value("BR", "direction") == 0. {
            1.
        } else {
            -1.
        };
        Some(Self {
            angle: (direction * ms / 60000.
                * config.value("BR", "spin_speed")
                * std::f64::consts::TAU) as f32,
        })
    }
    pub fn map(self, pos: [f32; 2], inverse: bool) -> [f32; 2] {
        let (angle, scale) = if inverse {
            (-self.angle, 1. / Self::SCALE)
        } else {
            (self.angle, Self::SCALE)
        };
        let (s, c) = angle.sin_cos();
        let x = (pos[0] - 256.) * scale;
        let y = (pos[1] - 192.) * scale;
        [256. + c * x - s * y, 192. + s * x + c * y]
    }
}
pub fn bubble_duration(preempt: f64) -> f64 {
    1700. + (2. * preempt).powf(1.07)
}
