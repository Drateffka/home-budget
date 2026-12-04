pub fn parse(date: &str) -> (i64, i64, i64) {
    let part = |range: std::ops::Range<usize>, default: i64| date.get(range).and_then(|s| s.parse().ok()).unwrap_or(default);
    (part(0..4, 1970), part(5..7, 1), part(8..10, 1))
}

pub fn format(year: i64, month: i64, day: i64) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

pub fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (if month <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, month, day)
}

pub fn day_number(date: &str) -> i64 {
    let (year, month, day) = parse(date);
    days_from_civil(year, month, day)
}

pub fn add_days(date: &str, days: i64) -> String {
    let (y, m, d) = civil_from_days(day_number(date) + days);
    format(y, m, d)
}

pub fn add_months(date: &str, months: i64, day: i64) -> String {
    let (y, m, _) = parse(date);
    let index = y * 12 + (m - 1) + months;
    let (year, month) = (index.div_euclid(12), index.rem_euclid(12) + 1);
    format(year, month, day.clamp(1, days_in_month(year, month)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_math() {
        assert_eq!(add_days("2026-02-27", 3), "2026-03-02");
        assert_eq!(add_days("2028-02-28", 1), "2028-02-29");
        assert_eq!(add_days("2026-12-31", 1), "2027-01-01");
        assert_eq!(add_months("2026-01-31", 1, 31), "2026-02-28");
        assert_eq!(add_months("2026-11-15", 3, 15), "2027-02-15");
    }
}
