//! Commands that answer while a value is typed.
use super::{
    reports::{pp, Goal},
    *,
};
use crate::sessions::Pace;
use ritsu_client::finder::Icon;
use ritsu_framework::ui::drawing;

/// 175.00 → 175, 87.45 → 87.5
fn short(bpm: f64) -> String {
    let text = format!("{bpm:.1}");
    text.strip_suffix(".0").unwrap_or(&text).into()
}
fn number(text: &str) -> Option<f64> {
    let value: f64 = text.trim().replace(',', ".").parse().ok()?;
    (value.is_finite() && value > 0.).then_some(value)
}
fn row(name: impl Into<String>, note: impl Into<String>) -> Row {
    let name = name.into();
    Row {
        note: note.into(),
        ..Row::new("answer", name)
    }
}
fn one(row: Row, choice: Choice) -> Result<Report, String> {
    Ok(Report {
        rows: vec![(row, choice)],
        ..Default::default()
    })
}
fn why(name: impl Into<String>, note: impl Into<String>) -> Result<Report, String> {
    one(Row::reason(name, note), Choice::Info)
}

impl App {
    /// The rows of a command, for the text after it.
    pub(super) fn answer(&mut self, name: &'static str, text: &str) -> Result<Report, String> {
        if let Some(mode) = self.modes.mode {
            match name {
                "mods save" => {
                    return self.name_row(text, tr("command.for_preset"), |name| {
                        Choice::Run("mods save", name)
                    })
                }
                "mods load" | "mods delete" => return self.preset_rows(mode, name),
                "mods" => return self.combination_rows(mode, text),
                "rate" => return self.rate_row(text),
                "strains" | "simulate" => return self.mode_analysis(name, text),
                _ => {}
            }
        }
        match name {
            "whatif" | "reach" => self.goal(text, name == "reach"),
            "bpm" => self.pace(text),
            "session save" => {
                if text.is_empty() {
                    return why(tr("command.type_name"), tr("command.for_session"));
                }
                let taken = self.session_choices()?;
                let taken = taken
                    .iter()
                    .any(|(name, _)| name.to_lowercase() == text.to_lowercase());
                let note = if taken {
                    tr("command.replaces").into()
                } else {
                    self.session_label()
                };
                let save = fill("command.save_as", &[("name", &text)]);
                one(row(save, note), Choice::SaveSession(text.into()))
            }
            "session load" | "session delete" => {
                let delete = name == "session delete";
                let rows = self.session_choices()?.into_iter().map(|(session, label)| {
                    let row = Row {
                        sure: delete,
                        keep: delete,
                        icon: Icon::Drawing(if delete {
                            drawing::TRASH
                        } else {
                            drawing::FOLDER
                        }),
                        ..row(&session[..], label)
                    };
                    (row, Choice::Run(name, session))
                });
                Ok(Report {
                    rows: rows.collect(),
                    ..Default::default()
                })
            }
            "mods" => {
                let rows = self.presets.iter().map(|preset| {
                    let row = Row {
                        icon: Icon::Drawing(drawing::MODS),
                        chips: ritsu_client::finder::codes(&preset.config),
                        ..row(&preset.name[..], "")
                    };
                    (row, Choice::Run(name, preset.name.clone()))
                });
                Ok(Report {
                    rows: rows.collect(),
                    ..Default::default()
                })
            }
            "queue remove" | "queue up" | "queue down" => {
                let queue = self.ui.command_queue();
                let library = self.browser_library();
                let last = queue.len().saturating_sub(1);
                let rows = queue.iter().enumerate().filter(|(at, _)| match name {
                    "queue up" => *at > 0,
                    "queue down" => *at < last,
                    _ => true,
                });
                let rows = rows.map(|(at, item)| {
                    let values = [
                        ("at", (at + 1).to_string()),
                        ("of", queue.len().to_string()),
                    ];
                    let [at_, of] = &values;
                    let place = fill("command.place", &[(at_.0, &at_.1), (of.0, &of.1)]);
                    let known = item.filter(|item| *item < library.maps.len());
                    let row = match known {
                        Some(item) => {
                            let map = ritsu_client::finder::difficulty(&library.maps, item);
                            Row {
                                note: format!("{place} · {}", library.maps[item].version),
                                ..map
                            }
                        }
                        None => row(tr("command.missing"), place),
                    };
                    let row = Row { keep: true, ..row };
                    (row, Choice::Run(name, (at + 1).to_string()))
                });
                Ok(Report {
                    rows: rows.collect(),
                    ..Default::default()
                })
            }
            _ => self.command_report(name, text),
        }
    }

    fn name_row(
        &self,
        text: &str,
        what: &str,
        run: impl FnOnce(String) -> Choice,
    ) -> Result<Report, String> {
        if text.is_empty() {
            return why(tr("command.type_name"), what);
        }
        let row = Row {
            chips: self.active_mods(),
            ..row(fill("command.save_as", &[("name", &text)]), "")
        };
        one(row, run(text.into()))
    }

    fn rate_row(&self, text: &str) -> Result<Report, String> {
        let now = format!("{:.2}×", self.mode_rate());
        if text.is_empty() {
            return why(tr("command.type_rate"), now);
        }
        match number(text.trim_end_matches(['x', '×'])) {
            Some(rate) if (0.5..=2.).contains(&rate) => {
                let name = fill("command.set_rate", &[("rate", &format!("{rate:.2}×"))]);
                one(row(name, now), Choice::Run("rate", rate.to_string()))
            }
            _ => why(tr("command.out_of_reach"), "0.50× – 2.00×"),
        }
    }

    fn pace(&mut self, text: &str) -> Result<Report, String> {
        let keep = text
            .split_whitespace()
            .any(|word| word.eq_ignore_ascii_case("--keep-ar"));
        let target: Vec<_> = text
            .split_whitespace()
            .filter(|word| !word.eq_ignore_ascii_case("--keep-ar"))
            .collect();
        let target = target.join(" ");
        let known = self.tempo_of(keep)?;
        let base = known.reference;
        let here = fill("command.bpm_is", &[("bpm", &short(base))]);
        if target.is_empty() {
            return why(tr("command.type_bpm"), here);
        }
        if number(&target).is_none() {
            return why(tr("command.bpm_positive"), here);
        }
        let Pace { rate, ar } = match known.at(&target) {
            Ok(pace) => pace,
            Err(error) => {
                let reachable = number(&target)
                    .is_some_and(|bpm| (0.5..=2.).contains(&((bpm / base * 100.).round() / 100.)));
                if reachable {
                    return Err(error);
                }
                let (low, high) = ((base / 2.).ceil(), (base * 2.).floor());
                let between = fill("command.bpm_between", &[("low", &low), ("high", &high)]);
                return why(tr("command.out_of_reach"), between);
            }
        };
        let mut note = if rate == 1. {
            tr("command.original_speed").to_string()
        } else {
            format!("{rate:.2}×")
        };
        if let Some(ar) = ar {
            note.push_str(&format!(" · AR {ar:.1}"));
        }
        let name = fill("command.set_bpm", &[("bpm", &short(base * rate))]);
        let mut report = one(row(name, note), Choice::Tempo(text.into()))?;
        if known.changes {
            let other = row(tr("command.other_tempo"), tr("command.tempo_changes"));
            report.rows.push((other, Choice::Run("bpm", text.into())));
        }
        Ok(report)
    }

    fn goal(&mut self, text: &str, reach: bool) -> Result<Report, String> {
        let player = self.ui.player_name();
        let known = self.projection()?;
        let now = known.now;
        let has = fill("command.has_pp", &[("name", &player), ("pp", &pp(now))]);
        if text.is_empty() {
            let ask = if reach {
                tr("command.type_total")
            } else {
                tr("command.type_score")
            };
            return why(ask, has);
        }
        let amount = number(text.trim_end_matches("pp")).filter(|pp| *pp <= 1e7);
        let Some(amount) = amount else {
            return why(tr("command.pp_positive"), has);
        };
        let answer = if reach {
            match known.reach(amount) {
                Goal::Reached => row(tr("command.already_reached"), has),
                Goal::Needs(score) => row(
                    pp(score.ceil()),
                    fill("command.to_reach", &[("pp", &pp(amount))]),
                ),
            }
        } else {
            let then = known.after(amount);
            let note = if then > now {
                fill("command.with_pp", &[("pp", &pp(amount))])
            } else {
                tr("command.already_better").into()
            };
            row(format!("{} → {}", pp(now), pp(then)), note)
        };
        one(answer, Choice::Info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> (tempfile::TempDir, App) {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        app.ui.reveal_map();
        (dir, app)
    }
    fn first(app: &mut App, name: &'static str, text: &str) -> (Row, Choice) {
        app.answer(name, text).unwrap().rows.remove(0)
    }

    #[test]
    fn a_bpm_says_what_it_would_do_then_does_it() {
        let (_dir, mut app) = app();
        let base = app.tempo_of(false).unwrap().reference;
        let (row, _) = first(&mut app, "bpm", "");
        assert_eq!(row.name, "Type a target BPM");
        assert!(row.note.contains(&short(base)));
        let far = (base * 3.).to_string();
        assert_eq!(first(&mut app, "bpm", &far).0.name, "Out of reach");
        assert_eq!(first(&mut app, "bpm", "fast").1, Choice::Info);
        let text = format!("{} --keep-ar", base * 1.5);
        let (row, choice) = first(&mut app, "bpm", &text);
        assert!(row.note.starts_with("1.50× · AR "), "{}", row.note);
        app.invoke(&mut Audio::default(), choice).unwrap();
        assert_eq!(app.config.rate(), 1.5);
        assert!(app.config.active("DA"));
    }

    #[test]
    fn a_session_is_saved_replaced_loaded_and_deleted() {
        let (_dir, mut app) = app();
        let mut audio = Audio::default();
        assert_eq!(first(&mut app, "session save", "").1, Choice::Info);
        for mods in [ritsu_contracts::mods::HD, ritsu_contracts::mods::HR] {
            app.config = ritsu_contracts::profiles::PlayConfig::standard(mods);
            let (_, save) = first(&mut app, "session save", "Aim");
            app.invoke(&mut audio, save).unwrap();
        }
        let (row, _) = first(&mut app, "session save", "aim");
        assert_eq!(row.note, "Replaces the session with this name");
        assert_eq!(app.session_choices().unwrap().len(), 1);
        app.config = ritsu_contracts::profiles::PlayConfig::standard(0);
        let (_, load) = first(&mut app, "session load", "");
        app.invoke(&mut audio, load).unwrap();
        assert!(app.config.active("HR"));
        let (row, delete) = first(&mut app, "session delete", "");
        assert!(row.sure && row.keep);
        app.invoke(&mut audio, delete).unwrap();
        assert!(app.session_choices().unwrap().is_empty());
    }

    #[test]
    fn a_goal_asks_for_a_number() {
        let (_dir, mut app) = app();
        assert_eq!(first(&mut app, "reach", "").0.name, "Type a profile total");
        for wrong in ["NaN", "-3", "many", "1e9"] {
            let (row, _) = first(&mut app, "whatif", wrong);
            assert_eq!(row.name, "PP is a positive number");
        }
        assert!(first(&mut app, "whatif", "120")
            .0
            .name
            .starts_with("0 pp → "));
        assert!(first(&mut app, "reach", "100").0.note.contains("100 pp"));
    }
}
