use ritsu_contracts::Performance;
use ritsu_framework::{
    scene::{Anchor, Color, Layout, Rect, Renderer, Sprite, SpriteText, TextureCache},
    scene_egui::EguiRenderer,
};

#[derive(Default)]
pub struct PerformanceView {
    pub fps: f64,
    pub frame_ms: f64,
    pub max_ms: f64,
    pub p99_ms: f64,
    pub ticks: f64,
    pub events: f64,
    pub input_ms: Option<f64>,
    pub native: bool,
    pub update_ms: f64,
    pub sim_ms: f64,
    pub pacer_ms: f64,
    pub buffer_ms: f64,
    pub cache_mb: f64,
    pub latency: Option<f64>,
    pub history: Vec<[f32; 6]>,
}
const WHITE: Color = Color(247, 245, 251, 255);
const SOFT: Color = Color(185, 180, 205, 255);
const GREEN: Color = Color(179, 237, 126, 255);
const PINK: Color = Color(255, 104, 174, 255);
const BG: Color = Color(21, 19, 32, 237);

pub fn show(ctx: &egui::Context, mode: Performance, v: &PerformanceView) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("performance"),
    ));
    let cache = TextureCache::default();
    let mut renderer = EguiRenderer::new(&painter, &cache);
    let bounds = ctx.screen_rect();
    let (width, height) = match mode {
        Performance::Off => return,
        Performance::Fps => (94., 28.),
        Performance::Basic => (320., 28.),
        Performance::Advanced => (366., 309.),
    };
    let scale = ((bounds.width() - 12.) / width)
        .min((bounds.height() - 16.) / height)
        .clamp(0.1, 1.);
    let origin = (
        bounds.right() - width * scale - 8.,
        bounds.bottom() - height * scale - 8.,
    );
    draw(
        &mut renderer,
        mode,
        v,
        (width, height),
        origin,
        scale,
        crate::shortcuts::Command::Stats.active(ctx),
    )
}

// All visual elements, including the graph bars, use the same scene backend.
fn draw(
    r: &mut dyn Renderer,
    mode: Performance,
    v: &PerformanceView,
    (w, h): (f32, f32),
    origin: (f32, f32),
    s: f32,
    shortcut: crate::shortcuts::Chord,
) {
    let rect = |x: f32, y: f32, width: f32, height: f32| {
        Rect::new(origin.0 + s * x, origin.1 + s * y, width * s, height * s)
    };
    let block = |r: &mut dyn Renderer, bounds: Rect, color: Color| {
        r.sprite(
            bounds,
            &Sprite {
                layout: Layout::FILL,
                color,
                texture: None,
            },
            1.,
        )
    };
    let text = |r: &mut dyn Renderer, x: f32, y: f32, size: f32, color: Color, value: String| {
        r.text(
            rect(x, y, w - x - 4., 0.),
            &SpriteText {
                layout: Layout::FILL,
                color,
                font_size: size * s,
                value,
                align: Anchor::CENTER_LEFT,
            },
            1.,
        );
    };
    block(r, rect(0., 0., w, h), BG);
    block(r, rect(0., 0., 3., h), PINK);
    text(r, 12., 14., 14., GREEN, format!("{:.0} FPS", v.fps));
    if mode == Performance::Fps {
        return;
    }
    let input = v
        .input_ms
        .map_or_else(|| "—".into(), |n| format!("{n:.2} ms"));
    let latency = v
        .latency
        .map_or_else(|| "—".into(), |n| format!("{n:.2} ms"));
    if mode == Performance::Basic {
        text(r, 96., 14., 13., WHITE, format!("{:.2} ms", v.frame_ms));
        text(r, 175., 14., 13., SOFT, format!("Input to UI  {latency}"));
        return;
    }
    text(r, 102., 14., 13., WHITE, format!("p99  {:.2} ms", v.p99_ms));
    text(r, 222., 14., 13., WHITE, format!("Max  {:.2} ms", v.max_ms));
    let rows = [
        ("Frame", PINK, format!("{:.2} ms", v.frame_ms)),
        (
            "Update",
            Color(115, 207, 255, 255),
            format!("{:.2} ms", v.update_ms),
        ),
        ("Simulation", GREEN, format!("{:.2} ms", v.sim_ms)),
        ("Queue peak", Color(254, 198, 103, 255), input),
        (
            "FPS limiter",
            Color(189, 153, 254, 255),
            format!("{:.2} ms", v.pacer_ms),
        ),
        ("Input to UI", Color(255, 154, 124, 255), latency),
    ];
    for (row, (label, color, val)) in rows.into_iter().enumerate() {
        let peak = v.history.iter().map(|col| col[row]).fold(0.1_f32, f32::max);
        text(
            r,
            317.,
            34. + row as f32 * 35. + 14.,
            11.,
            SOFT,
            format!("{peak:.1}"),
        );
        let y = 34. + row as f32 * 35.;
        text(r, 13., y + 6., 12., color, label.into());
        text(r, 13., y + 20., 13., WHITE, val);
        block(r, rect(100., y, w - 155., 28.), Color(49, 45, 65, 255));
        block(
            r,
            rect(100., y + 14., w - 155., 0.6),
            Color(72, 66, 91, 255),
        );
        let dx = (w - 155.) / 100.;
        for (i, column) in v.history.iter().enumerate() {
            if column[row] > 0. {
                let bar = (column[row] / peak * 28.).max(1.);
                block(r, rect(100. + dx * i as f32, y + 28. - bar, dx, bar), color);
            }
        }
    }
    text(
        r,
        13.,
        251.,
        12.,
        SOFT,
        format!(
            "5 s   ·   Peaks in ms   ·   {:.0} ticks/s   ·   {:.0} events/s",
            v.ticks, v.events
        ),
    );
    let buffer = if v.buffer_ms > 0. {
        format!("{:.2} ms", v.buffer_ms)
    } else {
        "—".into()
    };
    text(
        r,
        13.,
        272.,
        12.,
        SOFT,
        format!(
            "Audio buffer  {buffer}    ·    Samples  {:.1} MiB",
            v.cache_mb
        ),
    );
    text(
        r,
        13.,
        292.,
        12.,
        WHITE,
        if v.native {
            "Raw Input"
        } else {
            "No raw capture"
        }
        .into(),
    );
    text(
        r,
        173.,
        292.,
        12.,
        SOFT,
        format!("{}   ·   Close", shortcut.label()),
    );
}
