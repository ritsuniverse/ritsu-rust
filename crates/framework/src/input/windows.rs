use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows_sys::Win32::{
    Foundation::{HWND, POINT, WAIT_TIMEOUT},
    Graphics::Gdi::ScreenToClient,
    System::SystemInformation::GetTickCount64,
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
        Input::{
            GetRawInputData, GetRegisteredRawInputDevices,
            KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON, VK_X, VK_Z},
            MOUSE_MOVE_ABSOLUTE, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RAWKEYBOARD, RAWMOUSE,
            RID_INPUT, RIDEV_REMOVE, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE, RegisterRawInputDevices,
        },
        WindowsAndMessaging::*,
    },
};

use super::{Bindings, GameplayInputKind, HeldButtons, RawEvent};

mod pen;
pub(crate) use pen::{pen_message, tablet_status};

const COMMAND: u32 = WM_APP + 1;
const FOCUS_TIMER: usize = 1;
const MAX_PENDING: usize = 65_536;
const STARTUP_TIMEOUT: Duration = Duration::from_secs(2);
const COMMAND_TIMEOUT: Duration = Duration::from_millis(100);

#[derive(Default)]
struct Shared {
    active: bool,
    keyboard_only: bool,
    focus_lost: bool,
    events: Vec<RawEvent>,
    tablet: ritsu_contracts::TabletSettings,
    pen: Option<u32>,
}

impl Shared {
    fn deactivate(&mut self, lost: bool) {
        self.events.clear();
        self.active = false;
        self.pen = None;
        self.focus_lost |= lost;
    }

    fn push(&mut self, mut event: RawEvent) -> bool {
        if self.events.len() >= MAX_PENDING {
            // A pathological render stall may exhaust this bounded queue.
            // Abort the capture instead of silently losing a key transition.
            self.deactivate(true);
            return false;
        }
        if let Some(previous) = self.events.last() {
            event.at = event.at.max(previous.at);
        }
        self.events.push(event);
        true
    }
}

enum Control {
    Enable(Bindings, Sender<bool>),
    Disable,
    Shutdown,
}

pub(crate) struct Capture {
    window: isize,
    main_window: isize,
    controls: Sender<Control>,
    shared: Arc<Mutex<Shared>>,
    requested: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    wanted: bool,
}

impl Capture {
    pub(crate) fn start(main_window: isize) -> Option<Self> {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let requested = Arc::new(AtomicBool::new(false));
        let (controls, receiver) = mpsc::channel();
        let (ready, window) = mpsc::channel();
        let worker = {
            let shared = Arc::clone(&shared);
            let requested = Arc::clone(&requested);
            thread::Builder::new()
                .name("ritsu-gameplay-input".into())
                .spawn(move || {
                    capture_loop(main_window, receiver, ready, shared, requested);
                })
                .ok()?
        };
        let window = window.recv_timeout(STARTUP_TIMEOUT).ok()??;
        pen::attach(main_window, &shared);
        Some(Self {
            window,
            main_window,
            controls,
            shared,
            requested,
            worker: Some(worker),
            wanted: false,
        })
    }

    pub(crate) fn set_bindings(&mut self, bindings: Option<Bindings>) {
        if self.wanted {
            self.requested.store(false, Ordering::Release);
            self.shared.lock().unwrap().deactivate(false);
            self.post(Control::Disable);
        }
        self.wanted = bindings.is_some();
        if let Some(keys) = bindings {
            self.requested.store(true, Ordering::Release);
            let (reply, result) = mpsc::channel();
            if !self.post(Control::Enable(keys, reply))
                || !result.recv_timeout(COMMAND_TIMEOUT).unwrap_or(false)
            {
                self.requested.store(false, Ordering::Release);
                self.shared.lock().unwrap().deactivate(false);
                self.post(Control::Disable);
            }
        }
    }

    pub(crate) fn set_tablet(&mut self, tablet: ritsu_contracts::TabletSettings) {
        self.shared.lock().unwrap().tablet = tablet;
    }

    fn post(&self, command: Control) -> bool {
        self.controls.send(command).is_ok()
            // The thread's message-only window wakes GetMessageW.
            && unsafe { PostMessageW(self.window as HWND, COMMAND, 0, 0) != 0 }
    }

    pub(crate) fn drain(&mut self) -> Option<Vec<RawEvent>> {
        let mut state = self.shared.lock().unwrap();
        state.active.then(|| std::mem::take(&mut state.events))
    }

    pub(crate) fn take_focus_lost(&mut self) -> bool {
        let foreground = unsafe { GetForegroundWindow() == self.main_window as HWND };
        let mut state = self.shared.lock().unwrap();
        if state.active && !foreground {
            state.deactivate(true);
            self.requested.store(false, Ordering::Release);
            self.post(Control::Disable);
        }
        std::mem::take(&mut state.focus_lost)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.requested.store(false, Ordering::Release);
        self.post(Control::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn capture_loop(
    main_window: isize,
    controls: Receiver<Control>,
    ready: Sender<Option<isize>>,
    shared: Arc<Mutex<Shared>>,
    requested: Arc<AtomicBool>,
) {
    // All raw input calls and the hidden message window live on this thread.
    // The target window remains owned by eframe/winit on the render thread.
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let main_window = main_window as HWND;
    let class = [
        b'S' as u16,
        b'T' as u16,
        b'A' as u16,
        b'T' as u16,
        b'I' as u16,
        b'C' as u16,
        0,
    ];
    let window = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null(),
        )
    };
    if window.is_null() {
        let _ = ready.send(None);
        return;
    }
    if ready.send(Some(window as isize)).is_err() {
        unsafe { DestroyWindow(window) };
        return;
    }

    let mut registered = false;
    let mut previous_devices = Vec::new();
    let mut held = HeldButtons::default();
    let mut enabled_tick = 0u32;
    let mut keys = Bindings::Standard([VK_Z, VK_X]);
    let mut last_cursor = None;
    let mut message = MSG::default();

    'messages: loop {
        // Standard tablet drivers may only update the OS cursor and synthesize
        // Windows mouse buttons, without emitting raw mouse packets.
        // Poll while gameplay is focused, independently of the render interval.
        if registered
            && matches!(keys, Bindings::Standard(_))
            && unsafe {
                MsgWaitForMultipleObjectsEx(0, null(), 2, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
            } == WAIT_TIMEOUT
        {
            if unsafe { GetForegroundWindow() != main_window } {
                unregister(window, &mut registered, &previous_devices);
                shared.lock().unwrap().deactivate(true);
            } else if requested.load(Ordering::Acquire) {
                let mut state = shared.lock().unwrap();
                // Windows promotes pen input to cursor moves and mouse clicks.
                // Never feed those back into gameplay a second time.
                if state.pen.is_some() {
                    last_cursor = cursor(main_window);
                    continue;
                }
                let events = poll_cursor(main_window, &mut last_cursor, &mut held);
                for event in events.into_iter().flatten() {
                    if !state.active || !requested.load(Ordering::Acquire) {
                        break;
                    }
                    if !state.push(event) {
                        unregister(window, &mut registered, &previous_devices);
                        break;
                    }
                }
            }
            continue;
        }
        if unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } <= 0 {
            break;
        }
        match message.message {
            COMMAND => {
                for command in controls.try_iter() {
                    match command {
                        Control::Enable(new_keys, reply) => {
                            keys = new_keys;
                            let focused = unsafe { GetForegroundWindow() == main_window };
                            if focused && requested.load(Ordering::Acquire) {
                                previous_devices = original_registrations();
                                registered = register(window, true);
                                if !requested.load(Ordering::Acquire) {
                                    unregister(window, &mut registered, &previous_devices);
                                }
                            }
                            {
                                let mut state = shared.lock().unwrap();
                                state.events.clear();
                                state.active = registered;
                                state.keyboard_only = !matches!(keys, Bindings::Standard(_));
                                state.pen = None;
                                state.focus_lost = !focused;
                                if registered {
                                    held.reset(current_held(keys));
                                    last_cursor = if state.keyboard_only {
                                        None
                                    } else {
                                        cursor(main_window)
                                    };
                                    enabled_tick = unsafe { GetTickCount64() as u32 };
                                    if let Some(pos) = last_cursor {
                                        state.push(RawEvent {
                                            at: Instant::now(),
                                            physical_pos: pos,
                                            kind: GameplayInputKind::Move,
                                        });
                                    }
                                }
                            }
                            if registered {
                                unsafe { SetTimer(window, FOCUS_TIMER, 15, None) };
                            }
                            let _ = reply.send(registered);
                        }
                        Control::Disable => {
                            unregister(window, &mut registered, &previous_devices);
                            shared.lock().unwrap().deactivate(false);
                        }
                        Control::Shutdown => break 'messages,
                    }
                }
            }
            WM_TIMER if message.wParam == FOCUS_TIMER => {
                if registered && unsafe { GetForegroundWindow() != main_window } {
                    unregister(window, &mut registered, &previous_devices);
                    shared.lock().unwrap().deactivate(true);
                }
            }
            WM_INPUT => {
                if registered && requested.load(Ordering::Acquire) {
                    if unsafe { GetForegroundWindow() != main_window } {
                        unregister(window, &mut registered, &previous_devices);
                        shared.lock().unwrap().deactivate(true);
                    } else if (message.wParam as u32 & 0xff) == RIM_INPUT
                        && message.time.wrapping_sub(enabled_tick) <= i32::MAX as u32
                    {
                        let at = message_instant(message.time);
                        let events = raw_events(message.lParam, main_window, at, &mut held, keys);
                        let mut state = shared.lock().unwrap();
                        for event in events.into_iter().flatten() {
                            if !state.active || !requested.load(Ordering::Acquire) {
                                break;
                            }
                            last_cursor = Some(event.physical_pos);
                            if !state.push(event) {
                                unregister(window, &mut registered, &previous_devices);
                                break;
                            }
                        }
                    }
                }
                // Windows expects DefWindowProc for foreground WM_INPUT so
                // the system can release its raw-input packet.
                unsafe { DefWindowProcW(window, message.message, message.wParam, message.lParam) };
            }
            _ => unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            },
        }
    }

    unregister(window, &mut registered, &previous_devices);
    shared.lock().unwrap().deactivate(false);
    unsafe { DestroyWindow(window) };
}

fn register(window: HWND, enable: bool) -> bool {
    let devices = [2, 6].map(|usage| RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: usage,
        // Foreground-only registration. No INPUTSINK, NOLEGACY, or hooks;
        // the existing eframe menu continues receiving normal window input.
        dwFlags: if enable { 0 } else { RIDEV_REMOVE },
        hwndTarget: if enable { window } else { null_mut() },
    });
    unsafe {
        RegisterRawInputDevices(
            devices.as_ptr(),
            devices.len() as u32,
            size_of::<RAWINPUTDEVICE>() as u32,
        ) != 0
    }
}

fn original_registrations() -> Vec<RAWINPUTDEVICE> {
    let size = size_of::<RAWINPUTDEVICE>() as u32;
    let mut count = 0;
    if unsafe { GetRegisteredRawInputDevices(null_mut(), &mut count, size) } == u32::MAX {
        return Vec::new();
    }
    let mut devices = vec![RAWINPUTDEVICE::default(); count as usize];
    let actual = unsafe { GetRegisteredRawInputDevices(devices.as_mut_ptr(), &mut count, size) };
    if actual == u32::MAX {
        return Vec::new();
    }
    devices.truncate(actual as usize);
    devices.retain(|device| device.usUsagePage == 1 && matches!(device.usUsage, 2 | 6));
    devices
}

fn unregister(window: HWND, registered: &mut bool, previous: &[RAWINPUTDEVICE]) {
    if *registered {
        register(window, false);
        // Restore the process-wide registrations Winit had before gameplay.
        // This is needed even though egui also accepts legacy window events.
        if !previous.is_empty() {
            unsafe {
                RegisterRawInputDevices(
                    previous.as_ptr(),
                    previous.len() as u32,
                    size_of::<RAWINPUTDEVICE>() as u32,
                )
            };
        }
        unsafe { KillTimer(window, FOCUS_TIMER) };
        *registered = false;
    }
}

fn current_held(keys: Bindings) -> u32 {
    // Count only configured buttons when foreground capture starts.
    let codes: &[u16] = match &keys {
        Bindings::Standard([left, right]) => &[*left, *right, VK_LBUTTON, VK_RBUTTON],
        Bindings::Taiko(keys) => keys,
        Bindings::Catch([a, b, c, d, e, f]) => &[*a, *b, *c, *d, *e, *f, VK_LBUTTON],
        Bindings::Mania(keys) => keys,
    };
    codes
        .iter()
        .copied()
        .take_while(|key| *key != 0)
        .enumerate()
        .fold(0, |mask, (index, key)| {
            if unsafe { GetAsyncKeyState((key & 255) as i32) } < 0 {
                mask | (1 << index)
            } else {
                mask
            }
        })
}

fn cursor(main_window: HWND) -> Option<[i32; 2]> {
    let mut point = POINT::default();
    if unsafe { GetCursorPos(&mut point) != 0 && ScreenToClient(main_window, &mut point) != 0 } {
        Some([point.x, point.y])
    } else {
        None
    }
}

fn poll_cursor(
    main_window: HWND,
    last_position: &mut Option<[i32; 2]>,
    held: &mut HeldButtons,
) -> [Option<RawEvent>; 3] {
    let mut events = [None; 3];
    let Some(pos) = cursor(main_window) else {
        return events;
    };
    let at = Instant::now();
    if *last_position != Some(pos) {
        events[0] = Some(RawEvent {
            at,
            physical_pos: pos,
            kind: GameplayInputKind::Move,
        });
        *last_position = Some(pos);
    }
    for (index, key) in [VK_LBUTTON, VK_RBUTTON].into_iter().enumerate() {
        let pressed = unsafe { GetAsyncKeyState((key & 255) as i32) } < 0;
        if let Some(kind) = held.transition(4 << index, pressed) {
            events[index + 1] = Some(RawEvent {
                at,
                physical_pos: pos,
                kind,
            });
        }
    }
    events
}

fn message_instant(message_tick: u32) -> Instant {
    let now = Instant::now();
    let lag = (unsafe { GetTickCount64() as u32 }).wrapping_sub(message_tick);
    // Usually this dedicated thread receives the message promptly and QPC's
    // Instant provides a higher-resolution arrival timestamp than MSG.time.
    // If the queue is delayed, account for the original Windows posting time.
    if (32..=10_000).contains(&lag) {
        now.checked_sub(Duration::from_millis(lag as u64))
            .unwrap_or(now)
    } else {
        now
    }
}

fn raw_events(
    handle: isize,
    main_window: HWND,
    at: Instant,
    held: &mut HeldButtons,
    keys: Bindings,
) -> [Option<RawEvent>; 5] {
    let mut result = [None; 5];
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    let bytes = unsafe {
        GetRawInputData(
            handle as _,
            RID_INPUT,
            (&mut input as *mut RAWINPUT).cast(),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if bytes == u32::MAX {
        return result;
    }

    match input.header.dwType {
        RIM_TYPEKEYBOARD
            if bytes as usize >= size_of::<RAWINPUTHEADER>() + size_of::<RAWKEYBOARD>() =>
        {
            // The type and size are checked before reading the union.
            let keyboard = unsafe { input.data.keyboard };
            let code = crate::keyboard::normalize(
                keyboard.VKey,
                keyboard.MakeCode,
                keyboard.Flags & RI_KEY_E0 as u16 != 0,
            );
            let Some(mask) = keys.key_mask(code) else {
                return result;
            };
            let pressed = keyboard.Flags & RI_KEY_BREAK as u16 == 0;
            if let Some(kind) = held.transition(mask, pressed)
                && let Some(pos) = match keys {
                    Bindings::Standard(_) => cursor(main_window),
                    Bindings::Taiko(_) | Bindings::Catch(_) | Bindings::Mania(_) => Some([0, 0]),
                }
            {
                result[0] = Some(RawEvent {
                    at,
                    physical_pos: pos,
                    kind,
                });
            }
        }
        RIM_TYPEMOUSE
            if matches!(keys, Bindings::Catch(_))
                && bytes as usize >= size_of::<RAWINPUTHEADER>() + size_of::<RAWMOUSE>() =>
        {
            let flags = unsafe { input.data.mouse.Anonymous.Anonymous.usButtonFlags } as u32;
            for (i, (flag, down)) in [
                (RI_MOUSE_LEFT_BUTTON_DOWN, true),
                (RI_MOUSE_LEFT_BUTTON_UP, false),
            ]
            .into_iter()
            .enumerate()
            {
                if flags & flag != 0
                    && let Some(kind) = held.transition(64, down)
                {
                    result[i] = Some(RawEvent {
                        at,
                        physical_pos: [0, 0],
                        kind,
                    });
                }
            }
        }
        RIM_TYPEMOUSE
            if matches!(keys, Bindings::Standard(_))
                && bytes as usize >= size_of::<RAWINPUTHEADER>() + size_of::<RAWMOUSE>() =>
        {
            let mouse = unsafe { input.data.mouse };
            let flags = unsafe { mouse.Anonymous.Anonymous.usButtonFlags } as u32;
            let Some(pos) = cursor(main_window) else {
                return result;
            };
            if mouse.lLastX != 0 || mouse.lLastY != 0 || mouse.usFlags & MOUSE_MOVE_ABSOLUTE != 0 {
                result[0] = Some(RawEvent {
                    at,
                    physical_pos: pos,
                    kind: GameplayInputKind::Move,
                });
            }
            for (index, (flag, mask, pressed)) in [
                (RI_MOUSE_LEFT_BUTTON_DOWN, 4, true),
                (RI_MOUSE_LEFT_BUTTON_UP, 4, false),
                (RI_MOUSE_RIGHT_BUTTON_DOWN, 8, true),
                (RI_MOUSE_RIGHT_BUTTON_UP, 8, false),
            ]
            .into_iter()
            .enumerate()
            {
                if flags & flag != 0
                    && let Some(kind) = held.transition(mask, pressed)
                {
                    result[index + 1] = Some(RawEvent {
                        at,
                        physical_pos: pos,
                        kind,
                    });
                }
            }
        }
        _ => {}
    }
    result
}
