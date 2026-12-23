//! Local main menu, based on the Ritsu C# ButtonSystem and OsuLogo.
//! See assets/menu/LICENCE.txt for artwork and implementation credits.
mod art;

use crate::theme;
use egui::{Align2, Color32, Context, CursorIcon, Key, Pos2, Rect, Sense, Ui, vec2};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    None,
    Settings,
    Play,
    Workshop,
}

#[derive(Default)]
pub(crate) struct Menu {
    artwork: Option<art::Artwork>,
    collapsed: bool,
    exit: bool,
    hovered: Option<Action>,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Action {
    Settings,
    Play,
    Edit,
    Workshop,
    Exit,
}
use Action::*;

const BUTTONS: [(Action, &str, Color32); 5] = [
    (Settings, "settings", Color32::from_gray(85)),
    (Play, "play", Color32::from_rgb(102, 68, 204)),
    (Edit, "edit beatmap", Color32::from_rgb(238, 170, 0)),
    (Workshop, "workshop", Color32::from_rgb(165, 204, 0)),
    (Exit, "exit", Color32::from_rgb(238, 51, 153)),
];

impl Menu {
    pub(crate) fn confirming_exit(&self) -> bool {
        self.exit
    }

    pub(crate) fn show(&mut self, ctx: &Context, enabled: bool) -> Choice {
        let active = enabled && !self.exit;
        let click = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.draw(ui, active))
            .inner;
        if !enabled {
            return Choice::None;
        }
        if self.exit {
            self.exit = !exit_dialog(ctx);
            return Choice::None;
        }
        let key = if ctx.wants_keyboard_input() {
            None
        } else {
            shortcut(ctx)
        };
        self.activate(click, key)
    }

    fn activate(&mut self, click: Option<Action>, key: Option<Key>) -> Choice {
        if key == Some(Key::Escape) {
            self.exit = self.collapsed;
            self.collapsed = true;
        } else if self.collapsed {
            if click.is_some() || key.is_some() {
                self.collapsed = false;
            }
        } else {
            let action = click.or(match key {
                Some(Key::O | Key::S) => Some(Settings),
                Some(Key::P | Key::Enter | Key::Space) => Some(Play),
                Some(Key::W) => Some(Workshop),
                Some(Key::Q) => Some(Exit),
                _ => None,
            });
            match action {
                Some(Settings) => return Choice::Settings,
                Some(Play) => return Choice::Play,
                Some(Workshop) => return Choice::Workshop,
                Some(Exit) => self.exit = true,
                _ => {}
            }
        }
        Choice::None
    }

    fn draw(&mut self, ui: &mut Ui, active: bool) -> Option<Action> {
        let ctx = ui.ctx();
        let art = self.artwork.get_or_insert_with(|| art::Artwork::load(ctx));
        let p = ui.painter();
        let screen = ui.max_rect();
        if !screen.is_positive() {
            return None;
        }
        let scale = menu_scale(screen);
        let open = ctx.animate_bool_with_time(ui.id().with("ribbon"), !self.collapsed, 0.36);
        art.background(p, screen, open);
        let center = screen.center() + vec2(-202.5, 19.) * scale * open;
        let side = (454. - 227. * open) * scale;
        let response = ui.interact(screen, ui.id().with("menu-input"), Sense::CLICK);
        let pointer = response.hover_pos().filter(|_| active);
        let on_logo = pointer.is_some_and(|pos| pos.distance(center) <= side * 0.488);
        let mut target = on_logo.then_some(Play);
        let mut hovered = None;
        if open > 0. {
            let bar = Rect::from_center_size(
                egui::pos2(screen.center().x, center.y),
                vec2(screen.width(), 89. * scale),
            );
            p.rect_filled(bar, 0, Color32::from_gray(50).gamma_multiply(open));
            let mut end = 93.;
            for (action, label, color) in BUTTONS {
                let highlight = ctx.animate_bool_with_time(
                    ui.id().with(label),
                    self.hovered == Some(action),
                    0.18,
                );
                let width = 124.5 + 48. * highlight;
                let x = if action == Settings {
                    -93. - width * 0.5
                } else {
                    let x = end + width * 0.5;
                    end += width;
                    x
                };
                let mid = center + vec2(x * scale * open, 0.);
                let rect = Rect::from_center_size(mid, vec2(width * open + 18.5, 89.) * scale);
                let mut panel = p.clone();
                panel.set_opacity(open);
                for i in [5., 3., 1.] {
                    theme::sheared(
                        &panel,
                        rect.expand(i * scale),
                        Color32::from_black_alpha(20),
                        18. * scale,
                    );
                }
                theme::sheared(&panel, rect, color, 18. * scale);
                if highlight > 0. {
                    theme::sheared(
                        &panel,
                        rect,
                        Color32::from_white_alpha((25. * highlight) as u8),
                        18. * scale,
                    );
                }
                if open > 0.55 {
                    panel.set_opacity(((open - 0.55) / 0.38).min(1.));
                    art::symbol(
                        &panel,
                        mid - vec2(0., 2. * scale),
                        scale * (1. + 0.2 * highlight),
                        action,
                        &art.logo,
                    );
                    theme::text(
                        &panel,
                        mid + vec2(0., 32.) * scale,
                        Align2::CENTER_CENTER,
                        label,
                        12.5 * scale,
                        Color32::WHITE,
                    );
                }
                if !self.collapsed
                    && !on_logo
                    && open > 0.8
                    && pointer.is_some_and(|pos| inside(rect, pos, scale))
                {
                    if action == Edit {
                        response.clone().on_hover_text_at_pointer(
                            "The beatmap editor is not available in this client.",
                        );
                    } else {
                        hovered = Some(action);
                        target = hovered;
                    }
                }
            }
        }
        self.hovered = hovered;
        let zoom = ctx.animate_bool_with_time(ui.id().with("logo"), on_logo, 0.2);
        art::sprite(p, &art.circle, center, side * (1. + zoom * 0.1));
        if target.is_some() {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        target.filter(|_| response.clicked())
    }
}

fn inside(rect: Rect, pos: Pos2, scale: f32) -> bool {
    let v = pos - rect.center();
    v.y.abs() <= rect.height() * 0.5
        && (v.x + v.y * 18. / 89.).abs() <= rect.width() * 0.5 - scale * 9.
}

fn menu_scale(screen: Rect) -> f32 {
    (screen.height() / 720.).min(screen.width() / 1000.)
}

fn shortcut(ctx: &Context) -> Option<Key> {
    ctx.input_mut(|input| {
        let key = input.events.iter().find_map(|e| match e {
            egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } if modifiers.is_none()
                && matches!(
                    key,
                    Key::Escape
                        | Key::Enter
                        | Key::Space
                        | Key::O
                        | Key::S
                        | Key::P
                        | Key::W
                        | Key::Q
                ) =>
            {
                Some(*key)
            }
            _ => None,
        })?;
        input.consume_key(egui::Modifiers::NONE, key);
        Some(key)
    })
}

fn exit_dialog(ctx: &Context) -> bool {
    let mut back = false;
    let mut exit = false;
    let modal = egui::Modal::new("ritsu-exit".into())
        .frame(
            egui::Frame::NONE
                .fill(theme::SURFACE)
                .corner_radius(10)
                .inner_margin(24),
        )
        .show(ctx, |ui| {
            ui.heading("Exit Ritsu?");
            ui.add_space(12.);
            ui.horizontal(|ui| {
                back = theme::action(ui, "Back", false).clicked();
                exit = ui
                    .add(
                        egui::Button::new("Exit")
                            .fill(Color32::from_rgb(185, 44, 78))
                            .min_size(vec2(90., 38.)),
                    )
                    .clicked();
            });
        });
    if modal.should_close() || back {
        return true;
    }
    if exit || shortcut(ctx) == Some(Key::Enter) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlay_escape_and_modified_keys_never_activate_the_menu() {
        let ctx = Context::default();
        let mut menu = Menu::default();
        let mut frame = |key, modifiers, enabled| {
            let input = egui::RawInput {
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            };
            let mut choice = Choice::None;
            let _ = ctx.run(input, |ctx| choice = menu.show(ctx, enabled));
            choice
        };
        assert_eq!(
            frame(Key::Escape, egui::Modifiers::NONE, false),
            Choice::None
        );
        assert_eq!(frame(Key::W, egui::Modifiers::CTRL, true), Choice::None);
        assert_eq!(frame(Key::P, egui::Modifiers::NONE, true), Choice::Play);
    }

    #[test]
    fn back_collapses_then_asks_and_logo_reopens() {
        let mut menu = Menu::default();
        assert_eq!(menu.activate(None, Some(Key::Escape)), Choice::None);
        assert!(menu.collapsed && !menu.confirming_exit());
        assert_eq!(menu.activate(Some(Play), None), Choice::None);
        assert_eq!(menu.activate(Some(Play), None), Choice::Play);
        menu.activate(None, Some(Key::Escape));
        menu.activate(None, Some(Key::Escape));
        assert!(menu.confirming_exit());
    }

    #[test]
    fn disabled_editor_and_local_destinations() {
        let mut menu = Menu::default();
        assert_eq!(menu.activate(Some(Edit), None), Choice::None);
        assert_eq!(menu.activate(None, Some(Key::W)), Choice::Workshop);
        assert_eq!(menu.activate(None, Some(Key::S)), Choice::Settings);
        assert_eq!(menu.activate(None, Some(Key::P)), Choice::Play);
        assert_eq!(menu.activate(None, Some(Key::Q)), Choice::None);
        assert!(menu.confirming_exit());
    }

    #[test]
    fn narrow_and_wide_windows_keep_slanted_hit_regions() {
        for size in [vec2(640., 480.), vec2(1280., 720.), vec2(3440., 1440.)] {
            let screen = Rect::from_min_size(egui::pos2(48., 21.), size);
            let scale = menu_scale(screen);
            let mid = screen.center() + vec2(-358., 19.) * scale;
            let rect = Rect::from_center_size(mid, vec2(143., 89.) * scale);
            assert!(screen.contains(rect.left_top() - vec2(48. * scale, 0.)));
            assert!(!inside(rect, rect.left_top(), scale));
            assert!(inside(rect, mid, scale));
            assert!(inside(
                rect,
                rect.left_bottom() + vec2(4., -4.) * scale,
                scale
            ));
        }
    }
}
