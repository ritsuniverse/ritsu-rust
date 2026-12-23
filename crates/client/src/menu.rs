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
    page: Page,
    transition: Option<(Page, f64)>,
    exit: bool,
    hovered: Option<Action>,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Action {
    Settings,
    Play,
    Back,
    Solo,
    Skin,
    Interface,
    Edit,
    Workshop,
    Exit,
}
use Action::*;

#[derive(Copy, Clone, Default, PartialEq, Eq, Debug)]
enum Page {
    #[default]
    Main,
    Play,
    Workshop,
}

const BACK: (Action, &str, Color32) = (Back, "back", Color32::from_rgb(51, 58, 94));
const BUTTONS: [(Action, &str, Color32); 5] = [
    (Settings, "settings", Color32::from_gray(85)),
    (Play, "play", Color32::from_rgb(102, 68, 204)),
    (Edit, "edit beatmap", Color32::from_rgb(238, 170, 0)),
    (Workshop, "workshop", Color32::from_rgb(165, 204, 0)),
    (Exit, "exit", Color32::from_rgb(238, 51, 153)),
];

impl Page {
    fn buttons(self) -> &'static [(Action, &'static str, Color32)] {
        // Ritsu offline omits multi, playlists and daily challenges.
        const SOLO: &[(Action, &str, Color32)] =
            &[BACK, (Solo, "solo", Color32::from_rgb(102, 68, 204))];
        const WORKSHOPS: &[(Action, &str, Color32)] = &[
            BACK,
            (Skin, "skin workshop", Color32::from_rgb(165, 204, 0)),
            (
                Interface,
                "interface workshop",
                Color32::from_rgb(140, 180, 0),
            ),
        ];
        match self {
            Self::Main => &BUTTONS,
            Self::Play => SOLO,
            Self::Workshop => WORKSHOPS,
        }
    }

    fn primary(self) -> Action {
        match self {
            Self::Main => Play,
            Self::Play => Solo,
            Self::Workshop => Skin,
        }
    }
}

impl Menu {
    /// The caller supplies the full square, including the part beyond the footer.
    pub(super) fn select_logo(&mut self, ui: &mut Ui, rect: Rect, enabled: bool) -> bool {
        let ctx = ui.ctx();
        let art = self.artwork.get_or_insert_with(|| art::Artwork::load(ctx));
        let id = ui.id().with("select-logo");
        let side = rect.size().min_elem();
        let response = ui.interact(rect, id, Sense::click());
        let over = enabled
            && response
                .hover_pos()
                .is_some_and(|p| p.distance(rect.center()) <= side * 0.488);
        let zoom = ctx.animate_bool_with_time(id, over, 0.2);
        art::sprite(
            ui.painter(),
            &art.circle,
            rect.center(),
            side * (1. + 0.1 * zoom),
        );
        if over {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        over && response.clicked()
    }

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
        let previous = self.page;
        let choice = self.activate(click, key);
        if previous != self.page {
            self.transition = (choice == Choice::None).then(|| (previous, ctx.input(|i| i.time)));
            self.hovered = None;
            ctx.request_repaint();
        }
        choice
    }

    fn activate(&mut self, click: Option<Action>, key: Option<Key>) -> Choice {
        if key == Some(Key::Escape) || click == Some(Back) {
            if self.page != Page::Main {
                self.page = Page::Main;
            } else {
                self.exit = self.collapsed;
                self.collapsed = true;
            }
        } else if self.collapsed {
            if click.is_some() || key.is_some() {
                self.collapsed = false;
            }
        } else {
            let action = click.or_else(|| match (self.page, key?) {
                (_, Key::Enter | Key::Space) => Some(self.page.primary()),
                (Page::Main, Key::O | Key::S) => Some(Settings),
                (Page::Main, Key::P | Key::M | Key::L) => Some(Play),
                (Page::Main, Key::W) => Some(Workshop),
                (Page::Main, Key::Q) => Some(Exit),
                (Page::Play, Key::P) => Some(Solo),
                (Page::Workshop, Key::W | Key::S) => Some(Skin),
                _ => None,
            });
            match action {
                Some(Settings) => return Choice::Settings,
                Some(Play) => self.page = Page::Play,
                Some(Workshop) => self.page = Page::Workshop,
                Some(Solo | Skin) => {
                    self.page = Page::Main;
                    return if action == Some(Solo) {
                        Choice::Play
                    } else {
                        Choice::Workshop
                    };
                }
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
        let mut target = on_logo.then_some(self.page.primary());
        let mut hovered = None;
        if open > 0. {
            let bar = Rect::from_center_size(
                egui::pos2(screen.center().x, center.y),
                vec2(screen.width(), 89. * scale),
            );
            p.rect_filled(bar, 0, Color32::from_gray(50).gamma_multiply(open));
            // MainMenuButton expands in 500 ms. Moving deeper blows the
            // previous row outwards, Back contracts it towards the logo.
            let mut layers = [(self.page, 1., 1., true), (self.page, 0., 0., false)];
            if let Some((previous, start)) = self.transition {
                let elapsed = (ctx.input(|i| i.time) - start) as f32;
                if elapsed < 0.5 {
                    let expand = |duration| 1. - 2_f32.powf(-10. * elapsed / duration);
                    layers[0] = (self.page, expand(0.5), (elapsed * 12.).min(1.), true);
                    layers[1] = if previous == Page::Main {
                        (previous, 1. + expand(0.2), 1. - elapsed / 0.15, false)
                    } else {
                        (previous, 1. - expand(0.5), 1. - elapsed / 0.5, false)
                    };
                    ctx.request_repaint();
                } else {
                    self.transition = None;
                }
            }
            for (page, stretch, opacity, current) in layers {
                if opacity <= 0. {
                    continue;
                }
                let mut end = 93.;
                for &(action, label, color) in page.buttons() {
                    let highlight = ctx.animate_bool_with_time(
                        ui.id().with(label),
                        self.hovered == Some(action),
                        0.18,
                    );
                    let width = (124.5 + 48. * highlight) * stretch;
                    let x = if matches!(action, Settings | Back) {
                        -93. - width * 0.5
                    } else {
                        let x = end + width * 0.5;
                        end += width;
                        x
                    };
                    let mid = center + vec2(x * scale * open, 0.);
                    let rect = Rect::from_center_size(mid, vec2(width * open + 18.5, 89.) * scale);
                    let mut panel = p.clone();
                    panel.set_opacity(open * opacity);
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
                    if open * stretch > 0.5 {
                        panel.set_opacity(opacity * ((open * stretch - 0.5) / 0.3).min(1.));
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
                            if action == Interface {
                                11. * scale
                            } else {
                                12.5 * scale
                            },
                            Color32::WHITE,
                        );
                    }
                    if current
                        && !self.collapsed
                        && !on_logo
                        && open * stretch > 0.8
                        && pointer.is_some_and(|pos| inside(rect, pos, scale))
                    {
                        if matches!(action, Edit | Interface) {
                            response
                                .clone()
                                .on_hover_text_at_pointer(if action == Edit {
                                    "The beatmap editor is not available in this client."
                                } else {
                                    "Interface Workshop is not available in this client."
                                });
                        } else {
                            hovered = Some(action);
                            target = hovered;
                        }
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
                        | Key::M
                        | Key::L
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
                events: [true, false]
                    .map(|pressed| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    })
                    .to_vec(),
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
        assert_eq!(frame(Key::P, egui::Modifiers::NONE, true), Choice::None);
        assert_eq!(
            frame(Key::Escape, egui::Modifiers::NONE, false),
            Choice::None
        );
        assert_eq!(frame(Key::P, egui::Modifiers::NONE, true), Choice::Play);
    }

    #[test]
    fn back_collapses_then_asks_and_logo_reopens() {
        let mut menu = Menu::default();
        assert_eq!(menu.activate(None, Some(Key::Escape)), Choice::None);
        assert!(menu.collapsed && !menu.confirming_exit());
        assert_eq!(menu.activate(Some(Play), None), Choice::None);
        assert_eq!(menu.activate(Some(Play), None), Choice::None);
        assert_eq!(menu.page, Page::Play);
        assert_eq!(menu.activate(Some(Solo), None), Choice::Play);
        assert_eq!(menu.page, Page::Main);
        menu.activate(None, Some(Key::Escape));
        menu.activate(None, Some(Key::Escape));
        assert!(menu.confirming_exit());
    }

    #[test]
    fn disabled_editor_and_local_destinations() {
        let mut menu = Menu::default();
        assert_eq!(menu.activate(Some(Edit), None), Choice::None);
        assert_eq!(menu.activate(None, Some(Key::W)), Choice::None);
        assert_eq!(menu.activate(Some(Interface), None), Choice::None);
        assert_eq!(menu.page, Page::Workshop);
        assert_eq!(menu.activate(None, Some(Key::S)), Choice::Workshop);
        assert_eq!(menu.activate(None, Some(Key::S)), Choice::Settings);
        assert_eq!(menu.activate(None, Some(Key::P)), Choice::None);
        assert_eq!(menu.activate(None, Some(Key::Enter)), Choice::Play);
        assert_eq!(menu.activate(None, Some(Key::Q)), Choice::None);
        assert!(menu.confirming_exit());
    }

    #[test]
    fn submenu_back_does_not_collapse_or_exit() {
        let mut menu = Menu::default();
        for entry in [Play, Workshop] {
            menu.activate(Some(entry), None);
            menu.activate(None, Some(Key::Escape));
            assert_eq!(menu.page, Page::Main);
            assert!(!menu.collapsed && !menu.exit);
            menu.activate(Some(entry), None);
            menu.activate(Some(Back), None);
            assert_eq!(menu.page, Page::Main);
            assert!(!menu.collapsed && !menu.exit);
        }
    }

    #[test]
    fn select_logo_ignores_disabled_clicks_and_transparent_corners() {
        let ctx = Context::default();
        let mut menu = Menu::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.));
        let logo = Rect::from_center_size(egui::pos2(1213., 689.), vec2(180., 180.));
        let mut frame = |pos, pressed, enabled| {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            };
            let mut selected = false;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        selected = menu.select_logo(ui, logo, enabled);
                    });
            });
            selected
        };
        frame(logo.center(), false, true);
        for (pos, enabled, expected) in [
            (logo.left_top() + vec2(3., 3.), true, false),
            (logo.center(), false, false),
            (logo.center(), true, true),
        ] {
            assert!(!frame(pos, true, enabled));
            assert_eq!(frame(pos, false, enabled), expected);
        }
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
