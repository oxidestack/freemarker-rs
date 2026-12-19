//! `freemarker.core.NumberFormatTest` (`test/core/NumberFormatTest.java`): number formats at incompatible_improvements
//! 2.3.24 in the en_US locale (the class's `@Before setup()`), the `@` escaping of format strings across
//! incompatible_improvements, and `?c`/`computer` on infinities and NaN.
//!
//! Ported 3 of 18 upstream methods; 3 pass. The setup's `custom_number_formats` (`hex`, `loc`, `base`, `printfG`,
//! the test's own Java `TemplateNumberFormatFactory` classes) is not set: freemarker-rs has no custom number formats
//! (a Java extension point Keycloak doesn't use; inventory §4, java-config). Left out for that reason:
//! `testStringBI`,
//! `testSetting`, `testSetting2`, `testUnformattableNumber`, `testLocaleSensitive`, `testLocaleSensitive2`,
//! `testCustomParameterized`, `testCustomWithFallback`, `testEnvironmentGetters` (also `Environment` Java API),
//! `testStringBIDoesSnapshot`, `testAlieses`, `testAlieses2` (`AliasTemplateNumberFormatFactory`,
//! `TemplateConfiguration`), `testMarkupFormat`, `testPrintG`; and `testNullInModel`, whose Java
//! `TemplateNumberModel` returns `null` (freemarker-rs's `NumberModel` can't).
//!
//! Ported in part:
//! - `testUnknownCustomFormat`: the messages; the cause's class (`UndefinedCustomFormatException`) is a Java exception
//!   chain freemarker-rs's errors don't carry.
//! - `testIcIAndEscaping`: the half after `setCustomNumberFormats(emptyMap())`; the first half formats with `@hex`.
//! - `testCFormatOfSpecialNumbers`: the three template assertions at each incompatible_improvements; the fourth,
//!   on the deprecated `Environment.getCNumberFormat()` (a `java.text.NumberFormat`), is Java API.
//!
//! One expected string differs from upstream: the human-audience NaN is JDK 21's `NaN`, not Java 8's `\u{FFFD}`
//! (see [`US_NAN_SYMBOL`]).

use freemarker::beans::{JavaValue, wrap};
use freemarker::number::Number;

use crate::template_test::{TemplateTest, V_2_3_20, V_2_3_21, V_2_3_23, V_2_3_24, V_2_3_30, V_2_3_31, V_2_3_32};

/// `DecimalFormatSymbols(Locale.US).getNaN()`. Upstream expects `"\u{FFFD}"`, the Java 8 (COMPAT) locale data its
/// suite was written on; Keycloak's JDK 21 (CLDR) has `"NaN"`, as the oracle shows (freemarker-rs render vector
/// `locales/upstream-number-format`, and `docs/upstream-tests.md`'s `number-format` row).
const US_NAN_SYMBOL: &str = "NaN";

/// `@Before setup()` without the custom number formats.
fn t() -> TemplateTest {
    let mut t = TemplateTest::new(V_2_3_24);
    t.locale = Some(freemarker::engine::numfmt::default_locale());
    t
}

#[test]
fn test_unknown_custom_format() {
    let mut t = t();
    {
        t.number_format = Some("@noSuchFormat".into());
        t.assert_error_contains("${1}", &["\"@noSuchFormat\"", "\"noSuchFormat\""]);
        // assertThat(exc.getCause(), instanceOf(UndefinedCustomFormatException.class)): left out.
    }
    {
        t.number_format = Some("number".into());
        t.assert_error_contains("${1?string('@noSuchFormat2')}", &["\"@noSuchFormat2\"", "\"noSuchFormat2\""]);
        // assertThat(exc.getCause(), instanceOf(UndefinedCustomFormatException.class)): left out.
    }
}

#[test]
fn test_ic_i_and_escaping() {
    let mut t = t();
    // testIcIAndEscapingWhenCustFormsAccepted(cfg) at 2.3.24 and 2.3.23: needs the custom "hex" format.
    t.incompatible_improvements = V_2_3_23;
    // setCustomNumberFormats(emptyMap()): freemarker-rs has none anyway.
    t.number_format = Some("@hex".into());
    t.assert_output("${10}", "@hex10");
    t.number_format = Some("'@'0".into());
    t.assert_output("${10}", "@10");
    t.number_format = Some("@@0".into());
    t.assert_output("${10}", "@@10");

    t.incompatible_improvements = V_2_3_24;
    t.number_format = Some("@hex".into());
    t.assert_error_contains("${10}", &["custom", "\"hex\""]);
    t.number_format = Some("'@'0".into());
    t.assert_output("${10}", "@10");
    t.number_format = Some("@@0".into());
    t.assert_output("${10}", "@@10");
}

#[test]
fn test_c_format_of_special_numbers() {
    let mut t = t();
    let num = |d: f64| wrap(JavaValue::Number(Number::Double(d))).unwrap().unwrap();
    t.add_to_data_model("pInf", num(f64::INFINITY));
    t.add_to_data_model("nInf", num(f64::NEG_INFINITY));
    t.add_to_data_model("nan", num(f64::NAN));

    for ici in [V_2_3_20, V_2_3_21, V_2_3_30, V_2_3_31, V_2_3_32] {
        t.incompatible_improvements = ici;

        let c_built_in_broken = ici < V_2_3_21;
        let c_number_format_broken = ici < V_2_3_31;

        let human_audience_output = format!("\u{221e} -\u{221e} {US_NAN_SYMBOL}");
        let computer_audience_output = if ici < V_2_3_32 { "INF -INF NaN" } else { "Infinity -Infinity NaN" };

        t.assert_output(
            "${pInf?c} ${nInf?c} ${nan?c}",
            if c_built_in_broken { &human_audience_output } else { computer_audience_output },
        );
        t.assert_output(
            "<#setting numberFormat='computer'>${pInf} ${nInf} ${nan}",
            if c_number_format_broken { &human_audience_output } else { computer_audience_output },
        );
        t.assert_output("${pInf} ${nInf} ${nan}", &human_audience_output);
        // env.getCNumberFormat() (deprecated Java API): left out.
    }
}
