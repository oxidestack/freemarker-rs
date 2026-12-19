//! `freemarker.core.ExtendedDecimalFormatTest` (`test/core/ExtendedDecimalFormatTest.java`):
//! `ExtendedDecimalFormatParser` ([`extended_decimal_format`]) against java-compat-rs's `java.text.DecimalFormat`,
//! its `;;` parameters and their errors, and the extended syntax in `number_format` and `?string(...)`.
//!
//! Ported 6 of 6 upstream methods; 6 pass.

use freemarker::engine::numfmt::{extended_decimal_format, jdk21};
use java_compat::lang::JValue;
use java_compat::text::{DecimalFormat, DecimalFormatSymbols, Locale};

use crate::template_test::TemplateTest;

/// `Locale.US`.
fn loc() -> Locale {
    jdk21(Locale::us())
}

fn germany() -> Locale {
    jdk21(Locale::new("de", "DE", ""))
}

fn france() -> Locale {
    jdk21(Locale::new("fr", "FR", ""))
}

/// `DecimalFormatSymbols.getInstance(LOC)`.
fn syms() -> DecimalFormatSymbols {
    DecimalFormatSymbols::new(&loc())
}

/// `new DecimalFormat(fStr, SYMS)`.
fn decimal_format(f_str: &str) -> DecimalFormat {
    DecimalFormat::new(f_str, &syms()).unwrap_or_else(|e| panic!("{f_str:?}: {e:?}"))
}

/// `ExtendedDecimalFormatParser.parse(fStr, LOC)`, expected to succeed.
fn parse(f_str: &str) -> DecimalFormat {
    parse_in(f_str, &loc())
}

fn parse_in(f_str: &str, locale: &Locale) -> DecimalFormat {
    extended_decimal_format(f_str, locale).unwrap_or_else(|e| panic!("{f_str:?}: {e}"))
}

/// `ExtendedDecimalFormatParser.parse(fStr, LOC)`, expected to throw; the message.
#[track_caller]
fn parse_err(f_str: &str) -> String {
    match extended_decimal_format(f_str, &loc()) {
        Ok(_) => panic!("{f_str:?} parsed"),
        Err(m) => m,
    }
}

/// A Java `Number` argument as autoboxing makes it.
trait Num {
    fn jvalue(&self) -> JValue;
}
impl Num for i32 {
    fn jvalue(&self) -> JValue {
        JValue::Int(*self)
    }
}
impl Num for f64 {
    fn jvalue(&self) -> JValue {
        JValue::Double(*self)
    }
}

#[test]
fn test_non_extended() {
    for f_str in [
        "0.00",
        "0.###",
        "#,#0.###",
        "#0.####",
        "0.0;m",
        "0.0;",
        "0'x'",
        "0'x';'m'",
        "0';'",
        "0';';m",
        "0';';'#'m';'",
        "0';;'",
        "",
    ] {
        assert_formats_equivalent(&decimal_format(f_str), &parse(f_str));
    }

    assert!(DecimalFormat::new(";", &syms()).is_err());

    // Upstream doesn't fail() if this parses.
    let _ = extended_decimal_format(";", &loc());
}

#[test]
fn test_non_extended2() {
    assert_formats_equivalent(&decimal_format("0.0"), &parse("0.0;"));
    assert_formats_equivalent(&decimal_format("0.0"), &parse("0.0;;"));
    assert_formats_equivalent(&decimal_format("0.0;m"), &parse("0.0;m;"));
    assert_formats_equivalent(&decimal_format(""), &parse(";;"));
    assert_formats_equivalent(&decimal_format("0'x'"), &parse("0'x';;"));
    assert_formats_equivalent(&decimal_format("0'x';'m'"), &parse("0'x';'m';"));
    assert_formats_equivalent(&decimal_format("0';'"), &parse("0';';;"));
    assert_formats_equivalent(&decimal_format("0';';m"), &parse("0';';m;"));
    assert_formats_equivalent(&decimal_format("0';';'#'m';'"), &parse("0';';'#'m';';"));
    assert_formats_equivalent(&decimal_format("0';;'"), &parse("0';;';;"));

    assert!(DecimalFormat::new(";m", &syms()).is_err());
    assert!(DecimalFormat::new("; ;", &syms()).is_err());
    parse_err("; ;");
    parse_err(";m");
    parse_err(";m;");
}

#[test]
fn test_extended_params_parsing() {
    for fs in [
        "00.##;; decimalSeparator='D'",
        "00.##;;decimalSeparator=D",
        "00.##;;  decimalSeparator  =  D ",
        "00.##;; decimalSeparator = 'D' ",
    ] {
        assert_formatted(fs, &[(&1.125, "01D12")]);
    }
    for fs in [
        ",#0.0;; decimalSeparator=D, groupingSeparator=_",
        ",#0.0;;decimalSeparator=D,groupingSeparator=_",
        ",#0.0;; decimalSeparator = D , groupingSeparator = _ ",
        ",#0.0;; decimalSeparator='D', groupingSeparator='_'",
    ] {
        assert_formatted(fs, &[(&12345, "1_23_45D0")]);
    }

    assert_formatted("0.0;;infinity=infinity", &[(&f64::INFINITY, "infinity")]);
    assert_formatted("0.0;;infinity='infinity'", &[(&f64::INFINITY, "infinity")]);
    assert_formatted("0.0;;infinity=\"infinity\"", &[(&f64::INFINITY, "infinity")]);
    assert_formatted("0.0;;infinity=''", &[(&f64::INFINITY, "")]);
    assert_formatted("0.0;;infinity=\"\"", &[(&f64::INFINITY, "")]);
    assert_formatted("0.0;;infinity='x''y'", &[(&f64::INFINITY, "x'y")]);
    assert_formatted("0.0;;infinity=\"x'y\"", &[(&f64::INFINITY, "x'y")]);
    assert_formatted("0.0;;infinity='x\"\"y'", &[(&f64::INFINITY, "x\"\"y")]);
    assert_formatted("0.0;;infinity=\"x''y\"", &[(&f64::INFINITY, "x''y")]);
    assert_formatted("0.0;;decimalSeparator=''''", &[(&1, "1'0")]);
    assert_formatted("0.0;;decimalSeparator=\"'\"", &[(&1, "1'0")]);
    assert_formatted("0.0;;decimalSeparator='\"'", &[(&1, "1\"0")]);
    assert_formatted("0.0;;decimalSeparator=\"\"\"\"", &[(&1, "1\"0")]);

    let m = parse_err(";;decimalSeparator=D,");
    assert!(m.to_lowercase().contains("expected a(n) name") && m.contains(" end of "), "{m}");

    let m = parse_err(";;foo=D,");
    assert!(m.contains("\"foo\"") && m.contains("name"), "{m}");

    let m = parse_err(";;decimalSeparator='D");
    assert!(m.contains("quotation") && m.contains("closed"), "{m}");

    let m = parse_err(";;decimalSeparator=\"D");
    assert!(m.contains("quotation") && m.contains("closed"), "{m}");

    let m = parse_err(";;decimalSeparator='D'groupingSeparator=G");
    assert!(m.contains("separator") && m.contains("whitespace") && m.contains("comma"), "{m}");

    let m = parse_err(";;decimalSeparator=., groupingSeparator=G");
    assert!(m.to_lowercase().contains("expected a(n) value") && m.contains("., gr[...]"), "{m}");

    let m = parse_err("0.0;;decimalSeparator=''");
    assert!(m.to_lowercase().contains("\"decimalseparator\"") && m.contains("exactly 1 char"), "{m}");

    let m = parse_err("0.0;;multipier=ten");
    assert!(m.contains("\"multipier\"") && m.contains("\"ten\"") && m.contains("integer"), "{m}");
}

#[test]
fn test_extended_params_effect() {
    let cases = |xs: [&'static str; 9]| -> Vec<(&'static dyn Num, &'static str)> {
        let ns: [&'static dyn Num; 9] = [&1.5, &2.5, &3.5, &1.4, &1.6, &-1.4, &-1.5, &-2.5, &-1.6];
        ns.into_iter().zip(xs).collect()
    };
    assert_formatted("0", &cases(["2", "2", "4", "1", "2", "-1", "-2", "-2", "-2"]));
    assert_formatted("0;; roundingMode=halfEven", &cases(["2", "2", "4", "1", "2", "-1", "-2", "-2", "-2"]));
    assert_formatted("0;; roundingMode=halfUp", &cases(["2", "3", "4", "1", "2", "-1", "-2", "-3", "-2"]));
    assert_formatted("0;; roundingMode=halfDown", &cases(["1", "2", "3", "1", "2", "-1", "-1", "-2", "-2"]));
    assert_formatted("0;; roundingMode=floor", &cases(["1", "2", "3", "1", "1", "-2", "-2", "-3", "-2"]));
    assert_formatted("0;; roundingMode=ceiling", &cases(["2", "3", "4", "2", "2", "-1", "-1", "-2", "-1"]));
    assert_formatted("0;; roundingMode=up", &cases(["2", "3", "4", "2", "2", "-2", "-2", "-3", "-2"]));
    assert_formatted("0;; roundingMode=down", &cases(["1", "2", "3", "1", "1", "-1", "-1", "-2", "-1"]));
    assert_formatted("0;; roundingMode=unnecessary", &[(&2, "2")]);
    // ArithmeticException
    assert!(parse("0;; roundingMode=unnecessary").format(&2.5.jvalue()).is_err());

    assert_formatted("0.##;; multipier=100", &[(&12.345, "1234.5")]);
    assert_formatted("0.##;; multipier=1000", &[(&12.345, "12345")]);
    assert_formatted("0.##;; multiplier=100", &[(&12.345, "1234.5")]);
    assert_formatted("0.##;; multiplier=1000", &[(&12.345, "12345")]);

    assert_formatted(",##0.##;; groupingSeparator=_ decimalSeparator=D", &[(&12345.1, "12_345D1"), (&1, "1")]);

    assert_formatted("0.##E0;; exponentSeparator='*10^'", &[(&12345.1, "1.23*10^4")]);

    assert_formatted("0.##;; minusSign=m", &[(&-1, "m1"), (&1, "1")]);

    assert_formatted("0.##;; infinity=foo", &[(&f64::INFINITY, "foo"), (&f64::NEG_INFINITY, "-foo")]);

    assert_formatted("0.##;; nan=foo", &[(&f64::NAN, "foo")]);

    assert_formatted("0%;; percent='c'", &[(&0.75, "75c")]);

    assert_formatted("0\u{2030};; perMill='m'", &[(&0.75, "750m")]);

    assert_formatted("0.00;; zeroDigit='@'", &[(&10.5, "A@.E@")]);

    assert_formatted("0;; currencyCode=USD", &[(&10, "10")]);
    assert_formatted("0 \u{00A4};; currencyCode=USD", &[(&10, "10 $")]);
    assert_formatted("0 \u{00A4}\u{00A4};; currencyCode=USD", &[(&10, "10 USD")]);
    assert_formatted_in(&germany(), "0 \u{00A4};; currencyCode=EUR", &[(&10, "10 \u{20AC}")]);
    assert_formatted_in(&germany(), "0 \u{00A4}\u{00A4};; currencyCode=EUR", &[(&10, "10 EUR")]);
    // try { assertFormatted(...) } catch (ParseException e) { ... }: either formats or names ISO 4217.
    match extended_decimal_format("0;; currencyCode=USDX", &loc()) {
        Ok(df) => assert_eq!("10", df.format(&10.jvalue()).unwrap()),
        Err(m) => assert!(m.contains("ISO 4217"), "{m}"),
    }

    assert_formatted("0 \u{00A4};; currencyCode=USD currencySymbol=bucks", &[(&10, "10 bucks")]);
    // Order doesn't mater:
    assert_formatted("0 \u{00A4};; currencySymbol=bucks currencyCode=USD", &[(&10, "10 bucks")]);
    // International symbol isn't affected:
    assert_formatted("0 \u{00A4}\u{00A4};; currencyCode=USD currencySymbol=bucks", &[(&10, "10 USD")]);

    assert_formatted("0.0 \u{00A4};; monetaryDecimalSeparator=m", &[(&10.5, "10m5 $")]);
    assert_formatted("0.0 kg;; monetaryDecimalSeparator=m", &[(&10.5, "10.5 kg")]);
    assert_formatted("0.0 \u{00A4};; decimalSeparator=d", &[(&10.5, "10.5 $")]);
    assert_formatted("0.0 kg;; decimalSeparator=d", &[(&10.5, "10d5 kg")]);
    assert_formatted("0.0 \u{00A4};; monetaryDecimalSeparator=m decimalSeparator=d", &[(&10.5, "10m5 $")]);
    assert_formatted("0.0 kg;; monetaryDecimalSeparator=m decimalSeparator=d", &[(&10.5, "10d5 kg")]);
}

#[test]
fn test_locale() {
    assert_eq!("1000.0", parse_in("0.0", &loc()).format(&1000.jvalue()).unwrap());
    assert_eq!("1000,0", parse_in("0.0", &france()).format(&1000.jvalue()).unwrap());
    assert_eq!("1_000.0", parse_in(",000.0;;groupingSeparator=_", &loc()).format(&1000.jvalue()).unwrap());
    assert_eq!("1_000,0", parse_in(",000.0;;groupingSeparator=_", &france()).format(&1000.jvalue()).unwrap());
}

#[test]
fn test_templates() {
    let mut t = TemplateTest::default();
    t.locale = Some(loc());
    t.number_format = Some(",000.#".into());
    t.assert_output("${1000.15} ${1000.25}", "1,000.2 1,000.2");
    t.number_format = Some(",000.#;; roundingMode=halfUp groupingSeparator=_".into());
    t.assert_output("${1000.15} ${1000.25}", "1_000.2 1_000.3");
    t.locale = Some(germany());
    t.assert_output("${1000.15} ${1000.25}", "1_000,2 1_000,3");
    t.locale = Some(loc());
    t.assert_output(
        concat!(
            "${1000.15}; ",
            "${1000.15?string(',##.#;;groupingSeparator=\" \"')}; ",
            "<#setting locale='de_DE'>${1000.15}; ",
            "<#setting numberFormat='0.0;;roundingMode=down'>${1000.15}"
        ),
        "1_000.2; 10 00.2; 1_000,2; 1000,1",
    );
    t.assert_error_contains_class(
        "${1?string('#E')}",
        "freemarker.template.TemplateException",
        &["\"#E\"", "format string", "exponential"],
    );
    t.assert_error_contains_class(
        "<#setting numberFormat='#E'>${1}",
        "freemarker.template.TemplateException",
        &["\"#E\"", "format string", "exponential"],
    );
    t.assert_error_contains_class(
        "<#setting numberFormat=';;foo=bar'>${1}",
        "freemarker.template.TemplateException",
        &["\"foo\"", "supported"],
    );
    t.assert_error_contains_class(
        "<#setting numberFormat='0;;roundingMode=unnecessary'>${1.5}",
        "freemarker.template.TemplateException",
        &["can't format", "1.5", "UNNECESSARY"],
    );
}

#[track_caller]
fn assert_formatted(format_string: &str, number_and_expected_output: &[(&dyn Num, &str)]) {
    assert_formatted_in(&loc(), format_string, number_and_expected_output);
}

#[track_caller]
fn assert_formatted_in(loc: &Locale, format_string: &str, number_and_expected_output: &[(&dyn Num, &str)]) {
    let df = parse_in(format_string, loc);
    for (num, expected) in number_and_expected_output {
        let v = num.jvalue();
        assert_eq!(
            *expected,
            df.format(&v).unwrap_or_else(|e| panic!("{format_string:?} {v:?}: {e:?}")),
            "{format_string:?} {v:?}"
        );
    }
}

fn assert_formats_equivalent(df_expected: &DecimalFormat, df_actual: &DecimalFormat) {
    for signum in [1, -1] {
        // `signum * 0` is an int multiplication, so 0.0 for both signs (never -0.0).
        let _ = signum;
        assert_formats_equivalent_for(df_expected, df_actual, 0.0);
        for n in [0.5, 0.25, 0.125] {
            assert_formats_equivalent_for(df_expected, df_actual, signum as f64 * n);
        }
        for n in [1, 10, 100, 1000, 10000, 100000] {
            assert_formats_equivalent_for(df_expected, df_actual, (signum * n) as f64);
        }
    }
}

fn assert_formats_equivalent_for(df_expected: &DecimalFormat, df_actual: &DecimalFormat, n: f64) {
    let v = JValue::Double(n);
    assert_eq!(df_expected.format(&v).unwrap(), df_actual.format(&v).unwrap());
}
