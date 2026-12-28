//! Closing Ritsu: Escape held on the logo, the question, then the fade.
use super::art::Artwork;
use crate::theme::{BACKGROUND, CONTROL, HOVER, LILAC, SECONDARY, TEXT};
use egui::{
    Align2, Area, Color32, Context, Id, Key, Modifiers, Order, Rect, Sense, ViewportCommand, pos2,
    vec2,
};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Picture, Region,
    cue::{self, Cue, Voice},
    motion, press_with,
};
use ritsu_lang::{count, tr};

const FADE: f32 = 1.4;
/// Downloads named in the question.
const NAMED: usize = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Step {
    #[default]
    Idle,
    /// Escape is held.
    Hold(f64),
    /// Stay or exit, whichever is selected.
    Ask {
        exit: bool,
    },
    Closing {
        since: f64,
        sent: Option<f64>,
    },
}

#[derive(Default)]
pub(super) struct Leave {
    step: Step,
    /// The question was open the frame before, or Ritsu was closing.
    asked: bool,
    closing: bool,
}

impl Leave {
    /// The question is open, or Ritsu is closing.
    pub fn busy(&self) -> bool {
        matches!(self.step, Step::Ask { .. } | Step::Closing { .. })
    }
    pub fn ask(&mut self) {
        self.step = Step::Ask { exit: false };
    }
    /// Closes at once, unless that would stop a download.
    pub fn close(&mut self, now: f64, downloads: &[String]) {
        if downloads.is_empty() {
            self.step = Step::Closing {
                since: now,
                sent: None,
            };
        } else {
            self.ask();
        }
    }
    pub fn hold(&mut self, now: f64) {
        self.step = Step::Hold(now);
    }

    pub fn update(&mut self, ctx: &Context, now: f64, enabled: bool, ms: u16, busy: &[String]) {
        let asks = matches!(self.step, Step::Ask { .. });
        let closes = matches!(self.step, Step::Closing { .. });
        let asked = std::mem::replace(&mut self.asked, asks);
        if std::mem::replace(&mut self.closing, closes) != closes {
            // Without the fade, the window is gone before anything is heard.
            if closes && !motion::reduced(ctx) {
                cue::play(ctx, Cue::Goodbye);
            }
        } else if asked != asks {
            cue::play(ctx, if asks { Cue::DialogIn } else { Cue::DialogOut });
        }
        match self.step {
            Step::Hold(since) => {
                let (focused, held) = ctx.input(|i| (i.focused, i.key_down(Key::Escape)));
                if !enabled || !focused {
                    self.step = Step::Idle;
                } else if !held || ms == 0 {
                    self.ask();
                } else if now - since >= f64::from(ms) / 1000. {
                    self.close(now, busy);
                } else {
                    cue::hold(ctx, (now - since) as f32 * 1000. / f32::from(ms));
                }
                ctx.request_repaint();
            }
            Step::Closing { since, sent } => {
                let wait = if motion::reduced(ctx) { 0.05 } else { 1.5 };
                match sent {
                    None if now - since >= wait => {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                        self.step = Step::Closing {
                            since,
                            sent: Some(now),
                        };
                    }
                    // Something refused to close: give the screen back.
                    Some(sent) if now - sent > 2. => self.step = Step::Idle,
                    _ => {}
                }
                ctx.request_repaint();
            }
            Step::Idle | Step::Ask { .. } => {}
        }
    }

    /// Opacity of the black over the menu.
    pub fn darkness(&self, ctx: &Context, now: f64, ms: u16) -> f32 {
        match self.step {
            Step::Hold(since) => {
                0.75 * ((now - since) as f32 * 1000. / f32::from(ms.max(1))).min(1.)
            }
            Step::Closing { .. } if motion::reduced(ctx) => 1.,
            Step::Closing { since, .. } => (((now - since) as f32) / FADE).min(1.).powi(2),
            _ => 0.,
        }
    }

    pub fn show(&mut self, ctx: &Context, now: f64, u: f32, art: &Artwork, downloads: &[String]) {
        let Step::Ask { mut exit } = self.step else {
            return;
        };
        let (mut answer, mut turned) = (None, false);
        ctx.input_mut(|i| {
            for key in [
                Key::ArrowUp,
                Key::ArrowDown,
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::Tab,
            ] {
                if i.consume_key(Modifiers::NONE, key) || i.consume_key(Modifiers::SHIFT, key) {
                    exit = !exit;
                    turned = true;
                }
            }
            for key in [Key::Enter, Key::Space] {
                if i.consume_key(Modifiers::NONE, key) {
                    answer = Some(exit);
                }
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                answer = Some(false);
            }
        });
        if turned {
            cue::play(ctx, Cue::HoverButton);
        }
        let named = downloads.len().min(NAMED);
        let more = downloads.len() - named;
        let list = if named == 0 {
            0.
        } else {
            2.2 + 0.8 + 1.6 + 2.7 * named as f32 + if more > 0 { 3. } else { 0. } + 0.8
        };
        let screen = ctx.screen_rect();
        let size = vec2(44., 3. + 4.8 + 1.2 + list + 4.2 + 1.2 + 4.2 + 3.) * u;
        let card = Rect::from_center_size(screen.center(), size);
        Area::new(Id::new("ritsu-exit"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                let behind = ui.allocate_rect(screen, Sense::click());
                let p = ui.painter();
                p.rect_filled(screen, 0., Color32::from_rgba_unmultiplied(11, 10, 18, 166));
                let shape = Panel::new(BACKGROUND).rounded(1.4 * u);
                shape
                    .shadow(vec2(0., u), 4. * u, Color32::from_black_alpha(170))
                    .picture(Picture {
                        texture: art.silk.id(),
                        size: art.silk.size_vec2(),
                        tint: Gradient::vertical(Color32::WHITE, Color32::WHITE),
                    })
                    .paint(p, Region::new(card));
                let [top, bottom] =
                    [204, 242].map(|a| Color32::from_rgba_unmultiplied(25, 24, 34, a));
                shape
                    .gradient(Gradient::vertical(top, bottom))
                    .paint(p, Region::new(card));
                let inner = card.shrink(3. * u);
                let mut y = inner.top();
                let mut line = |height: f32| {
                    let rect =
                        Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), height * u));
                    y = rect.bottom();
                    rect
                };
                Label::new(2.8 * u, TEXT).bold().paint(
                    p,
                    Region::new(line(3.8)),
                    Align2::CENTER_CENTER,
                    tr("leave.title"),
                );
                line(2.2);
                if named > 0 {
                    let text = Label::new(1.65 * u, Color32::from_rgb(220, 216, 236));
                    let first = count("leave.downloads", downloads.len());
                    text.paint(p, Region::new(line(2.2)), Align2::LEFT_CENTER, &first);
                    line(0.8);
                    let field = line(1.6 + 2.7 * named as f32);
                    Panel::new(Color32::from_rgba_unmultiplied(15, 14, 22, 153))
                        .rounded(0.8 * u)
                        .paint(p, Region::new(field));
                    for (i, name) in downloads.iter().take(named).enumerate() {
                        let top = field.top() + (0.8 + 2.7 * i as f32) * u;
                        let cell = Rect::from_min_max(
                            pos2(field.left() + 1.4 * u, top),
                            pos2(field.right() - 1.4 * u, top + 2.7 * u),
                        );
                        Label::new(1.65 * u, TEXT).paint(
                            p,
                            Region::new(cell),
                            Align2::LEFT_CENTER,
                            name,
                        );
                    }
                    if more > 0 {
                        let rest = count("leave.more", more);
                        Label::new(1.65 * u, SECONDARY).paint(
                            p,
                            Region::new(line(3.)),
                            Align2::LEFT_CENTER,
                            &rest,
                        );
                    }
                    line(0.8);
                }
                let red = Color32::from_rgb(210, 64, 92);
                let bright = Color32::from_rgb(224, 92, 118);
                for (leaves, name, fill, over) in [
                    (false, tr("leave.stay"), CONTROL, HOVER),
                    (true, tr("leave.exit"), red, bright),
                ] {
                    let rect = line(4.2);
                    line(1.2);
                    let shape = Panel::new(fill).rounded(0.8 * u);
                    let hit = press_with(ui, ui.id().with(leaves), &shape, rect, Sense::CLICK);
                    cue::voice(ctx, hit.response.id, Voice(Some(Cue::HoverButton), None));
                    let fill = fill.lerp_to_gamma(over, hit.hover);
                    let shape = Panel::new(fill).rounded(0.8 * u);
                    shape.paint(p, Region::new(rect));
                    if exit == leaves {
                        shape.ring(0.25 * u, LILAC).paint(p, Region::new(rect));
                    }
                    Label::new(1.7 * u, TEXT).bold().paint(
                        p,
                        Region::new(rect),
                        Align2::CENTER_CENTER,
                        name,
                    );
                    if hit.clicked {
                        answer = Some(leaves);
                    }
                }
                let outside = behind
                    .interact_pointer_pos()
                    .is_some_and(|q| !card.contains(q));
                if behind.clicked() && outside {
                    answer = Some(false);
                }
            });
        self.step = match answer {
            Some(true) => Step::Closing {
                since: now,
                sent: None,
            },
            Some(false) => Step::Idle,
            None => Step::Ask { exit },
        };
        if let Some(exit) = answer {
            // Leaving has its own sound, which starts with the fade.
            if !exit || motion::reduced(ctx) {
                cue::play(ctx, if exit { Cue::Confirm } else { Cue::Cancel });
            }
            ctx.request_repaint();
        }
    }
}
