use super::{Style, raster};
use crate::gameplay::{combo_colour, head_size, point};
use egui::{ColorImage, Context, Rect};
use ritsu_contracts::{GameplaySnapshot, Kind, Object};
use std::sync::{Arc, LazyLock, mpsc};

const CAPACITY: usize = 3;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Viewport {
    clip: Rect,
    limit: f32,
    density: f32,
}

impl Viewport {
    pub(super) fn new(ctx: &Context, clip: Rect) -> Self {
        Self {
            clip,
            limit: ctx.input(|i| i.max_texture_side).min(1536) as f32,
            density: ctx.pixels_per_point(),
        }
    }

    pub(super) fn layout(self, bounds: Rect, radius: f32) -> Option<(Rect, f32, [usize; 2])> {
        let bounds = bounds.expand(radius + 2.).intersect(self.clip);
        if !bounds.is_positive() {
            return None;
        }
        let scale = self.density.min(self.limit / bounds.size().max_elem());
        let size = [
            (bounds.width() * scale).ceil() as usize,
            (bounds.height() * scale).ceil() as usize,
        ];
        let bounds = Rect::from_min_size(
            bounds.min,
            egui::vec2(size[0] as f32, size[1] as f32) / scale,
        );
        Some((bounds, scale, size))
    }
}

struct Job {
    field: Rect,
    path: Arc<[[f32; 2]]>,
    viewport: Viewport,
    style: Style,
    ready: mpsc::SyncSender<ColorImage>,
}

impl Job {
    fn render(mut self) -> Option<ColorImage> {
        let mut points: Vec<_> = self
            .path
            .iter()
            .map(|&[x, y]| point(self.field, x, y))
            .collect();
        let whole = Rect::from_points(&points);
        points.dedup();
        if points.len() < 2 || !whole.is_finite() {
            return None;
        }
        let (bounds, scale, size) = self.viewport.layout(whole, self.style.radius)?;
        self.style.radius *= scale;
        let ([x, y], region) = super::region(whole, bounds, scale, self.style.radius, size);
        let offset = egui::vec2(x as f32, y as f32);
        let path = points
            .iter()
            .map(|&p| ((p - bounds.min) * scale).to_pos2() - offset);
        let image = raster(region, path, self.style.radius, &self.style.palette());
        Some(super::pad(size, [x, y], image))
    }
}

struct Pending {
    start: f64,
    field: Rect,
    path: Arc<[[f32; 2]]>,
    viewport: Viewport,
    style: Style,
    image: mpsc::Receiver<ColorImage>,
}

#[derive(Default)]
pub(super) struct Queue(Vec<Pending>, pub(super) SliderReserve);

/// Blank textures are interchangeable only at the exact physical dimensions.
/// Nothing here contains a previous slider's pixels.
#[derive(Default)]
pub struct SliderReserve(Vec<([usize; 2], egui::TextureHandle)>);

impl SliderReserve {
    pub(super) fn take(&mut self, size: [usize; 2]) -> Option<egui::TextureHandle> {
        let index = self.0.iter().position(|(s, _)| *s == size)?;
        Some(self.0.swap_remove(index).1)
    }
}

impl crate::Client {
    /// Called once before audio starts. Bound both the initial upload and
    /// CPU preparation. Late sliders and resized windows use normal allocation.
    pub fn reserve_sliders(
        &self,
        ctx: &Context,
        settings: &ritsu_contracts::Settings,
        radius: f32,
        objects: &[Object],
    ) -> SliderReserve {
        let mut reserve = SliderReserve::default();
        if !settings.snake_in || ritsu_framework::render::active_backend() != "Dx11" {
            return reserve;
        }
        let begin = std::time::Instant::now();
        let screen = ctx.screen_rect();
        let field = crate::theme::game_field(screen, settings);
        let viewport = Viewport::new(ctx, screen);
        let mut remaining = 48 * 1024 * 1024;
        let skin = &self.game.skin;
        for object in objects {
            if reserve.0.len() >= 160 || begin.elapsed().as_millis() >= 100 {
                break;
            }
            let Kind::Slider { path, .. } = &object.kind else {
                continue;
            };
            if !(2..=256).contains(&path.len()) {
                continue;
            }
            let radius = radius * (field.width() / 512.) * head_size(skin, object);
            let style = Style::new(skin, radius, egui::Color32::WHITE);
            if style.radius <= 0. || style.graded != [None, None] {
                continue;
            }
            let mut whole = Rect::NOTHING;
            for &[x, y] in path.iter() {
                whole.extend_with(point(field, x, y));
            }
            let Some((_, _, size)) = viewport.layout(whole, style.radius) else {
                continue;
            };
            let bytes = size[0] * size[1] * 4;
            if bytes > remaining {
                break;
            }
            remaining -= bytes;
            let texture = ritsu_framework::render::stroke_texture(
                ctx,
                ColorImage::new(size, egui::Color32::TRANSPARENT),
            );
            reserve.0.push((size, texture));
        }
        reserve
    }

    pub fn begin_slider_run(&mut self, reserve: SliderReserve) {
        self.game.player.reset();
        self.game.player.sliders.preload.1 = reserve;
    }
}

impl Queue {
    pub(super) fn take(
        &mut self,
        p: &super::Projection,
        viewport: Viewport,
        style: &Style,
    ) -> Option<ColorImage> {
        let index = self
            .0
            .iter()
            .position(|v| v.start == p.start && Arc::ptr_eq(&v.path, &p.path))?;
        let v = self.0.swap_remove(index);
        if v.field != p.field || v.viewport != viewport || v.style != *style {
            return None;
        }
        v.image.try_recv().ok()
    }
}

// One worker even across rapid retries. Only the render thread touches textures.
static WORKER: LazyLock<Option<mpsc::SyncSender<Job>>> = LazyLock::new(|| {
    let (tx, rx) = mpsc::sync_channel::<Job>(CAPACITY);
    std::thread::Builder::new()
        .name("slider-preload".into())
        .spawn(move || {
            for job in rx {
                let ready = job.ready.clone();
                if let Some(image) = job.render() {
                    let _ = ready.try_send(image);
                }
            }
        })
        .ok()?;
    Some(tx)
});

impl crate::Client {
    pub fn prepare_sliders(
        &mut self,
        ctx: &Context,
        view: &GameplaySnapshot<'_>,
        objects: &[Object],
    ) {
        let pending = &mut self.game.player.sliders.preload.0;
        if view.settings.snake_in
            || view.settings.snake_out
            || view.config.active("FR")
            || view.config.active("CN")
        {
            pending.clear();
            return;
        }
        let horizon = view.time_ms + view.preempt_ms;
        pending.retain(|v| v.start >= horizon - 100. && v.start <= horizon + 350.);
        if pending.len() == CAPACITY {
            return;
        }
        let first = objects.partition_point(|o| o.start <= horizon);
        for object in objects[first..]
            .iter()
            .take(16)
            .take_while(|o| o.start <= horizon + 350.)
        {
            let Kind::Slider { path, .. } = &object.kind else {
                continue;
            };
            if !(2..=4096).contains(&path.len())
                || pending
                    .iter()
                    .any(|v| v.start == object.start && Arc::ptr_eq(&v.path, path))
            {
                continue;
            }
            let screen = ctx.screen_rect();
            let field = crate::theme::game_field(screen, view.settings);
            let skin = &self.game.skin;
            let radius = view.radius * (field.width() / 512.) * head_size(skin, object);
            let color = combo_colour(skin, object, view);
            let style = if object.start != view.first_hit_ms && view.config.active("TC") {
                Style::outline(radius, color)
            } else {
                Style::new(skin, radius, color)
            };
            if style.radius <= 0. || style.graded != [None, None] {
                continue;
            }
            let Some(worker) = WORKER.as_ref() else {
                return;
            };
            let viewport = Viewport::new(ctx, screen);
            let (ready, image) = mpsc::sync_channel(1);
            let job = Job {
                field,
                path: path.clone(),
                style: style.clone(),
                viewport,
                ready,
            };
            if worker.try_send(job).is_ok() {
                pending.push(Pending {
                    start: object.start,
                    field,
                    path: path.clone(),
                    viewport,
                    style,
                    image,
                });
            }
            break;
        }
    }
}

#[test]
fn prepared_pixels_match_the_first_upload_and_a_stale_clip_falls_back() {
    use super::{Cache, Cut};
    use ritsu_framework::render::Painter;
    let field = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512., 384.));
    let path: Arc<[[f32; 2]]> =
        Arc::from([[-12., 15.], [28., 64.], [28., 64.], [74., 28.], [20., 36.]]);
    let draw = |prepare: bool, stale: bool| {
        let ctx = Context::default();
        let mut cache = Cache::default();
        let output = ctx.run(Default::default(), |ctx| {
            let painter = Painter::new(
                ctx.layer_painter(egui::LayerId::background())
                    .with_clip_rect(field),
            );
            let style = Style::outline(9.25, egui::Color32::WHITE);
            if prepare {
                let viewport = Viewport::new(
                    ctx,
                    if stale {
                        field.shrink(5.)
                    } else {
                        painter.clip_rect()
                    },
                );
                let (ready, image) = mpsc::sync_channel(1);
                let job = Job {
                    field,
                    viewport,
                    path: path.clone(),
                    style: style.clone(),
                    ready: ready.clone(),
                };
                ready.try_send(job.render().unwrap()).unwrap();
                cache.preload.0.push(Pending {
                    start: 5.,
                    field,
                    path: path.clone(),
                    viewport,
                    style: style.clone(),
                    image,
                });
            }
            cache
                .project(field, 5., &path)
                .draw(&painter, style, Cut::Full, 0.5);
            cache.finish_frame();
        });
        assert_eq!(cache.last.rasterized_pixels == 0, prepare && !stale);
        output
            .textures_delta
            .set
            .into_iter()
            .filter_map(|(_, delta)| {
                let egui::ImageData::Color(image) = delta.image else {
                    return None;
                };
                Some((delta.pos, image))
            })
            .collect::<Vec<_>>()
    };
    let expected = draw(false, false);
    assert!(!expected.is_empty());
    assert_eq!(draw(true, false), expected);
    assert_eq!(draw(true, true), expected);
}

#[test]
fn reserved_textures_match_physical_size_and_are_never_reused() {
    let ctx = Context::default();
    let mut pool = SliderReserve::default();
    for size in [[320, 180], [180, 320], [320, 180]] {
        let handle = ritsu_framework::render::stroke_texture(
            &ctx,
            ColorImage::new(size, egui::Color32::TRANSPARENT),
        );
        pool.0.push((size, handle));
    }
    assert!(pool.take([321, 180]).is_none());
    let a = pool.take([320, 180]).unwrap();
    let b = pool.take([320, 180]).unwrap();
    assert_ne!(a.id(), b.id());
    assert!(pool.take([320, 180]).is_none());
    assert_eq!(pool.take([180, 320]).unwrap().size(), [180, 320]);
}
