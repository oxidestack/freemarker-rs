//! `freemarker.core.DefaultTruncateBuiltinAlgorithmTest` (`test/core/DefaultTruncateBuiltinAlgorithmTest.java`):
//! `DefaultTruncateBuiltinAlgorithm` and its helpers, as a unit test of the Rust port
//! ([`freemarker::engine::truncate`]); not a `TemplateTest`.
//!
//! The algorithm methods take no `Environment` (upstream's ignore it), and an `IllegalArgumentException` is their
//! `Err` message. `assertSame` is `Rc::ptr_eq`. Each `*_INSTANCE` constant is a function making the same algorithm.
//!
//! Ported 15 of 16 upstream methods; 15 pass. Not ported:
//! - `testConstructorIllegalArguments`: it passes a `null` `defaultTerminator`, which the Rust constructor's `&str`
//!   can't be (java-api).

use std::rc::Rc;

use freemarker::OutputFormat;
use freemarker::engine::truncate::{
    DefaultTruncateBuiltinAlgorithm, does_html_or_xml_start_with_dot, get_code_from_numerical_char_reference_name,
    get_length_without_tags, is_dot_char_reference,
};
use freemarker::model::{Model, SimpleNumber, SimpleScalar};

/// `ASCII_INSTANCE`.
fn ascii_instance() -> DefaultTruncateBuiltinAlgorithm {
    DefaultTruncateBuiltinAlgorithm::ascii_instance()
}

/// `UNICODE_INSTANCE`.
fn unicode_instance() -> DefaultTruncateBuiltinAlgorithm {
    DefaultTruncateBuiltinAlgorithm::unicode_instance()
}

fn empty_terminator_instance() -> DefaultTruncateBuiltinAlgorithm {
    DefaultTruncateBuiltinAlgorithm::new("", None, false)
}

fn dots_instance() -> DefaultTruncateBuiltinAlgorithm {
    DefaultTruncateBuiltinAlgorithm::new("...", None, true)
}

fn dots_no_w_space_instance() -> DefaultTruncateBuiltinAlgorithm {
    DefaultTruncateBuiltinAlgorithm::new("...", None, false)
}

fn ascii_no_w_space_instance() -> DefaultTruncateBuiltinAlgorithm {
    DefaultTruncateBuiltinAlgorithm::new("[...]", None, false)
}

fn m_term_instance() -> DefaultTruncateBuiltinAlgorithm {
    DefaultTruncateBuiltinAlgorithm::with_settings(
        "...",
        None,
        Some(true),
        Some(OutputFormat::Html.from_markup("<r>...</r>")),
        None,
        Some(true),
        true,
        Some(0.75),
    )
    .unwrap()
}

fn as_string(m: &Model) -> String {
    m.as_scalar().expect("TemplateScalarModel").get_as_string().unwrap().unwrap()
}

/// `HTMLOutputFormat.INSTANCE.getMarkupString((TemplateHTMLOutputModel) m)`.
fn html_markup_string(m: &Model) -> String {
    let mo = m.as_markup().expect("TemplateMarkupOutputModel");
    assert_eq!(mo.class_name(), "freemarker.core.TemplateHTMLOutputModel");
    OutputFormat::Html.markup_string(mo)
}

fn html(markup: &str) -> Model {
    Rc::new(OutputFormat::Html.from_markup(markup))
}

#[track_caller]
fn assert_illegal_argument(r: Result<Model, String>, part: &str) {
    match r {
        Ok(m) => panic!("no IllegalArgumentException, got {}", m.class_name()),
        Err(e) => assert!(e.contains(part), "{e:?} doesn't contain {part:?}"),
    }
}

#[test]
fn test_truncate_illegal_arguments() {
    ascii_instance().truncate("", 0, Some(SimpleScalar::model(".")), Some(1)).unwrap();

    assert_illegal_argument(ascii_instance().truncate("", -1, Some(SimpleScalar::model(".")), Some(1)), "maxLength");

    assert_illegal_argument(
        ascii_instance().truncate_m("sss", 2, Some(SimpleNumber::model(1)), Some(1)),
        "SimpleNumber",
    );

    assert_illegal_argument(
        ascii_instance().truncate("sss", 2, Some(SimpleScalar::model(".")), Some(-1)),
        "terminatorLength",
    );
}

#[track_caller]
fn assert_c(algorithm: &DefaultTruncateBuiltinAlgorithm, input: &str, max_length: i32, expected: &str) {
    let actual = algorithm.truncate_c(input, max_length, None, None).unwrap();
    assert_eq!(expected, as_string(&actual), "truncateC({input:?}, {max_length})");
}

#[track_caller]
fn assert_w(algorithm: &DefaultTruncateBuiltinAlgorithm, input: &str, max_length: i32, expected: &str) {
    let actual = algorithm.truncate_w(input, max_length, None, None).unwrap();
    assert_eq!(expected, as_string(&actual), "truncateW({input:?}, {max_length})");
}

#[track_caller]
fn assert_auto(algorithm: &DefaultTruncateBuiltinAlgorithm, input: &str, max_length: i32, expected: &str) {
    let actual = algorithm.truncate(input, max_length, None, None).unwrap();
    assert_eq!(expected, as_string(&actual), "truncate({input:?}, {max_length})");
}

#[test]
fn test_c_simple() {
    assert_c(&ascii_instance(), "12345678", 9, "12345678");
    assert_c(&ascii_instance(), "12345678", 8, "12345678");
    assert_c(&ascii_instance(), "12345678", 7, "12[...]");
    assert_c(&ascii_instance(), "12345678", 6, "1[...]");
    for max_length in (0..=5).rev() {
        assert_c(&ascii_instance(), "12345678", max_length, "[...]");
    }

    assert_c(&unicode_instance(), "12345678", 9, "12345678");
    assert_c(&unicode_instance(), "12345678", 8, "12345678");
    assert_c(&unicode_instance(), "12345678", 7, "1234[\u{2026}]");
    assert_c(&unicode_instance(), "12345678", 6, "123[\u{2026}]");
    assert_c(&unicode_instance(), "12345678", 5, "12[\u{2026}]");
    assert_c(&unicode_instance(), "12345678", 4, "1[\u{2026}]");
    for max_length in (0..=3).rev() {
        assert_c(&unicode_instance(), "12345678", max_length, "[\u{2026}]");
    }

    assert_c(&empty_terminator_instance(), "12345678", 9, "12345678");
    for length in (0..=8).rev() {
        assert_c(&empty_terminator_instance(), "12345678", length, &"12345678"[..length as usize]);
    }
}

#[test]
fn test_c_space_and_dot() {
    assert_c(&ascii_instance(), "123456  ", 9, "123456  ");
    assert_c(&ascii_instance(), "123456  ", 8, "123456  ");
    assert_c(&ascii_instance(), "123456  ", 7, "12[...]");
    assert_c(&ascii_instance(), "123456  ", 6, "1[...]");
    assert_c(&ascii_instance(), "123456  ", 5, "[...]");
    assert_c(&ascii_instance(), "123456  ", 4, "[...]");

    assert_c(&ascii_instance(), "1 345        ", 13, "1 345        ");
    assert_c(&ascii_instance(), "1 345        ", 12, "1 345 [...]"); // Not "1 345  [...]"
    assert_c(&ascii_instance(), "1 345        ", 11, "1 345 [...]");
    assert_c(&ascii_instance(), "1 345        ", 10, "1 34[...]"); // Not "12345[...]"
    assert_c(&ascii_instance(), "1 345        ", 9, "1 34[...]");
    assert_c(&ascii_instance(), "1 345        ", 8, "1 3[...]");
    assert_c(&ascii_instance(), "1 345        ", 7, "1 [...]");
    assert_c(&ascii_instance(), "1 345        ", 6, "[...]"); // Not "1[...]"
    assert_c(&ascii_instance(), "1 345        ", 5, "[...]");
    assert_c(&ascii_instance(), "1 345        ", 4, "[...]");

    assert_c(&ascii_no_w_space_instance(), "1 345        ", 13, "1 345        ");
    assert_c(&ascii_no_w_space_instance(), "1 345        ", 12, "1 345[...]"); // Differs!
    assert_c(&ascii_no_w_space_instance(), "1 345        ", 11, "1 345[...]"); // Differs!
    assert_c(&ascii_no_w_space_instance(), "1 345        ", 10, "1 345[...]"); // Differs!
    assert_c(&ascii_no_w_space_instance(), "1 345        ", 9, "1 34[...]");
    assert_c(&ascii_no_w_space_instance(), "1 345        ", 8, "1 3[...]");
    assert_c(&ascii_no_w_space_instance(), "1 345        ", 7, "1[...]"); // Differs!
    assert_c(&ascii_no_w_space_instance(), "1 345        ", 6, "1[...]"); // Differs!
    assert_c(&ascii_no_w_space_instance(), "1 345        ", 5, "[...]");
    assert_c(&ascii_no_w_space_instance(), "1 345        ", 4, "[...]");

    assert_c(&ascii_instance(), "1  4567890", 9, "1  4[...]");
    assert_c(&ascii_instance(), "1  4567890", 8, "1 [...]");
    assert_c(&ascii_no_w_space_instance(), "1  4567890", 9, "1  4[...]");
    assert_c(&ascii_no_w_space_instance(), "1  4567890", 8, "1[...]");

    assert_c(&ascii_instance(), "  3456789", 9, "  3456789");
    assert_c(&ascii_instance(), "  3456789", 8, "  3[...]");
    assert_c(&ascii_instance(), "  3456789", 7, "[...]");
    assert_c(&ascii_instance(), "  3456789", 6, "[...]");

    assert_c(&ascii_no_w_space_instance(), "  3456789", 8, "  3[...]");
    assert_c(&ascii_no_w_space_instance(), "  3456789", 7, "[...]");

    // Dots aren't treated specially by default:
    assert_c(&ascii_instance(), "1.  56...012345", 15, "1.  56...012345");
    assert_c(&ascii_instance(), "1.  56...012345", 14, "1.  56...[...]");
    assert_c(&ascii_instance(), "1.  56...012345", 13, "1.  56..[...]");
    assert_c(&ascii_instance(), "1.  56...012345", 12, "1.  56.[...]");
    assert_c(&ascii_instance(), "1.  56...012345", 11, "1.  56[...]");
    assert_c(&ascii_instance(), "1.  56...012345", 10, "1.  5[...]");
    assert_c(&ascii_instance(), "1.  56...012345", 9, "1. [...]");
    assert_c(&ascii_instance(), "1.  56...012345", 8, "1. [...]");
    assert_c(&ascii_instance(), "1.  56...012345", 7, "1[...]");
    assert_c(&ascii_instance(), "1.  56...012345", 6, "1[...]");
    assert_c(&ascii_instance(), "1.  56...012345", 5, "[...]");

    // Dots are treated specially here:
    assert_c(&dots_instance(), "1.  56...012345", 15, "1.  56...012345");
    assert_c(&dots_instance(), "1.  56...012345", 14, "1.  56...01...");
    assert_c(&dots_instance(), "1.  56...012345", 13, "1.  56...0...");
    assert_c(&dots_instance(), "1.  56...012345", 12, "1.  56...");
    assert_c(&dots_instance(), "1.  56...012345", 11, "1.  56...");
    assert_c(&dots_instance(), "1.  56...012345", 10, "1.  56...");
    assert_c(&dots_instance(), "1.  56...012345", 9, "1.  56...");
    assert_c(&dots_instance(), "1.  56...012345", 8, "1.  5...");
    assert_c(&dots_instance(), "1.  56...012345", 7, "1. ...");
    assert_c(&dots_instance(), "1.  56...012345", 6, "1. ...");
    assert_c(&dots_instance(), "1.  56...012345", 5, "1...");
    assert_c(&dots_instance(), "1.  56...012345", 4, "1...");
    assert_c(&dots_instance(), "1.  56...012345", 3, "...");
    assert_c(&dots_instance(), "1.  56...012345", 2, "...");
    assert_c(&dots_instance(), "1.  56...012345", 1, "...");
    assert_c(&dots_instance(), "1.  56...012345", 0, "...");

    assert_c(&dots_no_w_space_instance(), "1.  56...012345", 8, "1.  5...");
    assert_c(&dots_no_w_space_instance(), "1.  56...012345", 7, "1...");
    assert_c(&dots_no_w_space_instance(), "1.  56...012345", 6, "1...");
    assert_c(&dots_no_w_space_instance(), "1.  56...012345", 5, "1...");
    assert_c(&dots_no_w_space_instance(), "1.  56...012345", 4, "1...");
    assert_c(&dots_no_w_space_instance(), "1.  56...012345", 3, "...");

    assert_c(&empty_terminator_instance(), "ab. cd", 6, "ab. cd");
    assert_c(&empty_terminator_instance(), "ab. cd", 5, "ab. c");
    assert_c(&empty_terminator_instance(), "ab. cd", 4, "ab.");
    assert_c(&empty_terminator_instance(), "ab. cd", 3, "ab.");
    assert_c(&empty_terminator_instance(), "ab. cd", 2, "ab");
    assert_c(&empty_terminator_instance(), "ab. cd", 1, "a");
    assert_c(&empty_terminator_instance(), "ab. cd", 0, "");
}

#[test]
fn test_w_simple() {
    assert_w(&ascii_instance(), "word1 word2 word3", 18, "word1 word2 word3");
    assert_w(&ascii_instance(), "word1 word2 word3", 17, "word1 word2 word3");
    assert_w(&ascii_instance(), "word1 word2 word3", 16, "word1 [...]");
    assert_w(&ascii_instance(), "word1 word2 word3", 11, "word1 [...]");
    for max_length in (0..=10).rev() {
        assert_w(&ascii_instance(), "word1 word2 word3", max_length, "[...]");
    }

    assert_w(&unicode_instance(), "word1 word2 word3", 18, "word1 word2 word3");
    assert_w(&unicode_instance(), "word1 word2 word3", 17, "word1 word2 word3");
    assert_w(&unicode_instance(), "word1 word2 word3", 16, "word1 word2 [\u{2026}]");
    assert_w(&unicode_instance(), "word1 word2 word3", 15, "word1 word2 [\u{2026}]");
    assert_w(&unicode_instance(), "word1 word2 word3", 14, "word1 [\u{2026}]");
    assert_w(&unicode_instance(), "word1 word2 word3", 9, "word1 [\u{2026}]");
    for max_length in (0..=8).rev() {
        assert_w(&unicode_instance(), "word1 word2 word3", max_length, "[\u{2026}]");
    }

    assert_w(&empty_terminator_instance(), "word1 word2 word3", 18, "word1 word2 word3");
    assert_w(&empty_terminator_instance(), "word1 word2 word3", 17, "word1 word2 word3");
    assert_w(&empty_terminator_instance(), "word1 word2 word3", 16, "word1 word2");
    assert_w(&empty_terminator_instance(), "word1 word2 word3", 11, "word1 word2");
    assert_w(&empty_terminator_instance(), "word1 word2 word3", 10, "word1");
    assert_w(&empty_terminator_instance(), "word1 word2 word3", 5, "word1");
    for max_length in (0..=4).rev() {
        assert_w(&empty_terminator_instance(), "word1 word2 word3", max_length, "");
    }
}

#[test]
fn test_w_space_and_dot() {
    assert_w(&dots_instance(), "  word1  word2  ", 16, "  word1  word2  ");
    assert_w(&dots_instance(), "  word1  word2  ", 15, "  word1 ...");
    assert_w(&dots_instance(), "  word1  word2  ", 11, "  word1 ...");
    for max_length in (0..=10).rev() {
        assert_w(&dots_instance(), "  word1  word2  ", max_length, "...");
    }

    assert_w(&dots_no_w_space_instance(), "  word1  word2  ", 16, "  word1  word2  ");
    assert_w(&dots_no_w_space_instance(), "  word1  word2  ", 15, "  word1...");
    assert_w(&dots_no_w_space_instance(), "  word1  word2  ", 10, "  word1...");
    for max_length in (0..=9).rev() {
        assert_w(&dots_no_w_space_instance(), "  word1  word2  ", max_length, "...");
    }

    assert_w(&dots_instance(), " . . word1..  word2    ", 23, " . . word1..  word2    ");
    assert_w(&dots_instance(), " . . word1..  word2    ", 22, " . . word1.. ...");
    assert_w(&dots_instance(), " . . word1..  word2    ", 16, " . . word1.. ...");
    assert_w(&dots_instance(), " . . word1..  word2    ", 15, " . . ...");
    assert_w(&dots_instance(), " . . word1..  word2    ", 8, " . . ...");
    assert_w(&dots_instance(), " . . word1..  word2    ", 7, " . ...");
    assert_w(&dots_instance(), " . . word1..  word2    ", 6, " . ...");
    for max_length in (0..=5).rev() {
        assert_w(&dots_instance(), " . . word1..  word2    ", max_length, "...");
    }

    assert_w(&dots_no_w_space_instance(), " . . word1..  word2    ", 23, " . . word1..  word2    ");
    assert_w(&dots_no_w_space_instance(), " . . word1..  word2    ", 22, " . . word1..  word2...");
    assert_w(&dots_no_w_space_instance(), " . . word1..  word2    ", 21, " . . word1...");
    for max_length in (0..=13).rev() {
        assert_w(&dots_no_w_space_instance(), " . . word1..  word2    ", max_length, "...");
    }
}

//
// "Auto" means plain trunce(..) call, because the tested implementation chooses between CB and WB automatically.
//
#[test]
fn test_auto() {
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 24, "1 234567 90ABCDEFGHIJKL");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 23, "1 234567 90ABCDEFGHIJKL");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 22, "1 234567 90ABCDEF[...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 21, "1 234567 90ABCDE[...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 20, "1 234567 90ABCD[...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 19, "1 234567 90ABC[...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 18, "1 234567 [...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 17, "1 234567 [...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 16, "1 234567 [...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 15, "1 234567 [...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 14, "1 234567 [...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 13, "1 23456[...]"); // wb space
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJKL", 12, "1 23456[...]");

    assert_auto(&ascii_instance(), "1 234567  0ABCDEFGHIJKL", 22, "1 234567  0ABCDEF[...]");
    assert_auto(&ascii_instance(), "1 234567 9 ABCDEFGHIJKL", 22, "1 234567 9 ABCDEF[...]");
    assert_auto(&ascii_instance(), "1 234567 90 BCDEFGHIJKL", 22, "1 234567 90 [...]");
    assert_auto(&ascii_instance(), "1 234567 90A CDEFGHIJKL", 22, "1 234567 90A [...]");
    assert_auto(&ascii_instance(), "1 234567 90AB DEFGHIJKL", 22, "1 234567 90AB [...]");
    assert_auto(&ascii_instance(), "1 234567 90ABC EFGHIJKL", 22, "1 234567 90ABC [...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCD FGHIJKL", 22, "1 234567 90ABCD [...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDE GHIJKL", 22, "1 234567 90ABCDE [...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEF HIJKL", 22, "1 234567 90ABCDE[...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFG IJKL", 22, "1 234567 90ABCDEF[...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGH JKL", 22, "1 234567 90ABCDEF[...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHI KL", 22, "1 234567 90ABCDEF[...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJ L", 22, "1 234567 90ABCDEF[...]");
    assert_auto(&ascii_instance(), "1 234567 90ABCDEFGHIJK ", 22, "1 234567 90ABCDEF[...]");

    assert_auto(&ascii_no_w_space_instance(), "1 234567  0ABCDEFGHIJKL", 22, "1 234567  0ABCDEF[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 9 ABCDEFGHIJKL", 22, "1 234567 9 ABCDEF[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 90 BCDEFGHIJKL", 22, "1 234567 90 BCDEF[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 90A CDEFGHIJKL", 22, "1 234567 90A[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 90AB DEFGHIJKL", 22, "1 234567 90AB[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 90ABC EFGHIJKL", 22, "1 234567 90ABC[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 90ABCD FGHIJKL", 22, "1 234567 90ABCD[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 90ABCDE GHIJKL", 22, "1 234567 90ABCDE[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 90ABCDEF HIJKL", 22, "1 234567 90ABCDEF[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 90ABCDEFG IJKL", 22, "1 234567 90ABCDEF[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 90ABCDEFGH JKL", 22, "1 234567 90ABCDEF[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 90ABCDEFGHI KL", 22, "1 234567 90ABCDEF[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 90ABCDEFGHIJ L", 22, "1 234567 90ABCDEF[...]");
    assert_auto(&ascii_no_w_space_instance(), "1 234567 90ABCDEFGHIJK ", 22, "1 234567 90ABCDEF[...]");

    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 24, "12390ABCD..  . EFGHIJK .");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 23, "12390ABCD..  . ...");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 22, "12390ABCD..  . ...");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 21, "12390ABCD..  . ...");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 20, "12390ABCD..  . ...");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 19, "12390ABCD..  . ...");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 18, "12390ABCD..  . ...");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 17, "12390ABCD.. ...");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 16, "12390ABCD.. ...");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 15, "12390ABCD.. ...");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 14, "12390ABCD...");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 13, "12390ABCD...");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 12, "12390ABCD...");
    assert_auto(&dots_instance(), "12390ABCD..  . EFGHIJK .", 11, "12390ABC...");

    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 27, "word0 word1. word2 w3 . ...");
    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 26, "word0 word1. word2 w3 ...");
    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 25, "word0 word1. word2 w3 ...");
    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 24, "word0 word1. word2 ...");
    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 22, "word0 word1. word2 ...");
    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 21, "word0 word1. ...");
    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 16, "word0 word1. ...");
    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 15, "word0 word1...");
    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 14, "word0 word1...");
    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 13, "word0 word...");
    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 12, "word0 ...");
    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 9, "word0 ...");
    assert_auto(&dots_instance(), "word0 word1. word2 w3 . . w4", 8, "word...");
}

#[test]
fn test_extreme_word_boundary_min_lengths() {
    assert_c(&ascii_instance(), "1 3456789", 8, "1 3[...]");
    assert_w(&ascii_instance(), "1 3456789", 8, "1 [...]");
    let wb_min_len1_algo = DefaultTruncateBuiltinAlgorithm::with_settings(
        &ascii_instance().default_terminator(),
        None,
        None,
        None,
        None,
        None,
        true,
        Some(1.0),
    )
    .unwrap();
    assert_auto(&wb_min_len1_algo, "1 3456789", 8, "1 3[...]");

    assert_auto(&ascii_instance(), "123456789", 8, "123[...]");
    let wb_min_len0_algo = DefaultTruncateBuiltinAlgorithm::with_settings(
        &ascii_instance().default_terminator(),
        None,
        None,
        None,
        None,
        None,
        true,
        Some(0.0),
    )
    .unwrap();
    assert_auto(&wb_min_len0_algo, "123456789", 8, "[...]");
}

type TruncateCaller =
    fn(&DefaultTruncateBuiltinAlgorithm, &str, i32, Option<Model>, Option<i32>) -> Result<Model, String>;

#[test]
fn test_simple_edge_cases() {
    for alg in [
        ascii_instance(),
        unicode_instance(),
        empty_terminator_instance(),
        dots_instance(),
        ascii_no_w_space_instance(),
        m_term_instance(),
    ] {
        let callers: [TruncateCaller; 3] = [
            |alg, s, max_length, terminator, terminator_length| {
                alg.truncate_m(s, max_length, terminator, terminator_length)
            },
            |alg, s, max_length, terminator, terminator_length| {
                alg.truncate_cm(s, max_length, terminator, terminator_length)
            },
            |alg, s, max_length, terminator, terminator_length| {
                alg.truncate_wm(s, max_length, terminator, terminator_length)
            },
        ];
        for tc in callers {
            // `assertEquals("", tc.truncate(...).toString(), "")`: the message is the first argument, so it compares
            // "" with "".
            tc(&alg, "", 0, None, None).unwrap();
            tc(&alg, "", 0, None, None).unwrap();
            if let Some(m_terminator) = alg.default_m_terminator() {
                let truncated = tc(&alg, "x", 0, None, None).unwrap();
                assert!(truncated.as_markup().is_some());
                assert!(Rc::ptr_eq(m_terminator, &truncated));
            } else {
                let truncated = tc(&alg, "x", 0, None, None).unwrap();
                assert!(truncated.as_scalar().is_some());
                assert_eq!(alg.default_terminator(), as_string(&truncated));
            }
            let string_terminator = SimpleScalar::model("|");
            assert!(Rc::ptr_eq(&string_terminator, &tc(&alg, "x", 0, Some(string_terminator.clone()), None).unwrap()));
            let html_terminator = html("<x>.</x>");
            assert!(Rc::ptr_eq(&html_terminator, &tc(&alg, "x", 0, Some(html_terminator.clone()), None).unwrap()));
        }
    }
}

#[test]
fn test_standard_instance_settings() {
    assert_eq!("123[...]", as_string(&ascii_instance().truncate("1234567890", 8, None, None).unwrap()));
    assert_eq!(
        "12345<span class='truncateTerminator'>[&#8230;]</span>",
        html_markup_string(&ascii_instance().truncate_m("1234567890", 8, None, None).unwrap())
    );

    assert_eq!("12345[\u{2026}]", as_string(&unicode_instance().truncate("1234567890", 8, None, None).unwrap()));
    assert_eq!(
        "12345<span class='truncateTerminator'>[&#8230;]</span>",
        html_markup_string(&unicode_instance().truncate_m("1234567890", 8, None, None).unwrap())
    );
}

#[test]
fn test_get_length_without_tags() {
    assert_eq!(0, get_length_without_tags(""));
    assert_eq!(1, get_length_without_tags("a"));
    assert_eq!(2, get_length_without_tags("ab"));
    assert_eq!(0, get_length_without_tags("<tag>"));
    assert_eq!(1, get_length_without_tags("<tag>a"));
    assert_eq!(2, get_length_without_tags("<tag>a</tag>b"));
    assert_eq!(4, get_length_without_tags("ab<tag>cd</tag>"));
    assert_eq!(2, get_length_without_tags("ab<tag></tag>"));

    assert_eq!(2, get_length_without_tags("&chr;a"));
    assert_eq!(4, get_length_without_tags("&chr;a&chr;b"));
    assert_eq!(6, get_length_without_tags("ab&chr;cd&chr;"));
    assert_eq!(4, get_length_without_tags("ab&chr;&chr;"));
    assert_eq!(4, get_length_without_tags("ab<tag>&chr;</tag>&chr;"));

    assert_eq!(2, get_length_without_tags("<!--c-->ab"));
    assert_eq!(2, get_length_without_tags("a<!--c-->b<!--c-->"));
    assert_eq!(2, get_length_without_tags("a<!-->--><!---->b"));

    assert_eq!(3, get_length_without_tags("a<![CDATA[b]]>c"));
    assert_eq!(2, get_length_without_tags("a<![CDATA[]]>b"));
    assert_eq!(0, get_length_without_tags("<![CDATA[]]>"));
    assert_eq!(3, get_length_without_tags("<![CDATA[123"));
    assert_eq!(4, get_length_without_tags("<![CDATA[123]"));
    assert_eq!(5, get_length_without_tags("<![CDATA[123]]"));
    assert_eq!(3, get_length_without_tags("<![CDATA[123]]>"));

    assert_eq!(2, get_length_without_tags("ab<!--"));
    assert_eq!(2, get_length_without_tags("ab<tag"));
    assert_eq!(3, get_length_without_tags("ab&chr"));
    assert_eq!(2, get_length_without_tags("ab<!-"));
    assert_eq!(2, get_length_without_tags("ab<"));
    assert_eq!(3, get_length_without_tags("ab&"));
    assert_eq!(3, get_length_without_tags("a&;c"));
}

#[test]
fn test_get_code_from_numerical_char_reference_name() {
    assert_eq!(0, get_code_from_numerical_char_reference_name("#0"));
    assert_eq!(0, get_code_from_numerical_char_reference_name("#00"));
    assert_eq!(0, get_code_from_numerical_char_reference_name("#x0"));
    assert_eq!(0, get_code_from_numerical_char_reference_name("#x00"));
    assert_eq!(1, get_code_from_numerical_char_reference_name("#1"));
    assert_eq!(1, get_code_from_numerical_char_reference_name("#01"));
    assert_eq!(1, get_code_from_numerical_char_reference_name("#x1"));
    assert_eq!(1, get_code_from_numerical_char_reference_name("#x01"));
    assert_eq!(1, get_code_from_numerical_char_reference_name("#X1"));
    assert_eq!(1, get_code_from_numerical_char_reference_name("#X01"));
    assert_eq!(123409, get_code_from_numerical_char_reference_name("#123409"));
    assert_eq!(123409, get_code_from_numerical_char_reference_name("#00123409"));
    assert_eq!(0x123A0F, get_code_from_numerical_char_reference_name("#x123A0F"));
    assert_eq!(0x123A0F, get_code_from_numerical_char_reference_name("#x123a0f"));
    assert_eq!(0x123A0F, get_code_from_numerical_char_reference_name("#X00123A0f"));
    assert_eq!(-1, get_code_from_numerical_char_reference_name("#x1G"));
    assert_eq!(-1, get_code_from_numerical_char_reference_name("#1A"));
}

#[test]
fn test_is_dot_char_reference() {
    assert!(is_dot_char_reference("#46"));
    assert!(is_dot_char_reference("#x2E"));
    assert!(is_dot_char_reference("#x2026"));
    assert!(is_dot_char_reference("hellip"));
    assert!(is_dot_char_reference("period"));

    assert!(!is_dot_char_reference(""));
    assert!(!is_dot_char_reference("foo"));
    assert!(!is_dot_char_reference("#x46"));
    assert!(!is_dot_char_reference("#boo"));
}

#[test]
fn test_is_html_or_xml_starts_with_dot() {
    assert!(does_html_or_xml_start_with_dot("."));
    assert!(does_html_or_xml_start_with_dot(".etc"));
    assert!(does_html_or_xml_start_with_dot("&hellip;"));
    assert!(does_html_or_xml_start_with_dot("<tag x='y'/>&hellip;"));
    assert!(does_html_or_xml_start_with_dot("<span class='t'>...</span>"));
    assert!(does_html_or_xml_start_with_dot("<span class='t'>&#x2026;</span>"));
    assert!(does_html_or_xml_start_with_dot("<span class='t'>&#46;</span>"));
    assert!(does_html_or_xml_start_with_dot("<foo><!-- -->.etc"));

    assert!(!does_html_or_xml_start_with_dot(""));
    assert!(!does_html_or_xml_start_with_dot("[...]"));
    assert!(!does_html_or_xml_start_with_dot("etc."));
    assert!(!does_html_or_xml_start_with_dot("<span class='t'>[...]</span>"));
    assert!(!does_html_or_xml_start_with_dot("<span class='t'>etc.</span>"));
    assert!(!does_html_or_xml_start_with_dot("<span class='t'>&46;</span>"));
}

#[test]
fn test_truncate_adhoc_html_terminator() {
    let html_ellipsis = html("<i>&#x2026;</i>");
    let html_squ_ellipsis = html("<i>[&#x2026;]</i>");

    // Length detection
    {
        let actual = ascii_instance().truncate_m("abcd", 3, Some(html_ellipsis.clone()), None).unwrap();
        assert_eq!("ab<i>&#x2026;</i>", html_markup_string(&actual));
    }
    {
        let actual = ascii_instance().truncate_m("abcdef", 5, Some(html_squ_ellipsis.clone()), None).unwrap();
        assert_eq!("ab<i>[&#x2026;]</i>", html_markup_string(&actual));
    }
    {
        let actual = ascii_instance().truncate_m("abcdef", 5, Some(html_squ_ellipsis.clone()), Some(1)).unwrap();
        assert_eq!("abcd<i>[&#x2026;]</i>", html_markup_string(&actual));
    }

    // Dot removal
    {
        let actual = ascii_instance().truncate_m("a.cd", 3, Some(html_ellipsis.clone()), None).unwrap();
        assert_eq!("a<i>&#x2026;</i>", html_markup_string(&actual));
    }
    {
        let actual = ascii_instance().truncate_m("a.cdef", 5, Some(html_squ_ellipsis.clone()), None).unwrap();
        assert_eq!("a.<i>[&#x2026;]</i>", html_markup_string(&actual));
    }
}

#[test]
fn test_truncate_adhoc_plain_text_terminator() {
    let ellipsis = SimpleScalar::model("\u{2026}");
    let squ_ellipsis = SimpleScalar::model("[\u{2026}]");

    // Length detection
    {
        let actual = ascii_instance().truncate("abcd", 3, Some(ellipsis.clone()), None).unwrap();
        assert_eq!("ab\u{2026}", as_string(&actual));
    }
    {
        let actual = ascii_instance().truncate("abcdef", 5, Some(squ_ellipsis.clone()), None).unwrap();
        assert_eq!("ab[\u{2026}]", as_string(&actual));
    }
    {
        let actual = ascii_instance().truncate("abcdef", 5, Some(squ_ellipsis.clone()), Some(1)).unwrap();
        assert_eq!("abcd[\u{2026}]", as_string(&actual));
    }

    // Dot removal
    {
        let actual = ascii_instance().truncate("a.cd", 3, Some(ellipsis.clone()), None).unwrap();
        assert_eq!("a\u{2026}", as_string(&actual));
    }
    {
        let actual = ascii_instance().truncate("a.cdef", 5, Some(squ_ellipsis.clone()), None).unwrap();
        assert_eq!("a.[\u{2026}]", as_string(&actual));
    }
}
