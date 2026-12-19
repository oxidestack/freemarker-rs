//! `freemarker.core.MinMaxBITest` (`test/core/MinMaxBITest.java`): `?min` and `?max` over sequences and collections
//! of numbers, dates and nulls, their comparison errors, and right-unbounded ranges.
//!
//! Ported 3 of 3 upstream methods; 3 pass.

use freemarker::beans::{JavaValue, wrap};
use freemarker::model::{DateClass, Model};
use freemarker::number::Number;

use crate::template_test::{TemplateTest, V_2_3_21};

/// `InputMinMax`: the list (`xs`), the expected result of `?min`, of `?max`.
fn test_params() -> Vec<(Vec<JavaValue>, &'static str, &'static str)> {
    let int = |n: i32| JavaValue::Number(Number::Int(n));
    let double = |d: f64| JavaValue::Number(Number::Double(d));
    vec![
        (vec![int(1), int(2), int(3)], "1", "3"),
        (vec![int(3), int(2), int(1)], "1", "3"),
        (vec![int(1), int(3), int(2)], "1", "3"),
        (vec![int(2), int(1), int(3)], "1", "3"),
        (vec![int(2)], "2", "2"),
        (vec![], "-", "-"),
        (vec![double(1.5), double(-0.5), JavaValue::Number(Number::Long(1)), double(2.25)], "-0.5", "2.25"),
        // ∞ = ∞
        (vec![double(f64::NEG_INFINITY), int(1), double(f64::INFINITY)], "-\u{221E}", "\u{221E}"),
        (vec![JavaValue::Null, int(1), JavaValue::Null, int(2), JavaValue::Null], "1", "2"),
        (vec![JavaValue::Null, JavaValue::Null, JavaValue::Null], "-", "-"),
        (
            vec![
                JavaValue::Date(2000, DateClass::SqlTime),
                JavaValue::Date(3000, DateClass::SqlTime),
                JavaValue::Date(1000, DateClass::SqlTime),
            ],
            "00:00:01",
            "00:00:03",
        ),
    ]
}

#[test]
fn basics_test() {
    let mut t = TemplateTest::default();
    t.time_zone = Some(java_compat::util::TimeZone::get("UTC"));
    t.time_format = Some("HH:mm:ss".into());

    // Expose xs as SequenceTM or as CollectionTM
    for expose_as_seq in [true, false] {
        for (input, min_expected, max_expected) in test_params() {
            let xs: Model = if expose_as_seq {
                wrap(JavaValue::List(input)).unwrap().unwrap()
            } else {
                freemarker::beans::DefaultIterableAdapter::adapt(input)
            };
            t.add_to_data_model("xs", xs);
            t.assert_output("${xs?min!'-'}", min_expected);
            t.assert_output("${xs?max!'-'}", max_expected);
        }
    }
}

#[test]
fn comparison_error_test() {
    let t = TemplateTest::default();
    t.assert_error_contains("${['a', 'x']?min}", &["less-than", "string"]);
    t.assert_error_contains("${[0, true]?min}", &["number", "boolean"]);
}

#[test]
fn right_unbounded_numerical_range_test() {
    let mut t = TemplateTest::default();
    t.incompatible_improvements = V_2_3_21; // So (1..) is listable at all
    t.assert_error_contains("${(1..)?min}", &["right-unbounded", "infinite"]);
    t.assert_error_contains("${(1..)?max}", &["right-unbounded", "infinite"]);
    t.assert_output("${(1..2)?min}", "1");
    t.assert_output("${(1..2)?max}", "2");
}
