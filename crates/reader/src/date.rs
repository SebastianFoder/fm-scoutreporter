//! Calendar dates and the few formats the reader writes (no time zone library: dates are civil
//! dates, the clock comes from the OS).

/// A civil date (proleptic Gregorian).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

/// Days since 1970-01-01 of a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y as i64 - 1 } else { y as i64 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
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

impl Date {
    pub fn new(year: i32, month: u32, day: u32) -> Date {
        Date { year, month, day }
    }

    pub fn is_leap(year: i32) -> bool {
        (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
    }

    /// January 1st of `year` plus `doy - 1` days (rolls into the next year past its end, like
    /// .NET's `new DateTime(year, 1, 1).AddDays(doy - 1)`).
    pub fn from_ordinal(year: i32, doy: i32) -> Date {
        let (y, m, d) = civil_from_days(days_from_civil(year, 1, 1) + doy as i64 - 1);
        Date::new(y, m, d)
    }

    pub fn day_of_year(&self) -> i32 {
        (days_from_civil(self.year, self.month, self.day) - days_from_civil(self.year, 1, 1)) as i32 + 1
    }

    /// yyyy-MM-dd
    pub fn iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// A wall-clock moment (local or UTC, as asked for).
#[derive(Debug, Clone, Copy)]
pub struct DateTime {
    pub date: Date,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl DateTime {
    pub fn utc_now() -> DateTime {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
        let s = secs.rem_euclid(86_400) as u32;
        DateTime { date: Date::new(y, m, d), hour: s / 3600, minute: s / 60 % 60, second: s % 60 }
    }

    /// The local time (Windows' clock with its time zone; UTC elsewhere).
    pub fn local_now() -> DateTime {
        crate::platform::local_now().unwrap_or_else(DateTime::utc_now)
    }

    /// yyyy-MM-ddTHH:mm:ssZ
    pub fn iso_utc(&self) -> String {
        format!("{}T{:02}:{:02}:{:02}Z", self.date.iso(), self.hour, self.minute, self.second)
    }

    /// yyyy-MM-dd HH:mm:ss
    pub fn plain(&self) -> String {
        format!("{} {:02}:{:02}:{:02}", self.date.iso(), self.hour, self.minute, self.second)
    }
}

/// Number formats of the C# reader's logs (invariant culture).
pub mod fmt {
    /// "N0": thousands separated by commas.
    pub fn n0(v: i64) -> String {
        let digits = v.unsigned_abs().to_string();
        let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
        if v < 0 {
            out.push('-');
        }
        let first = digits.len() % 3;
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (i + 3 - first).is_multiple_of(3) {
                out.push(',');
            }
            out.push(c);
        }
        out
    }

    /// "N0" of a fractional number: rounded half away from zero.
    pub fn n0f(v: f64) -> String {
        n0(v.round() as i64)
    }

    /// "P1": a share as a percentage with one decimal, "4.1 %".
    pub fn p1(share: f64) -> String {
        let pct = share * 100.0;
        let tenths = (pct * 10.0).round() as i64;
        format!("{}.{} %", n0(tenths / 10), (tenths % 10).abs())
    }

    /// .NET's Math.Round(v, digits): to even at the midpoint.
    pub fn round_even(v: f64, digits: i32) -> f64 {
        let p = 10f64.powi(digits);
        (v * p).round_ties_even() / p
    }

    /// A double as .NET's "R" format writes small, finite values ("0.5", "12", "0.123").
    pub fn double(v: f64) -> String {
        if v == 0.0 { "0".to_string() } else { format!("{v}") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinal_dates() {
        assert_eq!(Date::from_ordinal(2027, 182).iso(), "2027-07-01");
        assert_eq!(Date::from_ordinal(2027, 366).iso(), "2028-01-01");
        assert_eq!(Date::from_ordinal(2028, 366).iso(), "2028-12-31");
        assert_eq!(Date::new(2027, 7, 1).day_of_year(), 182);
        assert_eq!(Date::from_ordinal(2007, 32).iso(), "2007-02-01");
    }

    #[test]
    fn number_formats() {
        assert_eq!(fmt::n0(0), "0");
        assert_eq!(fmt::n0(999), "999");
        assert_eq!(fmt::n0(1250), "1,250");
        assert_eq!(fmt::n0(402_282), "402,282");
        assert_eq!(fmt::n0(1_602_338), "1,602,338");
        assert_eq!(fmt::n0(-1234), "-1,234");
        assert_eq!(fmt::p1(0.0), "0.0 %");
        assert_eq!(fmt::p1(0.041), "4.1 %");
        assert_eq!(fmt::double(0.5), "0.5");
        assert_eq!(fmt::double(12.0), "12");
        assert_eq!(fmt::double(0.0), "0");
    }
}
