//! `freemarker.core.DateFormatTest` (`test/core/DateFormatTest.java`): date format strings at incompatible_improvements
//! 2.3.24 in en_US and `GMT+01:00` (the class's `@Before setup()`): malformed and unknown formats, the `@` escaping of
//! format strings across incompatible_improvements, and formatting a date of unknown type.
//!
//! Ported 5 of 14 upstream methods (2 whole, 3 in part); 5 pass. The setup's `custom_date_formats` (`epoch`, `loc`,
//! `div`, `appMeta`, `htmlIso`, the test's own Java `TemplateDateFormatFactory` classes) is not set: freemarker-rs has
//! no custom date formats (a Java extension point Keycloak doesn't use; keycloak-rs
//! `docs/upstream-tests.md` §4, java-config). Left out for that reason: `testCustomFormat`,
//! `testLocaleChange`, `testTimeZoneChange` (its every assertion mixes in `@loc`), `testCustomParameterized`,
//! `testAlieses`, `testAlieses2` (also `AliasTemplateDateFormatFactory`, `TemplateConfiguration`),
//! `testZeroArgDateBI` (parses with `@epoch`), `testAppMetaRoundtrip`; and `testNullInModel`, whose Java
//! `TemplateDateModel` returns `null` (freemarker-rs's `DateModel` can't). The setup's
//! `sql_date_and_time_time_zone` (UTC) is set although no ported assertion formats a `java.sql` value.
//!
//! Ported in part:
//! - `testUnknownCustomFormat`: the messages; the cause's class (`UndefinedCustomFormatException`) is a Java exception
//!   chain freemarker-rs's errors don't carry.
//! - `testIcIAndEscaping`: the half after `setCustomDateFormats(emptyMap())`; the first half
//!   (`testIcIAndEscapingWhenCustFormsAreAccepted`) formats with `@epoch`.
//! - `testEnvironmentGetters`: the closing `assertErrorContains` calls; the rest is `Environment` Java API
//!   (`getTemplateDateFormat` overloads, the format cache's object identity).

use freemarker::model::{DateClass, DateType, SimpleDate};
use java_compat::text::Locale;
use java_compat::util::TimeZone;

use crate::template_test::{TemplateTest, V_2_3_23, V_2_3_24};

/// 2015-09-06T12:00:00Z
const T: i64 = 1441540800000;

/// `TM`: `new SimpleDate(new Date(T), TemplateDateModel.DATETIME)`.
fn tm() -> freemarker::model::Model {
    SimpleDate::model(T, DateType::DateTime)
}

/// `@Before setup()` without the custom date formats.
fn t() -> TemplateTest {
    let mut t = TemplateTest::new(V_2_3_24);
    t.locale = Some(Locale::us());
    t.time_zone = Some(TimeZone::get("GMT+01:00"));
    t.sql_date_and_time_time_zone = Some(TimeZone::get("UTC"));
    t
}

#[test]
fn test_wrong_format_strings() {
    let mut t = t();
    t.datetime_format = Some("x1".into());
    t.assert_error_contains("${.now}", &["\"x1\"", "'x'"]);
    t.assert_error_contains("${.now?string}", &["\"x1\"", "'x'"]);
    t.datetime_format = Some("short".into());
    t.assert_error_contains("${.now?string('x2')}", &["\"x2\"", "'x'"]);
}

#[test]
fn test_unknown_custom_format() {
    let mut t = t();
    {
        t.datetime_format = Some("@noSuchFormat".into());
        t.assert_error_contains("${.now}", &["\"@noSuchFormat\"", "\"noSuchFormat\"", "\"datetime_format\""]);
        // assertThat(exc.getCause(), instanceOf(UndefinedCustomFormatException.class)): left out.
    }
    {
        t.date_format = Some("@noSuchFormatD".into());
        t.assert_error_contains("${.now?date}", &["\"@noSuchFormatD\"", "\"noSuchFormatD\"", "\"date_format\""]);
    }
    {
        t.time_format = Some("@noSuchFormatT".into());
        t.assert_error_contains("${.now?time}", &["\"@noSuchFormatT\"", "\"noSuchFormatT\"", "\"time_format\""]);
    }

    {
        t.datetime_format = Some("".into());
        t.assert_error_contains("${.now?string('@noSuchFormat2')}", &["\"@noSuchFormat2\"", "\"noSuchFormat2\""]);
        // assertThat(exc.getCause(), instanceOf(UndefinedCustomFormatException.class)): left out.
    }
}

#[test]
fn test_ic_i_and_escaping() {
    let mut t = t();
    t.add_to_data_model("d", SimpleDate::model(12345678, DateType::DateTime));

    // testIcIAndEscapingWhenCustFormsAreAccepted(cfg) at 2.3.24 and 2.3.23: needs the custom "epoch" format.

    t.incompatible_improvements = V_2_3_23;
    // cfg.setCustomDateFormats(Collections.emptyMap()): freemarker-rs has none.

    t.datetime_format = Some("@epoch".into());
    t.assert_error_contains("${d}", &["\"@epoch\""]);
    t.datetime_format = Some("'@'yyyy".into());
    t.assert_output("${d}", "@1970");
    t.datetime_format = Some("@@yyyy".into());
    t.assert_output("${d}", "@@1970");

    t.incompatible_improvements = V_2_3_24;
    t.datetime_format = Some("@epoch".into());
    t.assert_error_contains("${d}", &["custom", "\"epoch\""]);
    t.datetime_format = Some("'@'yyyy".into());
    t.assert_output("${d}", "@1970");
    t.datetime_format = Some("@@yyyy".into());
    t.assert_output("${d}", "@@1970");
}

#[test]
fn test_environment_getters() {
    let mut t = t();
    // The Environment.getTemplateDateFormat(...) assertions before these: Java API, left out.
    t.date_format = Some("yyyy.MM.dd. (Z)".into());
    t.time_format = Some("HH:mm".into());
    t.datetime_format = Some("yyyy.MM.dd. HH:mm".into());

    t.add_to_data_model("d", tm());
    t.assert_error_contains("${d?string('[wrong]')}", &["format string", "[wrong]"]);
    t.date_format = Some("[wrong d]".into());
    t.datetime_format = Some("[wrong dt]".into());
    t.time_format = Some("[wrong t]".into());
    t.assert_error_contains("${d?date}", &["\"date_format\"", "[wrong d]"]);
    t.assert_error_contains("${d?datetime}", &["\"datetime_format\"", "[wrong dt]"]);
    t.assert_error_contains("${d?time}", &["\"time_format\"", "[wrong t]"]);
}

#[test]
fn test_unknown_date_type() {
    let mut t = t();
    // new Date(T) as the object wrapper wraps it: a date of unknown type.
    t.add_to_data_model("u", SimpleDate::wrap(T, DateClass::UtilDate));
    t.assert_error_contains("${u?string}", &["isn't known"]);
    t.assert_output("${u?string('yyyy')}", "2015");
    t.assert_output("<#assign s = u?string>${s('yyyy')}", "2015");
}
