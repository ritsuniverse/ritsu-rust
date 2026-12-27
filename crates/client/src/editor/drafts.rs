//! What can be started, and what was already.
use super::*;
use egui::UiBuilder;

impl Screen {
    pub(super) fn drafts(&self, ui: &mut Ui, around: &Around<'_>, screen: Rect, u: f32) -> Do {
        let mut asked = Do::None;
        let head = screen.with_max_y(screen.top() + bench::HEAD * u);
        header(
            ui,
            head,
            u,
            drawing::PENCIL,
            tr("editor.title"),
            tr("editor.note"),
        );
        let width = (118. * u).min(screen.width() - 6. * u);
        let foot = screen.bottom() - 9.6 * u;
        let body = Rect::from_min_max(
            pos2(screen.center().x - width * 0.5, head.bottom() + 2. * u),
            pos2(screen.center().x + width * 0.5, foot),
        );
        let copy = match &around.selected {
            Some(name) => fill("editor.copy_note", &[("name", name)]),
            None => tr("editor.copy_none").to_owned(),
        };
        let cards = [
            (
                Do::New,
                drawing::NOTE,
                tr("editor.new"),
                tr("editor.new_note"),
                true,
            ),
            (
                Do::Fork,
                drawing::GROUP,
                tr("editor.copy"),
                &copy,
                around.selected.is_some(),
            ),
            (
                Do::OpenMapper,
                drawing::WAND,
                "Mapperatorinator",
                tr("editor.mapper_note"),
                true,
            ),
        ];
        let gap = 1.6 * u;
        let wide = (body.width() - 2. * gap) / 3.;
        for (i, (what, icon, name, note, on)) in cards.into_iter().enumerate() {
            let at = body.min + vec2(i as f32 * (wide + gap), 0.);
            let cell = Rect::from_min_size(at, vec2(wide, 13. * u));
            if card(
                ui,
                Id::new(("editor-start", i)),
                cell,
                u,
                icon,
                name,
                note,
                on,
            ) {
                asked = what;
            }
        }
        let title = Label::new(1.6 * u, LILAC).bold();
        let at = pos2(body.left(), body.top() + 16.6 * u);
        title.at(ui.painter(), at, Align2::LEFT_CENTER, tr("editor.drafts"));
        let list = body.with_min_y(body.top() + 18.6 * u);
        if around.drafts.is_empty() {
            let label = Label::new(1.65 * u, SECONDARY);
            let at = list.center_top() + vec2(0., 5. * u);
            label.at(ui.painter(), at, Align2::CENTER_TOP, tr("editor.no_drafts"));
        } else if let Some(i) = rows(ui, around.drafts, list, u) {
            asked = Do::Open(i);
        }
        footer::bar(ui, screen, u);
        if footer::back(ui, Id::new("editor-back"), footer::back_place(screen, u), u) {
            asked = Do::Back;
        }
        asked
    }
}

fn rows(ui: &mut Ui, drafts: &[Row], view: Rect, u: f32) -> Option<usize> {
    let id = Id::new("editor-drafts");
    let step = 6.8 * u;
    let mut scroll = Scroll::load(ui, id);
    scroll.update(ui, id, view, drafts.len() as f32 * step, u);
    let mut inner = ui.new_child(UiBuilder::new().max_rect(view));
    inner.set_clip_rect(view);
    let ui = &inner;
    let mut asked = None;
    for (i, draft) in drafts.iter().enumerate() {
        let top = view.top() + i as f32 * step - scroll.offset();
        let cell = Rect::from_min_size(pos2(view.left(), top), vec2(view.width(), 6. * u));
        if !cell.intersects(view) {
            continue;
        }
        let shape = Panel::new(SURFACE).rounded(0.9 * u);
        let on = draft.objects.is_some();
        let sense = if on { Sense::click() } else { Sense::hover() };
        let hit = press_with(ui, id.with(i), &shape, cell, sense);
        let p = ui.painter();
        let light = if on { hit.hover } else { 0. };
        Panel::new(SURFACE.lerp_to_gamma(RAISED, light))
            .rounded(0.9 * u)
            .paint(p, Region::new(cell));
        let inner = cell.shrink2(vec2(2. * u, 0.7 * u));
        let count = match draft.objects {
            Some(n) => count("editor.objects", n),
            None => tr("editor.unreadable").to_owned(),
        };
        let small = Label::new(1.5 * u, SECONDARY);
        let wide = small.measure(ui.ctx(), &count).x;
        small.paint(p, Region::new(inner), Align2::RIGHT_CENTER, &count);
        let text = inner.with_max_x(inner.right() - wide - 2. * u);
        let (up, down) = text.split_top_bottom_at_fraction(0.54);
        let name = Label::new(1.8 * u, TEXT).bold();
        name.paint(p, Region::new(up), Align2::LEFT_CENTER, &draft.title);
        let note = if draft.artist.is_empty() {
            draft.version.clone()
        } else {
            format!("{} · {}", draft.artist, draft.version)
        };
        small.paint(p, Region::new(down), Align2::LEFT_CENTER, &note);
        hit.ring(p, shape, cell, u);
        if hit.clicked && on {
            asked = Some(i);
        }
    }
    scroll.save(ui, id);
    asked
}

#[allow(clippy::too_many_arguments)]
fn card(
    ui: &Ui,
    id: Id,
    cell: Rect,
    u: f32,
    icon: Drawing,
    name: &str,
    note: &str,
    on: bool,
) -> bool {
    let shape = Panel::new(SURFACE).rounded(1.2 * u);
    let sense = if on { Sense::click() } else { Sense::hover() };
    let hit = press_with(ui, id, &shape, cell, sense);
    let light = if on { hit.hover } else { 0. };
    let mut p = ui.painter().clone();
    if !on {
        p.multiply_opacity(0.55);
    }
    Panel::new(SURFACE.lerp_to_gamma(CONTROL, light))
        .rounded(1.2 * u)
        .paint(&p, Region::new(cell));
    let inner = cell.shrink(2. * u);
    icon.paint(&p, inner.min + vec2(1.5, 1.4) * u, 3. * u, PINK, 0.);
    let title = Label::new(1.9 * u, TEXT).bold();
    let head = Region::new(Rect::from_min_size(
        inner.min + vec2(4.2, 0.) * u,
        vec2(inner.width() - 4.2 * u, 2.8 * u),
    ));
    title.paint(&p, head, Align2::LEFT_CENTER, name);
    let small = Label::new(1.5 * u, SECONDARY);
    let mut y = inner.top() + 4.2 * u;
    for line in small.lines(ui.ctx(), note, inner.width()).iter().take(3) {
        small.at(&p, pos2(inner.left(), y), Align2::LEFT_TOP, line);
        y += 2. * u;
    }
    hit.ring(ui.painter(), shape, cell, u);
    on && hit.clicked
}
