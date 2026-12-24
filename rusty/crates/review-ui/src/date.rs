//! Date and time as the old app showed them (`toLocaleDateString`): in the format of the Windows user, elsewhere 22/12/2026.
use jiff::{tz::TimeZone, Timestamp, ZonedDateTime};
fn zoned(ts: i64) -> ZonedDateTime { Timestamp::from_millisecond(ts).unwrap_or_default().to_zoned_datetime(TimeZone::system()) }
#[cfg(windows)]
fn local(z: &ZonedDateTime) -> Option<(String, String)> {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, Globalization::{GetDateFormatEx, GetTimeFormatEx, DATE_SHORTDATE}};
    let t = SYSTEMTIME { wYear: z.year() as u16, wMonth: z.month() as u16, wDayOfWeek: 0, wDay: z.day() as u16, wHour: z.hour() as u16, wMinute: z.minute() as u16, wSecond: z.second() as u16, wMilliseconds: 0 };
    let (mut d, mut h) = ([0u16; 80], [0u16; 80]);
    // SAFETY: valid pointers, the buffers' own lengths; null = the user's locale
    let (n, m) = unsafe { (GetDateFormatEx(std::ptr::null(), DATE_SHORTDATE, &t, std::ptr::null(), d.as_mut_ptr(), 80, std::ptr::null()), GetTimeFormatEx(std::ptr::null(), 0, &t, std::ptr::null(), h.as_mut_ptr(), 80)) };
    (n > 1 && m > 1).then(|| (String::from_utf16_lossy(&d[..n as usize - 1]), String::from_utf16_lossy(&h[..m as usize - 1])))
}
#[cfg(not(windows))]
fn local(_: &ZonedDateTime) -> Option<(String, String)> { None }
pub(crate) fn date(ts: i64) -> String { let z = zoned(ts); local(&z).map_or_else(|| z.strftime("%d/%m/%Y").to_string(), |x| x.0) }
pub(crate) fn date_time(ts: i64) -> String { let z = zoned(ts); local(&z).map_or_else(|| z.strftime("%d/%m/%Y, %H:%M:%S").to_string(), |x| format!("{}, {}", x.0, x.1)) }
/// "just now", "5 min ago", "3 h ago", then the date.
pub(crate) fn ago(ts: i64, now: f64) -> String {
    if ts <= 0 { return "never".into(); } let s = (now - ts as f64) / 1000.0;
    if s < 45.0 { "just now".into() } else if s < 3600.0 { format!("{} min ago", (s / 60.0).round()) } else if s < 86400.0 { format!("{} h ago", (s / 3600.0).round()) } else { date(ts) }
}
#[cfg(test)]
mod tests { use super::*;
    #[test]
    fn ages() { let n = 1_790_000_000_000.0; let t = |s: f64| ago((n - s * 1000.0) as i64, n); assert_eq!([t(3.0), t(46.0), t(3000.0), t(7200.0)], ["just now", "1 min ago", "50 min ago", "2 h ago"]); assert!(t(90000.0).contains("2026")); assert_eq!(ago(0, n), "never"); assert!(date_time(1_790_000_000_000).contains(':')); }
}
