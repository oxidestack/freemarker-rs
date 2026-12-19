//! `freemarker.template.ActualTagSyntaxTest` (`test/template/ActualTagSyntaxTest.java`):
//! `Template.getActualTagSyntax()` with and without an `#ftl` header, under each configured `tag_syntax`.
//!
//! Ported 3 of 3 upstream methods; 3 pass.
//! `getActualTagSyntax()` is [`freemarker::parser::Template::square_bracket_tag_syntax`]. The inventory had the
//! AUTO_DETECT and SQUARE_BRACKET configuration rows out (java-config); freemarker-rs parses with `tag_syntax`, so
//! every row is ported.

use freemarker::parser::{ParserConfig, TagSyntax};

const ANGLE_BRACKET_TAG_SYNTAX: TagSyntax = TagSyntax::AngleBracket;
const SQUARE_BRACKET_TAG_SYNTAX: TagSyntax = TagSyntax::SquareBracket;
const AUTO_DETECT_TAG_SYNTAX: TagSyntax = TagSyntax::AutoDetect;

#[test]
fn test_with_ftl_header() {
    with_ftl_header(AUTO_DETECT_TAG_SYNTAX);
    with_ftl_header(ANGLE_BRACKET_TAG_SYNTAX);
    with_ftl_header(SQUARE_BRACKET_TAG_SYNTAX);
}

#[track_caller]
fn with_ftl_header(cfg_tag_syntax: TagSyntax) {
    assert_eq!(get_actual_tag_syntax("[#ftl]foo", cfg_tag_syntax), SQUARE_BRACKET_TAG_SYNTAX);
    assert_eq!(get_actual_tag_syntax("<#ftl>foo", cfg_tag_syntax), ANGLE_BRACKET_TAG_SYNTAX);
}

#[test]
fn test_undecidable() {
    assert_eq!(get_actual_tag_syntax("foo", AUTO_DETECT_TAG_SYNTAX), ANGLE_BRACKET_TAG_SYNTAX);
    assert_eq!(get_actual_tag_syntax("foo", ANGLE_BRACKET_TAG_SYNTAX), ANGLE_BRACKET_TAG_SYNTAX);
    assert_eq!(get_actual_tag_syntax("foo", SQUARE_BRACKET_TAG_SYNTAX), SQUARE_BRACKET_TAG_SYNTAX);
}

#[test]
fn test_decidable_without_ftl_header() {
    assert_eq!(get_actual_tag_syntax("foo<#if true></#if>", AUTO_DETECT_TAG_SYNTAX), ANGLE_BRACKET_TAG_SYNTAX);
    assert_eq!(get_actual_tag_syntax("foo<#if true></#if>", ANGLE_BRACKET_TAG_SYNTAX), ANGLE_BRACKET_TAG_SYNTAX);
    assert_eq!(get_actual_tag_syntax("foo<#if true></#if>", SQUARE_BRACKET_TAG_SYNTAX), SQUARE_BRACKET_TAG_SYNTAX);

    assert_eq!(get_actual_tag_syntax("foo[#if true][/#if]", AUTO_DETECT_TAG_SYNTAX), SQUARE_BRACKET_TAG_SYNTAX);
    assert_eq!(get_actual_tag_syntax("foo[#if true][/#if]", ANGLE_BRACKET_TAG_SYNTAX), ANGLE_BRACKET_TAG_SYNTAX);
    assert_eq!(get_actual_tag_syntax("foo[#if true][/#if]", SQUARE_BRACKET_TAG_SYNTAX), SQUARE_BRACKET_TAG_SYNTAX);
}

/// `new Template(null, ftl, cfg).getActualTagSyntax()` with `new Configuration()` and `setTagSyntax(cfgTagSyntax)`.
fn get_actual_tag_syntax(ftl: &str, cfg_tag_syntax: TagSyntax) -> TagSyntax {
    let cfg = ParserConfig { tag_syntax: cfg_tag_syntax, ..ParserConfig::default() };
    let t = freemarker::parse(ftl, None, &cfg).expect("parses");
    if t.square_bracket_tag_syntax { SQUARE_BRACKET_TAG_SYNTAX } else { ANGLE_BRACKET_TAG_SYNTAX }
}
