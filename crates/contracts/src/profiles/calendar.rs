//! Days, months and weeks of the player's own clock. A day is a whole number of
//! days since 1970, already moved to the local time.

/// March-based Gregorian cycles: year, month from 1, day from 1.
pub fn date(day: u64) -> (u64, u64, u64) {
    let z = day.min(2_932_896) + 719_468;
    let d = z % 146_097;
    let y = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let doy = d - (365 * y + y / 4 - y / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        z / 146_097 * 400 + y + u64::from(m <= 2),
        m,
        doy - (153 * mp + 2) / 5 + 1,
    )
}
/// From Monday, 0 to 6.
pub fn weekday(day: u64) -> usize {
    ((day + 3) % 7) as usize
}
/// The local day of a moment, `zone` seconds ahead of UTC.
pub fn day(unix_seconds: u64, zone: i64) -> u64 {
    unix_seconds.saturating_add_signed(zone) / 86_400
}
/// First days of every month from the one of `from` to the one of `to`.
pub fn months(from: u64, to: u64) -> Vec<u64> {
    let mut starts = vec![];
    let mut start = from + 1 - date(from).2.min(from + 1);
    while start <= to {
        starts.push(start);
        let next = start + 32;
        start = next + 1 - date(next).2;
    }
    starts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_have_the_right_date_and_weekday() {
        assert_eq!(date(0), (1970, 1, 1));
        assert_eq!(date(11_016), (2000, 2, 29));
        assert_eq!(date(11_017), (2000, 3, 1));
        // 1970-01-01 was a Thursday.
        assert_eq!(weekday(0), 3);
        // 2026-12-26 is a Saturday.
        assert_eq!(date(20_813), (2026, 12, 26));
        assert_eq!(weekday(20_813), 5);
    }
    #[test]
    fn a_late_play_belongs_to_the_day_of_the_player() {
        let evening = 86_400 * 100 + 23 * 3600;
        assert_eq!(day(evening, 0), 100);
        assert_eq!(day(evening, 2 * 3600), 101);
        assert_eq!(day(100, -3600), 0);
    }
    #[test]
    fn months_go_on_across_a_year() {
        let starts = months(20_813, 20_813 + 40);
        let named: Vec<_> = starts.iter().map(|d| date(*d)).collect();
        assert_eq!(named, [(2026, 12, 1), (2027, 1, 1), (2027, 2, 1)]);
        assert_eq!(months(3, 40), [0, 31]);
    }
}
