//! Local-time scheduling without a date library: civil-date arithmetic plus a `Zone` that maps local wall-clock
//! times to instants. The Windows zone uses the dynamic time-zone rules of the OS, so daylight-saving changes are
//! the operating system's. Rules:
//! - a local time that does not exist (spring-forward gap) fires at the first valid minute after it;
//! - a local time that exists twice (fall-back) fires once (the earlier instant; the next fire is computed after it);
//! - S only fires while it runs: nothing is scheduled outside S, and fire times missed while S was closed or the
//!   computer slept are **not** made up (see `Engine` — a late wake is recorded as missed, then rescheduled).
use crate::model::Days;

pub const MIN_MS: f64 = 60_000.0;
pub const DAY_MS: f64 = 86_400_000.0;

pub fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}
pub fn days_in(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}
/// Days since 1970-01-01 (proleptic Gregorian; H. Hinnant's algorithm).
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((if m <= 2 { y + 1 } else { y }) as i32, m, d)
}
/// ISO weekday 1 (Monday) … 7 (Sunday).
pub fn weekday(days: i64) -> u32 {
    ((days + 3).rem_euclid(7) + 1) as u32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Local {
    pub y: i32,
    pub m: u32,
    pub d: u32,
    pub hh: u32,
    pub mm: u32,
}
impl Local {
    pub fn days(&self) -> i64 {
        days_from_civil(self.y, self.m, self.d)
    }
    pub fn weekday(&self) -> u32 {
        weekday(self.days())
    }
}

pub trait Zone: Send + Sync {
    fn to_local(&self, utc_ms: f64) -> Local;
    /// `None` = this wall-clock time does not exist in the zone (DST gap).
    fn to_utc(&self, l: Local) -> Option<f64>;
}

/// UTC wall clock (also the fallback if the OS zone cannot be read).
pub struct Utc;
impl Zone for Utc {
    fn to_local(&self, ms: f64) -> Local {
        let days = (ms / DAY_MS).floor() as i64;
        let (y, m, d) = civil_from_days(days);
        let mins = ((ms - days as f64 * DAY_MS) / MIN_MS).floor() as u32;
        Local {
            y,
            m,
            d,
            hh: mins / 60,
            mm: mins % 60,
        }
    }
    fn to_utc(&self, l: Local) -> Option<f64> {
        Some(l.days() as f64 * DAY_MS + (l.hh * 60 + l.mm) as f64 * MIN_MS)
    }
}

fn day_matches(days: Days, wd: u32) -> bool {
    match days {
        Days::Daily | Days::Once => true,
        Days::Weekdays => wd <= 5,
        Days::Weekend => wd >= 6,
    }
}

/// The instant a local wall-clock time maps to; inside a DST gap, the first valid minute after it.
fn resolve(z: &dyn Zone, date: (i32, u32, u32), hh: u32, mm: u32) -> Option<f64> {
    let base = days_from_civil(date.0, date.1, date.2);
    for k in 0..=180u32 {
        let total = hh * 60 + mm + k;
        let (y, m, d) = civil_from_days(base + (total / 1440) as i64);
        let t = total % 1440;
        if let Some(ms) = z.to_utc(Local {
            y,
            m,
            d,
            hh: t / 60,
            mm: t % 60,
        }) {
            return Some(ms);
        }
    }
    None
}

/// Next fire strictly after `after_ms` for a schedule trigger (`once`: only on `date`).
pub fn next_schedule(
    z: &dyn Zone,
    at: (u32, u32),
    days: Days,
    date: Option<(i32, u32, u32)>,
    after_ms: f64,
) -> Option<f64> {
    if days == Days::Once {
        let d = date?;
        return resolve(z, d, at.0, at.1).filter(|&t| t > after_ms);
    }
    let today = z.to_local(after_ms).days();
    for k in 0..9 {
        let day = today + k;
        if !day_matches(days, weekday(day)) {
            continue;
        }
        if let Some(t) = resolve(z, civil_from_days(day), at.0, at.1)
            && t > after_ms
        {
            return Some(t);
        }
    }
    None
}

/// Next fire of a bounded periodic trigger: `minutes` after the last fire (or after it was armed), at most
/// `max_per_day` per local day; when the day's budget is used the next fire is the next local midnight.
pub fn next_interval(
    z: &dyn Zone,
    minutes: u32,
    max_per_day: u32,
    last: Option<f64>,
    fired_today: u32,
    after_ms: f64,
) -> Option<f64> {
    let step = minutes as f64 * MIN_MS;
    let mut next = match last {
        Some(l) if l + step > after_ms => l + step,
        _ => after_ms + step,
    };
    let day_now = z.to_local(after_ms).days();
    if fired_today >= max_per_day && z.to_local(next).days() == day_now {
        let (y, m, d) = civil_from_days(day_now + 1);
        next = resolve(z, (y, m, d), 0, 0)?.max(after_ms + MIN_MS);
    }
    Some(next)
}

/// The operating system's time zone (dynamic DST rules).
#[cfg(windows)]
pub struct SystemZone;

#[cfg(windows)]
mod win {
    use super::*;
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::System::Time::{
        DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation,
        SystemTimeToTzSpecificLocalTimeEx, TzSpecificLocalTimeToSystemTimeEx,
    };

    fn tz() -> DYNAMIC_TIME_ZONE_INFORMATION {
        let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
        unsafe { GetDynamicTimeZoneInformation(&mut z) };
        z
    }
    fn st(l: Local) -> SYSTEMTIME {
        SYSTEMTIME {
            wYear: l.y as u16,
            wMonth: l.m as u16,
            wDayOfWeek: 0,
            wDay: l.d as u16,
            wHour: l.hh as u16,
            wMinute: l.mm as u16,
            wSecond: 0,
            wMilliseconds: 0,
        }
    }
    fn from_st(s: &SYSTEMTIME) -> Local {
        Local {
            y: s.wYear as i32,
            m: s.wMonth as u32,
            d: s.wDay as u32,
            hh: s.wHour as u32,
            mm: s.wMinute as u32,
        }
    }

    impl Zone for SystemZone {
        fn to_local(&self, utc_ms: f64) -> Local {
            let u = Utc.to_local(utc_ms);
            let z = tz();
            let mut out = SYSTEMTIME::default();
            match unsafe { SystemTimeToTzSpecificLocalTimeEx(Some(&z), &st(u), &mut out) } {
                Ok(()) => from_st(&out),
                Err(_) => u,
            }
        }
        fn to_utc(&self, l: Local) -> Option<f64> {
            let z = tz();
            let mut out = SYSTEMTIME::default();
            unsafe { TzSpecificLocalTimeToSystemTimeEx(Some(&z), &st(l), &mut out) }.ok()?;
            let ms = Utc.to_utc(from_st(&out))?;
            // a wall-clock time inside the DST gap does not round-trip
            (self.to_local(ms) == l).then_some(ms)
        }
    }
}

/// The zone S schedules in.
pub fn system_zone() -> Box<dyn Zone> {
    #[cfg(windows)]
    {
        Box::new(SystemZone)
    }
    #[cfg(not(windows))]
    {
        Box::new(Utc)
    }
}
