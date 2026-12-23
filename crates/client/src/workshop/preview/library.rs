use super::*;
use crate::{
    controls::{tab_at, tile},
    layout::HudKind,
};

// Same tab order as WorkshopComponentLibrary. This picker only targets
// components already in the current layout, including hidden ones.
const TABS: [&str; 8] = [
    "Health", "Score", "Combo", "Accuracy", "Rank", "Keys", "Progress", "Other",
];

#[derive(Default)]
pub(in crate::workshop) struct HudLibrary {
    tab: usize,
    search: String,
}

impl HudKind {
    pub(in crate::workshop) fn workshop_name(self) -> &'static str {
        match self {
            Self::Health => "Health bar",
            Self::Score => "Score",
            Self::Accuracy => "Accuracy",
            Self::Progress => "Progress",
            Self::Combo => "Combo",
            Self::Rank => "Rank",
            Self::Keys => "Key overlay",
            Self::Timing => "Timing",
            Self::Judgments => "Judgements",
            Self::Replay => "Replay",
            Self::Unknown => "Unknown element",
        }
    }

    fn tab(self) -> usize {
        match self {
            Self::Health => 0,
            Self::Score => 1,
            Self::Combo => 2,
            Self::Accuracy => 3,
            Self::Rank => 4,
            Self::Keys => 5,
            Self::Progress => 6,
            Self::Timing | Self::Judgments | Self::Replay | Self::Unknown => 7,
        }
    }
}

impl HudLibrary {
    fn filters(&mut self, ui: &mut Ui) {
        let s = scale(ui);
        let width = ui.available_width();
        let narrow = width < 560. * s;
        let columns = if width < 410. * s { 4 } else { 8 };
        let row_height = 34. * s;
        let rows = TABS.len() / columns;
        let (header, _) = ui.allocate_exact_size(
            vec2(
                width,
                (row_height + 4. * s) * (rows + usize::from(narrow)) as f32 - 4. * s,
            ),
            Sense::hover(),
        );
        let search_width = if narrow { width } else { 155. * s };
        let search = Rect::from_min_size(
            pos2(
                header.right() - search_width,
                header.top()
                    + if narrow {
                        rows as f32 * (row_height + 4. * s)
                    } else {
                        0.
                    },
            ),
            vec2(search_width, row_height),
        );
        let step = if narrow {
            width
        } else {
            width - search_width - 12. * s
        } / columns as f32;
        for (i, title) in TABS.iter().enumerate() {
            let at = header.min
                + vec2(
                    (i % columns) as f32 * step,
                    (i / columns) as f32 * (row_height + 4. * s),
                );
            let r = Rect::from_min_size(at, vec2(step - 3. * s, row_height));
            if tab_at(ui, r, title, i == self.tab)
                .on_hover_text(*title)
                .clicked()
            {
                self.tab = i;
            }
        }
        let mut field = ui.new_child(egui::UiBuilder::new().max_rect(search));
        crate::controls::search(&mut field, &mut self.search, "Search", search_width);
    }
}

impl Panel {
    pub(super) fn pick_layer(&mut self, ui: &mut Ui, layout: &[Item], view: Option<Rect>) {
        let s = scale(ui);
        let area = ui.available_rect_before_wrap();
        ui.painter().rect_filled(area, 6, BACKGROUND);
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(12. * s)));
        let ui = &mut body;
        ui.spacing_mut().item_spacing = vec2(10., 10.) * s;
        self.hud_library.filters(ui);
        let tab = self.hud_library.tab;
        let search = self.hud_library.search.trim().to_lowercase();
        let items: Vec<_> = layout
            .iter()
            .filter(|item| {
                item.kind.tab() == tab
                    && (search.is_empty()
                        || item
                            .kind
                            .workshop_name()
                            .to_ascii_lowercase()
                            .contains(&search)
                        || item.id.to_lowercase().contains(&search))
            })
            .collect();
        if items.is_empty() {
            let message = if layout.is_empty() {
                "No HUD elements in this preview."
            } else if !search.is_empty() {
                "No matching elements in this tab."
            } else {
                "This layout has no elements in this tab."
            };
            ui.colored_label(SECONDARY, message);
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt(("hud_tiles", tab, &search))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let cols = ((ui.available_width() / s + 10.) / 115.).floor().max(1.) as usize;
                let inset = (ui.available_width() - (cols as f32 * 115. - 10.) * s).max(0.) * 0.5;
                for row in items.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.add_space(inset);
                        for &item in row {
                            let selected = self.canvas.is_selected(&item.id);
                            let (picture, response) = tile(ui, item.kind.workshop_name(), selected);
                            if ui.is_rect_visible(picture) {
                                draw_sample(ui, picture, item, view, self.accent());
                            }
                            if response.on_hover_text(&item.id).clicked() {
                                self.canvas.select(&item.id, false);
                                self.library = false;
                            }
                        }
                    });
                }
            });
    }
}

// Representative marks identify the element type. The little screen beneath
// each mark uses its actual transformed bounds in the last gameplay frame.
fn draw_sample(ui: &Ui, r: Rect, item: &Item, view: Option<Rect>, accent: Color32) {
    let paint = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let s = scale(ui);
    let center = r.center() - vec2(0., 13. * s);
    let color = if item.edit.visible { TEXT } else { SECONDARY };
    let label = |value: &str, size: f32| {
        text(
            &paint,
            center,
            Align2::CENTER_CENTER,
            value,
            size * s,
            color,
        )
    };
    match item.kind {
        HudKind::Score => label("000152", 21.),
        HudKind::Accuracy => label("98.50%", 21.),
        HudKind::Rank => label("S", 34.),
        HudKind::Combo => label("42×", 27.),
        HudKind::Judgments => label("300", 26.),
        HudKind::Replay => label("Replay", 16.),
        HudKind::Unknown => label("?", 24.),
        HudKind::Keys => {
            for (dx, key) in [(-14., "K1"), (14., "K2")] {
                let at = center + vec2(dx * s, 0.);
                paint.rect_filled(
                    Rect::from_center_size(at, vec2(25., 26.) * s),
                    3,
                    if dx < 0. { accent } else { CONTROL },
                );
                text(
                    &paint,
                    at,
                    Align2::CENTER_CENTER,
                    key,
                    12. * s,
                    if dx < 0. { BACKGROUND } else { color },
                );
            }
        }
        HudKind::Progress => {
            paint.circle_stroke(center, 14. * s, Stroke::new(4. * s, CONTROL));
            arc(&paint, center, 14. * s, 0.65, Stroke::new(4. * s, color));
        }
        HudKind::Timing => {
            for (width, tint) in [
                (84., Color32::GOLD),
                (54., Color32::LIGHT_GREEN),
                (26., CYAN),
            ] {
                paint.rect_filled(Rect::from_center_size(center, vec2(width, 3.) * s), 1, tint);
            }
            paint.rect_filled(Rect::from_center_size(center, vec2(2., 13.) * s), 1, color);
        }
        HudKind::Health => {
            let bar = Rect::from_center_size(center, vec2(84., 7.) * s);
            paint.rect_filled(bar, 3, BACKGROUND);
            paint.rect_filled(bar.with_max_x(center.x + 18. * s), 3, accent);
            paint.circle_filled(center + vec2(18. * s, 0.), 5. * s, color);
        }
    }
    if let Some(viewport) = view.filter(Rect::is_positive) {
        let ratio = (42. * s / viewport.width()).min(24. * s / viewport.height());
        let screen = Rect::from_center_size(
            r.center_bottom() - vec2(0., 14. * s),
            viewport.size() * ratio,
        );
        paint.rect_filled(screen, 2, BACKGROUND);
        let bounds = item.bounds();
        let mark = Rect::from_center_size(
            screen.min + (bounds.center() - viewport.min) * ratio,
            (bounds.size() * ratio).max(vec2(3., 3.) * s),
        )
        .intersect(screen);
        if mark.is_positive() {
            paint.rect_filled(mark, 1, if item.edit.visible { accent } else { SECONDARY });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud_edit::Geometry;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};

    #[test]
    fn hud_library_filters_and_selects_an_existing_component_by_id() {
        let ctx = Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.));
        let geometry = Geometry::new(
            Rect::from_min_size(pos2(10., 10.), vec2(90., 30.)),
            screen,
            1.,
        );
        let items = ["score.left", "score.right"].map(|id| Item {
            kind: HudKind::Score,
            id: id.into(),
            geometry,
            edit: geometry.initial,
            hit: geometry.base,
            secondary_hit: None,
        });
        let mut panel = Panel {
            library: true,
            ..Default::default()
        };
        panel.hud_library.search = "RIGHT".into();
        let mut draw = |pos: Pos2, pressed: bool| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(screen),
                    events: vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            pressed,
                            button: PointerButton::Primary,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            let mut center = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(Rect::from_min_size(Pos2::ZERO, vec2(677., 526.))),
                            );
                            panel.pick_layer(&mut center, &items, Some(screen));
                        });
                },
            );
        };
        draw(Pos2::ZERO, false);
        for pos in [pos2(100., 29.), pos2(95., 117.)] {
            draw(pos, true);
            draw(pos, false);
        }
        assert!(!panel.library);
        assert!(panel.canvas.is_selected("score.right"));
        assert!(!panel.canvas.is_selected("score.left"));
    }
}
