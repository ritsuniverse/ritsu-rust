//! Observe Windows Ink messages on the owning winit thread. Menus retain
//! normal Windows behaviour and only focused native gameplay gets pen events.
use super::*;
use ritsu_contracts::TabletSettings;
use std::{
    cell::{Cell, RefCell},
    sync::Weak,
};
use windows_sys::Win32::{
    Foundation::RECT,
    UI::Input::Pointer::{
        GetPointerDeviceRects, GetPointerPenInfo, POINTER_FLAG_CANCELED, POINTER_FLAG_INCONTACT,
        POINTER_PEN_INFO,
    },
};

thread_local! {
    static TARGET: RefCell<(isize, Weak<Mutex<Shared>>)> = const { RefCell::new((0, Weak::new())) };
    static STATUS: Cell<Option<(f32, Option<f32>)>> = const { Cell::new(None) };
}

pub(super) fn attach(window: isize, state: &Arc<Mutex<Shared>>) {
    TARGET.replace((window, Arc::downgrade(state)));
    STATUS.set(None);
}

pub(crate) fn tablet_status() -> Option<(f32, Option<f32>)> {
    STATUS.get()
}

fn transform(s: TabletSettings, point: [f32; 2], ratio: f32, output: [i32; 2]) -> [i32; 2] {
    // Undo the orientation of the active rectangle in device space, before
    // scaling into client pixels. DPI conversion happens in InputTimeMapping.
    let x = (point[0] - s.centre[0]) * ratio;
    let y = point[1] - s.centre[1];
    let (sin, cos) = f32::from(s.rotation).to_radians().sin_cos();
    let pixel = |v: f32, n: i32| ((0.5 + v).clamp(0., 1.) * n as f32).round() as i32;
    [
        pixel((x * cos + y * sin) / (s.size[0] * ratio), output[0]),
        pixel((y * cos - x * sin) / s.size[1], output[1]),
    ]
}

fn tip(s: TabletSettings, contact: bool, pressure: Option<f32>) -> bool {
    contact && !s.disable_taps && pressure.is_none_or(|p| p >= s.pressure)
}

pub(crate) fn pen_message(m: &MSG) {
    if !matches!(
        m.message,
        WM_POINTERDOWN
            | WM_POINTERUPDATE
            | WM_POINTERUP
            | WM_POINTERENTER
            | WM_POINTERLEAVE
            | WM_POINTERCAPTURECHANGED
    ) {
        return;
    }
    let Some(shared) = TARGET.with_borrow(|(window, weak)| {
        if *window == m.hwnd as isize {
            weak.upgrade()
        } else {
            None
        }
    }) else {
        return;
    };
    let id = (m.wParam & 0xffff) as u32;
    let mut pen = POINTER_PEN_INFO::default();
    let leave = matches!(m.message, WM_POINTERLEAVE | WM_POINTERCAPTURECHANGED);
    if leave
        || unsafe { GetPointerPenInfo(id, &mut pen) } == 0
        || pen.pointerInfo.pointerFlags & POINTER_FLAG_CANCELED != 0
    {
        let mut state = shared.lock().unwrap();
        if state.pen == Some(id) {
            state.pen = None;
            state.push(RawEvent {
                at: message_instant(m.time),
                physical_pos: [0; 2],
                kind: GameplayInputKind::PenLeave,
            });
            STATUS.set(
                STATUS
                    .get()
                    .map(|(ratio, pressure)| (ratio, pressure.map(|_| 0.))),
            );
        }
        return;
    }
    if unsafe { GetForegroundWindow() } != m.hwnd {
        return;
    }
    let info = pen.pointerInfo;
    let (mut device, mut display, mut client) = (RECT::default(), RECT::default(), RECT::default());
    if unsafe { GetPointerDeviceRects(info.sourceDevice, &mut device, &mut display) } == 0
        || unsafe { GetClientRect(m.hwnd, &mut client) } == 0
    {
        return;
    }
    let width = display.right - display.left;
    let height = display.bottom - display.top;
    if width <= 0 || height <= 0 || client.right <= 0 || client.bottom <= 0 {
        return;
    }
    let ratio = if device.right > device.left && device.bottom > device.top {
        (device.right - device.left) as f32 / (device.bottom - device.top) as f32
    } else {
        width as f32 / height as f32
    };
    let pressure = (pen.penMask & PEN_MASK_PRESSURE != 0)
        .then_some(pen.pressure.min(1024) as f32 * (100. / 1024.));
    STATUS.set(Some((ratio, pressure)));
    let mut state = shared.lock().unwrap();
    if !state.active
        || state.keyboard_only
        || !state.tablet.enabled
        || state.pen.is_some_and(|p| p != id)
    {
        return;
    }
    let point = [
        (info.ptPixelLocationRaw.x - display.left) as f32 * 100. / width as f32,
        (info.ptPixelLocationRaw.y - display.top) as f32 * 100. / height as f32,
    ];
    let pos = transform(state.tablet, point, ratio, [client.right, client.bottom]);
    let pressed = tip(
        state.tablet,
        info.pointerFlags & POINTER_FLAG_INCONTACT != 0,
        pressure,
    );
    state.pen = Some(id);
    state.push(RawEvent {
        at: message_instant(m.time),
        physical_pos: pos,
        kind: GameplayInputKind::Pen { pressed },
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tablet_rotation_offsets_and_bounds() {
        let mut t = TabletSettings::default();
        let pixels = [1600, 900];
        assert_eq!(transform(t, [50., 50.], 2., pixels), [800, 450]);
        t.size = [50., 50.];
        t.centre = [30., 40.];
        assert_eq!(transform(t, [55., 15.], 2., pixels), [1600, 0]);
        t.rotation = 90;
        assert_eq!(transform(t, [30., 90.], 2., pixels), [1600, 450]);
        assert_eq!(transform(t, [90., 40.], 2., pixels), [800, 0]);
    }

    #[test]
    fn tablet_contact_requires_threshold_when_pressure_available() {
        let mut t = TabletSettings {
            pressure: 30.,
            ..Default::default()
        };
        assert!(!tip(t, false, Some(99.)));
        assert!(!tip(t, true, Some(29.)));
        assert!(tip(t, true, Some(30.)));
        assert!(tip(t, true, None));
        t.disable_taps = true;
        assert!(!tip(t, true, None));
    }
}
