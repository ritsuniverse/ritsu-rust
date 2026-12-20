use std::path::PathBuf;

fn main() -> Result<(), String> {
    let path = std::env::args_os().nth(1).map(PathBuf::from);
    let mut error = None;
    let automated = std::env::var_os("RITSU_SMOKE").is_some();
    let mut frame = 0;
    let mut paused_position = 0.0;
    ritsu_framework::run(move |ctx, audio| {
        frame += 1;
        if let Some(path) = path.as_ref() {
            if automated {
                match frame {
                    1 => {
                        audio.play(path).expect("music starts");
                        eprintln!("Music decoded and device opened");
                    }
                    30 => {
                        audio.hit();
                        audio.pause();
                        paused_position = audio.position_ms();
                    }
                    40 => {
                        assert_eq!(audio.position_ms(), paused_position);
                        audio.resume();
                    }
                    60 => {
                        assert!(audio.position_ms() > paused_position);
                        let before = std::time::Instant::now();
                        audio.play(path).expect("retry starts");
                        eprintln!(
                            "Cached music restart took {:.2} ms",
                            before.elapsed().as_secs_f64() * 1000.0
                        );
                        assert!(audio.position_ms() < paused_position);
                    }
                    90 => {
                        assert!(audio.position_ms() > 0.0);
                        audio.stop();
                        assert_eq!(audio.position_ms(), 0.0);
                        eprintln!("Music pause/resume/retry/stop clock checks passed");
                    }
                    _ => {}
                }
            }
            if ctx.input(|input| input.key_pressed(egui::Key::R)) {
                error = audio.play(path).err();
            }
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            audio.pause();
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Space)) {
            audio.resume();
        }
        let pressed =
            ctx.input(|input| input.key_pressed(egui::Key::Z) || input.key_pressed(egui::Key::X));
        if pressed {
            audio.hit();
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label("Ritsu framework / WGPU");
            ui.label("R: play or retry · Escape: pause · Space: resume · Z/X: hit");
            ui.label(format!("{:.0} ms", audio.position_ms()));
            if let Some(error) = &error {
                ui.label(error);
            }
            let center = ui.available_rect_before_wrap().center();
            ui.painter().circle_stroke(
                center,
                52.0,
                egui::Stroke::new(4.0_f32, egui::Color32::WHITE),
            );
            if let Some(pointer) = ctx.input(|input| input.pointer.hover_pos()) {
                ui.painter()
                    .circle_filled(pointer, 6.0, egui::Color32::from_rgb(240, 110, 150));
            }
        });
    })
}
