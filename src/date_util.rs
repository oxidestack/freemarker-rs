//! `freemarker.template.utility.DateUtil`: FreeMarker's own ISO 8601 and XML Schema date/time formatting and parsing
//! (`?iso_*`, `?string.iso`/`.xs`, the `iso`/`xs` format settings), with its calendar converters
//! (`TrivialDateToISO8601CalendarFactory`, `TrivialCalendarFieldsToDateConverter`): a `GregorianCalendar` whose
//! Gregorian change is `new Date(Long.MIN_VALUE)`, so the proleptic Gregorian calendar, in the given time zone.

use std::sync::LazyLock;

use java_compat::util::TimeZone;
use regex::Regex;

pub const ACCURACY_HOURS: i32 = 4;
pub const ACCURACY_MINUTES: i32 = 5;
pub const ACCURACY_SECONDS: i32 = 6;
pub const ACCURACY_MILLISECONDS: i32 = 7;
pub const ACCURACY_MILLISECONDS_FORCED: i32 = 8;

const MS_PER_DAY: i64 = 86_400_000;

/// `DateUtil.UTC` (`TimeZone.getTimeZone("UTC")`).
pub fn utc() -> TimeZone {
    TimeZone::get("UTC")
}

/// The patterns as `Pattern.toString()` shows them in messages, and compiled for a whole-string match.
struct JPattern {
    source: String,
    re: Regex,
}

impl JPattern {
    fn new(source: String) -> JPattern {
        let re = Regex::new(&format!("^(?:{source})$")).expect("DateUtil pattern");
        JPattern { source, re }
    }
}

const XS_TIME_ZONE: &str = r"Z|(?:[-+][0-9]{2}:[0-9]{2})";
const ISO8601_BASIC_TIME_ZONE: &str = r"Z|(?:[-+][0-9]{2}(?:[0-9]{2})?)";
const ISO8601_EXTENDED_TIME_ZONE: &str = r"Z|(?:[-+][0-9]{2}(?::[0-9]{2})?)";
const XS_DATE_BASE: &str = r"(-?[0-9]+)-([0-9]{2})-([0-9]{2})";
const ISO8601_BASIC_DATE_BASE: &str = r"(-?[0-9]{4,}?)([0-9]{2})([0-9]{2})";
const ISO8601_EXTENDED_DATE_BASE: &str = r"(-?[0-9]{4,})-([0-9]{2})-([0-9]{2})";
const XS_TIME_BASE: &str = r"([0-9]{2}):([0-9]{2}):([0-9]{2})(?:\.([0-9]+))?";
const ISO8601_BASIC_TIME_BASE: &str = r"([0-9]{2})(?:([0-9]{2})(?:([0-9]{2})(?:[\.,]([0-9]+))?)?)?";
const ISO8601_EXTENDED_TIME_BASE: &str = r"([0-9]{2})(?::([0-9]{2})(?::([0-9]{2})(?:[\.,]([0-9]+))?)?)?";

fn opt(tz: &str) -> String {
    format!("({tz})?")
}

struct Patterns {
    xs_date: JPattern,
    iso_basic_date: JPattern,
    iso_extended_date: JPattern,
    xs_time: JPattern,
    iso_basic_time: JPattern,
    iso_extended_time: JPattern,
    xs_date_time: JPattern,
    iso_basic_date_time: JPattern,
    iso_extended_date_time: JPattern,
}

static PATTERNS: LazyLock<Patterns> = LazyLock::new(|| Patterns {
    xs_date: JPattern::new(format!("{XS_DATE_BASE}{}", opt(XS_TIME_ZONE))),
    iso_basic_date: JPattern::new(ISO8601_BASIC_DATE_BASE.to_string()),
    iso_extended_date: JPattern::new(ISO8601_EXTENDED_DATE_BASE.to_string()),
    xs_time: JPattern::new(format!("{XS_TIME_BASE}{}", opt(XS_TIME_ZONE))),
    iso_basic_time: JPattern::new(format!("{ISO8601_BASIC_TIME_BASE}{}", opt(ISO8601_BASIC_TIME_ZONE))),
    iso_extended_time: JPattern::new(format!("{ISO8601_EXTENDED_TIME_BASE}{}", opt(ISO8601_EXTENDED_TIME_ZONE))),
    xs_date_time: JPattern::new(format!("{XS_DATE_BASE}T{XS_TIME_BASE}{}", opt(XS_TIME_ZONE))),
    iso_basic_date_time: JPattern::new(format!(
        "{ISO8601_BASIC_DATE_BASE}T{ISO8601_BASIC_TIME_BASE}{}",
        opt(ISO8601_BASIC_TIME_ZONE)
    )),
    iso_extended_date_time: JPattern::new(format!(
        "{ISO8601_EXTENDED_DATE_BASE}T{ISO8601_EXTENDED_TIME_BASE}{}",
        opt(ISO8601_EXTENDED_TIME_ZONE)
    )),
});

const MSG_YEAR_0_NOT_ALLOWED: &str = "Year 0 is not allowed in XML schema dates. BC 1 is -1, AD 1 is 1.";

/// `DateUtil.getTimeZone(name)`: `None` is `UnrecognizedTimeZoneException` (a name `TimeZone.getTimeZone` turns into
/// GMT although it doesn't mean GMT).
pub fn get_time_zone(name: &str) -> Option<TimeZone> {
    if is_gmtish(name) {
        if name.eq_ignore_ascii_case("UTC") {
            return Some(utc());
        }
        return Some(TimeZone::get(name));
    }
    let tz = TimeZone::get(name);
    if is_gmtish(tz.id()) {
        return None;
    }
    Some(tz)
}

fn is_gmtish(name: &str) -> bool {
    let b: Vec<char> = name.chars().collect();
    if b.len() < 3 {
        return false;
    }
    let (c1, c2, c3) = (b[0].to_ascii_lowercase(), b[1].to_ascii_lowercase(), b[2]);
    let gmt = c1 == 'g' && c2 == 'm' && c3.eq_ignore_ascii_case(&'t');
    let utc = c1 == 'u' && c2 == 't' && c3.eq_ignore_ascii_case(&'c');
    let ut1 = c1 == 'u' && c2 == 't' && c3 == '1';
    if !gmt && !utc && !ut1 {
        return false;
    }
    if b.len() == 3 {
        return true;
    }
    let offset: String = b[3..].iter().collect();
    if offset.starts_with('+') {
        matches!(offset.as_str(), "+0" | "+00" | "+00:00")
    } else {
        matches!(offset.as_str(), "-0" | "-00" | "-00:00")
    }
}

/// Days since 1970-01-01 of a proleptic Gregorian date (astronomical year: 0 is 1 BC).
pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The proleptic Gregorian (astronomical year, month 1-12, day) of a day number.
pub(crate) fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// The proleptic Gregorian calendar fields of an instant in a zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fields {
    /// Astronomical year (0 is 1 BC).
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub millisecond: i64,
}

pub(crate) fn fields(millis: i64, tz: &TimeZone) -> Fields {
    let local = millis + tz.offset(millis) as i64;
    let days = local.div_euclid(MS_PER_DAY);
    let ms = local.rem_euclid(MS_PER_DAY);
    let (year, month, day) = civil_from_days(days);
    Fields {
        year,
        month,
        day,
        hour: ms / 3_600_000,
        minute: ms / 60_000 % 60,
        second: ms / 1000 % 60,
        millisecond: ms % 1000,
    }
}

/// `DateUtil.dateToISO8601String`.
pub fn date_to_iso8601_string(
    millis: i64,
    date_part: bool,
    time_part: bool,
    offset_part: bool,
    accuracy: i32,
    tz: &TimeZone,
) -> String {
    date_to_string(millis, date_part, time_part, offset_part, accuracy, tz, false)
}

/// `DateUtil.dateToXSString`.
pub fn date_to_xs_string(
    millis: i64,
    date_part: bool,
    time_part: bool,
    offset_part: bool,
    accuracy: i32,
    tz: &TimeZone,
) -> String {
    date_to_string(millis, date_part, time_part, offset_part, accuracy, tz, true)
}

fn append00(res: &mut String, x: i64) {
    res.push((b'0' + (x / 10) as u8) as char);
    res.push((b'0' + (x % 10) as u8) as char);
}

fn date_to_string(
    millis: i64,
    date_part: bool,
    time_part: bool,
    offset_part: bool,
    accuracy: i32,
    tz: &TimeZone,
    xs_mode: bool,
) -> String {
    // (ISO mode without a time part never asks for the offset: the callers drop it.)
    let cal = fields(millis, tz);
    let mut res = String::with_capacity(30);
    if date_part {
        // Calendar.YEAR with ERA: BC years count down from 1.
        let mut x = if cal.year <= 0 { 1 - cal.year } else { cal.year };
        if x > 0 && cal.year <= 0 {
            x = -x + if xs_mode { 0 } else { 1 };
        }
        if (0..9999).contains(&x) {
            res.push((b'0' + (x / 1000) as u8) as char);
            res.push((b'0' + (x % 1000 / 100) as u8) as char);
            res.push((b'0' + (x % 100 / 10) as u8) as char);
            res.push((b'0' + (x % 10) as u8) as char);
        } else {
            res.push_str(&x.to_string());
        }
        res.push('-');
        append00(&mut res, cal.month);
        res.push('-');
        append00(&mut res, cal.day);
        if time_part {
            res.push('T');
        }
    }
    if time_part {
        append00(&mut res, cal.hour);
        if accuracy >= ACCURACY_MINUTES {
            res.push(':');
            append00(&mut res, cal.minute);
            if accuracy >= ACCURACY_SECONDS {
                res.push(':');
                append00(&mut res, cal.second);
                if accuracy >= ACCURACY_MILLISECONDS {
                    let mut x = cal.millisecond;
                    let mut forced_digits = if accuracy == ACCURACY_MILLISECONDS_FORCED { 3 } else { 0 };
                    if x != 0 || forced_digits != 0 {
                        res.push('.');
                        loop {
                            res.push((b'0' + (x / 100) as u8) as char);
                            forced_digits -= 1;
                            x = x % 100 * 10;
                            if !(x != 0 || forced_digits > 0) {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    if offset_part {
        let mut dt = tz.offset(millis) as i64;
        let positive = dt >= 0;
        dt = dt.abs() / 1000;
        let off_s = dt % 60;
        dt /= 60;
        let off_m = dt % 60;
        let off_h = dt / 60;
        if off_s == 0 && off_m == 0 && off_h == 0 {
            res.push('Z');
        } else {
            res.push(if positive { '+' } else { '-' });
            append00(&mut res, off_h);
            res.push(':');
            append00(&mut res, off_m);
            if off_s != 0 {
                res.push(':');
                append00(&mut res, off_s);
            }
        }
    }
    res
}

/// `DateUtil.DateParseException`'s message.
pub type ParseResult = Result<i64, String>;

fn did_not_match(p: &JPattern) -> String {
    format!("The value didn't match the expected pattern: {}", p.source)
}

/// `DateUtil.parseXSDate`.
pub fn parse_xs_date(s: &str, default_tz: &TimeZone) -> ParseResult {
    let p = &PATTERNS.xs_date;
    let m = p.re.captures(s).ok_or_else(|| did_not_match(p))?;
    parse_date_matcher(&groups(&m), default_tz, true)
}

/// `DateUtil.parseISO8601Date`.
pub fn parse_iso8601_date(s: &str, default_tz: &TimeZone) -> ParseResult {
    let ps = &*PATTERNS;
    let m = ps.iso_extended_date.re.captures(s).or_else(|| ps.iso_basic_date.re.captures(s)).ok_or_else(|| {
        format!(
            "The value didn't match the expected pattern: {} or {}",
            ps.iso_extended_date.source, ps.iso_basic_date.source
        )
    })?;
    parse_date_matcher(&groups(&m), default_tz, false)
}

fn groups(m: &regex::Captures) -> Vec<Option<String>> {
    (0..m.len()).map(|i| m.get(i).map(|g| g.as_str().to_string())).collect()
}

fn era_year(g: &Option<String>, xs_mode: bool) -> Result<i64, String> {
    let year = group_to_int(g.as_deref(), "year", i32::MIN as i64, i32::MAX as i64)?;
    if year <= 0 {
        let y = -year + if xs_mode { 0 } else { 1 };
        if y == 0 {
            return Err(MSG_YEAR_0_NOT_ALLOWED.into());
        }
        // BC `y` is astronomical year 1 - y.
        Ok(1 - y)
    } else {
        Ok(year)
    }
}

fn parse_date_matcher(g: &[Option<String>], default_tz: &TimeZone, xs_mode: bool) -> ParseResult {
    let year = era_year(&g[1], xs_mode)?;
    let month = group_to_int(g[2].as_deref(), "month", 1, 12)?;
    let day = group_to_int(g[3].as_deref(), "day-of-month", 1, 31)?;
    let tz = if xs_mode {
        parse_matching_time_zone(g.get(4).cloned().flatten().as_deref(), default_tz)?
    } else {
        default_tz.clone()
    };
    calculate(year, month, day, 0, 0, 0, 0, false, &tz).map_err(|_| {
        "Date calculation faliure. Probably the date is formally correct, but refers to an unexistent date (like \
         February 30)."
            .to_string()
    })
}

/// `DateUtil.parseXSTime`.
pub fn parse_xs_time(s: &str, default_tz: &TimeZone) -> ParseResult {
    let p = &PATTERNS.xs_time;
    let m = p.re.captures(s).ok_or_else(|| did_not_match(p))?;
    parse_time_matcher(&groups(&m), default_tz)
}

/// `DateUtil.parseISO8601Time`.
pub fn parse_iso8601_time(s: &str, default_tz: &TimeZone) -> ParseResult {
    let ps = &*PATTERNS;
    let m = ps.iso_extended_time.re.captures(s).or_else(|| ps.iso_basic_time.re.captures(s)).ok_or_else(|| {
        format!(
            "The value didn't match the expected pattern: {} or {}",
            ps.iso_extended_time.source, ps.iso_basic_time.source
        )
    })?;
    parse_time_matcher(&groups(&m), default_tz)
}

fn parse_time_matcher(g: &[Option<String>], default_tz: &TimeZone) -> ParseResult {
    let mut hours = group_to_int(g[1].as_deref(), "hour-of-day", 0, 24)?;
    let hour_was_24 = hours == 24;
    if hour_was_24 {
        hours = 0;
    }
    let minutes = match &g[2] {
        Some(m) => group_to_int(Some(m), "minute", 0, 59)?,
        None => 0,
    };
    let secs = match &g[3] {
        Some(s) => group_to_int(Some(s), "second", 0, 60)?,
        None => 0,
    };
    let millis = group_to_millisecond(g[4].as_deref())?;
    let tz = parse_matching_time_zone(g[5].as_deref(), default_tz)?;
    let day = if hour_was_24 {
        if minutes == 0 && secs == 0 && millis == 0 {
            2
        } else {
            return Err("Hour 24 is only allowed in the case of midnight.".into());
        }
    } else {
        1
    };
    calculate(1970, 1, day, hours, minutes, secs, millis, false, &tz)
        .map_err(|_| "Unexpected time calculation faliure.".to_string())
}

/// `DateUtil.parseXSDateTime`.
pub fn parse_xs_date_time(s: &str, default_tz: &TimeZone) -> ParseResult {
    let p = &PATTERNS.xs_date_time;
    let m = p.re.captures(s).ok_or_else(|| did_not_match(p))?;
    parse_date_time_matcher(&groups(&m), default_tz, true)
}

/// `DateUtil.parseISO8601DateTime`.
pub fn parse_iso8601_date_time(s: &str, default_tz: &TimeZone) -> ParseResult {
    let ps = &*PATTERNS;
    let m = ps.iso_extended_date_time.re.captures(s).or_else(|| ps.iso_basic_date_time.re.captures(s)).ok_or_else(
        || {
            format!(
                "The value ({s}) didn't match the expected pattern: {} or {}",
                ps.iso_extended_date_time.source, ps.iso_basic_date_time.source
            )
        },
    )?;
    parse_date_time_matcher(&groups(&m), default_tz, false)
}

fn parse_date_time_matcher(g: &[Option<String>], default_tz: &TimeZone, xs_mode: bool) -> ParseResult {
    let year = era_year(&g[1], xs_mode)?;
    let month = group_to_int(g[2].as_deref(), "month", 1, 12)?;
    let day = group_to_int(g[3].as_deref(), "day-of-month", 1, 31)?;
    let mut hours = group_to_int(g[4].as_deref(), "hour-of-day", 0, 24)?;
    let hour_was_24 = hours == 24;
    if hour_was_24 {
        hours = 0;
    }
    let minutes = match &g[5] {
        Some(m) => group_to_int(Some(m), "minute", 0, 59)?,
        None => 0,
    };
    let secs = match &g[6] {
        Some(s) => group_to_int(Some(s), "second", 0, 60)?,
        None => 0,
    };
    let millis = group_to_millisecond(g[7].as_deref())?;
    let tz = parse_matching_time_zone(g[8].as_deref(), default_tz)?;
    if hour_was_24 && (minutes != 0 || secs != 0 || millis != 0) {
        return Err("Hour 24 is only allowed in the case of midnight.".into());
    }
    calculate(year, month, day, hours, minutes, secs, millis, hour_was_24, &tz).map_err(|_| {
        "Date-time calculation faliure. Probably the date-time is formally correct, but refers to an unexistent \
         date-time (like February 30)."
            .to_string()
    })
}

/// `DateUtil.parseXSTimeZone`: an XML Schema time zone (`Z` or `±hh:mm`) as a fixed-offset zone.
pub fn parse_xs_time_zone(s: &str) -> Result<TimeZone, String> {
    static P: LazyLock<JPattern> = LazyLock::new(|| JPattern::new(XS_TIME_ZONE.to_string()));
    if !P.re.is_match(s) {
        return Err(format!("The time zone offset didn't match the expected pattern: {}", P.source));
    }
    parse_matching_time_zone(Some(s), &utc())
}

/// `groupToInt`.
fn group_to_int(g: Option<&str>, name: &str, min: i64, max: i64) -> Result<i64, String> {
    let Some(g) = g else { return Err(format!("The {name} part is missing.")) };
    let (negative, mut start) = if g.starts_with('-') { (true, 1) } else { (false, 0) };
    let b = g.as_bytes();
    while start < b.len().saturating_sub(1) && b[start] == b'0' {
        start += 1;
    }
    let digits = &g[start..];
    let r: i64 = match digits.parse::<i32>() {
        Ok(v) => v as i64,
        Err(_) => return Err(format!("The {name} part is a malformed integer.")),
    };
    let r = if negative { -r } else { r };
    if r < min {
        return Err(format!("The {name} part must be at least {min}."));
    }
    if r > max {
        return Err(format!("The {name} part can't be more than {max}."));
    }
    Ok(r)
}

/// `parseMatchingTimeZone`.
fn parse_matching_time_zone(s: Option<&str>, default_tz: &TimeZone) -> Result<TimeZone, String> {
    let Some(s) = s else { return Ok(default_tz.clone()) };
    if s == "Z" {
        return Ok(utc());
    }
    let mut sb = String::from("GMT");
    sb.push_str(&s[..1]);
    let h = &s[1..3];
    group_to_int(Some(h), "offset-hours", 0, 23)?;
    sb.push_str(h);
    if s.len() > 3 {
        let start = if s.as_bytes()[3] == b':' { 4 } else { 3 };
        let m = &s[start..start + 2];
        group_to_int(Some(m), "offset-minutes", 0, 59)?;
        sb.push(':');
        sb.push_str(m);
    }
    Ok(TimeZone::get(&sb))
}

/// `groupToMillisecond`.
fn group_to_millisecond(g: Option<&str>) -> Result<i64, String> {
    let Some(g) = g else { return Ok(0) };
    let g = if g.len() > 3 { &g[..3] } else { g };
    let i = group_to_int(Some(g), "partial-seconds", 0, i32::MAX as i64)?;
    Ok(match g.len() {
        1 => i * 100,
        2 => i * 10,
        _ => i,
    })
}

/// `TrivialCalendarFieldsToDateConverter.calculate` (a non-lenient proleptic Gregorian calendar; `Err` is its
/// `IllegalArgumentException`). `year` is astronomical, `month` 1-12.
#[allow(clippy::too_many_arguments)]
fn calculate(
    year: i64,
    month: i64,
    day: i64,
    hours: i64,
    minutes: i64,
    secs: i64,
    millis: i64,
    add_one_day: bool,
    tz: &TimeZone,
) -> Result<i64, ()> {
    let wall =
        days_from_civil(year, month, day) * MS_PER_DAY + hours * 3_600_000 + minutes * 60_000 + secs * 1000 + millis;
    // The non-lenient calendar rejects fields that don't survive the round trip (February 30, second 60, a wall
    // time in a DST gap).
    let (raw, dst) = tz.offsets_by_wall(wall);
    let t = wall - raw as i64 - dst as i64;
    let f = fields(t, tz);
    if (f.year, f.month, f.day, f.hour, f.minute, f.second, f.millisecond)
        != (year, month, day, hours, minutes, secs, millis)
    {
        return Err(());
    }
    if !add_one_day {
        return Ok(t);
    }
    let wall = wall + MS_PER_DAY;
    let (raw, dst) = tz.offsets_by_wall(wall);
    Ok(wall - raw as i64 - dst as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_round_trip() {
        for z in [-800_000, -719_468, -1, 0, 1, 11_000, 2_932_896] {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z);
        }
        assert_eq!(civil_from_days(0), (1970, 1, 1));
    }
}
