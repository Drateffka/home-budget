use crate::assets::valid_date;
use crate::dates;

const LAST_SERIAL_1900: f64 = 2_958_465.0;
const LAST_SERIAL_1904: f64 = 2_957_003.0;
const FALSE_LEAP_DAY: i64 = 60;
const DIGITS_AFTER_FIRST: i32 = 14;

pub fn date_from_serial(serial: f64, uses_1904_dates: bool) -> Option<String> {
    let (first, last) = if uses_1904_dates { (0.0, LAST_SERIAL_1904) } else { (1.0, LAST_SERIAL_1900) };
    let day = serial.floor();
    if !(first..=last).contains(&day) {
        return None;
    }
    let day = day as i64;
    let day_zero = if uses_1904_dates {
        "1904-01-01"
    } else if day < FALSE_LEAP_DAY {
        "1899-12-31"
    } else {
        "1899-12-30"
    };
    (uses_1904_dates || day != FALSE_LEAP_DAY).then(|| dates::add_days(day_zero, day))
}

pub fn date_from_iso(text: &str) -> Option<String> {
    let date = text.get(..10).filter(|date| valid_date(date))?;
    (text == date || text[date.len()..].starts_with('T')).then(|| date.to_string())
}

pub fn to_minor_units(number: f64) -> Option<i64> {
    let text = format!("{:.*e}", DIGITS_AFTER_FIRST as usize, number.abs());
    let (digits, exponent) = text.split_once('e')?;
    let digits: i128 = digits.replace('.', "").parse().ok()?;
    let shift = exponent.parse::<i32>().ok()? + 2 - DIGITS_AFTER_FIRST;
    let power = 10_i128.checked_pow(shift.unsigned_abs());
    let units = if shift >= 0 {
        digits.checked_mul(power?)?
    } else {
        power.map_or(0, |power| (digits + power / 2) / power)
    };
    i64::try_from(if number < 0.0 { -units } else { units }).ok()
}
