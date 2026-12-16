//! The player's own date and time, for what happens by the real clock: the secret masters
//! who come at midnight, or on a single day of the year. Everything else in the game counts
//! days in UTC (the daily challenges, the shop's deal), so that it is the same for everyone.
//!
//! `ESCOVA_CLOCK=2026-07-07T00:10` sets the clock, for screenshots and tests by hand.

/// A local date and time, to the minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Local {
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
    /// 0 to 23.
    pub hour: u8,
    pub minute: u8,
}

/// The local date and time now (UTC where the system does not say its time zone).
pub fn now() -> Local {
    if let Some(l) = crate::debug::var("ESCOVA_CLOCK").and_then(|v| parse(&v)) {
        return l;
    }
    system().unwrap_or_else(|| utc(crate::progress::now()))
}

/// `YYYY-MM-DDTHH:MM` (the time may be left out: midday).
fn parse(s: &str) -> Option<Local> {
    let (date, time) = s.split_once('T').unwrap_or((s, "12:00"));
    let mut d = date.split('-').map(|p| p.parse::<i32>().ok());
    let (year, month, day) = (d.next()??, d.next()??, d.next()??);
    let (h, m) = time.split_once(':')?;
    let (hour, minute) = (h.parse::<u8>().ok()?, m.parse::<u8>().ok()?);
    let ok = (1..=12).contains(&month) && (1..=31).contains(&day) && hour < 24 && minute < 60;
    ok.then_some(Local { year, month: month as u8, day: day as u8, hour, minute })
}

/// A Unix time as a UTC date (the civil-from-days algorithm of Howard Hinnant).
pub fn utc(t: u64) -> Local {
    let days = (t / 86_400) as i64;
    let secs = t % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
    Local { year, month, day, hour: (secs / 3600) as u8, minute: (secs / 60 % 60) as u8 }
}

#[cfg(unix)]
fn system() -> Option<Local> {
    // SAFETY: `time` and `localtime_r` only write to the values given to them; `tm` is plain
    // data, for which all zeroes is a valid value.
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return None;
        }
        Some(Local {
            year: tm.tm_year + 1900,
            month: (tm.tm_mon + 1).clamp(1, 12) as u8,
            day: tm.tm_mday.clamp(1, 31) as u8,
            hour: tm.tm_hour.clamp(0, 23) as u8,
            minute: tm.tm_min.clamp(0, 59) as u8,
        })
    }
}

#[cfg(windows)]
fn system() -> Option<Local> {
    // SAFETY: `GetLocalTime` fills the structure it is given and cannot fail.
    let st = unsafe {
        let mut st: winapi::um::minwinbase::SYSTEMTIME = std::mem::zeroed();
        winapi::um::sysinfoapi::GetLocalTime(&mut st);
        st
    };
    let ok = (1..=12).contains(&st.wMonth) && (1..=31).contains(&st.wDay) && st.wHour < 24 && st.wMinute < 60;
    ok.then_some(Local { year: i32::from(st.wYear), month: st.wMonth as u8, day: st.wDay as u8, hour: st.wHour as u8, minute: st.wMinute as u8 })
}

#[cfg(not(any(unix, windows)))]
fn system() -> Option<Local> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_dates() {
        assert_eq!(utc(0), Local { year: 1970, month: 1, day: 1, hour: 0, minute: 0 });
        // 2024-02-29 23:59 (a leap day)
        assert_eq!(utc(1_709_251_140), Local { year: 2024, month: 2, day: 29, hour: 23, minute: 59 });
        // 2026-07-07 00:10
        assert_eq!(utc(1_783_383_000), Local { year: 2026, month: 7, day: 7, hour: 0, minute: 10 });
    }

    #[test]
    fn parses_the_test_clock() {
        assert_eq!(parse("2026-07-07T00:10"), Some(Local { year: 2026, month: 7, day: 7, hour: 0, minute: 10 }));
        assert_eq!(parse("2026-07-07").map(|l| l.hour), Some(12));
        assert_eq!(parse("2026-13-07T00:10"), None);
        assert_eq!(parse("nonsense"), None);
    }

    #[test]
    fn the_system_clock_reads() {
        let l = now();
        assert!((1..=12).contains(&l.month) && (1..=31).contains(&l.day) && l.hour < 24);
    }
}
