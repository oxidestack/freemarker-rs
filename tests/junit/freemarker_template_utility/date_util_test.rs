//! `freemarker.template.utility.DateUtilTest` (`test/template/utility/DateUtilTest.java`): FreeMarker's own ISO 8601
//! and XML Schema date/time formatting and parsing (`freemarker::date_util`), behind `?iso_*`, the `iso`/`xs` formats
//! and `?date`/`?time`/`?datetime` parsing, and `DateUtil.getTimeZone`.
//!
//! Ported 15 of 15 upstream methods; 15 pass.
//!
//! The class's `df` (`new SimpleDateFormat("G yyyy-MM-dd HH:mm:ss:S Z", Locale.US)` in UTC, a hybrid Julian/Gregorian
//! `GregorianCalendar`) is java-compat's `SimpleDateFormat`, so the expected strings stay the upstream ones, Julian
//! dates before 1582 included. `DateUtil`'s `calendarFactory`/`cf2dc` arguments (the trivial
//! `TrivialDateToISO8601CalendarFactory` and `TrivialCalendarFieldsToDateConverter`) are what `freemarker::date_util`
//! always uses, so they have no Rust parameter; a `DateParseException` is the functions' `Err`.
//!
//! The class sets the JVM default time zone to Europe/Prague (`setUp`); only `testParseXSDateTimeFTLAndJavax` reads it,
//! as the `defaultTZ` argument, which the port passes as Europe/Prague. That method compares with
//! `javax.xml.datatype.DatatypeFactory.newXMLGregorianCalendar(s).toGregorianCalendar().getTime()`, a JDK API; its
//! values are materialized in [`JAVAX_XS_DATE_TIMES`].

use std::cell::RefCell;

use freemarker::date_util::{
    self, ACCURACY_HOURS, ACCURACY_MILLISECONDS, ACCURACY_MILLISECONDS_FORCED, ACCURACY_MINUTES, ACCURACY_SECONDS, utc,
};
use java_compat::text::{Locale, SimpleDateFormat};
use java_compat::util::TimeZone;

thread_local! {
    /// `df`: `new SimpleDateFormat("G yyyy-MM-dd HH:mm:ss:S Z", Locale.US)`, `df.setTimeZone(DateUtil.UTC)`.
    static DF: RefCell<SimpleDateFormat> = RefCell::new(
        SimpleDateFormat::new("G yyyy-MM-dd HH:mm:ss:S Z", &Locale::us(), &utc()).unwrap(),
    );
}

/// `df.parse(s)`.
#[track_caller]
fn df_parse(s: &str) -> i64 {
    DF.with(|df| df.borrow_mut().parse(s)).unwrap_or_else(|| panic!("Unparseable date: \"{s}\""))
}

/// `df.format(d)`.
fn df_format(d: i64) -> String {
    DF.with(|df| df.borrow_mut().format(d))
}

fn tz(id: &str) -> TimeZone {
    TimeZone::get(id)
}

#[test]
fn test_date_to_utc_string() {
    assert_eq!(
        "1998-10-30T15:30:00.512Z",
        date_to_iso8601_utc_date_time_ms_string(df_parse("AD 1998-10-30 19:30:00:512 +0400"), true)
    );
    assert_eq!(
        "1998-10-30T15:30:00.5Z",
        date_to_iso8601_utc_date_time_ms_string(df_parse("AD 1998-10-30 19:30:00:500 +0400"), true)
    );
    assert_eq!(
        "1998-10-30T15:30:00.51Z",
        date_to_iso8601_utc_date_time_ms_string(df_parse("AD 1998-10-30 19:30:00:510 +0400"), true)
    );
    assert_eq!(
        "1998-10-30T15:30:00.1Z",
        date_to_iso8601_utc_date_time_ms_string(df_parse("AD 1998-10-30 19:30:00:100 +0400"), true)
    );
    assert_eq!(
        "1998-10-30T15:30:00.01Z",
        date_to_iso8601_utc_date_time_ms_string(df_parse("AD 1998-10-30 19:30:00:10 +0400"), true)
    );
    assert_eq!(
        "1998-10-30T15:30:00.001Z",
        date_to_iso8601_utc_date_time_ms_string(df_parse("AD 1998-10-30 19:30:00:1 +0400"), true)
    );
    assert_eq!(
        "2000-02-08T06:05:04Z",
        date_to_iso8601_utc_date_time_ms_string(df_parse("AD 2000-02-08 09:05:04:0 +0300"), true)
    );
    assert_eq!(
        "0099-02-28T06:15:24Z",
        date_to_iso8601_utc_date_time_string(df_parse("AD 0099-03-02 09:15:24:0 +0300"), true)
    );
    assert_eq!(
        "0010-02-28T06:15:24Z",
        date_to_iso8601_utc_date_time_string(df_parse("AD 0010-03-02 09:15:24:0 +0300"), true)
    );
    assert_eq!(
        "0001-02-28T06:15:24Z",
        date_to_iso8601_utc_date_time_string(df_parse("AD 0001-03-02 09:15:24:0 +0300"), true)
    );
    assert_eq!(
        "0000-02-29T06:15:24Z",
        date_to_iso8601_utc_date_time_string(df_parse("BC 0001-03-02 09:15:24:0 +0300"), true)
    );
    assert_eq!(
        "-1-02-28T06:15:24Z",
        date_to_iso8601_utc_date_time_string(df_parse("BC 2-03-02 09:15:24:0 +0300"), true)
    );
    assert_eq!(
        "10000-02-28T06:15:24Z",
        date_to_iso8601_utc_date_time_string(df_parse("AD 10000-02-28 09:15:24:0 +0300"), true)
    );

    let d = df_parse("AD 1998-10-30 19:30:00:512 +0400");
    assert_eq!("1998-10-30", date_to_iso8601_utc_date_string(d));
    assert_eq!("15:30:00.512Z", date_to_iso8601_utc_time_ms_string(d, true));
    assert_eq!("15:30:00.512", date_to_iso8601_utc_time_ms_string(d, false));
    // new java.sql.Date(d.getTime()), new java.sql.Time(d.getTime()): the same instant.
    assert_eq!("1998-10-30", date_to_iso8601_utc_date_string(d));
    assert_eq!("15:30:00.512Z", date_to_iso8601_utc_time_ms_string(d, true));
}

#[test]
fn test_local_time() {
    let dsum = df_parse("AD 2010-05-09 20:00:00:0 UTC");
    let dwin = df_parse("AD 2010-01-01 20:00:00:0 UTC");

    let tz_rome = tz("Europe/Rome");
    assert_ne!(tz_rome.offset(0), 0, "Can't get time zone for Europe/Rome!");
    assert_eq!("2010-05-09T22:00:00+02:00", date_to_iso8601_date_time_string(dsum, &tz_rome));
    assert_eq!("2010-01-01T21:00:00+01:00", date_to_iso8601_date_time_string(dwin, &tz_rome));
    assert_eq!("2010-05-09", date_to_iso8601_date_string(dsum, &tz_rome));
    assert_eq!("2010-01-01", date_to_iso8601_date_string(dwin, &tz_rome));
    assert_eq!("22:00:00+02:00", date_to_iso8601_time_string(dsum, &tz_rome));
    assert_eq!("21:00:00+01:00", date_to_iso8601_time_string(dwin, &tz_rome));

    let tz_ny = tz("America/New_York");
    assert_ne!(tz_ny.offset(0), 0, "Can't get time zone for America/New_York!");
    assert_eq!("2010-05-09T16:00:00-04:00", date_to_iso8601_date_time_string(dsum, &tz_ny));
    assert_eq!("2010-01-01T15:00:00-05:00", date_to_iso8601_date_time_string(dwin, &tz_ny));
    assert_eq!("2010-05-09", date_to_iso8601_date_string(dsum, &tz_ny));
    assert_eq!("2010-01-01", date_to_iso8601_date_string(dwin, &tz_ny));
    assert_eq!("16:00:00-04:00", date_to_iso8601_time_string(dsum, &tz_ny));
    assert_eq!("15:00:00-05:00", date_to_iso8601_time_string(dwin, &tz_ny));

    let tz_fixed = tz("GMT+02:30");
    assert_eq!("2010-05-09T22:30:00+02:30", date_to_iso8601_date_time_string(dsum, &tz_fixed));
    assert_eq!("2010-01-01T22:30:00+02:30", date_to_iso8601_date_time_string(dwin, &tz_fixed));
}

#[test]
fn test_get_time_zone() {
    // `!=` and `assertEquals` on `TimeZone`s: by ID (`DateUtil.UTC` is the one zone with ID "UTC").
    assert!(date_util::get_time_zone("GMT").unwrap() != utc());
    assert!(date_util::get_time_zone("UT1").unwrap() != utc());
    assert_eq!(date_util::get_time_zone("UTC").unwrap(), utc());

    assert_eq!(date_util::get_time_zone("Europe/Rome").unwrap(), tz("Europe/Rome"));

    assert_eq!(
        date_util::get_time_zone("Iceland").unwrap(), // GMT and no DST
        tz("Iceland")
    );

    // UnrecognizedTimeZoneException
    assert!(date_util::get_time_zone("Europe/NoSuch").is_none());
}

#[test]
fn test_time_only_date() {
    let t = 0i64;
    let mut tf = SimpleDateFormat::new("HH:mm:ss", &Locale::us(), &TimeZone::default_zone()).unwrap();

    tf.set_time_zone(&utc());
    assert_eq!("00:00:00", tf.format(t));
    assert_eq!("00:00:00", date_to_iso8601_utc_time_string(t, false));

    let gmt1 = date_util::get_time_zone("GMT+01").unwrap();
    tf.set_time_zone(&gmt1);
    assert_eq!("01:00:00", tf.format(t));
    assert_eq!("01:00:00+01:00", date_to_iso8601_time_string(t, &gmt1));
}

#[test]
fn test_accuracy() {
    let d = df_parse("AD 2000-02-08 09:05:04:250 UTC");
    assert_eq!("2000-02-08T09:05:04Z", date_to_iso8601_utc_date_time_string(d, true));
    assert_eq!("2000-02-08T09:05:04.25Z", date_to_iso8601_string(d, true, true, true, ACCURACY_MILLISECONDS, None));
    assert_eq!("2000-02-08T09:05:04Z", date_to_iso8601_string(d, true, true, true, ACCURACY_SECONDS, None));
    assert_eq!("2000-02-08T09:05Z", date_to_iso8601_string(d, true, true, true, ACCURACY_MINUTES, None));
    assert_eq!("2000-02-08T09Z", date_to_iso8601_string(d, true, true, true, ACCURACY_HOURS, None));

    let d = df_parse("AD 1998-10-30 19:30:00:000 +0400");
    assert_eq!("15:30:00Z", date_to_iso8601_utc_time_ms_string(d, true));
    assert_eq!("15:30:00.000Z", date_to_iso8601_utc_time_msf_string(d, true));
    assert_eq!("1998-10-30T15:30:00Z", date_to_iso8601_utc_date_time_ms_string(d, true));
    assert_eq!("1998-10-30T15:30:00.000Z", date_to_iso8601_utc_date_time_msf_string(d, true));

    let d = df_parse("AD 1998-10-30 19:30:00:100 +0400");
    assert_eq!("15:30:00.1Z", date_to_iso8601_utc_time_ms_string(d, true));
    assert_eq!("15:30:00.100Z", date_to_iso8601_utc_time_msf_string(d, true));
    assert_eq!("1998-10-30T15:30:00.1Z", date_to_iso8601_utc_date_time_ms_string(d, true));
    assert_eq!("1998-10-30T15:30:00.100Z", date_to_iso8601_utc_date_time_msf_string(d, true));

    let d = df_parse("AD 1998-10-30 19:30:00:010 +0400");
    assert_eq!("15:30:00.01Z", date_to_iso8601_utc_time_ms_string(d, true));
    assert_eq!("15:30:00.010Z", date_to_iso8601_utc_time_msf_string(d, true));
    assert_eq!("1998-10-30T15:30:00.01Z", date_to_iso8601_utc_date_time_ms_string(d, true));
    assert_eq!("1998-10-30T15:30:00.010Z", date_to_iso8601_utc_date_time_msf_string(d, true));

    let d = df_parse("AD 1998-10-30 19:30:00:001 +0400");
    assert_eq!("15:30:00.001Z", date_to_iso8601_utc_time_ms_string(d, true));
    assert_eq!("15:30:00.001Z", date_to_iso8601_utc_time_msf_string(d, true));
    assert_eq!("1998-10-30T15:30:00.001Z", date_to_iso8601_utc_date_time_ms_string(d, true));
    assert_eq!("1998-10-30T15:30:00.001Z", date_to_iso8601_utc_date_time_msf_string(d, true));
}

#[test]
fn test_xs_format_iso_deviations() {
    let dsum = df_parse("AD 2010-05-09 20:00:00:0 UTC");
    let dwin = df_parse("AD 2010-01-01 20:00:00:0 UTC");

    let tz_rome = date_util::get_time_zone("Europe/Rome").unwrap();

    assert_eq!(
        "2010-01-01T21:00:00+01:00",
        date_util::date_to_xs_string(dwin, true, true, true, ACCURACY_SECONDS, &tz_rome)
    );
    assert_eq!(
        "2010-05-09T22:00:00+02:00",
        date_util::date_to_xs_string(dsum, true, true, true, ACCURACY_SECONDS, &tz_rome)
    );
    assert_eq!(
        "2010-01-01+01:00", // ISO doesn't allow date-only with TZ
        date_util::date_to_xs_string(dwin, true, false, true, ACCURACY_SECONDS, &tz_rome)
    );
    assert_eq!(
        "2010-05-09+02:00", // ISO doesn't allow date-only with TZ
        date_util::date_to_xs_string(dsum, true, false, true, ACCURACY_SECONDS, &tz_rome)
    );
    assert_eq!("21:00:00+01:00", date_util::date_to_xs_string(dwin, false, true, true, ACCURACY_SECONDS, &tz_rome));
    assert_eq!("22:00:00+02:00", date_util::date_to_xs_string(dsum, false, true, true, ACCURACY_SECONDS, &tz_rome));

    assert_eq!(
        "-1-02-29T06:15:24Z", // ISO uses 0 for BC 1
        date_util::date_to_xs_string(
            df_parse("BC 0001-03-02 09:15:24:0 +0300"),
            true,
            true,
            true,
            ACCURACY_SECONDS,
            &utc()
        )
    );
    assert_eq!(
        "-2-02-28T06:15:24Z", // ISO uses -1 for BC 2
        date_util::date_to_xs_string(
            df_parse("BC 2-03-02 09:15:24:0 +0300"),
            true,
            true,
            true,
            ACCURACY_SECONDS,
            &utc()
        )
    );
}

fn date_to_iso8601_date_time_string(date: i64, tz: &TimeZone) -> String {
    date_to_iso8601_string(date, true, true, true, ACCURACY_SECONDS, Some(tz))
}

fn date_to_iso8601_utc_date_time_string(date: i64, offset_part: bool) -> String {
    date_to_iso8601_string(date, true, true, offset_part, ACCURACY_SECONDS, Some(&utc()))
}

fn date_to_iso8601_utc_date_time_ms_string(date: i64, offset_part: bool) -> String {
    date_to_iso8601_string(date, true, true, offset_part, ACCURACY_MILLISECONDS, Some(&utc()))
}

fn date_to_iso8601_utc_date_time_msf_string(date: i64, offset_part: bool) -> String {
    date_to_iso8601_string(date, true, true, offset_part, ACCURACY_MILLISECONDS_FORCED, Some(&utc()))
}

fn date_to_iso8601_date_string(date: i64, tz: &TimeZone) -> String {
    date_to_iso8601_string(date, true, false, false, ACCURACY_SECONDS, Some(tz))
}

fn date_to_iso8601_utc_date_string(date: i64) -> String {
    date_to_iso8601_string(date, true, false, false, ACCURACY_SECONDS, Some(&utc()))
}

fn date_to_iso8601_time_string(date: i64, tz: &TimeZone) -> String {
    date_to_iso8601_string(date, false, true, true, ACCURACY_SECONDS, Some(tz))
}

fn date_to_iso8601_utc_time_string(date: i64, offset_part: bool) -> String {
    date_to_iso8601_string(date, false, true, offset_part, ACCURACY_SECONDS, Some(&utc()))
}

fn date_to_iso8601_utc_time_ms_string(date: i64, offset_part: bool) -> String {
    date_to_iso8601_string(date, false, true, offset_part, ACCURACY_MILLISECONDS, Some(&utc()))
}

fn date_to_iso8601_utc_time_msf_string(date: i64, offset_part: bool) -> String {
    date_to_iso8601_string(date, false, true, offset_part, ACCURACY_MILLISECONDS_FORCED, Some(&utc()))
}

/// The class's `dateToISO8601String(date, datePart, timePart, offsetPart, accuracy, timeZone)`. A `null` time zone
/// (`testAccuracy`) is `DateUtil`'s default, UTC (`if (timeZone == null) timeZone = UTC`).
fn date_to_iso8601_string(
    date: i64,
    date_part: bool,
    time_part: bool,
    offset_part: bool,
    accuracy: i32,
    time_zone: Option<&TimeZone>,
) -> String {
    let tz = time_zone.cloned().unwrap_or_else(utc);
    date_util::date_to_iso8601_string(date, date_part, time_part, offset_part, accuracy, &tz)
}

/// `DateUtil.parseXSTimeZone(s)`, which the expected `DateParseException`s never reach.
fn xs_tz(s: &str) -> TimeZone {
    date_util::parse_xs_time_zone(s).unwrap()
}

#[test]
fn test_parse_date() {
    let utc = utc();
    assert_date_parsing2(Some("AD 1998-10-29 20:00:00:0 +0000"), None, "1998-10-30+04:00", &utc);
    assert_date_parsing2(Some("AD 1998-10-30 02:00:00:0 +0000"), None, "1998-10-30-02:00", &utc);
    assert_date_parsing("AD 1998-10-30 02:00:00:0 +0000", "1998-10-30", &xs_tz("-02:00"));
    assert_date_parsing2(None, Some("AD 1998-10-30 02:00:00:0 +0000"), "19981030", &xs_tz("-02:00"));
    assert_date_parsing2(Some("AD 1998-10-30 00:00:00:0 +0000"), None, "1998-10-30Z", &utc);
    assert_date_parsing("AD 1998-10-30 00:00:00:0 +0000", "1998-10-30", &utc);
    assert_date_parsing2(None, Some("AD 1998-10-30 00:00:00:0 +0000"), "19981030", &utc);

    assert_date_parsing2(Some("AD 1998-10-29 20:00:00:0 +0000"), None, "1998-10-30+04:00", &utc);
    assert_date_parsing2(Some("AD 1998-10-30 04:00:00:0 +0000"), None, "1998-10-30-04:00", &utc);
    assert_date_parsing2(Some("AD 1998-10-30 00:00:00:0 +0000"), None, "1998-10-30Z", &utc);

    // XS doesn't have year 0
    assert!(date_util::parse_xs_date("0000-02-03Z", &utc).is_err());
    assert_date_parsing2(None, Some("BC 0001-02-05 00:00:00:0 +0000"), "0000-02-03", &utc);
    assert_date_parsing2(None, Some("BC 0001-02-05 00:00:00:0 +0000"), "00000203", &utc);

    assert_date_parsing2(
        Some("BC 0001-02-05 00:00:00:0 +0000"), // Julian
        Some("BC 0002-02-05 00:00:00:0 +0000"), // Julian
        "-0001-02-03",
        &utc, // Proleptic Gregorian
    );
    assert_date_parsing2(
        None,
        Some("BC 0002-02-05 00:00:00:0 +0000"), // Julian
        "-00010203",
        &utc, // Proleptic Gregorian
    );

    assert_date_parsing2(
        Some("AD 0001-02-05 00:00:00:0 +0000"), // Julian
        None,
        "0001-02-03Z",
        &utc, // Proleptic Gregorian
    );
    assert_date_parsing(
        "AD 0001-02-05 00:00:00:0 +0000", // Julian
        "0001-02-03",
        &utc, // Proleptic Gregorian
    );
    assert_date_parsing2(
        None,
        Some("AD 0001-02-05 00:00:00:0 +0000"), // Julian
        "00010203",
        &utc, // Proleptic Gregorian
    );
    assert_date_parsing2(
        Some("AD 1001-12-07 00:00:00:0 +0000"), // Julian
        None,
        "1001-12-13Z",
        &utc, // Proleptic Gregorian
    );
    assert_date_parsing(
        "AD 1001-12-07 00:00:00:0 +0000", // Julian
        "1001-12-13",
        &utc, // Proleptic Gregorian
    );

    assert_date_parsing2(Some("AD 2006-12-31 00:00:00:0 +0000"), None, "2006-12-31Z", &utc);
    assert_date_parsing("AD 2006-12-31 00:00:00:0 +0000", "2006-12-31", &utc);
    assert_date_parsing2(Some("AD 2006-01-01 00:00:00:0 +0000"), None, "2006-01-01Z", &utc);
    assert_date_parsing("AD 2006-01-01 00:00:00:0 +0000", "2006-01-01", &utc);
    assert_date_parsing("AD 12006-01-01 00:00:00:0 +0000", "12006-01-01", &utc);
    assert_date_parsing2(None, Some("AD 12006-01-01 00:00:00:0 +0000"), "120060101", &utc);
}

#[test]
fn test_parse_date_malformed() {
    assert_date_malformed("1998-10-30x");
    assert_date_malformed("+1998-10-30");
    assert_date_malformed("1998-10-");
    assert_date_malformed("1998-1-30");
    assert_date_malformed("1998-10-30+01");
    assert_date_malformed("1998-00-01");
    assert_date_malformed("1998-13-01");
    assert_date_malformed("1998-10-00");
    assert_date_malformed("1998-10-32");
    assert_date_malformed("1998-02-31");

    assert_iso8601_date_malformed("2100103");
    assert_iso8601_date_malformed("210-01-03");
    assert_iso8601_date_malformed("2012-0301");
    assert_iso8601_date_malformed("201203-01");
    assert_iso8601_date_malformed("2012-01-01+01:00");
}

#[test]
fn test_parse_time() {
    let utc = utc();
    assert_time_parsing("AD 1970-01-01 17:30:05:0 +0000", "17:30:05", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-01 17:30:05:0 +0000"), "173005", &utc);
    assert_time_parsing("AD 1970-01-01 07:30:00:100 +0000", "07:30:00.1", &utc);
    assert_time_parsing("AD 1970-01-01 07:30:00:120 +0000", "07:30:00.12", &utc);
    assert_time_parsing("AD 1970-01-01 07:30:00:123 +0000", "07:30:00.123", &utc);
    assert_time_parsing("AD 1970-01-01 07:30:00:123 +0000", "07:30:00.1235", &utc);
    assert_time_parsing("AD 1970-01-01 07:30:00:123 +0000", "07:30:00.12346", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-01 07:30:00:123 +0000"), "073000.12346", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-01 07:30:00:123 +0000"), "073000,12346", &utc);
    assert_time_parsing("AD 1970-01-01 07:30:00:120 +0000", "07:30:00.12", &utc);
    assert_time_parsing("AD 1970-01-01 07:30:00:500 +0000", "07:30:00.5", &utc);

    assert_time_parsing("AD 1970-01-01 16:30:05:0 +0000", "17:30:05+01:00", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-01 16:30:05:0 +0000"), "173005+01", &utc);
    assert_time_parsing("AD 1970-01-01 19:00:05:0 +0000", "17:30:05-01:30", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-01 19:00:05:0 +0000"), "173005-0130", &utc);
    assert_time_parsing("AD 1970-01-01 16:30:05:500 +0000", "17:30:05.5+01:00", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-01 16:30:05:500 +0000"), "173005.5+0100", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-01 16:30:05:500 +0000"), "173005.5+01", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-01 16:00:00:0 +0000"), "170000+01", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-01 16:00:00:0 +0000"), "1700+01", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-01 16:00:00:0 +0000"), "17+01", &utc);

    assert_time_parsing("AD 1970-01-01 00:00:00:0 +0000", "00:00:00", &utc);
    assert_time_parsing("AD 1970-01-02 00:00:00:0 +0000", "24:00:00", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-02 00:00:00:0 +0000"), "240000", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-02 00:00:00:0 +0000"), "2400", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-02 00:00:00:0 +0000"), "24:00", &utc);
    assert_time_parsing2(None, Some("AD 1970-01-02 00:00:00:0 +0000"), "24", &utc);

    assert_time_parsing("AD 1970-01-01 23:59:59:999 +0000", "23:59:59.999", &utc);
}

#[test]
fn test_parse_time_malformed() {
    assert_time_malformed("00:0000");
    assert_time_malformed("00:00:00-01:60");
    assert_time_malformed("24:00:01");
    assert_time_malformed("00:00:61");
    assert_time_malformed("00:60:00");
    assert_time_malformed("25:00:00");
    assert_time_malformed("2:00:00");
    assert_time_malformed("02:0:00");
    assert_time_malformed("02:00:0");

    assert_iso8601_time_malformed("1010101");
    assert_iso8601_time_malformed("10101");
    assert_iso8601_time_malformed("101");
    assert_iso8601_time_malformed("1");
    assert_iso8601_time_malformed("101010-1");
    assert_iso8601_time_malformed("101010-100");
    assert_iso8601_time_malformed("101010-10000");
    assert_iso8601_time_malformed("101010+1");
    assert_iso8601_time_malformed("101010+100");
    assert_iso8601_time_malformed("101010+10000");
}

#[test]
fn test_parse_date_time() {
    let utc = utc();
    assert_date_time_parsing("AD 1998-10-30 11:30:00:0 +0000", "1998-10-30T15:30:00+04:00", &utc);
    assert_date_time_parsing2(None, Some("AD 1998-10-30 11:30:00:0 +0000"), "19981030T153000+0400", &utc);
    assert_date_time_parsing("AD 1998-10-30 11:30:00:500 +0000", "1998-10-30T15:30:00.5+04:00", &utc);
    assert_date_time_parsing("AD 1998-10-30 15:30:00:0 +0000", "1998-10-30T15:30:00Z", &utc);
    assert_date_time_parsing2(None, Some("AD 1998-10-30 15:30:00:0 +0000"), "19981030T1530Z", &utc);
    assert_date_time_parsing("AD 1998-10-30 15:30:00:500 +0000", "1998-10-30T15:30:00.5Z", &utc);
    assert_date_time_parsing("AD 1998-10-30 11:30:00:0 +0000", "1998-10-30T15:30:00+04:00", &utc);
    assert_date_time_parsing("AD 1998-10-30 15:30:00:0 +0000", "1998-10-30T15:30:00Z", &utc);
    assert_date_time_parsing("AD 1998-10-30 15:30:00:0 +0000", "1998-10-30T15:30:00", &utc);
    assert_date_time_parsing2(None, Some("AD 1998-10-30 15:30:00:0 +0000"), "1998-10-30T15:30", &utc);

    assert_date_time_parsing("AD 1998-10-29 20:00:00:0 +0000", "1998-10-30T00:00:00+04:00", &utc);
    assert_date_time_parsing("AD 1998-10-30 02:00:00:0 +0000", "1998-10-30T00:00:00-02:00", &utc);
    assert_date_time_parsing("AD 1998-10-30 00:00:00:0 +0000", "1998-10-30T00:00:00Z", &utc);

    assert_date_time_parsing("AD 1998-10-29 20:00:00:0 +0000", "1998-10-30T00:00:00+04:00", &utc);
    assert_date_time_parsing("AD 1998-10-30 00:00:00:0 +0000", "1998-10-30T00:00:00Z", &utc);
    assert_date_time_parsing2(None, Some("AD 1998-10-30 00:00:00:0 +0000"), "1998-10-30T00:00Z", &utc);
    assert_date_time_parsing2(None, Some("AD 1998-10-30 00:00:00:0 +0000"), "1998-10-30T00:00", &utc);
    assert_date_time_parsing2(None, Some("AD 1998-10-30 00:00:00:0 +0000"), "19981030T00Z", &utc);

    // BC years
    // (assertDateTimeParsing("", null, ...) fails in parseXSDateTime, before comparing.)
    assert!(date_util::parse_xs_date_time("0000-02-03T00:00:00Z", &utc).is_err());
    assert_date_time_parsing2(None, Some("BC 0001-02-05 00:00:00:0 +0000"), "0000-02-03T00:00:00Z", &utc);

    assert_date_time_parsing2(
        Some("BC 0001-02-05 00:00:00:0 +0000"), // Julian
        Some("BC 0002-02-05 00:00:00:0 +0000"), // Julian
        "-0001-02-03T00:00:00Z",
        &utc, // Proleptic Gregorian
    );

    assert_date_time_parsing(
        "AD 0001-02-05 00:00:00:0 +0000", // Julian
        "0001-02-03T00:00:00Z",
        &utc, // Proleptic Gregorian
    );
    assert_date_time_parsing(
        "AD 1001-12-07 00:00:00:0 +0000", // Julian
        "1001-12-13T00:00:00Z",
        &utc, // Proleptic Gregorian
    );
    assert_date_time_parsing("AD 11001-12-13 00:00:00:0 +0000", "11001-12-13T00:00:00Z", &utc);
    assert_date_time_parsing2(None, Some("AD 11001-12-13 00:00:00:0 +0000"), "110011213T00Z", &utc);

    assert_date_time_parsing("AD 2006-12-31 00:00:00:0 +0000", "2006-12-31T00:00:00Z", &utc);
    assert_date_time_parsing("AD 2006-01-01 00:00:00:0 +0000", "2006-01-01T00:00:00Z", &utc);

    assert_date_time_parsing("AD 1970-01-01 07:30:00:123 +0000", "1970-01-01T07:30:00.123", &utc);
    assert_date_time_parsing("AD 1970-01-01 07:30:00:123 +0000", "1970-01-01T07:30:00.1235", &utc);
    assert_date_time_parsing("AD 1970-01-01 07:30:00:123 +0000", "1970-01-01T07:30:00.12346", &utc);
    assert_date_time_parsing("AD 1970-01-01 07:30:00:120 +0000", "1970-01-01T07:30:00.12", &utc);
    assert_date_time_parsing("AD 1970-01-01 07:30:00:500 +0000", "1970-01-01T07:30:00.5", &utc);

    assert_date_time_parsing("AD 1970-01-01 16:30:05:0 +0000", "1970-01-01T17:30:05+01:00", &utc);
    assert_date_time_parsing("AD 1970-01-01 16:30:05:500 +0000", "1970-01-01T17:30:05.5+01:00", &utc);

    assert_date_time_parsing("AD 1970-01-01 00:00:00:0 +0000", "1970-01-01T00:00:00", &utc);
    assert_date_time_parsing("AD 1970-01-02 00:00:00:0 +0000", "1970-01-01T24:00:00", &utc);

    assert_date_time_parsing("AD 1970-01-01 23:59:59:999 +0000", "1970-01-01T23:59:59.999", &utc);
}

#[test]
fn test_parse_date_time_malformed() {
    assert_date_time_malformed("1998-00-01T00:00:00");
    assert_date_time_malformed("1998-13-01T00:00:00");
    assert_date_time_malformed("1998-10-00T00:00:00");
    assert_date_time_malformed("1998-10-32T00:00:00");
    assert_date_time_malformed("1998-02-31T00:00:00");
    assert_date_time_malformed("1970-01-02T24:00:01");
    assert_date_time_malformed("1970-01-01T00:00:61");
    assert_date_time_malformed("1970-01-01T00:60:00");
    assert_date_time_malformed("1970-01-01T25:00:00");

    assert_iso8601_date_time_malformed("197-01-01T20:00:00");
}

#[test]
fn test_parse_xs_time_zone() {
    assert_eq!(0, xs_tz("Z").offset(0));
    assert_eq!(0, xs_tz("-00:00").offset(0));
    assert_eq!(0, xs_tz("+00:00").offset(0));
    assert_eq!(90 * 60 * 1000, xs_tz("+01:30").offset(0));
    assert_eq!(-4 * 60 * 60 * 1000, xs_tz("-04:00").offset(0));
    assert_eq!(((-23 * 60) - 59) * 60 * 1000, xs_tz("-23:59").offset(0));
    assert_eq!(((23 * 60) + 59) * 60 * 1000, xs_tz("+23:59").offset(0));
}

#[test]
fn test_parse_xs_time_zone_wrong() {
    for s in ["04:00", "-04:00x", "-04", "+24:00", "-24:00", "-01:60"] {
        assert!(date_util::parse_xs_time_zone(s).is_err(), "{s}");
    }
}

/// `datetypeFactory.newXMLGregorianCalendar(s).toGregorianCalendar().getTime().getTime()` with the JVM default time
/// zone Europe/Prague, materialized from OpenJDK 25.0.2 (`javax.xml.datatype` is JDK API).
const JAVAX_XS_DATE_TIMES: &[(&str, i64)] = &[
    ("2014-01-01T13:35:08Z", 1388583308000),
    ("2014-01-01T13:35:08+02:00", 1388576108000),
    ("2014-01-01T13:35:08", 1388579708000),
    ("2014-07-01T13:35:08", 1404214508000),
    ("1500-01-01T13:35:08Z", -14831720692000),
    ("0200-01-01T13:35:08Z", -55855736692000),
    ("0001-01-01T00:00:00+05:00", -62135614800000),
    ("0001-01-01T13:35:08Z", -62135547892000),
    ("-0001-01-01T13:35:08Z", -62167170292000),
    ("2014-01-01T23:59:59", 1388617199000),
    ("2014-01-31T24:00:00", 1391209200000),
    ("2014-01-01T24:00:00", 1388617200000),
    ("2014-01-02T00:00:00", 1388617200000),
    ("2014-02-01T00:00:00", 1391209200000),
    ("2014-01-01T23:59:59.123456789", 1388617199123),
    ("2014-01-01T23:59:59.1235", 1388617199123),
];

#[test]
fn test_parse_xs_date_time_ftl_and_javax() {
    // Explicit time zone:
    assert_javax_and_ftl_xs_date_times_same("2014-01-01T13:35:08Z");
    assert_javax_and_ftl_xs_date_times_same("2014-01-01T13:35:08+02:00");

    // Default time zone:
    assert_javax_and_ftl_xs_date_times_same("2014-01-01T13:35:08"); // winter
    assert_javax_and_ftl_xs_date_times_same("2014-07-01T13:35:08"); // summer

    // Proleptic Gregorian
    assert_javax_and_ftl_xs_date_times_same("1500-01-01T13:35:08Z");
    assert_javax_and_ftl_xs_date_times_same("0200-01-01T13:35:08Z");
    assert_javax_and_ftl_xs_date_times_same("0001-01-01T00:00:00+05:00");

    // BC
    assert_javax_and_ftl_xs_date_times_same("0001-01-01T13:35:08Z");
    assert_javax_and_ftl_xs_date_times_same("-0001-01-01T13:35:08Z");

    // Hour 24
    assert_javax_and_ftl_xs_date_times_same("2014-01-01T23:59:59");
    // isAtLeastJava6()
    assert_javax_and_ftl_xs_date_times_same("2014-01-31T24:00:00");
    assert_javax_and_ftl_xs_date_times_same("2014-01-01T24:00:00");
    assert_javax_and_ftl_xs_date_times_same("2014-01-02T00:00:00"); // same as the previous
    assert_javax_and_ftl_xs_date_times_same("2014-02-01T00:00:00"); // same as the previous

    // Under ms
    assert_javax_and_ftl_xs_date_times_same("2014-01-01T23:59:59.123456789");
    assert_javax_and_ftl_xs_date_times_same("2014-01-01T23:59:59.1235");
}

#[track_caller]
fn assert_javax_and_ftl_xs_date_times_same(s: &str) {
    let javax_date = JAVAX_XS_DATE_TIMES.iter().find(|(k, _)| *k == s).expect("materialized javax value").1;
    let ftl_date = date_util::parse_xs_date_time(s, &tz("Europe/Prague")).unwrap();
    assert_eq!(javax_date, ftl_date, "{s}");
}

#[track_caller]
fn assert_date_parsing(expected: &str, parsed: &str, tz: &TimeZone) {
    assert_date_parsing2(Some(expected), Some(expected), parsed, tz);
}

#[track_caller]
fn assert_date_parsing2(expected_xs: Option<&str>, expected_iso8601: Option<&str>, parsed: &str, tz: &TimeZone) {
    if let Some(e) = expected_xs {
        assert_eq!(e, df_format(date_util::parse_xs_date(parsed, tz).unwrap()), "XS {parsed}");
    }
    if let Some(e) = expected_iso8601 {
        assert_eq!(e, df_format(date_util::parse_iso8601_date(parsed, tz).unwrap()), "ISO {parsed}");
    }
}

#[track_caller]
fn assert_date_time_parsing(expected: &str, parsed: &str, tz: &TimeZone) {
    assert_date_time_parsing2(Some(expected), Some(expected), parsed, tz);
}

#[track_caller]
fn assert_date_time_parsing2(expected_xs: Option<&str>, expected_iso8601: Option<&str>, parsed: &str, tz: &TimeZone) {
    if let Some(e) = expected_xs {
        assert_eq!(e, df_format(date_util::parse_xs_date_time(parsed, tz).unwrap()), "XS {parsed}");
    }
    if let Some(e) = expected_iso8601 {
        assert_eq!(e, df_format(date_util::parse_iso8601_date_time(parsed, tz).unwrap()), "ISO {parsed}");
    }
}

#[track_caller]
fn assert_time_parsing(expected: &str, parsed: &str, tz: &TimeZone) {
    assert_time_parsing2(Some(expected), Some(expected), parsed, tz);
}

#[track_caller]
fn assert_time_parsing2(expected_xs: Option<&str>, expected_iso8601: Option<&str>, parsed: &str, tz: &TimeZone) {
    if let Some(e) = expected_xs {
        assert_eq!(e, df_format(date_util::parse_xs_time(parsed, tz).unwrap()), "XS {parsed}");
    }
    if let Some(e) = expected_iso8601 {
        assert_eq!(e, df_format(date_util::parse_iso8601_time(parsed, tz).unwrap()), "ISO {parsed}");
    }
}

#[track_caller]
fn assert_date_malformed(parsed: &str) {
    assert!(date_util::parse_xs_date(parsed, &utc()).is_err(), "XS {parsed}");
    assert!(date_util::parse_iso8601_date(parsed, &utc()).is_err(), "ISO {parsed}");
}

#[track_caller]
fn assert_time_malformed(parsed: &str) {
    assert!(date_util::parse_xs_time(parsed, &utc()).is_err(), "XS {parsed}");
    assert!(date_util::parse_iso8601_time(parsed, &utc()).is_err(), "ISO {parsed}");
}

#[track_caller]
fn assert_date_time_malformed(parsed: &str) {
    assert!(date_util::parse_xs_date_time(parsed, &utc()).is_err(), "XS {parsed}");
    assert!(date_util::parse_iso8601_date_time(parsed, &utc()).is_err(), "ISO {parsed}");
}

#[track_caller]
fn assert_iso8601_date_malformed(parsed: &str) {
    assert!(date_util::parse_iso8601_date(parsed, &utc()).is_err(), "ISO {parsed}");
}

#[track_caller]
fn assert_iso8601_time_malformed(parsed: &str) {
    assert!(date_util::parse_iso8601_time(parsed, &utc()).is_err(), "ISO {parsed}");
}

#[track_caller]
fn assert_iso8601_date_time_malformed(parsed: &str) {
    assert!(date_util::parse_iso8601_date_time(parsed, &utc()).is_err(), "ISO {parsed}");
}
