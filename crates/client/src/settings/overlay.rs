//! Desktop settings drawer. The screen behind it is drawn by Client with input masked.
use super::{Category, SettingsPanel};
use crate::controls::{self, Icon};
use crate::theme::{TEXT, text};
use egui::{Align2, Color32, Context, Id, Rect, RichText, Sense, Ui, pos2, vec2};

const PANEL: Color32 = Color32::from_rgb(31, 29, 39);
const SIDE: Color32 = Color32::from_rgb(23, 22, 29);
pub(super) const ROW: Color32 = Color32::from_rgb(43, 40, 54);
pub(super) const MUTED: Color32 = Color32::from_rgb(161, 156, 180);
pub(super) const ACCENT: Color32 = Color32::from_rgb(169, 155, 255);
pub(super) const DANGER: Color32 = Color32::from_rgb(255, 139, 158);
const VIOLET: Color32 = Color32::from_rgb(140, 125, 255);
const DURATION: f64 = 0.6;

#[derive(Default)]
pub(super) struct Motion {
    start: Option<f64>,
    exit: Option<(f64, f32, Vec<egui::epaint::ClippedShape>)>,
}

fn ease(t: f64) -> f32 {
    1. - (1. - t.clamp(0., 1.) as f32).powi(5)
}

fn layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Foreground, Id::new("settings-overlay"))
}

impl SettingsPanel {
    /// Paint only the inert shapes captured at dismissal. Do not retain any hit targets.
    pub fn closing(&mut self, ctx: &Context) {
        let Some((at, width, shapes)) = &self.motion.exit else {
            return;
        };
        let t = (ctx.input(|i| i.time) - at) / 0.26;
        if t >= 1. {
            self.motion.exit = None;
            return;
        }
        let offset = vec2(-width * ease(t), 0.);
        let mut p = ctx.layer_painter(layer());
        p.set_opacity(1. - t as f32);
        for (index, item) in shapes.iter().enumerate() {
            let mut shape = item.shape.clone();
            let shift = if index == 0 { egui::Vec2::ZERO } else { offset };
            shape.translate(shift);
            p.with_clip_rect(item.clip_rect.translate(shift)).add(shape);
        }
        ctx.request_repaint();
    }
}

impl Motion {
    pub fn dismiss(&mut self, ctx: &Context, width: f32) {
        let at = ctx.input(|i| i.time);
        // No texture handles from the underlying scene are held here.
        self.exit = ctx.graphics(|g| {
            g.get(layer())
                .map(|l| (at, width, l.all_entries().cloned().collect()))
        });
    }
}

pub(super) struct Shell {
    pub width: f32,
    pub outside: bool,
    pub focus: bool,
    pub popup: bool,
    pub close: bool,
    pub apply: bool,
    pub reset: bool,
}

impl Shell {
    pub fn new(
        ctx: &Context,
        motion: &mut Motion,
        draw: impl FnOnce(&mut Ui, &mut Shell, Rect, Rect, Rect, Rect),
    ) -> Self {
        let screen = ctx.screen_rect();
        let now = ctx.input(|i| i.time);
        let focus = motion.start.is_none();
        let t = (now - *motion.start.get_or_insert(now)) / DURATION;
        if t < 1. {
            ctx.request_repaint();
        }
        let width = screen.width().min(648.);
        let left = screen.left() - width * (1. - ease(t));
        let base = pos2(left, screen.top());
        let panel = Rect::from_min_size(base, vec2(width, screen.height()));
        let mut state = Self {
            width,
            outside: false,
            focus,
            popup: ctx.memory(|m| m.any_popup_open()),
            close: false,
            apply: false,
            reset: false,
        };
        egui::Area::new(layer().id)
            .order(layer().order)
            .fixed_pos(screen.min)
            .constrain(false)
            .default_size(screen.size())
            .fade_in(false)
            .sense(Sense::click())
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                ui.set_clip_rect(screen);
                ui.painter().rect_filled(
                    screen,
                    0,
                    Color32::from_black_alpha((104. * ease(t * 2.)) as u8),
                );
                let gap = Rect::from_min_max(
                    pos2(panel.right().max(screen.left()), screen.top()),
                    screen.max,
                );
                if gap.width() > 0. {
                    state.outside = ui
                        .interact(gap, Id::new("settings-dismiss"), Sense::click())
                        .clicked();
                }
                let rail = if width < 557. { 48. } else { 173. };
                let sidebar = panel.with_max_x(left + rail);
                let body = panel.with_min_x(sidebar.right());
                let header = body.with_max_y(panel.top() + 107.);
                let footer = body.with_min_y(body.bottom() - 66.);
                let content = body.with_min_y(header.bottom()).with_max_y(footer.top());
                ui.painter().rect_filled(panel, 0, PANEL);
                ui.painter().rect_filled(sidebar, 0, SIDE);
                ui.painter().rect_filled(footer, 0, SIDE);
                ui.painter()
                    .hline(body.x_range(), header.bottom(), (1., SIDE));
                for x in 0..10 {
                    ui.painter().vline(
                        panel.right() + x as f32,
                        panel.y_range(),
                        (1., Color32::from_black_alpha(55 - x * 6)),
                    );
                }
                ui.shrink_clip_rect(panel);
                let style = ui.style_mut();
                style.spacing.item_spacing = vec2(7., 7.);
                style.spacing.button_padding = vec2(10., 6.);
                style.spacing.interact_size.y = 25.;
                style.spacing.slider_width = (body.width() - 156.).clamp(72., 300.);
                style.visuals.override_text_color = Some(TEXT);
                style.visuals.selection.bg_fill = VIOLET;
                style.visuals.selection.stroke = egui::Stroke::new(2_f32, SIDE);
                style.visuals.extreme_bg_color = SIDE;
                style.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(63, 58, 81);
                style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(111, 97, 180);
                style.visuals.widgets.hovered.bg_fill = VIOLET;
                style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(85, 75, 135);
                style.visuals.widgets.active.bg_fill = ACCENT;
                style.visuals.slider_trailing_fill = true;
                draw(ui, &mut state, sidebar, header, content, footer);
            });
        state
    }

    pub fn search(&mut self, ui: &mut Ui, bounds: Rect, query: &mut String, enabled: bool) {
        let pad = if bounds.width() < 370. { 10. } else { 19. };
        let at = bounds.min + vec2(pad, 29.);
        let p = ui.painter();
        text(p, at, Align2::LEFT_CENTER, "Settings", 27., TEXT);
        let close = Rect::from_center_size(pos2(bounds.right() - pad - 12., at.y), vec2(29., 29.));
        let r = ui
            .interact(close, Id::new("settings-close"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Close settings (Esc)");
        self.close = r.clicked();
        let c = if r.hovered() { TEXT } else { MUTED };
        for x in [-5., 5.] {
            p.line_segment(
                [close.center() - vec2(x, 5.), close.center() + vec2(x, 5.)],
                (2., c),
            );
        }
        let field = bounds
            .shrink2(vec2(pad, 0.))
            .with_min_y(bounds.top() + 55.)
            .with_max_y(bounds.top() + 92.);
        p.rect_filled(field, 7., ROW);
        let center = field.left_center() + vec2(18., -1.);
        p.circle_stroke(center, 5., (1.7, MUTED));
        p.line_segment([center + vec2(4., 4.), center + vec2(8., 8.)], (1.7, MUTED));
        let mut input = child(ui, field.shrink2(vec2(34., 6.)), "fixed-search");
        let response = input.add_enabled(
            enabled,
            egui::TextEdit::singleline(query)
                .hint_text("Search settings")
                .frame(false)
                .vertical_align(egui::Align::Center)
                .font(egui::FontId::proportional(15.))
                .desired_width(input.available_width()),
        );
        if enabled
            && (self.focus
                || crate::shortcuts::consume(ui.ctx(), crate::shortcuts::Command::FindSettings))
        {
            response.request_focus();
        }
        if !query.is_empty() {
            let clear =
                Rect::from_center_size(field.right_center() - vec2(18., 0.), vec2(30., 28.));
            if ui
                .interact(clear, Id::new("settings-clear"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                query.clear();
                response.request_focus();
            }
            text(
                ui.painter(),
                clear.center(),
                Align2::CENTER_CENTER,
                "×",
                19.,
                MUTED,
            );
        }
    }

    pub fn footer(&mut self, ui: &mut Ui, bounds: Rect, changed: bool) {
        let pad = if bounds.width() < 370. { 8. } else { 18. };
        let row = bounds.shrink2(vec2(pad, 14.));
        let space = (row.width() - 12.) / 3.;
        for (i, label) in ["Back", "Reset", "Apply"].into_iter().enumerate() {
            let rect = Rect::from_min_size(
                row.min + vec2(i as f32 * (space + 6.), 0.),
                vec2(space, row.height()),
            );
            let response = ui
                .interact(rect, Id::new(("settings-action", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let fill = if i == 2 {
                if response.hovered() { ACCENT } else { VIOLET }
            } else if response.hovered() {
                Color32::from_rgb(65, 59, 86)
            } else {
                ROW
            };
            ui.painter().rect_filled(rect, 7., fill);
            text(
                ui.painter(),
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                15.,
                if i == 2 { SIDE } else { TEXT },
            );
            if i == 2 && changed {
                ui.painter()
                    .circle_filled(rect.right_center() - vec2(10., 0.), 3., SIDE);
            }
            if response.clicked() {
                match i {
                    0 => self.close = true,
                    1 => self.reset = true,
                    _ => self.apply = true,
                }
            }
            response.on_hover_text(
                [
                    "Discard changes",
                    "Reset draft to defaults",
                    "Save and close",
                ][i],
            );
        }
    }
}

pub(super) fn child(ui: &mut Ui, bounds: Rect, name: &str) -> Ui {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(name)
            .max_rect(bounds)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.shrink_clip_rect(bounds);
    child
}

fn icon(category: Category) -> Icon {
    use Category::*;
    match category {
        General => Icon::Settings,
        Library => Icon::Library,
        Profiles => Icon::Layers,
        Twitch => Icon::Sounds,
        Controls => Icon::Pointer,
        Gameplay => Icon::Game,
        Osu => Icon::Circle,
        Taiko => Icon::Spinner,
        Mania => Icon::List,
        Appearance => Icon::Brush,
        Menus => Icon::Layers,
        Audio => Icon::Sounds,
        Display => Icon::Full,
        Online => Icon::Compare,
        Maintenance => Icon::Reset,
        Debug => Icon::Slider,
    }
}

pub(super) fn nav(ui: &mut Ui, bounds: Rect, current: &mut Category, query: &str) {
    let mut rail = child(ui, bounds, "settings-nav");
    let compact = bounds.width() < 90.;
    rail.spacing_mut().item_spacing.y = 0.;
    let mut destination = None;
    egui::ScrollArea::vertical()
        .id_salt("sections")
        .show(&mut rail, |ui| {
            ui.add_space(8.);
            let mut last = "";
            for &c in Category::ALL.iter().filter(|c| visible(**c, query)) {
                let group = c.info().0;
                if last != group {
                    if !compact {
                        let (r, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::hover());
                        text(
                            ui.painter(),
                            r.left_center() + vec2(15., 3.),
                            Align2::LEFT_CENTER,
                            group,
                            11.,
                            MUTED,
                        );
                    } else {
                        ui.add_space(5.);
                    }
                    last = group;
                }
                let active = c == *current;
                let (r, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::click());
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                if active {
                    let changed = ui.data_mut(|d| {
                        let id = Id::new("settings-active-category");
                        let last = d.get_temp::<Category>(id);
                        d.insert_temp(id, c);
                        last != Some(c)
                    });
                    if changed {
                        response.scroll_to_me(None);
                    }
                }
                if active || response.hovered() {
                    ui.painter()
                        .rect_filled(r, 0, if active { PANEL } else { ROW });
                }
                if active {
                    ui.painter()
                        .rect_filled(r.with_max_x(r.left() + 3.), 0, VIOLET);
                }
                let color = if active || response.hovered() {
                    TEXT
                } else {
                    MUTED
                };
                controls::icon_scaled(
                    ui.painter(),
                    r.left_center() + vec2(23., 0.),
                    icon(c),
                    if active { ACCENT } else { color },
                    0.78,
                );
                if !compact {
                    text(
                        ui.painter(),
                        r.left_center() + vec2(43., 0.),
                        Align2::LEFT_CENTER,
                        c.title(),
                        14.,
                        color,
                    );
                }
                if response.clicked() {
                    *current = c;
                    destination = Some(String::new());
                }
                if compact {
                    response.on_hover_text(c.title());
                }
                if active && query.is_empty() && !compact {
                    let items = ui
                        .data(|d| d.get_temp::<Vec<String>>(Id::new(("settings-parts", c))))
                        .unwrap_or_default();
                    for title in items {
                        let (r, response) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 23.), Sense::click());
                        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                        ui.painter().rect_filled(r, 0, PANEL);
                        let p = ui.painter().with_clip_rect(r.shrink2(vec2(5., 0.)));
                        let label = RichText::new(&title)
                            .size(12.)
                            .color(if response.hovered() { ACCENT } else { MUTED });
                        let mut line =
                            child(ui, r.with_min_x(r.left() + 43.), &format!("sub-{title}"));
                        line.add(
                            egui::Label::new(label)
                                .truncate()
                                .selectable(false)
                                .sense(Sense::hover()),
                        );
                        if response.hovered() {
                            p.vline(r.left() + 33., r.y_range(), (1., ACCENT));
                        }
                        if response.clicked() {
                            destination = Some(title);
                        }
                    }
                }
            }
            ui.add_space(20.);
        });
    if let Some(title) = destination {
        ui.data_mut(|d| d.insert_temp(Id::new("settings-jump"), title));
    }
}

pub(super) fn visible(c: Category, query: &str) -> bool {
    c != Category::Online && c.matches(query)
}

pub(super) fn begin_sections(ui: &mut Ui, c: Category) {
    ui.data_mut(|d| {
        d.insert_temp(Id::new("settings-page"), c);
        d.insert_temp(Id::new(("settings-parts", c)), Vec::<String>::new());
    });
    jump(ui, "");
}

pub(super) fn mark(ui: &mut Ui, title: &str) {
    ui.data_mut(|d| {
        if let Some(c) = d.get_temp::<Category>(Id::new("settings-page")) {
            let items = d.get_temp_mut_or_default::<Vec<String>>(Id::new(("settings-parts", c)));
            if !items.iter().any(|name| name == title) {
                items.push(title.to_owned());
            }
        }
    });
    jump(ui, title);
}

fn jump(ui: &mut Ui, title: &str) {
    let should = ui.data_mut(|d| {
        let id = Id::new("settings-jump");
        if d.get_temp::<String>(id).as_deref() == Some(title) {
            d.remove::<String>(id);
            true
        } else {
            false
        }
    });
    if should {
        ui.scroll_to_cursor(Some(egui::Align::Min));
    }
}
