//! Windows virtual keys. Keep keypad Enter distinct from Return.
use egui::Key;
pub use ritsu_contracts::mania_keys::ManiaKeys;
use std::cell::Cell;
thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static PENDING: Cell<Option<u16>> = const { Cell::new(None) };
}
pub fn arm(active: bool) {
    ARMED.set(active);
    if !active {
        PENDING.set(None);
    }
}
pub fn take() -> Option<u16> {
    PENDING.take()
}

#[cfg(windows)]
pub(crate) fn install(options: &mut eframe::NativeOptions) {
    options.event_loop_builder = Some(Box::new(install_hook));
}
#[cfg(windows)]
pub(crate) fn install_hook<T>(builder: &mut winit::event_loop::EventLoopBuilder<T>) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, MSG, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
    };
    use winit::platform::windows::EventLoopBuilderExtWindows;
    builder.with_msg_hook(|ptr| {
        // winit passes a borrowed Win32 MSG on the window thread.
        let m = unsafe { &*ptr.cast::<MSG>() };
        crate::input::pen_message(m);
        if ARMED.get() {
            // Some keyboards report Print Screen on release only.
            if ((matches!(m.message, WM_KEYDOWN | WM_SYSKEYDOWN) && m.lParam & (1 << 30) == 0)
                || (m.message == WM_KEYUP && m.wParam == 44))
                && !m.hwnd.is_null()
                && m.hwnd == unsafe { GetForegroundWindow() }
            {
                let key = normalize(
                    m.wParam as u16,
                    ((m.lParam >> 16) & 255) as u16,
                    m.lParam & (1 << 24) != 0,
                );
                if valid(key) && PENDING.get().is_none() {
                    PENDING.set(Some(key));
                }
            }
        }
        false
    });
}

pub fn valid(code: u16) -> bool {
    matches!(code, 8..=254 | 0x10d)
}
pub fn normalize(vk: u16, scan: u16, extended: bool) -> u16 {
    match vk {
        16 => {
            if scan == 54 {
                161
            } else {
                160
            }
        }
        17 => {
            if extended {
                163
            } else {
                162
            }
        }
        18 => {
            if extended {
                165
            } else {
                164
            }
        }
        13 if extended => 0x10d,
        // The keypad sends navigation keys with Num Lock off.
        33..=40 | 45 | 46 | 12 if !extended => match scan {
            71 => 103,
            72 => 104,
            73 => 105,
            75 => 100,
            76 => 101,
            77 => 102,
            79 => 97,
            80 => 98,
            81 => 99,
            82 => 96,
            83 => 110,
            _ => vk,
        },
        _ => vk,
    }
}
pub fn fallback(key: Key) -> Option<u16> {
    use Key::*;
    let name = key.name();
    Some(match key {
        Backspace => 8,
        Tab => 9,
        Enter => 13,
        Escape => 27,
        Space => 32,
        PageUp => 33,
        PageDown => 34,
        End => 35,
        Home => 36,
        ArrowLeft => 37,
        ArrowUp => 38,
        ArrowRight => 39,
        ArrowDown => 40,
        Insert => 45,
        Delete => 46,
        Semicolon | Colon => 186,
        Equals | Plus => 187,
        Comma => 188,
        Minus => 189,
        Period => 190,
        Slash | Questionmark => 191,
        Backtick => 192,
        OpenBracket | OpenCurlyBracket => 219,
        Backslash | Pipe => 220,
        CloseBracket | CloseCurlyBracket => 221,
        Quote => 222,
        _ if name.len() == 1 && name.as_bytes()[0].is_ascii_alphanumeric() => {
            name.as_bytes()[0] as u16
        }
        _ if (F1 as u16..=F24 as u16).contains(&(key as u16)) => 112 + key as u16 - F1 as u16,
        _ => return None,
    })
}
pub fn label(k: u16) -> String {
    #[cfg(windows)]
    if matches!(k,186..=192 | 219..=223 | 226) {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetKeyNameTextW, MAPVK_VK_TO_VSC, MapVirtualKeyW,
        };
        let mut buf = [0u16; 64];
        // OEM punctuation depends on the active layout (e.g. AZERTY).
        let scan = unsafe { MapVirtualKeyW(k.into(), MAPVK_VK_TO_VSC) };
        let len =
            unsafe { GetKeyNameTextW((scan << 16) as i32, buf.as_mut_ptr(), buf.len() as i32) };
        if len > 0 {
            return String::from_utf16_lossy(&buf[..len as usize]);
        }
    }
    match k {
        48..=57 | 65..=90 => return (k as u8 as char).to_string(),
        96..=105 => return format!("Num {}", k - 96),
        112..=135 => return format!("F{}", k - 111),
        8 => "Backspace",
        9 => "Tab",
        13 => "Enter",
        19 => "Pause",
        20 => "Caps Lock",
        27 => "Esc",
        32 => "Space",
        33 => "Page Up",
        34 => "Page Down",
        35 => "End",
        36 => "Home",
        37 => "Left",
        38 => "Up",
        39 => "Right",
        40 => "Down",
        44 => "Print Screen",
        45 => "Insert",
        46 => "Delete",
        91 => "Left Win",
        92 => "Right Win",
        93 => "Menu",
        106 => "Num *",
        107 => "Num +",
        109 => "Num -",
        110 => "Num .",
        111 => "Num /",
        0x10d => "Num Enter",
        144 => "Num Lock",
        145 => "Scroll Lock",
        160 => "Left Shift",
        161 => "Right Shift",
        162 => "Left Ctrl",
        163 => "Right Ctrl",
        164 => "Left Alt",
        165 => "Right Alt",
        186 => ";",
        187 => "=",
        188 => ",",
        189 => "-",
        190 => ".",
        191 => "/",
        192 => "`",
        219 => "[",
        220 => "\\",
        221 => "]",
        222 => "'",
        226 => "OEM 102",
        _ => return format!("VK {k:02X}"),
    }
    .into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_paths_agree() {
        for (key, code) in [
            (Key::R, 82),
            (Key::F12, 123),
            (Key::Num3, 51),
            (Key::Space, 32),
            (Key::ArrowDown, 40),
        ] {
            assert_eq!(fallback(key), Some(code));
        }
        assert_eq!(normalize(16, 54, false), 161);
        assert_eq!(normalize(17, 29, true), 163);
        assert_eq!(normalize(13, 28, true), 269);
        assert_eq!(normalize(35, 79, false), 97);
        assert_eq!(normalize(35, 79, true), 35);
    }
}
