//! `freemarker.core.TruncateBuiltInTest` (`test/core/TruncateBuiltInTest.java`): `?truncate` and its variants under
//! the HTML output format (the class's `createConfiguration()`), as in Keycloak's `*.ftl`.
//!
//! `getConfiguration().setTruncateBuiltinAlgorithm(...)` is [`TemplateTest::truncate_builtin_algorithm`].
//!
//! Ported 8 of 8 upstream methods; 8 pass.

use std::rc::Rc;

use freemarker::OutputFormat;
use freemarker::engine::truncate::DefaultTruncateBuiltinAlgorithm;
use freemarker::model::SimpleScalar;

use crate::template_test::TemplateTest;

const M_TERM_SRC: &str = "<span class=trunc>&hellips;</span>";

/// `createConfiguration()` with the output format set, then `setup()`.
fn t() -> TemplateTest {
    let mut t = TemplateTest::default();
    t.output_format = OutputFormat::Html;
    t.add_to_data_model("t", SimpleScalar::model("Some text for truncation testing."));
    t.add_to_data_model("u", SimpleScalar::model("CaNotBeBrokenAnywhere"));
    t.add_to_data_model("mTerm", Rc::new(OutputFormat::Html.from_markup(M_TERM_SRC)));
    t
}

#[test]
fn test_truncate() {
    let t = t();
    t.assert_output("${t?truncate(20)}", "Some text for [...]");
    t.assert_output("${t?truncate(20, '|')}", "Some text for |");
    t.assert_output("${t?truncate(20, '|', 7)}", "Some text |");

    t.assert_output("${u?truncate(20)}", "CaNotBeBrokenAn[...]");
    t.assert_output("${u?truncate(20, '|')}", "CaNotBeBrokenAnywhe|");
    t.assert_output("${u?truncate(20, '|', 3)}", "CaNotBeBrokenAnyw|");

    t.assert_output("${t?truncate(20)?isMarkupOutput?c}", "false");

    // Edge cases that are still allowed:
    t.assert_output("${t?truncate(0)}", "[...]");
    t.assert_output("${u?truncate(3, '', 0)}", "CaN");

    // Disallowed:
    t.assert_error_contains("${t?truncate(200, mTerm)}", &["#2", "string", "markup"]);
    t.assert_error_contains("${t?truncate(-1)}", &["#1", "negative"]);
    t.assert_error_contains("${t?truncate(200, 'x', -1)}", &["#3", "negative"]);
}

#[test]
fn test_truncate_m() {
    let t = t();
    t.assert_output("${t?truncateM(15)}", "Some text <span class='truncateTerminator'>[&#8230;]</span>"); // String arg allowed...
    t.assert_output("${t?truncate_m(15, mTerm)}", &format!("Some text for {M_TERM_SRC}"));
    t.assert_output("${t?truncateM(15, mTerm)}", &format!("Some text for {M_TERM_SRC}"));
    t.assert_output("${t?truncateM(15, mTerm, 3)}", &format!("Some text {M_TERM_SRC}"));

    t.assert_output("${u?truncateM(20, mTerm)}", &format!("CaNotBeBrokenAnywhe{M_TERM_SRC}"));
    t.assert_output("${u?truncateM(20, mTerm, 3)}", &format!("CaNotBeBrokenAnyw{M_TERM_SRC}"));

    t.assert_output("${t?truncateM(15, '|')}", "Some text for |"); // String arg allowed...
    t.assert_output("${t?truncateM(15, '|')?isMarkupOutput?c}", "false"); // ... and results in string.
    t.assert_output("${t?truncateM(15, mTerm)?isMarkupOutput?c}", "true");
}

#[test]
fn test_truncate_c() {
    let t = t();
    t.assert_output("${t?truncate_c(20)}", "Some text for t[...]");
    t.assert_output("${t?truncateC(20)}", "Some text for t[...]");
    t.assert_output("${t?truncateC(20, '|')}", "Some text for trunc|");
    t.assert_output("${t?truncateC(20, '|', 0)}", "Some text for trunca|");

    t.assert_error_contains("${t?truncateC(200, mTerm)}", &["#2", "string", "markup"]);

    t.assert_output("${t?truncateC(20)?isMarkupOutput?c}", "false");
}

#[test]
fn test_truncate_c_m() {
    let t = t();
    t.assert_output("${t?truncate_c_m(20, mTerm)}", &format!("Some text for trunc{M_TERM_SRC}"));
    t.assert_output("${t?truncateCM(20, mTerm, 3)}", &format!("Some text for tru{M_TERM_SRC}"));

    t.assert_output("${t?truncateCM(20)?isMarkupOutput?c}", "true");
    t.assert_output("${t?truncateCM(20, '|')?isMarkupOutput?c}", "false");
    t.assert_output("${t?truncateCM(20, mTerm)?isMarkupOutput?c}", "true");
}

#[test]
fn test_truncate_w() {
    let t = t();
    t.assert_output("${t?truncate_w(20)}", "Some text for [...]");
    t.assert_output("${t?truncateW(20)}", "Some text for [...]");
    t.assert_output("${u?truncateW(20)}", "[...]"); // Proof of no fallback to C

    t.assert_error_contains("${t?truncateW(200, mTerm)}", &["#2", "string", "markup"]);

    t.assert_output("${t?truncateW(20)?isMarkupOutput?c}", "false");
    t.assert_output("${t?truncateW(20, '|')?isMarkupOutput?c}", "false");
}

#[test]
fn test_truncate_w_m() {
    let t = t();
    t.assert_output("${t?truncate_w_m(15, mTerm)}", &format!("Some text for {M_TERM_SRC}"));
    t.assert_output("${t?truncateWM(15, mTerm)}", &format!("Some text for {M_TERM_SRC}"));
    t.assert_output("${t?truncateWM(15, mTerm, 3)}", &format!("Some text {M_TERM_SRC}"));

    t.assert_output("${u?truncateWM(20, mTerm)}", M_TERM_SRC); // Proof of no fallback to C

    t.assert_output("${t?truncateCM(20)?isMarkupOutput?c}", "true");
    t.assert_output("${t?truncateCM(20, '|')?isMarkupOutput?c}", "false");
    t.assert_output("${t?truncateCM(20, mTerm)?isMarkupOutput?c}", "true");
}

#[test]
fn test_setting_has_effect() {
    let mut t = t();
    t.assert_output("${t?truncate(20)}", "Some text for [...]");
    t.assert_output("${t?truncateC(20)}", "Some text for t[...]");
    t.truncate_builtin_algorithm = Some(DefaultTruncateBuiltinAlgorithm::unicode_instance());
    t.assert_output("${t?truncate(20)}", "Some text for [\u{2026}]");
    t.assert_output("${t?truncateC(20)}", "Some text for tru[\u{2026}]");
}

#[test]
fn test_different_markup_separator_setting() {
    let mut t = t();
    t.assert_output("${t?truncate(20)}", "Some text for [...]");
    t.assert_output("${t?truncateM(20)}", "Some text for <span class='truncateTerminator'>[&#8230;]</span>");
    t.truncate_builtin_algorithm =
        Some(DefaultTruncateBuiltinAlgorithm::new("|...", Some(OutputFormat::Html.from_markup(M_TERM_SRC)), true));
    t.assert_output("${t?truncate(20)}", "Some text for |...");
    t.assert_output("${t?truncateM(20)}", &format!("Some text for {M_TERM_SRC}"));
}
