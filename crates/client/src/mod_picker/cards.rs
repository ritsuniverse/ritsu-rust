//! Search, category filters and mod cards.
use super::*;
use egui::{Align2, CursorIcon, Rect, Response, Sense, Vec2, WidgetInfo, WidgetType};

/// Active mods that enabling this one would switch off.
fn replaced(draft: &PlayConfig, code: &str, all: &[Entry]) -> Vec<&'static str> {
    if empty(draft) || draft.active(code) {
        return Vec::new();
    }
    let mut next = draft.clone();
    next.toggle(code);
    all.iter()
        .filter(|entry| draft.active(entry.code) && !next.active(entry.code))
        .map(|entry| entry.code)
        .collect()
}

fn alone(code: &str) -> PlayConfig {
    let mut config = PlayConfig::standard(0);
    config.toggle(code);
    config
}

fn incompatible(code: &str, all: &[Entry]) -> Vec<&'static str> {
    all.iter()
        .filter(|other| other.code != code && !replaced(&alone(other.code), code, all).is_empty())
        .map(|other| other.code)
        .collect()
}

fn matches(entry: &Entry, query: &str) -> bool {
    query.is_empty()
        || [entry.code, entry.name, entry.description]
            .iter()
            .any(|text| text.to_lowercase().contains(query))
}

/// The exact acronym or name wins over the first partial match.
fn best(shown: &[Entry], query: &str) -> Option<Entry> {
    shown
        .iter()
        .find(|entry| entry.code.to_lowercase() == query || entry.name.to_lowercase() == query)
        .or(shown.first())
        .copied()
}

impl Picker {
    pub(super) fn cards(&mut self, ui: &mut Ui, draft: &mut PlayConfig, s: f32, wide: bool) {
        let width = ui.available_width();
        let search = controls::search(ui, &mut self.search, "Search mods", width);
        let all = entries();
        let active = all.iter().filter(|entry| draft.active(entry.code)).count();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6., 6.);
            let mut choice = |ui: &mut Ui, label: &str, filter: Filter| {
                if controls::button(ui, label, self.filter == filter).clicked() {
                    self.filter = filter;
                }
            };
            choice(ui, "All", Filter::All);
            choice(ui, &format!("Selected ({active})"), Filter::Selected);
            for (index, (name, _)) in GROUPS.iter().enumerate() {
                if all.iter().any(|entry| group(entry.code) == index) {
                    choice(ui, name, Filter::Group(index));
                }
            }
        });

        let query = self.search.trim().to_lowercase();
        let shown: Vec<Entry> = all
            .iter()
            .filter(|entry| match self.filter {
                Filter::All => true,
                Filter::Selected => draft.active(entry.code),
                Filter::Group(index) => group(entry.code) == index,
            })
            .filter(|entry| matches(entry, &query))
            .copied()
            .collect();
        let mut chosen = None;
        if search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !query.is_empty() {
            chosen = best(&shown, &query);
            search.request_focus();
        }

        ScrollArea::vertical()
            .id_salt("mod-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if shown.is_empty() {
                    let text = if self.filter == Filter::Selected && query.is_empty() {
                        "No mods selected."
                    } else {
                        "No mods match this search."
                    };
                    ui.label(RichText::new(text).color(SECONDARY));
                }
                // Keep the cards clear of the floating scroll bar.
                let width = ui.available_width() - 10.;
                let gap = 8.;
                let columns = ((width + gap) / (240. * s + gap)).floor().clamp(1., 3.);
                let size = vec2((width - gap * (columns - 1.)) / columns, 58. * s);
                for (index, (name, tint)) in GROUPS.into_iter().enumerate() {
                    let members: Vec<_> = shown
                        .iter()
                        .filter(|entry| group(entry.code) == index)
                        .copied()
                        .collect();
                    if members.is_empty() {
                        continue;
                    }
                    ui.add_space(4. * s);
                    ui.label(RichText::new(name).size(14. * s).strong().color(tint));
                    for row in members.chunks(columns as usize) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for &entry in row {
                                if card(ui, size, s, entry, draft, &all, tint).clicked() {
                                    chosen = Some(entry);
                                }
                            }
                        });
                    }
                }
            });
        if let Some(entry) = chosen {
            draft.toggle(entry.code);
            if wide && entry.customisable() && draft.active(entry.code) {
                self.page = Page::Settings;
            }
        }
    }
}

fn card(
    ui: &mut Ui,
    size: Vec2,
    s: f32,
    entry: Entry,
    draft: &PlayConfig,
    all: &[Entry],
    tint: Color32,
) -> Response {
    let active = draft.active(entry.code);
    let (r, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, active, entry.name));
    if ui.is_rect_visible(r) {
        let replaced = replaced(draft, entry.code, all);
        let p = ui.painter();
        let lit = response.hovered() || response.has_focus();
        let base = if lit { CONTROL } else { RAISED };
        let fill = if active {
            base.lerp_to_gamma(tint, 0.28)
        } else {
            base
        };
        controls::plate(p, r, fill, fill);
        let tag = Rect::from_min_size(r.min, vec2(62. * s, r.height()));
        let tag_fill = if active { tint } else { BACKGROUND };
        controls::plate(p, tag, tag_fill, tag_fill);
        text(
            p,
            tag.center() - vec2(2. * s, 0.),
            Align2::CENTER_CENTER,
            entry.code,
            if entry.code.len() > 3 { 14. } else { 18. } * s,
            if active { BACKGROUND } else { tint },
        );
        let body = r
            .with_min_x(tag.right() + 8. * s)
            .with_max_x(r.right() - 12. * s);
        let top = body.with_max_y(r.center().y + 2. * s);
        controls::caption(
            ui,
            top.with_max_x(body.right() - 46. * s),
            entry.name,
            15. * s,
            TEXT,
        );
        let mut own = alone(entry.code);
        if let Some(values) = draft.parameters.get(entry.code) {
            own.parameters.insert(entry.code.into(), values.clone());
        }
        text(
            ui.painter(),
            top.right_center(),
            Align2::RIGHT_CENTER,
            format!("×{:.2}", own.multiplier()),
            13. * s,
            SECONDARY,
        );
        let (note, color) = if replaced.is_empty() {
            (entry.description.to_owned(), SECONDARY)
        } else {
            (format!("Replaces {}", replaced.join(", ")), PINK)
        };
        controls::caption(ui, body.with_min_y(r.center().y), &note, 12. * s, color);
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_ui(|ui| {
            ui.set_max_width(320. * s);
            ui.label(entry.description);
            // The full rule stays available when nothing conflicts yet.
            let others = incompatible(entry.code, all);
            if !others.is_empty() {
                ui.label(format!("Incompatible with {}", others.join(", ")));
            }
            if alone(entry.code).practice_only() {
                ui.label(RichText::new(PRACTICE).color(WARNING));
            }
            if let Some(key) = keys::shortcut(entry.code) {
                ui.label(RichText::new(format!("Shortcut: {}", key.name())).color(SECONDARY));
            }
            if entry.customisable() {
                ui.label(RichText::new("Has settings").color(SECONDARY));
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflicts_name_only_the_mods_being_replaced() {
        let all = entries();
        let check = |bits, code| replaced(&PlayConfig::standard(bits), code, &all);
        assert_eq!(check(mods::HR | mods::HD, "EZ"), ["HR"]);
        assert_eq!(check(mods::NC, "DT"), ["NC"]);
        assert_eq!(check(mods::DT | mods::HD, "DC"), ["DT"]);
        assert!(check(mods::HD, "HR").is_empty());
        assert!(check(mods::HD, "HD").is_empty());
        assert!(incompatible("DC", &all).contains(&"HT"));
    }

    #[test]
    fn exact_search_wins_over_the_first_partial_match() {
        let all = entries();
        let shown: Vec<_> = all.iter().filter(|e| matches(e, "hd")).copied().collect();
        assert_eq!(best(&shown, "hd").unwrap().code, "HD");
        assert_eq!(best(&all, "hard rock").unwrap().code, "HR");
        assert!(best(&[], "hd").is_none());
    }
}
