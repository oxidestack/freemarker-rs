//! `freemarker.template.ActualNamingConvetionTest` (`test/template/ActualNamingConvetionTest.java`):
//! `Template.getActualNamingConvention()` for templates with no, legacy and camel case names, under each configured
//! `naming_convention`.
//!
//! Ported 3 of 3 upstream methods; 3 pass.
//! `getActualNamingConvention()` is [`freemarker::parser::Template::naming_convention`]. The inventory had the rows
//! with an explicit LEGACY or CAMEL_CASE `setNamingConvention` out (java-config); freemarker-rs parses with
//! `naming_convention`, so every row is ported.

use freemarker::lexer::NamingConvention;
use freemarker::parser::ParserConfig;

const AUTO_DETECT_NAMING_CONVENTION: NamingConvention = NamingConvention::AutoDetect;
const LEGACY_NAMING_CONVENTION: NamingConvention = NamingConvention::Legacy;
const CAMEL_CASE_NAMING_CONVENTION: NamingConvention = NamingConvention::CamelCase;

#[test]
fn test_undetectable() {
    let ftl = "<#if true>${x?size}</#if>";
    assert_eq!(get_actual_naming_convention(ftl, AUTO_DETECT_NAMING_CONVENTION), AUTO_DETECT_NAMING_CONVENTION);
    assert_eq!(get_actual_naming_convention(ftl, LEGACY_NAMING_CONVENTION), LEGACY_NAMING_CONVENTION);
    assert_eq!(get_actual_naming_convention(ftl, CAMEL_CASE_NAMING_CONVENTION), CAMEL_CASE_NAMING_CONVENTION);
}

#[test]
fn test_legacy_detected() {
    let ftl = "${x?upper_case}";
    assert_eq!(get_actual_naming_convention(ftl, AUTO_DETECT_NAMING_CONVENTION), LEGACY_NAMING_CONVENTION);
    assert_eq!(get_actual_naming_convention(ftl, LEGACY_NAMING_CONVENTION), LEGACY_NAMING_CONVENTION);
}

#[test]
fn test_camel_case_detected() {
    let ftl = "${x?upperCase}";
    assert_eq!(get_actual_naming_convention(ftl, AUTO_DETECT_NAMING_CONVENTION), CAMEL_CASE_NAMING_CONVENTION);
    assert_eq!(get_actual_naming_convention(ftl, CAMEL_CASE_NAMING_CONVENTION), CAMEL_CASE_NAMING_CONVENTION);
}

/// `new Template(null, ftl, cfg).getActualNamingConvention()` with `new Configuration()` and
/// `setNamingConvention(namingConvention)`.
fn get_actual_naming_convention(ftl: &str, naming_convention: NamingConvention) -> NamingConvention {
    let cfg = ParserConfig { naming_convention, ..ParserConfig::default() };
    freemarker::parse(ftl, None, &cfg).expect("parses").naming_convention
}
