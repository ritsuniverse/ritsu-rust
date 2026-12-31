pub fn menu_tint(open: f32) -> u32 {
    let light = (245. - 41. * open) as u32;
    (light << 16) | (light << 8) | light
}

pub fn menu_response(seconds: f32, response_ms: f32) -> f32 {
    1. - 0.92_f32.powf(seconds.clamp(0., 0.1) * 60. * (200. / response_ms))
}

pub fn menu_offset(x: f32, y: f32) -> (f32, f32) {
    (1.9 * x, 1.1 * y)
}

pub fn logo_offset(x: f32, y: f32) -> (f32, f32) {
    (0.9 * x, 0.5 * y)
}

// Ritsu sh_RitsuMotion.fs, flowOffset. Copyright (c) 2026 Ritsu contributors.
pub fn silk(x: f32, y: f32, t: f32) -> (f32, f32) {
    (
        0.012 * (y * 6. + t * 0.21).sin() + 0.006 * (y * 13. - t * 0.17 + x * 4.).sin(),
        0.012 * (x * 5. + t * 0.18).sin() + 0.006 * (x * 11. + t * 0.13 + y * 3.).sin(),
    )
}

pub fn row_inset(slanted: bool, difficulty: bool, selected: f32, from_middle: f32) -> f32 {
    let curve = from_middle * from_middle * 6.;
    curve
        + match (slanted, difficulty) {
            (true, true) => 6.2 - 2.8 * selected,
            (true, false) => -2.8 * selected,
            (false, true) => 7.9 - 5.5 * selected,
            (false, false) => 9. - 11. * selected,
        }
}

pub fn play_response(step_ms: f32) -> f32 {
    1. - (-step_ms.max(0.) / 180.).exp()
}

pub fn play_depth(depth: f32) -> f32 {
    0.025 * depth
}
