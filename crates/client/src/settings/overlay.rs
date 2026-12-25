//! Desktop settings drawer. The screen behind it is drawn by Client with input masked.
//! Proportions and colours follow Ritsu's C# SettingsPanel and SettingsSidebar (MIT).
//! Its lengths are in a 768-unit-high space, converted to points by `unit`.
use super::{Category, SettingsPanel};
use crate::controls::{self, Icon};
use crate::presentation::lazer::{BOLD, REGULAR};
use crate::theme::TEXT;
use egui::{
    Align2, Color32, Context, FontFamily, FontId, Id, Painter, Rect, Sense, TextStyle, Ui, pos2,
    vec2,
};
use ritsu_framework::ui::motion::{animate, out_quint, reduced};

const PANEL: Color32 = Color32::from_rgb(26, 26, 54);
const SIDE: Color32 = Color32::from_rgb(35, 34, 45);
const TILE: Color32 = Color32::from_rgb(40, 38, 49);
const POPUP: Color32 = Color32::from_rgb(34, 32, 45);
pub(super) const ROW: Color32 = Color32::from_rgb(42, 40, 49);
pub(super) const MUTED: Color32 = Color32::from_rgb(161, 156, 180);
pub(super) const ACCENT: Color32 = Color32::from_rgb(169, 155, 255);
pub(super) const DANGER: Color32 = Color32::from_rgb(255, 139, 158);
// OverlayColourProvider, Purple scheme (hue 255).
pub(super) const VIOLET: Color32 = Color32::from_rgb(140, 102, 255);
pub(super) const BUTTON: Color32 = Color32::from_rgb(89, 51, 204);
pub(super) const LIGHT: Color32 = Color32::from_rgb(194, 184, 224);
pub(super) const SOFT: Color32 = Color32::from_rgb(224, 219, 240);
const DIMMED: Color32 = Color32::from_rgb(163, 148, 209);

const WIDTH: f32 = 570.;
const RAIL: f32 = 170.;
const COMPACT_RAIL: f32 = 60.;
/// Left and right margins of the settings. The right one holds the revert buttons.
const MARGINS: [f32; 2] = [12., 22.];
const HEADER: f32 = 50.;
const FOOTER: f32 = 52.;
const DURATION: f64 = 0.6;
const STRONG: &str = "settings-strong";

/// Points per C# unit: 1.406 on a 1080-point-high window.
pub(super) fn unit(ctx: &Context) -> f32 {
    let size = ctx.screen_rect().size();
    (size.y / 768.).min(size.x / 760.).clamp(0.9, 2.5)
}

pub(super) fn font(ui: &Ui, size: f32, strong: bool) -> FontId {
    let kind = if strong {
        TextStyle::Name(STRONG.into())
    } else {
        TextStyle::Body
    };
    let family = ui
        .style()
        .text_styles
        .get(&kind)
        .map_or(FontFamily::Proportional, |f| f.family.clone());
    FontId::new((size * unit(ui.ctx())).max(10.5), family)
}

/// One line, vertically centred in `r` and cut with an ellipsis.
pub(super) fn line(ui: &Ui, r: Rect, label: &str, font: FontId, color: Color32) {
    if r.width() <= 1. {
        return;
    }
    // Skin names often use CJK brackets, which the default font lacks.
    let mut label = std::borrow::Cow::Borrowed(label);
    for (from, to) in [('《', "«"), ('》', "»"), ('『', "["), ('』', "]")] {
        if label.contains(from) && !ui.ctx().fonts(|f| f.has_glyph(&font, from)) {
            label = label.replace(from, to).into();
        }
    }
    let mut job = egui::text::LayoutJob::simple_singleline(label.into_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width());
    let galley = ui.painter().layout_job(job);
    let at = pos2(r.left(), r.center().y - galley.size().y * 0.5);
    ui.painter().galley(at, galley, color);
}

/// Shared by the drawer and its popups, which start from the global style.
pub(super) fn style(ui: &mut Ui, width: f32) {
    let u = unit(ui.ctx());
    let families = ui.ctx().fonts(|f| f.families());
    let pick = |name: &'static str| {
        let family = FontFamily::Name(name.into());
        if families.contains(&family) {
            family
        } else {
            FontFamily::Proportional
        }
    };
    let (regular, bold) = (pick(REGULAR), pick(BOLD));
    let style = ui.style_mut();
    for (kind, size, least, family) in [
        (TextStyle::Small, 9.5, 10., &regular),
        (TextStyle::Body, 11.8, 12.5, &regular),
        (TextStyle::Button, 11.8, 12.5, &regular),
        (TextStyle::Name(STRONG.into()), 11.8, 12.5, &bold),
    ] {
        style
            .text_styles
            .insert(kind, FontId::new((size * u).max(least), family.clone()));
    }
    style.spacing.item_spacing = vec2(5., 5.) * u;
    style.spacing.button_padding = vec2(9., 5.) * u;
    style.spacing.interact_size.y = (20. * u).max(25.);
    style.spacing.slider_width = (width - 190. * u.max(1.)).clamp(72., 230. * u.max(1.));
    let visuals = &mut style.visuals;
    visuals.override_text_color = Some(TEXT);
    visuals.window_fill = POPUP;
    visuals.selection.bg_fill = BUTTON;
    visuals.selection.stroke = egui::Stroke::new(2_f32, TEXT);
    visuals.extreme_bg_color = SIDE;
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(63, 58, 81);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(111, 97, 180);
    visuals.widgets.hovered.bg_fill = VIOLET;
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(85, 75, 135);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.slider_trailing_fill = true;
}

/// Static, so an open drawer does not keep the client repainting.
fn triangles(p: &Painter, r: Rect, u: f32) {
    const SHAPES: [(f32, f32, f32, bool); 11] = [
        (0.64, 0.17, 100., true),
        (0.36, 0.20, 190., false),
        (0.97, 0.30, 120., true),
        (0.62, 0.31, 170., false),
        (0.12, 0.38, 90., true),
        (0.50, 0.52, 110., true),
        (0.55, 0.50, 240., false),
        (0.86, 0.66, 150., false),
        (0.20, 0.72, 160., true),
        (0.70, 0.86, 130., true),
        (0.30, 0.95, 210., false),
    ];
    let fill = Color32::from_rgba_unmultiplied(45, 44, 80, 8);
    let edge = Color32::from_rgba_unmultiplied(58, 56, 95, 10);
    for (x, y, size, solid) in SHAPES {
        let c = r.min + r.size() * vec2(x, y);
        let (w, h) = (size * u * 0.5, size * u * 0.433);
        let points = vec![c - vec2(0., h), c + vec2(w, h), c + vec2(-w, h)];
        p.add(if solid {
            egui::Shape::convex_polygon(points, fill, egui::Stroke::NONE)
        } else {
            egui::Shape::closed_line(points, egui::Stroke::new(1.5 * u, edge))
        });
    }
}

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
        if reduced(ctx) {
            return;
        }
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
    /// Leave the editor pane, keeping the draft and the drawer open.
    pub back: bool,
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
        let u = unit(ctx);
        let now = ctx.input(|i| i.time);
        let focus = motion.start.is_none();
        let mut t = (now - *motion.start.get_or_insert(now)) / DURATION;
        if reduced(ctx) {
            t = 1.;
        }
        if t < 1. {
            ctx.request_repaint();
        }
        let width = screen.width().min(WIDTH * u);
        let left = screen.left() - width * (1. - ease(t));
        let base = pos2(left, screen.top());
        let panel = Rect::from_min_size(base, vec2(width, screen.height()));
        let mut state = Self {
            width,
            outside: false,
            focus,
            popup: ctx.memory(|m| m.any_popup_open()),
            close: false,
            back: false,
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
                let rail = if width < 520. * u {
                    COMPACT_RAIL * u
                } else {
                    RAIL * u
                };
                let sidebar = panel.with_max_x(left + rail);
                let body = panel.with_min_x(sidebar.right());
                let header = body.with_max_y(panel.top() + HEADER * u);
                let footer = body.with_min_y(body.bottom() - FOOTER * u);
                let content = body.with_min_y(header.bottom()).with_max_y(footer.top());
                ui.painter().rect_filled(panel, 0, PANEL);
                triangles(&ui.painter().with_clip_rect(body), body, u);
                for r in [sidebar, header, footer] {
                    ui.painter().rect_filled(r, 0, SIDE);
                }
                for x in 0..10 {
                    ui.painter().vline(
                        panel.right() + x as f32,
                        panel.y_range(),
                        (1., Color32::from_black_alpha(55 - x * 6)),
                    );
                }
                ui.shrink_clip_rect(panel);
                style(ui, body.width());
                draw(ui, &mut state, sidebar, header, content, footer);
            });
        state
    }

    pub fn search(&mut self, ui: &mut Ui, bounds: Rect, query: &mut String, enabled: bool) {
        let u = unit(ui.ctx());
        let field = Rect::from_min_max(
            bounds.min + vec2(MARGINS[0], 5.) * u,
            bounds.max - vec2(MARGINS[1], 5.) * u,
        );
        ui.painter().rect_filled(field, 5. * u, ROW);
        let row = Rect::from_center_size(field.center(), vec2(field.width(), 21. * u))
            .with_min_x(field.left() + 5. * u)
            .with_max_x(field.right() - 40. * u);
        let mut input = child(ui, row, "fixed-search");
        let size = font(ui, 14., false);
        let response = input.add_enabled(
            enabled,
            egui::TextEdit::singleline(query)
                .hint_text(egui::RichText::new("type to search").color(MUTED))
                .frame(false)
                .vertical_align(egui::Align::Center)
                .font(size)
                .desired_width(input.available_width()),
        );
        if enabled
            && (self.focus
                || crate::shortcuts::consume(ui.ctx(), crate::shortcuts::Command::FindSettings))
        {
            response.request_focus();
        }
        let end = field.right_center() - vec2(20. * u, 0.);
        if query.is_empty() {
            let (p, pen) = (ui.painter(), egui::Stroke::new(3. * u, TEXT));
            let c = end - vec2(2., 2.) * u;
            p.circle_stroke(c, 6. * u, pen);
            p.line_segment([c + vec2(4.5, 4.5) * u, c + vec2(10., 10.) * u], pen);
            return;
        }
        let r = ui
            .interact(
                Rect::from_center_size(end, vec2(30., 30.) * u),
                Id::new("settings-clear"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Clear search");
        let pen = egui::Stroke::new(2. * u, if r.hovered() { TEXT } else { MUTED });
        for x in [-5., 5.] {
            ui.painter()
                .line_segment([end - vec2(x, 5.) * u, end + vec2(x, 5.) * u], pen);
        }
        if r.clicked() {
            query.clear();
            response.request_focus();
        }
    }

    /// Header of the editor pane, in place of the search field.
    pub fn pane(&mut self, ui: &Ui, bounds: Rect, title: &str) {
        let u = unit(ui.ctx());
        let r = Rect::from_min_max(
            bounds.min + vec2(MARGINS[0], 5.) * u,
            bounds.max - vec2(MARGINS[1], 5.) * u,
        );
        let response = ui
            .interact(r, Id::new("settings-pane-back"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Back to Appearance (Esc)");
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                "Back to Appearance",
            )
        });
        let lit = response.hovered() || response.has_focus();
        let t = animate(
            ui.ctx(),
            response.id.with("lit"),
            if lit { 1. } else { 0. },
            0.,
            0.2,
            out_quint,
        );
        ui.painter()
            .rect_filled(r, 5. * u, ROW.lerp_to_gamma(BUTTON, t));
        controls::icon_scaled(
            ui.painter(),
            r.left_center() + vec2(18. - 3. * t, 0.) * u,
            Icon::Back,
            TEXT,
            0.85 * u,
        );
        let label = r.with_min_x(r.left() + 36. * u);
        line(ui, label, title, font(ui, 14., false), TEXT);
        self.back |= response.clicked();
    }

    pub fn footer(&mut self, ui: &mut Ui, bounds: Rect, changed: bool, pane: bool) {
        let u = unit(ui.ctx());
        let row = Rect::from_min_max(
            bounds.min + vec2(MARGINS[0], 7.) * u,
            bounds.max - vec2(MARGINS[1], 7.) * u,
        );
        let space = (row.width() - 10. * u) / 3.;
        for (i, label) in ["Back", "Reset", "Apply"].into_iter().enumerate() {
            let rect = Rect::from_min_size(
                row.min + vec2(i as f32 * (space + 5. * u), 0.),
                vec2(space, row.height()),
            );
            let response = ui
                .interact(rect, Id::new(("settings-action", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let fill = match (i == 2, response.hovered()) {
                (true, true) => VIOLET,
                (true, false) => BUTTON,
                (false, true) => Color32::from_rgb(65, 59, 86),
                (false, false) => Color32::from_rgb(52, 49, 63),
            };
            ui.painter().rect_filled(rect, 5. * u, fill);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                font(ui, 13., true),
                TEXT,
            );
            if i == 2 && changed {
                ui.painter()
                    .circle_filled(rect.right_center() - vec2(10. * u, 0.), 2.5 * u, TEXT);
            }
            if response.clicked() {
                match i {
                    0 if pane => self.back = true,
                    0 => self.close = true,
                    1 => self.reset = true,
                    _ => self.apply = true,
                }
            }
            response.on_hover_text(match i {
                0 if pane => "Back to Appearance",
                0 => "Discard changes",
                1 => "Reset draft to defaults",
                _ => "Save and close",
            });
        }
    }
}

/// Scrollable area. The right margin stays inside it, for the revert buttons.
pub(super) fn viewport(ui: &mut Ui, bounds: Rect) -> Ui {
    let u = unit(ui.ctx());
    child(
        ui,
        bounds.with_min_x(bounds.left() + MARGINS[0] * u),
        "settings-viewport",
    )
}

pub(super) fn content_width(ui: &Ui) -> f32 {
    ui.available_width() - MARGINS[1] * unit(ui.ctx())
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
        Catch => Icon::Game,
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

/// Returns whether an entry was chosen.
pub(super) fn nav(ui: &mut Ui, bounds: Rect, current: &mut Category, query: &str) -> bool {
    let u = unit(ui.ctx());
    let mut rail = child(ui, bounds, "settings-nav");
    let compact = bounds.width() < 100. * u;
    rail.spacing_mut().item_spacing.y = 0.;
    let mut destination = None;
    egui::ScrollArea::vertical()
        .id_salt("sections")
        .show(&mut rail, |ui| {
            ui.add_space(4. * u);
            let mut last = "";
            for &c in Category::ALL.iter().filter(|c| visible(**c, query)) {
                let group = c.info().0;
                if last != group {
                    if compact {
                        ui.add_space(6. * u);
                    } else {
                        let size = vec2(ui.available_width(), 28. * u);
                        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                        let r = r.with_min_x(r.left() + 20. * u);
                        line(ui, r, group, font(ui, 9.6, true), MUTED);
                    }
                    last = group;
                }
                let active = c == *current;
                let small = matches!(
                    c,
                    Category::Osu | Category::Taiko | Category::Catch | Category::Mania
                );
                let scale = if small && !compact { 0.8 } else { 1. };
                let indent = if small && !compact { 20. } else { 0. };
                let size = vec2(ui.available_width(), 46. * scale * u);
                let (r, response) = ui.allocate_exact_size(size, Sense::click());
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
                entry(ui, r, c, &response, [active, compact], [scale, indent]);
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
                    if items.len() < 2 {
                        continue;
                    }
                    for title in items {
                        let size = vec2(ui.available_width(), 24. * u);
                        let (r, response) = ui.allocate_exact_size(size, Sense::click());
                        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let lit = response.hovered() || response.has_focus();
                        let label = r
                            .with_min_x(r.left() + 50. * u)
                            .with_max_x(r.right() - 5. * u);
                        let ink = if lit { TEXT } else { DIMMED };
                        line(ui, label, &title, font(ui, 10.4, false), ink);
                        if response.clicked() {
                            destination = Some(title);
                        }
                    }
                }
            }
            ui.add_space(20. * u);
        });
    let chosen = destination.is_some();
    if let Some(title) = destination {
        go_to(ui.ctx(), &title);
    }
    chosen
}

fn entry(
    ui: &Ui,
    r: Rect,
    c: Category,
    response: &egui::Response,
    [active, compact]: [bool; 2],
    [scale, indent]: [f32; 2],
) {
    if !ui.is_rect_visible(r) {
        return;
    }
    let u = unit(ui.ctx());
    let lit = response.hovered() || response.has_focus();
    let fade = |name: &str, on: bool| {
        animate(
            ui.ctx(),
            response.id.with(name),
            if on { 1. } else { 0. },
            0.,
            0.3,
            out_quint,
        )
    };
    let (hover, chosen) = (fade("lit", lit), fade("active", active));
    let tile = r.shrink2(vec2(5. + indent, 2.5 * scale) * u);
    let p = ui.painter();
    p.rect_filled(
        tile,
        5. * u,
        TILE.lerp_to_gamma(Color32::from_rgb(58, 53, 77), hover),
    );
    if chosen > 0. {
        let bar = Rect::from_center_size(
            pos2(
                tile.left() + if compact { 3. } else { 11. } * u,
                r.center().y,
            ),
            vec2(3.5, 4. + 14. * chosen) * u,
        );
        p.rect_filled(bar, 1.5 * u, VIOLET.gamma_multiply(chosen));
    }
    let ink = DIMMED
        .lerp_to_gamma(LIGHT, hover)
        .lerp_to_gamma(TEXT, chosen);
    let x = if compact {
        r.width() * 0.5
    } else {
        (37. + indent) * u
    };
    controls::icon_scaled(
        p,
        pos2(r.left() + x, r.center().y),
        icon(c),
        ink,
        1.05 * scale * u,
    );
    if !compact {
        let label = r
            .with_min_x(r.left() + (55. + indent) * u)
            .with_max_x(tile.right() - 3. * u);
        line(ui, label, c.title(), font(ui, 13.4 * scale, false), ink);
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
    #[cfg(test)]
    ui.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<String>>(super::find::met_id())
            .push(title.into());
    });
    jump(ui, title);
}

fn jump_id() -> Id {
    Id::new("settings-jump")
}

/// The next page drawn scrolls to this setting or part.
pub(super) fn go_to(ctx: &Context, label: &str) {
    ctx.data_mut(|d| {
        d.insert_temp(jump_id(), label.to_owned());
        d.remove::<Lit>(Id::new("settings-lit"));
    });
}

fn asked(ui: &Ui, title: &str) -> bool {
    ui.data_mut(|d| {
        let here = d.get_temp::<String>(jump_id()).as_deref() == Some(title);
        if here {
            d.remove::<String>(jump_id());
        }
        here
    })
}

fn jump(ui: &mut Ui, title: &str) {
    if asked(ui, title) {
        ui.scroll_to_cursor(Some(egui::Align::Min));
    }
}

/// The setting opened from the search, lit for a moment.
#[derive(Clone)]
struct Lit {
    label: String,
    at: f64,
}
const LIT: f64 = 1.6;

/// Where a setting starts. The search can lead there.
pub(crate) fn reach(ui: &mut Ui, label: &str) {
    let lit = reached(ui, label, 30.);
    light(ui, 30., lit);
}

/// The same for a name with its control under it.
pub(crate) fn reach_pair(ui: &mut Ui, label: &str) {
    let lit = reached(ui, label, PAIR);
    light(ui, PAIR, lit);
}
const PAIR: f32 = 52.;

fn light(ui: &Ui, height: f32, lit: f32) {
    if lit > 0. {
        let u = unit(ui.ctx());
        let row = vec2(ui.available_width(), height * u);
        let row = Rect::from_min_size(ui.cursor().min, row);
        ui.painter().rect_filled(
            row.expand2(vec2(5., 1.) * u),
            5. * u,
            VIOLET.gamma_multiply(0.45 * lit),
        );
    }
}

/// How lit a setting of this height is, from 0 to 1, for one that draws its own row.
pub(super) fn reached(ui: &mut Ui, label: &str, height: f32) -> f32 {
    let id = Id::new("settings-lit");
    let now = ui.input(|i| i.time);
    let row = Rect::from_min_size(
        ui.cursor().min,
        vec2(ui.available_width(), height * unit(ui.ctx())),
    );
    if asked(ui, label) {
        ui.scroll_to_rect(row, Some(egui::Align::Center));
        let label = label.to_owned();
        ui.data_mut(|d| d.insert_temp(id, Lit { label, at: now }));
    }
    #[cfg(test)]
    ui.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<String>>(super::find::met_id())
            .push(label.into());
    });
    let lit = ui.data(|d| d.get_temp::<Lit>(id));
    let Some(lit) = lit.filter(|lit| lit.label == label) else {
        return 0.;
    };
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(Id::new("settings-landed"), row.top()));
    let left = 1. - ((now - lit.at) / LIT) as f32;
    if left > 0. {
        ui.ctx().request_repaint();
    }
    (left * 2.).clamp(0., 1.)
}

/// What the page does not have is not looked for on the next one.
pub(super) fn end_sections(ui: &Ui) {
    ui.data_mut(|d| d.remove::<String>(jump_id()));
}
