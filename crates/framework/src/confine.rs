//! Keeps the pointer inside the window. On Windows winit cannot do it during a
//! play: it holds a pointer that is confined and hidden on a single pixel, in
//! the middle of the window.
use ritsu_contracts::MouseConfinement;

#[derive(Default)]
pub(crate) struct Confine {
    pub mode: MouseConfinement,
    held: bool,
}

impl Confine {
    fn wanted(&self, focused: bool, playing: bool) -> bool {
        focused
            && match self.mode {
                MouseConfinement::Never => false,
                MouseConfinement::DuringGameplay => playing,
                MouseConfinement::Always => true,
            }
    }

    #[cfg(windows)]
    pub fn update(&mut self, _: &egui::Context, focused: bool, playing: bool) {
        let area = self
            .wanted(focused, playing)
            .then(platform::window)
            .flatten();
        if let Some(area) = area {
            self.held = true;
            // winit lets the pointer go each time it shows or hides it.
            platform::hold(area);
        } else if std::mem::take(&mut self.held) && focused {
            // Without the focus, Windows has already let it go.
            platform::release();
        }
    }

    #[cfg(not(windows))]
    pub fn update(&mut self, ctx: &egui::Context, focused: bool, playing: bool) {
        use egui::{CursorGrab, ViewportCommand};
        let wanted = self.wanted(focused, playing);
        if wanted != self.held {
            self.held = wanted;
            ctx.send_viewport_cmd(ViewportCommand::CursorGrab(if wanted {
                CursorGrab::Confined
            } else {
                CursorGrab::None
            }));
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::ptr::null;
    use windows_sys::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::ClientToScreen,
        UI::WindowsAndMessaging::{
            ClipCursor, GetClientRect, GetClipCursor, GetForegroundWindow, GetWindowThreadProcessId,
        },
    };

    /// The inside of our window on the screen, when it is in front.
    pub fn window() -> Option<[i32; 4]> {
        let (mut rect, mut corner, mut process) = (RECT::default(), POINT::default(), 0);
        unsafe {
            let window = GetForegroundWindow();
            GetWindowThreadProcessId(window, &mut process);
            if process != std::process::id()
                || GetClientRect(window, &mut rect) == 0
                || ClientToScreen(window, &mut corner) == 0
            {
                return None;
            }
        }
        let area = [
            corner.x,
            corner.y,
            corner.x + rect.right,
            corner.y + rect.bottom,
        ];
        // A minimised window has no inside.
        (rect.right > 0 && rect.bottom > 0).then_some(area)
    }

    pub fn held() -> Option<[i32; 4]> {
        let mut now = RECT::default();
        (unsafe { GetClipCursor(&mut now) } != 0)
            .then_some([now.left, now.top, now.right, now.bottom])
    }

    /// Only when it changes: each call sends a mouse move.
    pub fn hold(area: [i32; 4]) {
        if held() != Some(area) {
            let [left, top, right, bottom] = area;
            let area = RECT {
                left,
                top,
                right,
                bottom,
            };
            unsafe { ClipCursor(&area) };
        }
    }

    pub fn release() {
        unsafe { ClipCursor(null()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_is_only_kept_when_asked() {
        use MouseConfinement::*;
        for (mode, focused, playing, wanted) in [
            (Never, true, true, false),
            (DuringGameplay, true, true, true),
            (DuringGameplay, true, false, false),
            (DuringGameplay, false, true, false),
            (Always, true, false, true),
            (Always, false, true, false),
        ] {
            let confine = Confine { mode, held: false };
            assert_eq!(confine.wanted(focused, playing), wanted, "{mode:?}");
        }
    }
}
