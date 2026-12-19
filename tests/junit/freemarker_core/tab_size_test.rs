//! `freemarker.core.TabSizeTest` (`test/core/TabSizeTest.java`): parse error column numbers with tabs expanded to
//! `tab_size`, in templates, `?eval`, `?interpret` and string literal interpolations, at incompatible_improvements
//! 2.3.22 (not gating any of it).
//!
//! Ported 4 of 4 upstream methods; 4 pass.
//! `setTabSize(n)` mid-test assigns [`TemplateTest::tab_size`]. The inventory had the `setTabSize(1/4/16)` halves out
//! (java-config); freemarker-rs parses with a `tab_size`, so every assertion is ported.

use crate::template_test::{TemplateTest, V_2_3_22};

fn t() -> TemplateTest {
    TemplateTest::new(V_2_3_22)
}

#[test]
fn test_basics() {
    let mut t = t();
    assert_error_column_number(&mut t, 3, "${*}");
    assert_error_column_number(&mut t, 8 + 3, "\t${*}");
    assert_error_column_number(&mut t, 16 + 3, "\t\t${*}");
    assert_error_column_number(&mut t, 16 + 3, "  \t  \t${*}");

    t.tab_size = 1;
    assert_error_column_number(&mut t, 3, "${*}");
    assert_error_column_number(&mut t, 1 + 3, "\t${*}");
    assert_error_column_number(&mut t, 2 + 3, "\t\t${*}");
    assert_error_column_number(&mut t, 6 + 3, "  \t  \t${*}");
}

#[test]
fn test_eval_bi() {
    let mut t = t();
    t.assert_error_contains("${r'\t~'?eval}", &["column 9"]);
    t.tab_size = 4;
    t.assert_error_contains("${r'\t~'?eval}", &["column 5"]);
}

#[test]
fn test_interpret_bi() {
    let mut t = t();
    t.assert_error_contains("<@'\\t$\\{*}'?interpret />", &["column 11"]);
    t.tab_size = 4;
    t.assert_error_contains("<@'\\t$\\{*}'?interpret />", &["column 7"]);
}

#[test]
fn test_string_literal_interpolation() {
    let mut t = t();
    assert_error_column_number(&mut t, 6, "${'${*}'}");
    assert_error_column_number(&mut t, 9, "${'${\t*}'}");
    t.tab_size = 16;
    assert_error_column_number(&mut t, 17, "${'${\t*}'}");
}

/// The `ParseException`'s column, of the template got by name (`getTemplate("t")`) and of `new Template(null, ...)`.
#[track_caller]
fn assert_error_column_number(t: &mut TemplateTest, expected_column: i32, template_source: &str) {
    t.add_template("t", template_source);
    let e = t.assert_error_contains_for_named("t", &[]);
    assert_eq!(e.class, "freemarker.core.ParseException", "{}", e.message);
    assert_eq!(e.position.map(|p| p.column), Some(expected_column), "{template_source:?}");

    let e = t.get_output(template_source).expect_err("fail()");
    assert_eq!(e.class, "freemarker.core.ParseException", "{}", e.message);
    assert_eq!(e.position.map(|p| p.column), Some(expected_column), "{template_source:?}");
}
