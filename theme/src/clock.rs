//! The menu bar's clock: seconds since 1970 as "Wed 19 Nov 14:05", in the
//! theme's timezone and hour style.
//!
//! No allocation, so the kernel and programs alike can use it: the text is
//! written into a buffer the caller owns.

use crate::Theme;

const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// A day since 1970 as (year, month 1-12, day 1-31): Howard Hinnant's
/// `civil_from_days`, exact for every day this clock will see.
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + (month <= 2) as i64;
    (year, month, day)
}

/// Write `unix` seconds as the menu bar shows them into `buffer`, and
/// return the text.
pub fn format<'a>(unix: i64, theme: &Theme, buffer: &'a mut [u8; 32]) -> &'a str {
    let local = unix + theme.utc_offset as i64 * 60;
    let days = local.div_euclid(86_400);
    let seconds = local.rem_euclid(86_400);
    let (_, month, day) = civil(days);
    let (hour, minute) = (seconds / 3600, seconds / 60 % 60);

    let mut writer = Writer { buffer, len: 0 };
    let weekday = DAYS[days.rem_euclid(7) as usize];
    let month = MONTHS[month as usize - 1];
    let _ = if theme.clock_24h {
        core::fmt::write(
            &mut writer,
            format_args!("{weekday} {day} {month}  {hour:02}:{minute:02}"),
        )
    } else {
        let (twelve, half) = match hour {
            0 => (12, "AM"),
            1..=11 => (hour, "AM"),
            12 => (12, "PM"),
            _ => (hour - 12, "PM"),
        };
        core::fmt::write(
            &mut writer,
            format_args!("{weekday} {day} {month}  {twelve}:{minute:02} {half}"),
        )
    };
    let len = writer.len;
    // Only ASCII is ever written.
    core::str::from_utf8(&buffer[..len]).unwrap_or("")
}

struct Writer<'a> {
    buffer: &'a mut [u8; 32],
    len: usize,
}

impl core::fmt::Write for Writer<'_> {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = self.len + text.len();
        let slot = self.buffer.get_mut(self.len..end).ok_or(core::fmt::Error)?;
        slot.copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

/// Days since 1970 of a date: Howard Hinnant's `days_from_civil`, the
/// inverse of [`civil`].
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let mp = (month as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// A reading of the CMOS real-time clock, as seconds since 1970: `regs`
/// are registers 0x00, 0x02, 0x04, 0x07, 0x08, 0x09 and 0x32 (second,
/// minute, hour, day, month, year, century) and `status_b` register 0x0b,
/// which says how they are kept. Bit 2 set: binary, else BCD. Bit 1 set:
/// 24-hour, else 12-hour with PM in the hour's top bit (12 AM is midnight,
/// 12 PM noon). `None` for a reading that is not a date.
pub fn rtc_unix(regs: [u8; 7], status_b: u8) -> Option<i64> {
    let bcd = status_b & 0x04 == 0;
    let decode = |value: u8| -> i64 {
        if bcd {
            ((value >> 4) * 10 + (value & 0x0f)) as i64
        } else {
            value as i64
        }
    };
    let [second, minute, hour_raw, day, month, year, century] = regs;
    let twelve = status_b & 0x02 == 0;
    let mut hour = decode(hour_raw & if twelve { 0x7f } else { 0xff });
    if twelve {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + if hour_raw & 0x80 != 0 { 12 } else { 0 };
    }
    // Not every board keeps a century register; 0x32 is the common one.
    let century = match decode(century) {
        century @ 19..=21 => century,
        _ => 20,
    };
    let year = century * 100 + decode(year);
    let (month, day, minute, second) = (decode(month), decode(day), decode(minute), decode(second));
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || year < 2000
        || !(0..24).contains(&hour) || !(0..60).contains(&minute) || !(0..60).contains(&second)
    {
        return None;
    }
    let days = days_from_civil(year, month as u32, day as u32);
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_become_dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_016), (2000, 2, 29));
        // 2026-11-19.
        assert_eq!(civil(20_776), (2026, 11, 19));
    }

    #[test]
    fn the_clock_reads_as_macos_writes_it() {
        let mut buffer = [0; 32];
        // 2026-11-19 14:05:00 UTC, a Thursday.
        let unix = 20_776 * 86_400 + 14 * 3600 + 5 * 60;
        let utc = crate::CORRODE;
        assert_eq!(format(unix, &utc, &mut buffer), "Thu 19 Nov  14:05");
        let twelve = Theme {
            clock_24h: false,
            utc_offset: -8 * 60,
            ..utc
        };
        assert_eq!(format(unix, &twelve, &mut buffer), "Thu 19 Nov  6:05 AM");
        let east = Theme {
            utc_offset: 11 * 60,
            ..utc
        };
        assert_eq!(format(unix, &east, &mut buffer), "Fri 20 Nov  01:05");
    }

    // 2027-03-14 21:26:53 UTC.
    const PI_DAY: i64 = 1_805_059_613;

    #[test]
    fn days_from_civil_inverts_civil() {
        for days in [-1, 0, 11_016, 20_776, 21_000, 100_000] {
            let (y, m, d) = civil(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
    }

    #[test]
    fn rtc_bcd_24_hour() {
        let regs = [0x53, 0x26, 0x21, 0x14, 0x03, 0x27, 0x20];
        assert_eq!(rtc_unix(regs, 0x02), Some(PI_DAY));
    }

    #[test]
    fn rtc_binary_24_hour() {
        let regs = [53, 26, 21, 14, 3, 27, 20];
        assert_eq!(rtc_unix(regs, 0x06), Some(PI_DAY));
    }

    #[test]
    fn rtc_bcd_12_hour_pm() {
        // 9 PM: 0x09 with the top bit.
        let regs = [0x53, 0x26, 0x89, 0x14, 0x03, 0x27, 0x20];
        assert_eq!(rtc_unix(regs, 0x00), Some(PI_DAY));
    }

    #[test]
    fn rtc_binary_12_hour_pm() {
        let regs = [53, 26, 0x80 | 9, 14, 3, 27, 20];
        assert_eq!(rtc_unix(regs, 0x04), Some(PI_DAY));
    }

    #[test]
    fn rtc_12_hour_midnight_and_noon() {
        let midnight = rtc_unix([0, 0, 0x12, 0x14, 0x03, 0x27, 0x20], 0x00).unwrap();
        let noon = rtc_unix([0, 0, 0x92, 0x14, 0x03, 0x27, 0x20], 0x00).unwrap();
        assert_eq!(midnight % 86_400, 0);
        assert_eq!(noon % 86_400, 12 * 3600);
    }

    #[test]
    fn rtc_without_a_century_register_is_this_century() {
        let regs = [0x53, 0x26, 0x21, 0x14, 0x03, 0x27, 0x00];
        assert_eq!(rtc_unix(regs, 0x02), Some(PI_DAY));
    }

    #[test]
    fn rtc_nonsense_is_refused() {
        assert_eq!(rtc_unix([0; 7], 0x02), None); // month 0
        assert_eq!(rtc_unix([0x61, 0, 0, 1, 1, 0x27, 0x20], 0x02), None); // second 61
        assert_eq!(rtc_unix([0, 0, 0x00, 1, 1, 0x27, 0x20], 0x00), None); // hour 0 in 12-hour mode
        assert_eq!(rtc_unix([0, 0, 0x24, 1, 1, 0x27, 0x20], 0x02), None); // hour 24
    }
}
