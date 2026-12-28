//! The clock, written once a second.
use egui::Context;
use ritsu_lang::fill;

#[derive(Clone, Default)]
pub(super) struct Time {
    /// Seconds since midnight.
    pub seconds: u64,
    pub time: String,
    elapsed: u64,
    full: bool,
}

impl Time {
    pub fn tick(&mut self, ctx: &Context, full: bool) {
        let elapsed = ctx.input(|i| i.time) as u64;
        if elapsed != self.elapsed || full != self.full || self.time.is_empty() {
            self.elapsed = elapsed;
            self.full = full;
            self.seconds = wall_time();
            self.time = written(self.seconds, full);
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }

    pub fn running(&self) -> String {
        fill("bar.running", &[("time", &hms(self.elapsed))])
    }

    /// Angles of the hour and minute hands, from the right and clockwise.
    pub fn hands(&self) -> [f32; 2] {
        let minutes = (self.seconds / 60) as f32;
        let turn = |part: f32| (part.fract() - 0.25) * std::f32::consts::TAU;
        [turn(minutes / 720.), turn(minutes / 60.)]
    }
}

fn written(seconds: u64, full: bool) -> String {
    if full {
        return hms(seconds);
    }
    let hours = seconds / 3600;
    let half = if hours < 12 { "AM" } else { "PM" };
    let (minutes, seconds) = (seconds / 60 % 60, seconds % 60);
    format!("{}:{minutes:02}:{seconds:02} {half}", (hours + 11) % 12 + 1)
}

fn hms(t: u64) -> String {
    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}

#[cfg(windows)]
fn wall_time() -> u64 {
    let mut time = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: GetLocalTime writes a single SYSTEMTIME synchronously.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut time) };
    u64::from(time.wHour) * 3600 + u64::from(time.wMinute) * 60 + u64::from(time.wSecond)
}

/// Seconds that the clock of the player is ahead of UTC, to the minute.
#[cfg(windows)]
pub fn zone() -> i64 {
    let mut time = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: GetSystemTime writes a single SYSTEMTIME synchronously.
    unsafe { windows_sys::Win32::System::SystemInformation::GetSystemTime(&mut time) };
    let there = i64::from(time.wHour) * 60 + i64::from(time.wMinute);
    ahead(wall_time() as i64 / 60 - there) * 60
}
#[cfg(not(windows))]
pub fn zone() -> i64 {
    let now = since_epoch() as libc::time_t;
    // A plain structure, filled by the call.
    let mut there: libc::tm = unsafe { std::mem::zeroed() };
    let known = unsafe { !libc::localtime_r(&now, &mut there).is_null() };
    if known { there.tm_gmtoff as i64 } else { 0 }
}
#[cfg(not(windows))]
fn since_epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}
/// Minutes between two clocks, whatever the day: from -12 to +14 hours. They
/// are read one after the other, so a minute may pass between them.
#[cfg(any(windows, test))]
fn ahead(minutes: i64) -> i64 {
    let round = (minutes + 7).div_euclid(15) * 15;
    (round + 12 * 60 - 1).rem_euclid(24 * 60) - 12 * 60 + 1
}

#[cfg(not(windows))]
fn wall_time() -> u64 {
    (since_epoch() + zone()).rem_euclid(86400) as u64
}

#[test]
fn the_zone_is_the_same_whatever_the_day() {
    for (minutes, zone) in [(60, 60), (59, 60), (-1380, 60), (1140, -300), (345, 345)] {
        assert_eq!(ahead(minutes), zone);
    }
}
#[test]
fn the_clock_reads_like_a_clock() {
    assert_eq!(hms(0), "00:00:00");
    // Running time does not start over after a day.
    assert_eq!(hms(90061), "25:01:01");
    assert_eq!(written(0, false), "12:00:00 AM");
    assert_eq!(written(13 * 3600 + 62, false), "1:01:02 PM");
    let time = Time {
        seconds: 3 * 3600,
        ..Default::default()
    };
    let [hour, minute] = time.hands();
    assert!(hour.abs() < 0.001);
    assert!((minute + std::f32::consts::FRAC_PI_2).abs() < 0.001);
}
