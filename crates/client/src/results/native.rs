//! Results for non-standard rulesets. Keep each mode's own hit types.
use super::*;

pub enum Judgements {
    Taiko {
        great: u32,
        ok: u32,
        miss: u32,
        strong: u32,
        bonus: u32,
    },
    Catch {
        fruits: u32,
        droplets: u32,
        miss: u32,
        tiny: u32,
        tiny_miss: u32,
        bananas: u32,
    },
    Mania {
        keys: u8,
        perfect: u32,
        great: u32,
        good: u32,
        ok: u32,
        meh: u32,
        miss: u32,
    },
}

pub struct NativeResult<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub mods: String,
    pub bits: u32,
    pub stars: f64,
    pub replay: bool,
    pub score: u32,
    pub combo: u32,
    pub accuracy: f64,
    pub grade: &'static str,
    pub pp: Option<f64>,
    pub failed: bool,
    pub message: &'a str,
    pub judgements: Judgements,
}

impl Judgements {
    pub fn ruleset(&self) -> ritsu_contracts::profiles::Ruleset {
        use ritsu_contracts::profiles::Ruleset;
        match self {
            Self::Taiko { .. } => Ruleset::Taiko,
            Self::Catch { .. } => Ruleset::Catch,
            Self::Mania { .. } => Ruleset::Mania,
        }
    }

    pub(super) fn mode(&self) -> String {
        match self {
            Self::Taiko { .. } => "osu!taiko".into(),
            Self::Catch { .. } => "osu!catch".into(),
            Self::Mania { keys, .. } => format!("osu!mania {keys}K"),
        }
    }

    fn cells(&self) -> [(&'static str, u32, Color32); 6] {
        match *self {
            Self::Taiko {
                great,
                ok,
                miss,
                strong,
                bonus,
            } => [
                (ritsu_lang::tr("other.great"), great, CYAN),
                ("OK", ok, LIME),
                (ritsu_lang::tr("results.miss"), miss, RED),
                (ritsu_lang::tr("other.strong"), strong, PINK),
                (ritsu_lang::tr("other.bonus"), bonus, BLUE),
                ("", 0, TEXT),
            ],
            Self::Catch {
                fruits,
                droplets,
                miss,
                tiny,
                tiny_miss,
                bananas,
            } => [
                (ritsu_lang::tr("other.fruit"), fruits, CYAN),
                (ritsu_lang::tr("other.droplets"), droplets, LIME),
                (ritsu_lang::tr("results.miss"), miss, RED),
                (ritsu_lang::tr("other.tiny"), tiny, BLUE),
                (ritsu_lang::tr("other.tiny_miss"), tiny_miss, RED),
                (ritsu_lang::tr("other.bananas"), bananas, PINK),
            ],
            Self::Mania {
                perfect,
                great,
                good,
                ok,
                meh,
                miss,
                ..
            } => [
                ("MAX", perfect, PINK),
                ("300", great, CYAN),
                ("200", good, LIME),
                ("100", ok, BLUE),
                ("50", meh, Color32::from_rgb(255, 176, 102)),
                (ritsu_lang::tr("results.miss"), miss, RED),
            ],
        }
    }
}

pub(super) fn score(c: &Canvas<'_>, width: f32, row: &NativeResult<'_>) {
    c.label(32., 242., &format!("{:08}", row.score), 68., width, TEXT);
    let step = width / 3.;
    let col = step - 13.;
    c.label(
        32.,
        307.,
        ritsu_lang::tr("other.combo"),
        16.,
        col,
        SECONDARY,
    );
    c.label(32., 342., &format!("{}×", row.combo), 32., col, TEXT);
    c.label(
        32. + step,
        307.,
        ritsu_lang::tr("other.difficulty"),
        16.,
        col,
        SECONDARY,
    );
    c.label(
        32. + step,
        342.,
        &format!("{:.2} ★", row.stars),
        26.,
        col,
        CYAN,
    );
    for (i, (name, count, tint)) in row.judgements.cells().into_iter().enumerate() {
        if name.is_empty() {
            continue;
        }
        let x = 32. + step * (i % 3) as f32;
        let y = 375. + (i / 3) as f32 * 95.;
        plate(c.p, c.rect(x, y, col, 3.), tint, tint);
        c.label(x, y + 23., name, 18., col, tint);
        c.label(x, y + 56., &format!("{count}×"), 30., col, TEXT);
    }
}

pub(super) fn performance(
    c: &Canvas<'_>,
    width: f32,
    row: &NativeResult<'_>,
    map: Option<&MapInfo>,
) {
    let x = 56.;
    let w = width - 2. * x;
    let pp = row.pp.map_or_else(
        || ritsu_lang::tr("set.rules.gone").into(),
        |v| format!("{v:.2} pp"),
    );
    c.label(x, 75., &pp, 42., w, TEXT);
    if let Some(best) = map.map(|m| m.best).filter(|v| *v != 0) {
        c.label(x, 125., ritsu_lang::tr("other.before"), 15., w, SECONDARY);
        c.label(x, 158., &grouped(best), 26., w, TEXT);
        if !row.failed && !row.replay {
            let change = i64::from(row.score) - best as i64;
            c.right(
                x + w,
                158.,
                &format!("{change:+}"),
                20.,
                w * 0.48,
                if change > 0 { LIME } else { SECONDARY },
            );
        }
    }
    let status = if row.replay {
        ritsu_lang::tr("other.unsaved")
    } else {
        row.message
    };
    c.title(
        x,
        210.,
        status,
        17.,
        w,
        if status.starts_with("Save failed") {
            RED
        } else {
            CYAN
        },
    );
}

impl crate::Client {
    pub fn native_results(
        &mut self,
        ctx: &Context,
        row: &NativeResult<'_>,
        map: Option<&MapInfo>,
        selected: usize,
        revision: u64,
        layout: &ritsu_contracts::interface::InterfaceSettings,
    ) -> Action {
        self.heading.update_cover(
            ctx,
            map.and_then(|m| m.catalogue.thumbnail.as_deref()),
            revision,
        );
        self.watch.results(ctx, row.grade, false);
        let mut action = Action::None;
        let picking = self.result_collections.open && map.is_some();
        let mut draw = || {
            render(
                ctx,
                (row, map),
                layout,
                &mut action,
                &mut self.heading,
                &mut self.result_collections.open,
            )
        };
        if picking {
            crate::underlay(ctx, draw);
            return self
                .result_collections
                .for_map(ctx, map, selected, &self.search_index.named);
        }
        draw();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            action = Action::Back;
        }
        if matches!(action, Action::Back | Action::Replay | Action::Retry) {
            self.result_collections = Picker::default();
        }
        action
    }

    pub fn native_queue_result(&mut self, result: Result<(), String>) {
        self.result_collections.open = result.is_err();
        self.result_collections.error = result.err();
    }
}
