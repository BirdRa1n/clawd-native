//! Local dates and hours for Recap, as upstream `src/recap-time.js`. The time zone is given by
//! the caller as an offset function, so tests can use fixed or made-up zones and the app the
//! system's own.

/// A time zone: its name and its offset from UTC at an instant.
pub trait Zone {
    fn id(&self) -> &str;
    fn offset_minutes(&self, epoch_ms: i64) -> i32;
}

/// A zone with one offset all year.
pub struct Fixed {
    pub id: String,
    pub minutes: i32,
}

impl Zone for Fixed {
    fn id(&self) -> &str {
        &self.id
    }

    fn offset_minutes(&self, _epoch_ms: i64) -> i32 {
        self.minutes
    }
}

/// Days since 1970-01-01 for a civil date.
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let month = i64::from(month);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day count.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

pub fn format_date(year: i64, month: u32, day: u32) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// `parseLocalDate`: a real `YYYY-MM-DD` date.
pub fn parse_date(text: &str) -> Option<(i64, u32, u32)> {
    let bytes = text.as_bytes();
    let digits = |range: std::ops::Range<usize>| bytes[range].iter().all(u8::is_ascii_digit);
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !digits(0..4)
        || !digits(5..7)
        || !digits(8..10)
    {
        return None;
    }
    let year: i64 = text[0..4].parse().ok()?;
    let month: u32 = text[5..7].parse().ok()?;
    let day: u32 = text[8..10].parse().ok()?;
    let again = civil_from_days(days_from_civil(year, month, day));
    ((1..=12).contains(&month) && again == (year, month, day)).then_some((year, month, day))
}

pub fn add_days(date: &str, amount: i64) -> Option<String> {
    let (y, m, d) = parse_date(date)?;
    let (y, m, d) = civil_from_days(days_from_civil(y, m, d) + amount);
    Some(format_date(y, m, d))
}

/// Local wall clock parts of an instant: date, hour, minute.
pub struct Local {
    pub date: String,
    pub hour: u32,
    pub minute: u32,
    pub offset: i32,
}

pub fn local(epoch_ms: i64, zone: &dyn Zone) -> Local {
    let offset = zone.offset_minutes(epoch_ms);
    let local_ms = epoch_ms + i64::from(offset) * 60_000;
    let days = local_ms.div_euclid(86_400_000);
    let in_day = local_ms.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    Local {
        date: format_date(y, m, d),
        hour: (in_day / 3_600_000) as u32,
        minute: ((in_day / 60_000) % 60) as u32,
        offset,
    }
}

/// Which hours of a local day exist and how long they are: 60 minutes normally, 0 in a spring
/// gap, 120 in an autumn fold, as `describeLocalDay`.
pub fn day_capacities(date: &str, zone: &dyn Zone) -> Option<[u32; 24]> {
    let (y, m, d) = parse_date(date)?;
    let center = days_from_civil(y, m, d) * 86_400_000 + 12 * 3_600_000;
    let mut seen: Vec<Vec<Vec<i32>>> = vec![vec![Vec::new(); 4]; 24];
    let mut epoch = center - 36 * 3_600_000;
    while epoch <= center + 36 * 3_600_000 {
        let parts = local(epoch, zone);
        if parts.date == date {
            let cell = &mut seen[parts.hour as usize][(parts.minute / 15) as usize];
            if !cell.contains(&parts.offset) {
                cell.push(parts.offset);
            }
        }
        epoch += 15 * 60_000;
    }
    let mut out = [0; 24];
    for (hour, quarters) in seen.iter().enumerate() {
        out[hour] = quarters.iter().map(Vec::len).sum::<usize>() as u32 * 15;
    }
    Some(out)
}

/// `rangeForPeriod`: today, the week from Monday, the month or the year, up to `anchor`.
pub fn range(period: &str, anchor: &str) -> Option<(String, String)> {
    let (y, m, d) = parse_date(anchor)?;
    let start = match period {
        "today" => anchor.to_owned(),
        "week" => {
            let weekday = (days_from_civil(y, m, d) + 4).rem_euclid(7);
            add_days(anchor, -((weekday + 6) % 7))?
        }
        "month" => format_date(y, m, 1),
        "year" => format_date(y, 1, 1),
        _ => return None,
    };
    Some((start, anchor.to_owned()))
}

/// `2026-01-02T03:04:05.000Z`.
pub fn iso(epoch_ms: i64) -> String {
    let (year, month, day) = civil_from_days(epoch_ms.div_euclid(86_400_000));
    let ms = epoch_ms.rem_euclid(86_400_000);
    let (hour, minute, second) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1_000 % 60);
    format!(
        "{}T{hour:02}:{minute:02}:{second:02}.{:03}Z",
        format_date(year, month, day),
        ms % 1_000
    )
}
