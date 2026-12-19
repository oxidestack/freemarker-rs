//! `freemarker.core.NumberBiTest` (`test/core/NumberBiTest.java`): `?number` then `?c`, at incompatible_improvements
//! 2.3.21 (the class's `createConfiguration()`), so `?c` formats infinities and NaN with `LegacyCFormat`'s 2.3.21
//! prototype (`INF`, `NaN`).
//!
//! Ported 2 of 2 upstream methods; 2 pass.

use crate::template_test::{TemplateTest, V_2_3_21};

fn t() -> TemplateTest {
    TemplateTest::new(V_2_3_21)
}

#[track_caller]
fn assert_number_bi(t: &TemplateTest, input: &str, output: &str) {
    t.assert_output(&format!("${{'{input}'?number?c}}"), output);
}

#[test]
fn test_simple() {
    let t = t();
    assert_number_bi(&t, "1", "1");
    assert_number_bi(&t, "-1", "-1");
    assert_number_bi(&t, "1.9000", "1.9");
    assert_number_bi(&t, "19E-1", "1.9");
    assert_number_bi(&t, "INF", "INF");
    assert_number_bi(&t, "-Infinity", "-INF");
    assert_number_bi(&t, "NaN", "NaN");
}

#[test]
fn test_plus_prefix() {
    let t = t();
    assert_number_bi(&t, "+1", "1");
}
