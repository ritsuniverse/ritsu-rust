//! GameplayMenuOverlay and DialogButton, adapted from osu! / Ritsu.
//! Copyright (c) ppy Pty Ltd <contact@ppy.sh>. MIT licence.
use crate::{
    controls::{Icon, icon_scaled, plate as panel},
    theme::{PINK, SECONDARY, sheared, text},
};
use egui::{Align2, Color32, Context, FontId, Id, Painter, Pos2, Rect, vec2};
use ritsu_contracts::{Action, View};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Choice {
    Continue,
    Retry,
    Quit,
    Settings,
}

fn options(failed: bool) -> &'static [Choice] {
    use Choice::*;
    if failed {
        &[Retry, Quit, Settings]
    } else {
        &[Continue, Retry, Quit, Settings]
    }
}

#[derive(Clone, Default)]
struct Menu {
    pass: u64,
    opened: f64,
    selected: Option<usize>,
    pressed: Option<usize>,
    hover: [f32; 4],
}

impl Menu {
    fn navigate(&mut self, count: usize, forward: bool) {
        self.selected = Some(if forward {
            self.selected.map_or(0, |i| (i + 1) % count)
        } else {
            (self.selected.unwrap_or(0) + count - 1) % count
        });
    }
}

fn progress(now: f64, start: f64, end: f64) -> u32 {
    if end <= start {
        return 0;
    }
    ((now - start) * 100. / (end - start)).clamp(0., 100.) as u32
}

/// Desktop handles the bound pause and retry keys, even before an overlay is visible.
pub(super) fn show(ctx: &Context, view: &View<'_>, action: &mut Action) -> bool {
    let id = Id::new(("intermission", view.failed));
    let now = ctx.input(|i| i.time);
    let pass = ctx.cumulative_pass_nr();
    let mut menu = ctx
        .data(|d| d.get_temp::<Menu>(id))
        .filter(|m| m.pass + 1 == pass)
        .unwrap_or(Menu {
            opened: now,
            ..Menu::default()
        });
    menu.pass = pass;
    let t = (now - menu.opened) as f32;
    let screen = ctx.screen_rect();
    let s = (screen.height() / 768.)
        .min(screen.width() / 600.)
        .max(0.01);
    let mut p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, id));
    p.set_opacity((t / 0.2).clamp(0., 1.).powi(2));
    p.rect_filled(screen, 0., Color32::from_black_alpha(191));
    let mut content = screen;
    if view.failed {
        content.max.y -= 50. * s;
        let footer = Rect::from_min_max(content.left_bottom(), screen.right_bottom());
        p.rect_filled(footer, 0., Color32::from_gray(51));
        // Failed attempts don't replace the last completed replay.
        let save = Rect::from_center_size(footer.center(), vec2(300., 30.) * s);
        p.rect_filled(save, 4. * s, Color32::from_gray(36));
        text(
            &p,
            save.center(),
            Align2::CENTER_CENTER,
            "Replay unavailable",
            16. * s,
            SECONDARY,
        );
    }

    let choices = options(view.failed);
    let rows = choices.len() - 1;
    let block = Rect::from_center_size(
        content.center(),
        vec2(content.width() - 100. * s, (82. * rows as f32 - 2.) * s),
    );
    let settings = Rect::from_center_size(
        content.right_bottom() - vec2(89., 35.) * s,
        vec2(140., 44.) * s,
    );
    let bounds = |i: usize| {
        if i == rows {
            settings
        } else {
            Rect::from_min_size(
                block.min + vec2(0., 82. * i as f32 * s),
                vec2(block.width(), 80. * s),
            )
        }
    };
    let picked = ctx.input(|input| {
        let pointer = &input.pointer;
        let over = pointer
            .interact_pos()
            .and_then(|pos| (0..choices.len()).find(|&i| bounds(i).contains(pos)));
        if pointer.delta() != egui::Vec2::ZERO {
            menu.selected = over;
        }
        if pointer.primary_pressed() {
            menu.pressed = over;
            menu.selected = over;
        }
        if pointer.primary_released() {
            return menu.pressed.take().filter(|&i| over == Some(i));
        }
        {
            use crate::shortcuts::Command::*;
            if Below.binding(view.settings).pressed(input) {
                menu.navigate(choices.len(), true);
            } else if Above.binding(view.settings).pressed(input) {
                menu.navigate(choices.len(), false);
            } else if Choose.binding(view.settings).pressed(input) {
                return menu.selected;
            }
        }
        None
    });
    let head = content.center_top().lerp(block.center_top(), 0.5);
    label(
        &p,
        head,
        if view.failed { "failed" } else { "paused" },
        48. * s,
        5. * s,
        Color32::from_rgb(255, 204, 34),
    );

    let dt = ctx.input(|i| i.stable_dt);
    for (i, &choice) in choices.iter().enumerate() {
        let selected = menu.selected == Some(i);
        let phase = &mut menu.hover[i];
        *phase = (*phase + dt * if selected { 2.5 } else { -5. }).clamp(0., 1.);
        let glow = 1. - (1. - *phase).powi(5);
        let rect = bounds(i);
        let (title, tint) = match choice {
            Choice::Continue => ("Continue", Color32::from_rgb(136, 179, 0)),
            Choice::Retry => ("Retry", Color32::from_rgb(238, 170, 0)),
            Choice::Quit => ("Quit", Color32::from_rgb(170, 27, 39)),
            Choice::Settings => {
                let colour = if selected { PINK } else { Color32::WHITE };
                icon_scaled(
                    &p,
                    rect.center() - vec2(47. * s, 0.),
                    Icon::Settings,
                    colour,
                    s,
                );
                text(
                    &p,
                    rect.center() + vec2(12. * s, 0.),
                    Align2::CENTER_CENTER,
                    "Settings",
                    19. * s,
                    colour,
                );
                continue;
            }
        };
        let width = if menu.pressed == Some(i) {
            0.882
        } else {
            0.8 + 0.1 * glow
        };
        let plate =
            Rect::from_center_size(rect.center(), vec2(width * rect.width(), rect.height()));
        button(&p, plate, tint, glow, t);
        label(
            &p,
            plate.center(),
            title,
            (28. + 0.56 * glow) * s,
            glow * 1.4 * s,
            Color32::WHITE,
        );
    }

    // The object slice only spans the current approach window.
    let end = view
        .maps
        .get(view.selected)
        .map_or(0., |map| map.duration_ms);
    let percent = progress(view.time_ms, view.first_hit_ms, end);
    let info = format!(
        "Retry count: {}\nSong progress: {percent}%\nAccuracy: {:.2}%",
        view.retries,
        view.stats.accuracy()
    );
    text(
        &p,
        block.center_bottom().lerp(content.center_bottom(), 0.5),
        Align2::CENTER_CENTER,
        info,
        18. * s,
        Color32::WHITE,
    );
    ctx.request_repaint();
    ctx.data_mut(|d| d.insert_temp(id, menu));
    match picked.map(|i| choices[i]) {
        Some(Choice::Continue) => *action = Action::Resume,
        Some(Choice::Retry) => *action = Action::Retry,
        Some(Choice::Quit) => *action = Action::Back,
        Some(Choice::Settings) => return true,
        None => {}
    }
    false
}

fn label(p: &Painter, center: Pos2, value: &str, size: f32, spacing: f32, colour: Color32) {
    let mut job =
        egui::text::LayoutJob::simple_singleline(value.into(), FontId::proportional(size), colour);
    job.sections[0].format.extra_letter_spacing = spacing;
    let galley = p.layout_job(job);
    let pos = center - 0.5 * galley.size();
    p.galley_with_override_text_color(
        pos + vec2(0., size * 0.06),
        galley.clone(),
        Color32::from_black_alpha(32),
    );
    p.galley(pos, galley, colour);
}

fn button(p: &Painter, plate: Rect, tint: Color32, glow: f32, t: f32) {
    let h = plate.height();
    let skew = 0.2 * h;
    if glow > 0. {
        for step in 1..=8 {
            let outer = plate.expand2(vec2(step as f32 * 0.005 * plate.width(), 0.));
            sheared(p, outer, tint.gamma_multiply(0.12 * glow), skew);
        }
    }
    panel(p, plate, tint, tint);
    // Keep triangles inside both slanted edges while clipping their vertical motion.
    let p = p.with_clip_rect(plate);
    let mut mesh = egui::Mesh::default();
    let width = plate.width() - 2. * skew;
    for i in 0..(width / h * 3.) as u32 {
        let r = h * (0.13 + (i * 13 % 19) as f32 * 0.012);
        let x = skew + r + (width - 2. * r) * (i as f32 * 0.618034).fract();
        let phase = (i as f32 * 0.371 + t * (0.08 + (i % 5) as f32 * 0.012)).fract();
        let center = plate.left_bottom() + vec2(x, r - phase * (h + 2. * r));
        let base = mesh.vertices.len() as u32;
        for offset in [vec2(-1., 0.8), vec2(0., -1.), vec2(1., 0.8)] {
            mesh.colored_vertex(center + offset * r, {
                let opacity = 6 + (i % 13) as u8;
                Color32::from_rgba_premultiplied(opacity, opacity, opacity, opacity)
            });
        }
        mesh.add_triangle(base, base + 1, base + 2);
    }
    p.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_cannot_resume_and_navigation_wraps() {
        let failed = options(true);
        assert!(!failed.contains(&Choice::Continue));
        let mut menu = Menu::default();
        menu.navigate(failed.len(), true);
        assert_eq!(failed[menu.selected.unwrap()], Choice::Retry);
        menu.navigate(failed.len(), false);
        assert_eq!(failed[menu.selected.unwrap()], Choice::Settings);
        assert_eq!(options(false)[0], Choice::Continue);
    }

    #[test]
    fn progress_uses_playable_bounds() {
        assert_eq!(progress(-10., 50., 150.), 0);
        assert_eq!(progress(100., 50., 150.), 50);
        assert_eq!(progress(160., 50., 150.), 100);
        assert_eq!(progress(150., 50., 50.), 0);
    }
}
