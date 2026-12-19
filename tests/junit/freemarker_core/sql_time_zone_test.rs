//! `freemarker.core.SQLTimeZoneTest` (`test/core/SQLTimeZoneTest.java`): the `sql_date_and_time_time_zone` setting,
//! which formats `java.sql.Date` and `java.sql.Time` values (not `java.sql.Timestamp`, not `java.util.Date`) in its
//! own zone, against `time_zone`, through `<#setting>`, the `iso`/`xs` formats and the date format cache.
//!
//! Ported 10 of 10 upstream methods; 10 pass.
//!
//! The inventory (`docs/upstream-tests.md` §4) scoped this class to its
//! `java.util.Date` columns, on the grounds that Keycloak never passes `java.sql` values. freemarker-rs models them
//! anyway (`DateClass`, `Configuration.sql_date_and_time_time_zone`), so every method is ported whole.
//!
//! The data model is the test object itself (`createDataModel()` returns `this`), which the 2.3.21
//! `DefaultObjectWrapper` exposes through its getters; each getter's value is wrapped as `SimpleDate::wrap` wraps that
//! `java.util.Date` subclass, so the port puts those five values in the data model directly.
//!
//! `testWithDefaultTZAndNullSQL` and `testWithDefaultTZAndGMT2SQL` set the JVM default time zone to `GMT+02` and
//! `unsetTimeZone()`, so `time_zone` is that default. freemarker-rs has no JVM default zone to change; the port sets
//! `time_zone` to `GMT+02`, which is what the configuration then holds (the class asserts
//! `assertEquals(TimeZone.getDefault(), cfg.getTimeZone())`).

use freemarker::date_util::utc;
use freemarker::model::{DateClass, SimpleDate};
use java_compat::text::{Locale, SimpleDateFormat};
use java_compat::util::TimeZone;

use crate::template_test::{TemplateTest, V_2_3_21};

fn gmt_p02() -> TimeZone {
    TimeZone::get("GMT+02")
}

/// `utcToLong`: `new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss", Locale.US)` in UTC, `parse(isoDateTime).getTime()`.
fn utc_to_long(iso_date_time: &str) -> i64 {
    let mut df = SimpleDateFormat::new("yyyy-MM-dd'T'HH:mm:ss", &Locale::us(), &utc()).unwrap();
    df.parse(iso_date_time).expect("ParseException")
}

/// `createConfiguration()` and `createDataModel()`.
fn t() -> TemplateTest {
    let mut t = TemplateTest::new(V_2_3_21);
    t.locale = Some(Locale::us());
    t.date_format = Some("yyyy-MM-dd".into());
    t.time_format = Some("HH:mm:ss".into());
    t.datetime_format = Some("yyyy-MM-dd'T'HH:mm:ss".into());

    // Values that JDBC in GMT+02 would produce
    t.add_to_data_model("sqlDate", SimpleDate::wrap(utc_to_long("2014-07-11T22:00:00"), DateClass::SqlDate)); // 2014-07-12
    t.add_to_data_model("sqlTime", SimpleDate::wrap(utc_to_long("1970-01-01T10:30:05"), DateClass::SqlTime)); // 12:30:05
    t.add_to_data_model("sqlTimestamp", SimpleDate::wrap(utc_to_long("2014-07-12T10:30:05"), DateClass::SqlTimestamp)); // 2014-07-12T12:30:05
    t.add_to_data_model("javaDate", SimpleDate::wrap(utc_to_long("2014-07-12T10:30:05"), DateClass::UtilDate)); // 2014-07-12T12:30:05
    t.add_to_data_model("javaDayErrorDate", SimpleDate::wrap(utc_to_long("2014-07-11T22:00:00"), DateClass::UtilDate)); // 2014-07-12T12:30:05
    t
}

const FTL: &str = concat!(
    "${sqlDate} ${sqlTime} ${sqlTimestamp} ${javaDate?datetime}\n",
    "${sqlDate?string.iso_fz} ${sqlTime?string.iso_fz} ",
    "${sqlTimestamp?string.iso_fz} ${javaDate?datetime?string.iso_fz}\n",
    "${sqlDate?string.xs_fz} ${sqlTime?string.xs_fz} ",
    "${sqlTimestamp?string.xs_fz} ${javaDate?datetime?string.xs_fz}\n",
    "${sqlDate?string.xs} ${sqlTime?string.xs} ",
    "${sqlTimestamp?string.xs} ${javaDate?datetime?string.xs}\n",
    "<#setting time_zone='GMT'>\n",
    "${sqlDate} ${sqlTime} ${sqlTimestamp} ${javaDate?datetime}\n",
    "${sqlDate?string.iso_fz} ${sqlTime?string.iso_fz} ",
    "${sqlTimestamp?string.iso_fz} ${javaDate?datetime?string.iso_fz}\n",
    "${sqlDate?string.xs_fz} ${sqlTime?string.xs_fz} ",
    "${sqlTimestamp?string.xs_fz} ${javaDate?datetime?string.xs_fz}\n",
    "${sqlDate?string.xs} ${sqlTime?string.xs} ",
    "${sqlTimestamp?string.xs} ${javaDate?datetime?string.xs}\n",
);

const OUTPUT_BEFORE_SETTING_GMT_CFG_GMT2: &str = concat!(
    "2014-07-12 12:30:05 2014-07-12T12:30:05 2014-07-12T12:30:05\n",
    "2014-07-12 12:30:05+02:00 2014-07-12T12:30:05+02:00 2014-07-12T12:30:05+02:00\n",
    "2014-07-12+02:00 12:30:05+02:00 2014-07-12T12:30:05+02:00 2014-07-12T12:30:05+02:00\n",
    "2014-07-12 12:30:05 2014-07-12T12:30:05+02:00 2014-07-12T12:30:05+02:00\n",
);

const OUTPUT_BEFORE_SETTING_GMT_CFG_GMT1_SQL_DIFFERENT: &str = concat!(
    "2014-07-12 12:30:05 2014-07-12T11:30:05 2014-07-12T11:30:05\n",
    "2014-07-12 12:30:05+02:00 2014-07-12T11:30:05+01:00 2014-07-12T11:30:05+01:00\n",
    "2014-07-12+02:00 12:30:05+02:00 2014-07-12T11:30:05+01:00 2014-07-12T11:30:05+01:00\n",
    "2014-07-12 12:30:05 2014-07-12T11:30:05+01:00 2014-07-12T11:30:05+01:00\n",
);

const OUTPUT_BEFORE_SETTING_GMT_CFG_GMT1_SQL_SAME: &str = concat!(
    "2014-07-11 11:30:05 2014-07-12T11:30:05 2014-07-12T11:30:05\n",
    "2014-07-11 11:30:05+01:00 2014-07-12T11:30:05+01:00 2014-07-12T11:30:05+01:00\n",
    "2014-07-11+01:00 11:30:05+01:00 2014-07-12T11:30:05+01:00 2014-07-12T11:30:05+01:00\n",
    "2014-07-11 11:30:05 2014-07-12T11:30:05+01:00 2014-07-12T11:30:05+01:00\n",
);

const OUTPUT_AFTER_SETTING_GMT_CFG_SQL_SAME: &str = concat!(
    "2014-07-11 10:30:05 2014-07-12T10:30:05 2014-07-12T10:30:05\n",
    "2014-07-11 10:30:05Z 2014-07-12T10:30:05Z 2014-07-12T10:30:05Z\n",
    "2014-07-11Z 10:30:05Z 2014-07-12T10:30:05Z 2014-07-12T10:30:05Z\n",
    "2014-07-11 10:30:05 2014-07-12T10:30:05Z 2014-07-12T10:30:05Z\n",
);

const OUTPUT_AFTER_SETTING_GMT_CFG_SQL_DIFFERENT: &str = concat!(
    "2014-07-12 12:30:05 2014-07-12T10:30:05 2014-07-12T10:30:05\n",
    "2014-07-12 12:30:05+02:00 2014-07-12T10:30:05Z 2014-07-12T10:30:05Z\n",
    "2014-07-12+02:00 12:30:05+02:00 2014-07-12T10:30:05Z 2014-07-12T10:30:05Z\n",
    "2014-07-12 12:30:05 2014-07-12T10:30:05Z 2014-07-12T10:30:05Z\n",
);

#[test]
fn test_with_default_tz_and_null_sql() {
    let mut t = t();
    // TimeZone.setDefault(GMT_P02); cfg.unsetTimeZone(): see the module header.
    t.time_zone = Some(gmt_p02());
    assert!(t.sql_date_and_time_time_zone.is_none());

    t.assert_output(FTL, &format!("{OUTPUT_BEFORE_SETTING_GMT_CFG_GMT2}{OUTPUT_AFTER_SETTING_GMT_CFG_SQL_SAME}"));
}

#[test]
fn test_with_default_tz_and_gmt2_sql() {
    let mut t = t();
    // TimeZone.setDefault(GMT_P02); cfg.unsetTimeZone(): see the module header.
    t.time_zone = Some(gmt_p02());
    t.sql_date_and_time_time_zone = Some(gmt_p02());

    t.assert_output(FTL, &format!("{OUTPUT_BEFORE_SETTING_GMT_CFG_GMT2}{OUTPUT_AFTER_SETTING_GMT_CFG_SQL_DIFFERENT}"));
}

#[test]
fn test_with_gmt1_and_null_sql() {
    let mut t = t();
    assert!(t.sql_date_and_time_time_zone.is_none());
    t.time_zone = Some(TimeZone::get("GMT+01:00"));

    t.assert_output(
        FTL,
        &format!("{OUTPUT_BEFORE_SETTING_GMT_CFG_GMT1_SQL_SAME}{OUTPUT_AFTER_SETTING_GMT_CFG_SQL_SAME}"),
    );
}

#[test]
fn test_with_gmt1_and_gmt2_sql() {
    let mut t = t();
    t.sql_date_and_time_time_zone = Some(gmt_p02());
    t.time_zone = Some(TimeZone::get("GMT+01:00"));

    t.assert_output(
        FTL,
        &format!("{OUTPUT_BEFORE_SETTING_GMT_CFG_GMT1_SQL_DIFFERENT}{OUTPUT_AFTER_SETTING_GMT_CFG_SQL_DIFFERENT}"),
    );
}

#[test]
fn test_with_gmt2_and_null_sql() {
    let mut t = t();
    assert!(t.sql_date_and_time_time_zone.is_none());
    t.time_zone = Some(TimeZone::get("GMT+02"));

    t.assert_output(FTL, &format!("{OUTPUT_BEFORE_SETTING_GMT_CFG_GMT2}{OUTPUT_AFTER_SETTING_GMT_CFG_SQL_SAME}"));
}

#[test]
fn test_with_gmt2_and_gmt2_sql() {
    let mut t = t();
    t.sql_date_and_time_time_zone = Some(gmt_p02());
    t.time_zone = Some(TimeZone::get("GMT+02"));

    t.assert_output(FTL, &format!("{OUTPUT_BEFORE_SETTING_GMT_CFG_GMT2}{OUTPUT_AFTER_SETTING_GMT_CFG_SQL_DIFFERENT}"));
}

#[test]
fn test_cache_flushings() {
    let mut t = t();
    t.time_zone = Some(utc());
    t.date_format = Some("yyyy-MM-dd E".into());
    t.time_format = Some("HH:mm:ss E".into());
    t.datetime_format = Some("yyyy-MM-dd'T'HH:mm:ss E".into());

    t.assert_output(
        concat!(
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n",
            "<#setting locale='hu'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n"
        ),
        concat!(
            "2014-07-11 Fri, 10:30:05 Thu, 2014-07-12T10:30:05 Sat, 2014-07-12T10:30:05 Sat, 2014-07-12 Sat, 10:30:05 Sat\n",
            "2014-07-11 P, 10:30:05 Cs, 2014-07-12T10:30:05 Szo, 2014-07-12T10:30:05 Szo, 2014-07-12 Szo, 10:30:05 Szo\n"
        ),
    );
    t.assert_output(
        concat!(
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n",
            "<#setting date_format='yyyy-MM-dd'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n"
        ),
        concat!(
            "2014-07-11 Fri, 10:30:05 Thu, 2014-07-12T10:30:05 Sat, 2014-07-12T10:30:05 Sat, 2014-07-12 Sat, 10:30:05 Sat\n",
            "2014-07-11, 10:30:05 Thu, 2014-07-12T10:30:05 Sat, 2014-07-12T10:30:05 Sat, 2014-07-12, 10:30:05 Sat\n"
        ),
    );
    t.assert_output(
        concat!(
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n",
            "<#setting time_format='HH:mm:ss'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n"
        ),
        concat!(
            "2014-07-11 Fri, 10:30:05 Thu, 2014-07-12T10:30:05 Sat, 2014-07-12T10:30:05 Sat, 2014-07-12 Sat, 10:30:05 Sat\n",
            "2014-07-11 Fri, 10:30:05, 2014-07-12T10:30:05 Sat, 2014-07-12T10:30:05 Sat, 2014-07-12 Sat, 10:30:05\n"
        ),
    );
    t.assert_output(
        concat!(
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n",
            "<#setting datetime_format='yyyy-MM-dd\\'T\\'HH:mm:ss'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n"
        ),
        concat!(
            "2014-07-11 Fri, 10:30:05 Thu, 2014-07-12T10:30:05 Sat, 2014-07-12T10:30:05 Sat, 2014-07-12 Sat, 10:30:05 Sat\n",
            "2014-07-11 Fri, 10:30:05 Thu, 2014-07-12T10:30:05, 2014-07-12T10:30:05, 2014-07-12 Sat, 10:30:05 Sat\n"
        ),
    );

    t.sql_date_and_time_time_zone = Some(gmt_p02());
    t.assert_output(
        concat!(
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n",
            "<#setting locale='hu'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n"
        ),
        concat!(
            "2014-07-12 Sat, 12:30:05 Thu, 2014-07-12T10:30:05 Sat, 2014-07-12T10:30:05 Sat, 2014-07-12 Sat, 10:30:05 Sat\n",
            "2014-07-12 Szo, 12:30:05 Cs, 2014-07-12T10:30:05 Szo, 2014-07-12T10:30:05 Szo, 2014-07-12 Szo, 10:30:05 Szo\n"
        ),
    );
    t.assert_output(
        concat!(
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n",
            "<#setting date_format='yyyy-MM-dd'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n"
        ),
        concat!(
            "2014-07-12 Sat, 12:30:05 Thu, 2014-07-12T10:30:05 Sat, 2014-07-12T10:30:05 Sat, 2014-07-12 Sat, 10:30:05 Sat\n",
            "2014-07-12, 12:30:05 Thu, 2014-07-12T10:30:05 Sat, 2014-07-12T10:30:05 Sat, 2014-07-12, 10:30:05 Sat\n"
        ),
    );
    t.assert_output(
        concat!(
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n",
            "<#setting time_format='HH:mm:ss'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n"
        ),
        concat!(
            "2014-07-12 Sat, 12:30:05 Thu, 2014-07-12T10:30:05 Sat, 2014-07-12T10:30:05 Sat, 2014-07-12 Sat, 10:30:05 Sat\n",
            "2014-07-12 Sat, 12:30:05, 2014-07-12T10:30:05 Sat, 2014-07-12T10:30:05 Sat, 2014-07-12 Sat, 10:30:05\n"
        ),
    );
    t.assert_output(
        concat!(
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n",
            "<#setting datetime_format='yyyy-MM-dd\\'T\\'HH:mm:ss'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}, ${javaDate?date}, ${javaDate?time}\n"
        ),
        concat!(
            "2014-07-12 Sat, 12:30:05 Thu, 2014-07-12T10:30:05 Sat, 2014-07-12T10:30:05 Sat, 2014-07-12 Sat, 10:30:05 Sat\n",
            "2014-07-12 Sat, 12:30:05 Thu, 2014-07-12T10:30:05, 2014-07-12T10:30:05, 2014-07-12 Sat, 10:30:05 Sat\n"
        ),
    );
}

#[test]
fn test_date_and_time_built_ins_has_no_effect() {
    let mut t = t();
    t.time_zone = Some(utc());
    t.sql_date_and_time_time_zone = Some(gmt_p02());
    t.assert_output(
        concat!(
            "${javaDayErrorDate?date} ${javaDayErrorDate?time} ${sqlTimestamp?date} ${sqlTimestamp?time} ",
            "${sqlDate?date} ${sqlTime?time}\n",
            "<#setting time_zone='GMT+02'>\n",
            "${javaDayErrorDate?date} ${javaDayErrorDate?time} ${sqlTimestamp?date} ${sqlTimestamp?time} ",
            "${sqlDate?date} ${sqlTime?time}\n",
            "<#setting time_zone='GMT-11'>\n",
            "${javaDayErrorDate?date} ${javaDayErrorDate?time} ${sqlTimestamp?date} ${sqlTimestamp?time} ",
            "${sqlDate?date} ${sqlTime?time}\n"
        ),
        concat!(
            "2014-07-11 22:00:00 2014-07-12 10:30:05 2014-07-12 12:30:05\n",
            "2014-07-12 00:00:00 2014-07-12 12:30:05 2014-07-12 12:30:05\n",
            "2014-07-11 11:00:00 2014-07-11 23:30:05 2014-07-12 12:30:05\n"
        ),
    );
}

#[test]
fn test_change_setting_in_template() {
    let mut t = t();
    t.time_zone = Some(utc());

    assert!(t.sql_date_and_time_time_zone.is_none());

    t.assert_output(
        concat!(
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}\n",
            "<#setting sql_date_and_time_time_zone='GMT+02'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}\n",
            "<#setting sql_date_and_time_time_zone='null'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}\n",
            "<#setting time_zone='GMT+03'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}\n",
            "<#setting sql_date_and_time_time_zone='GMT+02'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}\n",
            "<#setting sql_date_and_time_time_zone='GMT-11'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}\n",
            "<#setting date_format='xs fz'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}\n",
            "<#setting time_format='xs fz'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}\n",
            "<#setting datetime_format='iso m'>\n",
            "${sqlDate}, ${sqlTime}, ${sqlTimestamp}, ${javaDate?datetime}\n"
        ),
        concat!(
            "2014-07-11, 10:30:05, 2014-07-12T10:30:05, 2014-07-12T10:30:05\n",
            "2014-07-12, 12:30:05, 2014-07-12T10:30:05, 2014-07-12T10:30:05\n",
            "2014-07-11, 10:30:05, 2014-07-12T10:30:05, 2014-07-12T10:30:05\n",
            "2014-07-12, 13:30:05, 2014-07-12T13:30:05, 2014-07-12T13:30:05\n",
            "2014-07-12, 12:30:05, 2014-07-12T13:30:05, 2014-07-12T13:30:05\n",
            "2014-07-11, 23:30:05, 2014-07-12T13:30:05, 2014-07-12T13:30:05\n",
            "2014-07-11-11:00, 23:30:05, 2014-07-12T13:30:05, 2014-07-12T13:30:05\n",
            "2014-07-11-11:00, 23:30:05-11:00, 2014-07-12T13:30:05, 2014-07-12T13:30:05\n",
            "2014-07-11-11:00, 23:30:05-11:00, 2014-07-12T13:30+03:00, 2014-07-12T13:30+03:00\n"
        ),
    );
}

#[test]
fn test_format_utc_flag_has_no_effect() {
    let mut t = t();
    t.sql_date_and_time_time_zone = Some(gmt_p02());
    t.time_zone = Some(TimeZone::get("GMT-01"));

    t.assert_output(
        concat!(
            "<#setting date_format='xs fz'><#setting time_format='xs fz'>\n",
            "${sqlDate}, ${sqlTime}, ${javaDate?time}\n",
            "<#setting date_format='xs fz u'><#setting time_format='xs fz u'>\n",
            "${sqlDate}, ${sqlTime}, ${javaDate?time}\n",
            "<#setting sql_date_and_time_time_zone='GMT+03'>\n",
            "${sqlDate}, ${sqlTime}, ${javaDate?time}\n",
            "<#setting sql_date_and_time_time_zone='null'>\n",
            "${sqlDate}, ${sqlTime}, ${javaDate?time}\n",
            "<#setting date_format='xs fz'><#setting time_format='xs fz'>\n",
            "${sqlDate}, ${sqlTime}, ${javaDate?time}\n",
            "<#setting date_format='xs fz fu'><#setting time_format='xs fz fu'>\n",
            "${sqlDate}, ${sqlTime}, ${javaDate?time}\n"
        ),
        concat!(
            "2014-07-12+02:00, 12:30:05+02:00, 09:30:05-01:00\n",
            "2014-07-12+02:00, 12:30:05+02:00, 10:30:05Z\n",
            "2014-07-12+03:00, 13:30:05+03:00, 10:30:05Z\n",
            "2014-07-11-01:00, 09:30:05-01:00, 10:30:05Z\n",
            "2014-07-11-01:00, 09:30:05-01:00, 09:30:05-01:00\n",
            "2014-07-11Z, 10:30:05Z, 10:30:05Z\n"
        ),
    );
}
