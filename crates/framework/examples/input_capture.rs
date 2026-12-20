#[cfg(windows)]
fn main() -> Result<(), String> {
    use ritsu_framework::GameplayInputKind;
    use windows_sys::Win32::UI::Input::{GetRegisteredRawInputDevices, RAWINPUTDEVICE};

    fn registrations() -> Vec<(u16, u32, isize)> {
        let size = std::mem::size_of::<RAWINPUTDEVICE>() as u32;
        let mut count = 0;
        assert_ne!(
            unsafe { GetRegisteredRawInputDevices(std::ptr::null_mut(), &mut count, size) },
            u32::MAX
        );
        let mut devices = vec![RAWINPUTDEVICE::default(); count as usize];
        let count = unsafe { GetRegisteredRawInputDevices(devices.as_mut_ptr(), &mut count, size) };
        assert_ne!(count, u32::MAX);
        devices.truncate(count as usize);
        let mut registrations: Vec<_> = devices
            .into_iter()
            .filter(|device| device.usUsagePage == 1 && matches!(device.usUsage, 2 | 6))
            .map(|device| (device.usUsage, device.dwFlags, device.hwndTarget as isize))
            .collect();
        registrations.sort_unstable();
        registrations
    }

    let mut frames = 0;
    let mut original = Vec::new();
    ritsu_framework::run(move |context, audio| {
        frames += 1;
        match frames {
            5 => original = registrations(),
            10 | 25 => {
                if frames == 10 {
                    eprintln!("Original Winit registrations: {original:?}");
                }
                audio.set_gameplay_input(true);
                let initial = audio
                    .drain_gameplay_input()
                    .expect("foreground raw capture active");
                assert!(
                    initial
                        .iter()
                        .any(|event| event.kind == GameplayInputKind::Move)
                );
                let active = registrations();
                assert_eq!(active.len(), 2);
                assert!(
                    active
                        .iter()
                        .all(|(_, flags, target)| *flags == 0 && *target != 0)
                );
                assert_ne!(active, original);
                eprintln!(
                    "Foreground capture registered; initial cursor event received: {initial:?}"
                );
            }
            15 | 30 => {
                audio.pause();
                assert!(audio.drain_gameplay_input().is_none());
            }
            20 | 35 => {
                assert_eq!(registrations(), original);
                eprintln!("Capture disabled; original Winit registrations restored.");
            }
            _ => {}
        }
        egui::CentralPanel::default().show(context, |ui| {
            ui.label("Ritsu raw-input registration smoke");
        });
        if frames >= 40 {
            context.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    })
}

#[cfg(not(windows))]
fn main() {}
