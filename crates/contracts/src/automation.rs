use crate::advanced::{Setting, Spec};

pub const ALL: &[Spec] = &[
    Spec {
        code: "HS",
        name: "Hit Sounder",
        description: "Play a sound on each press, even between notes.",
        settings: &[
            Setting {
                key: "bank",
                label: "Bank (0 map, 1 normal, 2 soft, 3 drum)",
                min: 0.,
                max: 3.,
                step: 1.,
                default: 0.,
            },
            Setting {
                key: "use_note_samples",
                label: "Keep note hitsounds",
                min: 0.,
                max: 1.,
                step: 1.,
                default: 1.,
            },
        ],
        conflicts: &["AT", "CN"],
    },
    Spec {
        code: "RX",
        name: "Relax",
        description: "Aim and spin. Ritsu taps and holds for you.",
        settings: &[],
        conflicts: &["AP", "AT", "CN", "AL", "SG"],
    },
    Spec {
        code: "AP",
        name: "Autopilot",
        description: "Tap and hold to the rhythm. Ritsu moves the cursor.",
        settings: &[Setting {
            key: "linearisation",
            label: "Linearisation",
            min: 0.,
            max: 100.,
            step: 1.,
            default: 50.,
        }],
        conflicts: &["AT", "CN", "SO"],
    },
    Spec {
        code: "AT",
        name: "Autoplay",
        description: "Watch Ritsu play the map.",
        settings: &[],
        conflicts: &["CN", "SO", "AL", "SG"],
    },
    Spec {
        code: "CN",
        name: "Cinema",
        description: "Watch the map with gameplay hidden.",
        settings: &[],
        conflicts: &["SO", "AL", "SG", "NF", "SD", "PF", "MC", "AC"],
    },
];
