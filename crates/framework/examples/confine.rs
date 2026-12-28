//! Opens a window for a moment and checks that a hidden pointer can still move
//! inside it when the player asked to keep it there.
#[cfg(windows)]
fn main() -> Result<(), String> {
    use windows_sys::Win32::{Foundation::RECT, UI::WindowsAndMessaging::GetClipCursor};
    let (tx, rx) = std::sync::mpsc::channel();
    let mut frame = 0;
    let options = ritsu_framework::RunOptions {
        vsync: true,
        ..Default::default()
    };
    ritsu_framework::run_with_options(options, move |ctx, audio| {
        frame += 1;
        ctx.request_repaint();
        ctx.set_cursor_icon(egui::CursorIcon::None);
        let kept = frame < 60;
        audio.configure_window(&ritsu_contracts::Settings {
            confine_mouse: if kept {
                ritsu_contracts::MouseConfinement::Always
            } else {
                ritsu_contracts::MouseConfinement::Never
            },
            ..Default::default()
        });
        if frame == 50 || frame == 70 {
            let mut now = RECT::default();
            unsafe { GetClipCursor(&mut now) };
            let size = [now.right - now.left, now.bottom - now.top];
            let _ = tx.send((ctx.input(|i| i.focused), size));
        }
        if frame == 72 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    })?;
    let seen = || rx.recv().map_err(|e| e.to_string());
    let ((focused, kept), (_, free)) = (seen()?, seen()?);
    println!("focused {focused}, kept in {kept:?}, then free in {free:?}");
    if !focused {
        return Err("The window never had the focus".into());
    }
    if kept[0] < 100 || kept[1] < 100 || free[0] <= kept[0] {
        return Err("The pointer is stuck, or was not let go".into());
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() {}
