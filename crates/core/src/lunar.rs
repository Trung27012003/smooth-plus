//! Vietnamese lunar calendar (âm lịch), UTC+7. Astronomical conversion after Hồ Ngọc Đức.
use crate::date::Date;

/// Lunar date of a solar (Gregorian) day in Vietnam's time zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lunar {
    pub day: u8,
    pub month: u8,
    pub year: i32,
    pub leap: bool,
}

const TZ: f64 = 7.0;
const PI: f64 = std::f64::consts::PI;
const DR: f64 = PI / 180.0;

fn jd_from_date(d: Date) -> i64 {
    d.days() + 2_440_588
}

/// Julian day of the new moon number `k` (k = 0 is the one of January 1900).
fn new_moon(k: i64) -> f64 {
    let t = k as f64 / 1236.85;
    let (t2, t3) = (t * t, t * t * t);
    let mut jd1 = 2415020.75933 + 29.53058868 * k as f64 + 0.0001178 * t2 - 0.000000155 * t3;
    jd1 += 0.00033 * (166.56 + 132.87 * t - 0.009173 * t2).to_radians().sin();
    let m = (359.2242 + 29.10535608 * k as f64 - 0.0000333 * t2 - 0.00000347 * t3).to_radians();
    let mpr = (306.0253 + 385.81691806 * k as f64 + 0.0107306 * t2 + 0.00001236 * t3).to_radians();
    let f = (21.2964 + 390.67050646 * k as f64 - 0.0016528 * t2 - 0.00000239 * t3).to_radians();
    let mut c1 = (0.1734 - 0.000393 * t) * m.sin() + 0.0021 * (2.0 * m).sin();
    c1 -= 0.4068 * mpr.sin() - 0.0161 * (2.0 * mpr).sin() + 0.0004 * (3.0 * mpr).sin();
    c1 += 0.0104 * (2.0 * f).sin() - 0.0051 * (m + mpr).sin() - 0.0074 * (m - mpr).sin();
    c1 += 0.0004 * (2.0 * f + m).sin() - 0.0004 * (2.0 * f - m).sin() - 0.0006 * (2.0 * f + mpr).sin();
    c1 += 0.0010 * (2.0 * f - mpr).sin() + 0.0005 * (2.0 * mpr + m).sin();
    let deltat = if t < -11.0 {
        0.001 + 0.000839 * t + 0.0002261 * t2 - 0.00000845 * t3 - 0.000000081 * t * t3
    } else {
        -0.000278 + 0.000265 * t + 0.000262 * t2
    };
    jd1 + c1 - deltat
}

fn sun_longitude(jdn: f64) -> f64 {
    let t = (jdn - 2451545.0) / 36525.0;
    let t2 = t * t;
    let m = 357.5291 + 35999.0503 * t - 0.0001559 * t2 - 0.00000048 * t * t2;
    let l0 = 280.46645 + 36000.76983 * t + 0.0003032 * t2;
    let mut dl = (1.9146 - 0.004817 * t - 0.000014 * t2) * (DR * m).sin();
    dl += (0.019993 - 0.000101 * t) * (DR * 2.0 * m).sin() + 0.00029 * (DR * 3.0 * m).sin();
    let mut l = (l0 + dl) * DR;
    l -= 2.0 * PI * (l / (2.0 * PI)).floor();
    l
}

/// Sun longitude at local midnight, in twelfth parts of the circle (0..11).
fn sun_sector(day_number: i64) -> i32 {
    (sun_longitude(day_number as f64 - 0.5 - TZ / 24.0) / PI * 6.0) as i32
}

fn new_moon_day(k: i64) -> i64 {
    (new_moon(k) + 0.5 + TZ / 24.0).floor() as i64
}

/// Start of the lunar month containing the 11th month of solar year `year`.
fn lunar_month_11(year: i32) -> i64 {
    let off = jd_from_date(Date::new(year, 12, 31)) - 2415021;
    let k = (off as f64 / 29.530588853).floor() as i64;
    let mut nm = new_moon_day(k);
    if sun_sector(nm) >= 9 {
        nm = new_moon_day(k - 1);
    }
    nm
}

fn leap_month_offset(a11: i64) -> i32 {
    let k = ((a11 as f64 - 2415021.076998695) / 29.530588853 + 0.5).floor() as i64;
    let mut i = 1;
    let mut last = sun_sector(new_moon_day(k + i));
    loop {
        i += 1;
        let arc = sun_sector(new_moon_day(k + i));
        if arc == last || i >= 14 {
            break;
        }
        last = arc;
    }
    (i - 1) as i32
}

pub fn from_solar(d: Date) -> Lunar {
    let day_number = jd_from_date(d);
    let k = ((day_number as f64 - 2415021.076998695) / 29.530588853).floor() as i64;
    let mut month_start = new_moon_day(k + 1);
    if month_start > day_number {
        month_start = new_moon_day(k);
    }
    let mut a11 = lunar_month_11(d.y);
    let mut b11 = a11;
    let mut lunar_year;
    if a11 >= month_start {
        lunar_year = d.y;
        a11 = lunar_month_11(d.y - 1);
    } else {
        lunar_year = d.y + 1;
        b11 = lunar_month_11(d.y + 1);
    }
    let lunar_day = (day_number - month_start + 1) as u8;
    let diff = ((month_start - a11) as f64 / 29.0).floor() as i32;
    let mut lunar_month = diff + 11;
    let mut leap = false;
    if b11 - a11 > 365 {
        let leap_off = leap_month_offset(a11);
        if diff >= leap_off {
            lunar_month = diff + 10;
            if diff == leap_off {
                leap = true;
            }
        }
    }
    if lunar_month > 12 {
        lunar_month -= 12;
    }
    if lunar_month >= 11 && diff < 4 {
        lunar_year -= 1;
    }
    Lunar { day: lunar_day, month: lunar_month as u8, year: lunar_year, leap }
}

/// Short lunar label for a day cell: the day number, or the month on the first day (`1/11`, `1/6N` for a leap month).
pub fn cell_label(d: Date) -> String {
    let l = from_solar(d);
    if l.day == 1 {
        if l.leap {
            format!("1/{}\u{004e}", l.month)
        } else {
            format!("1/{}", l.month)
        }
    } else {
        l.day.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lunar(y: i32, m: u8, d: u8) -> (u8, u8, i32, bool) {
        let l = from_solar(Date::new(y, m, d));
        (l.day, l.month, l.year, l.leap)
    }

    #[test]
    fn lunar_new_years() {
        assert_eq!(lunar(2024, 2, 10), (1, 1, 2024, false));
        assert_eq!(lunar(2025, 1, 29), (1, 1, 2025, false));
        assert_eq!(lunar(2026, 2, 17), (1, 1, 2026, false));
        assert_eq!(lunar(2027, 2, 6), (1, 1, 2027, false));
        assert_eq!(lunar(2028, 1, 26), (1, 1, 2028, false));
        // The day before each New Year still belongs to the old year.
        assert_eq!(lunar(2025, 1, 28).2, 2024);
        assert_eq!(lunar(2026, 2, 16).2, 2025);
        assert_eq!(lunar(2026, 12, 28), (20, 11, 2026, false));
    }

    #[test]
    fn leap_month_in_2025_is_the_sixth() {
        // 2025 has a leap sixth month, starting 25 July 2025.
        assert_eq!(lunar(2025, 7, 25), (1, 6, 2025, true));
        assert_eq!(lunar(2025, 8, 22), (29, 6, 2025, true));
        assert_eq!(lunar(2025, 8, 23), (1, 7, 2025, false));
        assert_eq!(lunar(2025, 6, 24).1, 5);
        assert_eq!(lunar(2025, 6, 25), (1, 6, 2025, false));
    }

    #[test]
    fn mid_autumn_is_the_fifteenth_of_the_eighth() {
        assert_eq!(lunar(2025, 10, 6), (15, 8, 2025, false));
        assert_eq!(lunar(2024, 9, 17), (15, 8, 2024, false));
        assert_eq!(lunar(2026, 9, 25), (15, 8, 2026, false));
    }
}
