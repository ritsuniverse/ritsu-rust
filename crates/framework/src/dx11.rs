//! Windows single-viewport host. The SDK calls are isolated in dx11.cpp.
//! Mesh callbacks stay in egui's paint list so text and sprites interleave.
use super::{Application, Audio, InputHook, RunOptions, render};
use eframe::egui_wgpu::profiling_gpu as metrics;
use egui::{
    Context, Event, TextureFilter, TextureId, TextureWrapMode, ViewportId, epaint::Primitive,
};
use egui_winit::{ActionRequested, State};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use render::{Frame, Layer, Vertex};
use std::{
    cell::Cell,
    ffi::{CStr, c_void},
    ptr,
    sync::{Arc, Mutex, atomic::Ordering},
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

type Handle = *mut c_void;
unsafe extern "C" {
    fn r11_create(hwnd: Handle, out: *mut Handle, name: *mut i8) -> i32;
    fn r11_destroy(d: Handle);
    fn r11_texture(
        d: Handle,
        id: u64,
        w: u32,
        h: u32,
        rgba: *const u8,
        sampler: u32,
        partial: u32,
        x: u32,
        y: u32,
    ) -> i32;
    fn r11_free(d: Handle, id: u64);
    fn r11_begin(
        d: Handle,
        w: u32,
        h: u32,
        dpi: f32,
        v: *const Vertex,
        vs: u32,
        i: *const u32,
        is: u32,
        profile: u32,
        ms: *mut f64,
    ) -> i32;
    fn r11_draw(d: Handle, id: u64, start: u32, count: u32, base: i32, clip: *const i32) -> i32;
    fn r11_present(d: Handle, vsync: u32, pixels: *mut u8) -> i32;
}
const _: () = assert!(std::mem::size_of::<Vertex>() == 20);
fn check(stage: &str, hr: i32) -> Result<(), String> {
    if hr < 0 {
        Err(format!(
            "Direct3D 11 {stage} failed (0x{hr:08X}). Set RITSU_RENDERER=auto to start with wgpu."
        ))
    } else {
        Ok(())
    }
}
thread_local! {
 pub(crate) static SURFACE:Cell<metrics::SurfaceMetrics>=Cell::default();
 pub(crate) static GPU:Cell<Option<f64>>=const{Cell::new(None)};
}
pub(crate) struct Mesh(pub Frame, pub Layer);
impl Drop for Mesh {
    fn drop(&mut self) {
        render::wgpu::recycle(std::mem::take(&mut self.0));
    }
}
struct Draw {
    id: u64,
    start: u32,
    count: u32,
    base: i32,
    clip: [i32; 4],
}
fn texture_id(id: TextureId) -> u64 {
    match id {
        TextureId::Managed(i) => i,
        TextureId::User(i) => i | (1 << 63),
    }
}
fn scissor(rect: egui::Rect, scale: f32, w: u32, h: u32) -> Option<[i32; 4]> {
    let [x, y, r, b] = [rect.min.x, rect.min.y, rect.max.x, rect.max.y]
        .map(|v| (v * scale).round().max(0.) as i32);
    let r = r.min(w as i32);
    let b = b.min(h as i32);
    (x < r && y < b).then_some([x, y, r, b])
}
#[derive(Default)]
struct Stream {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    draws: Vec<Draw>,
}
impl Stream {
    fn gather(
        &mut self,
        primitives: &[egui::ClippedPrimitive],
        dpi: f32,
        w: u32,
        h: u32,
    ) -> Result<(), String> {
        self.vertices.clear();
        self.indices.clear();
        self.draws.clear();
        let mut batches = 0;
        for primitive in primitives {
            let Some(clip) = scissor(primitive.clip_rect, dpi, w, h) else {
                continue;
            };
            let base = self.vertices.len() as i32;
            let start = self.indices.len() as u32;
            match &primitive.primitive {
                Primitive::Mesh(m) => {
                    if m.indices.is_empty() {
                        continue;
                    }
                    self.vertices.extend(m.vertices.iter().map(|v| Vertex {
                        pos: [v.pos.x, v.pos.y],
                        uv: [v.uv.x, v.uv.y],
                        color: v.color.to_array(),
                    }));
                    self.indices.extend_from_slice(&m.indices);
                    self.draws.push(Draw {
                        id: texture_id(m.texture_id),
                        start,
                        count: m.indices.len() as u32,
                        base,
                        clip,
                    });
                }
                Primitive::Callback(c) => {
                    let mesh = c
                        .callback
                        .downcast_ref::<Mesh>()
                        .ok_or("Unsupported Direct3D 11 callback")?;
                    let frame = &mesh.0;
                    self.vertices.extend_from_slice(&frame.vertices);
                    self.indices.extend_from_slice(&frame.indices);
                    for batch in &frame.batches {
                        let id = match batch.texture {
                            render::TextureId::White => 0,
                            render::TextureId::Managed(i) => i,
                            render::TextureId::User(i) => texture_id(TextureId::User(i)),
                        };
                        self.draws.push(Draw {
                            id,
                            start: start + batch.indices.start,
                            count: batch.indices.len() as u32,
                            base,
                            clip,
                        });
                    }
                    batches += frame.batches.len() as u64;
                    if metrics::enabled() {
                        render::METRICS.with_borrow_mut(|m| {
                            let l = &mut m[mesh.1 as usize];
                            l.draws += frame.batches.len() as u64;
                            l.triangles += frame.indices.len() as u64 / 3;
                            l.upload_bytes +=
                                (20 * frame.vertices.len() + 4 * frame.indices.len()) as u64;
                        });
                    }
                }
            }
        }
        render::wgpu::DRAWN_BATCHES.fetch_add(batches, Ordering::Relaxed);
        Ok(())
    }
}
struct Device(Handle);
impl Drop for Device {
    fn drop(&mut self) {
        unsafe { r11_destroy(self.0) }
    }
}
impl Device {
    fn create(window: &Window) -> Result<(Self, isize), String> {
        let RawWindowHandle::Win32(win) =
            window.window_handle().map_err(|e| e.to_string())?.as_raw()
        else {
            return Err("Expected HWND".into());
        };
        let hwnd = win.hwnd.get();
        let mut d = ptr::null_mut();
        let mut name = [0i8; 512];
        // The device is dropped before the Window, and never leaves this thread.
        check("create", unsafe {
            r11_create(hwnd as Handle, &mut d, name.as_mut_ptr())
        })?;
        let adapter = unsafe { CStr::from_ptr(name.as_ptr()) }
            .to_string_lossy()
            .to_string();
        eprintln!("Renderer {adapter} Dx11");
        let _ = render::ADAPTER.set(adapter);
        let _ = render::ACTIVE.set("Dx11".into());
        Ok((Self(d), hwnd))
    }
    fn paint(
        &self,
        stream: &Stream,
        delta: egui::TexturesDelta,
        size: [u32; 2],
        dpi: f32,
        vsync: bool,
        capture: bool,
    ) -> Result<Option<Arc<egui::ColorImage>>, String> {
        let [w, h] = size;
        let mut stats = metrics::SurfaceMetrics::default();
        let tick = Instant::now();
        for (id, delta) in delta.set {
            let [tw, th] = delta.image.size();
            let colors: Vec<_>;
            let pixels = match &delta.image {
                egui::ImageData::Color(c) => c.pixels.as_slice(),
                egui::ImageData::Font(f) => {
                    colors = f.srgba_pixels(None).collect();
                    &colors
                }
            };
            if pixels.len() != tw * th {
                return Err("Invalid texture".into());
            }
            let [x, y] = delta.pos.unwrap_or_default();
            let opts = delta.options;
            let sampler = u32::from(opts.minification == TextureFilter::Linear)
                + 2 * u32::from(opts.magnification == TextureFilter::Linear)
                + match opts.wrap_mode {
                    TextureWrapMode::ClampToEdge => 0,
                    TextureWrapMode::Repeat => 4,
                    TextureWrapMode::MirroredRepeat => 8,
                };
            // D3D copies source memory during each call. No borrowed pointers escape.
            check("texture", unsafe {
                r11_texture(
                    self.0,
                    texture_id(id),
                    tw as u32,
                    th as u32,
                    pixels.as_ptr().cast(),
                    sampler,
                    delta.pos.is_some() as u32,
                    x as u32,
                    y as u32,
                )
            })?;
            stats.texture_uploads += 1;
            stats.texture_upload_bytes += 4 * pixels.len() as u64;
        }
        stats.texture_ms = tick.elapsed().as_secs_f64() * 1000.;
        let tick = Instant::now();
        let mut ms = -1.;
        let vb = u32::try_from(std::mem::size_of_val(stream.vertices.as_slice()))
            .map_err(|_| "Vertex limit")?;
        let ib = u32::try_from(std::mem::size_of_val(stream.indices.as_slice()))
            .map_err(|_| "Index limit")?;
        check("begin", unsafe {
            r11_begin(
                self.0,
                w,
                h,
                dpi,
                stream.vertices.as_ptr(),
                vb,
                stream.indices.as_ptr(),
                ib,
                metrics::enabled() as u32,
                &mut ms,
            )
        })?;
        if ms >= 0. {
            GPU.set(Some(ms));
        }
        for draw in &stream.draws {
            check("draw", unsafe {
                r11_draw(
                    self.0,
                    draw.id,
                    draw.start,
                    draw.count,
                    draw.base,
                    draw.clip.as_ptr(),
                )
            })?;
        }
        if metrics::enabled() {
            metrics::draws(stream.draws.len() as u64, stream.indices.len() as u64 / 3);
        }
        for id in delta.free {
            unsafe { r11_free(self.0, texture_id(id)) };
        }
        stats.submit_ms = tick.elapsed().as_secs_f64() * 1000.;
        let mut rgba = capture.then(|| vec![0u8; w as usize * h as usize * 4]);
        let tick = Instant::now();
        check("present", unsafe {
            r11_present(
                self.0,
                vsync as u32,
                rgba.as_mut().map_or(ptr::null_mut(), |p| p.as_mut_ptr()),
            )
        })?;
        stats.present_ms = tick.elapsed().as_secs_f64() * 1000.;
        stats.presented = Some(Instant::now());
        SURFACE.set(stats);
        Ok(rgba.map(|pixels| {
            Arc::new(egui::ColorImage::from_rgba_premultiplied(
                [w as usize, h as usize],
                &pixels,
            ))
        }))
    }
}
struct Surface {
    device: Device,
    state: State,
    window: Window,
    stream: Stream,
    ctx: Context,
    init: bool,
}
struct Host<F> {
    app: Application<F>,
    surface: Option<Surface>,
    viewport: egui::ViewportBuilder,
    vsync: bool,
    error: Option<String>,
    next: Instant,
}
impl Surface {
    fn redraw<F: FnMut(&Context, &Arc<Mutex<Audio>>)>(
        &mut self,
        app: &mut Application<F>,
        vsync: bool,
    ) -> Result<Option<Duration>, String> {
        let size = self.window.inner_size();
        let (w, h) = (size.width, size.height);
        if w == 0 || h == 0 || self.window.is_minimized() == Some(true) {
            return Ok(Some(Duration::from_millis(100)));
        }
        let state = &mut self.state;
        egui_winit::update_viewport_info(
            state
                .egui_input_mut()
                .viewports
                .entry(ViewportId::ROOT)
                .or_default(),
            &self.ctx,
            &self.window,
            self.init,
        );
        self.init = false;
        let mut input = state.take_egui_input(&self.window);
        app.apply_screen_layout(&mut input);
        if let Some(hook) = app.input_hook {
            hook(&self.ctx, &mut input);
        }
        let mut out = self.ctx.run(input, |ctx| app.tick(ctx));
        state.handle_platform_output(&self.window, out.platform_output);
        let viewport = out
            .viewport_output
            .remove(&ViewportId::ROOT)
            .ok_or("Missing root viewport")?;
        let close = viewport
            .commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::Close));
        let mut actions = Default::default();
        egui_winit::process_viewport_commands(
            &self.ctx,
            state
                .egui_input_mut()
                .viewports
                .entry(ViewportId::ROOT)
                .or_default(),
            viewport.commands,
            &self.window,
            &mut actions,
        );
        let primitives = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        self.stream
            .gather(&primitives, out.pixels_per_point, w, h)?;
        let capture = actions
            .iter()
            .any(|a| matches!(a, ActionRequested::Screenshot(_)));
        let image = self.device.paint(
            &self.stream,
            out.textures_delta,
            [w, h],
            out.pixels_per_point,
            vsync,
            capture,
        )?;
        for a in actions {
            let ev = match a {
                ActionRequested::Screenshot(user_data) => Event::Screenshot {
                    viewport_id: ViewportId::ROOT,
                    user_data,
                    image: image.clone().unwrap(),
                },
                ActionRequested::Copy => Event::Copy,
                ActionRequested::Cut => Event::Cut,
                ActionRequested::Paste => Event::Paste(state.clipboard_text().unwrap_or_default()),
            };
            state.egui_input_mut().events.push(ev);
        }
        Ok((!close).then_some(viewport.repaint_delay.min(Duration::from_millis(32))))
    }
}
impl<F: FnMut(&Context, &Arc<Mutex<Audio>>)> ApplicationHandler for Host<F> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.surface.is_some() {
            return;
        }
        let ctx = Context::default();
        let result = (|| -> Result<Surface, String> {
            let window =
                egui_winit::create_window(&ctx, el, &self.viewport).map_err(|e| e.to_string())?;
            let (device, hwnd) = Device::create(&window)?;
            let state = State::new(
                ctx.clone(),
                ViewportId::ROOT,
                &window,
                Some(window.scale_factor() as f32),
                window.theme(),
                Some(16384),
            );
            self.app.audio.lock().unwrap().attach_capture(hwnd);
            Ok(Surface {
                device,
                state,
                window,
                stream: Stream::default(),
                ctx,
                init: true,
            })
        })();
        match result {
            Ok(s) => self.surface = Some(s),
            Err(e) => {
                self.error = Some(e);
                el.exit();
            }
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(s) = self.surface.as_mut() else {
            return;
        };
        if matches!(event, WindowEvent::CloseRequested | WindowEvent::Destroyed) {
            el.exit();
            return;
        }
        let response = s.state.on_window_event(&s.window, &event);
        if matches!(event, WindowEvent::RedrawRequested) {
            match s.redraw(&mut self.app, self.vsync) {
                Ok(Some(delay)) => self.next = Instant::now() + delay,
                Ok(None) => el.exit(),
                Err(e) => {
                    self.error = Some(e);
                    el.exit();
                }
            }
        } else if response.repaint {
            self.next = Instant::now();
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if let Some(s) = &self.surface {
            if self.next <= Instant::now() {
                s.window.request_redraw();
                el.set_control_flow(ControlFlow::Poll);
            } else {
                el.set_control_flow(ControlFlow::WaitUntil(self.next));
            }
        }
    }
}
pub(super) fn run<F: FnMut(&Context, &Arc<Mutex<Audio>>) + 'static>(
    settings: RunOptions,
    app: F,
    input_hook: Option<InputHook>,
    smoke_frames: Option<u32>,
    viewport: egui::ViewportBuilder,
) -> Result<(), String> {
    let mut builder = EventLoop::builder();
    crate::keyboard::install_hook(&mut builder);
    let el = builder.build().map_err(|e| e.to_string())?;
    let mut host = Host {
        app: Application::new(settings, app, input_hook, smoke_frames),
        surface: None,
        viewport,
        vsync: settings.vsync,
        error: None,
        next: Instant::now(),
    };
    el.run_app(&mut host).map_err(|e| e.to_string())?;
    host.error.map_or(Ok(()), Err)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scissor_clips_after_dpi_scaling() {
        let r = egui::Rect::from_min_max(egui::pos2(-3., 4.), egui::pos2(105., 20.));
        assert_eq!(scissor(r, 1.5, 100, 100), Some([0, 6, 100, 30]));
        assert_eq!(scissor(r, 1., 100, 2), None);
    }
}
