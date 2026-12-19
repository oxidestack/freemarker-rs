//! `freemarker.core.CamelCaseTest` (`test/core/CamelCaseTest.java`): camel case and legacy (underscored) names of
//! special variables, settings, `#ftl` header parameters, `#include` parameters, built-ins and directives; naming
//! convention auto-detection, its errors, and its inheritance into string literals, `?eval` and `?interpret`.
//!
//! Ported 16 of 16 upstream methods; 16 pass.
//! The inventory had `camelCaseDirectivesNonStrict` (`setStrictSyntaxMode(false)`), `explicitNamingConvention` and
//! the `setNamingConvention` tails of three methods, and the AUTO_DETECT_TAG_SYNTAX half of `camelCaseDirectives`
//! out (java-config); freemarker-rs parses with `strict_syntax`, `naming_convention` and `tag_syntax`, so every
//! method is ported whole.
//! `getSupportedBuiltInNames()` and `BuiltIn.BUILT_INS_BY_NAME` are [`freemarker::builtins::BUILT_INS`] (the same
//! `BuiltIn` object is the same implementing class), `BuiltinVariable.SPEC_VAR_NAMES` is
//! [`freemarker::builtins::SPEC_VAR_NAMES`].

use std::collections::HashSet;

use freemarker::builtins::{BUILT_INS, SPEC_VAR_NAMES};
use freemarker::lexer::{NamingConvention, identifier_naming_convention};
use freemarker::model::SimpleScalar;
use freemarker::parser::TagSyntax;
use java_compat::text::Locale;

use crate::template_test::TemplateTest;

const AUTO_DETECT_NAMING_CONVENTION: NamingConvention = NamingConvention::AutoDetect;
const LEGACY_NAMING_CONVENTION: NamingConvention = NamingConvention::Legacy;
const CAMEL_CASE_NAMING_CONVENTION: NamingConvention = NamingConvention::CamelCase;

#[test]
fn camel_case_special_vars() {
    let mut t = TemplateTest::default();
    t.output_encoding = Some("utf-8".into());
    t.url_escaping_charset = Some("iso-8859-1".into());
    t.locale = Some(freemarker::engine::numfmt::jdk21(Locale::new("de", "DE", "")));
    t.assert_output("${.dataModel?isHash?c}", "true");
    t.assert_output("${.data_model?is_hash?c}", "true");
    t.assert_output("${.localeObject.toString()}", "de_DE");
    t.assert_output("${.locale_object.toString()}", "de_DE");
    // getConfiguration().getTimeZone().getID(): TemplateTest's "GMT+1".
    t.assert_output("${.time_zone}", "GMT+01:00");
    t.assert_output("${.timeZone}", "GMT+01:00");
    t.assert_output("${.templateName?length}", "0");
    t.assert_output("${.template_name?length}", "0");
    t.assert_output("${.outputEncoding}", "utf-8");
    t.assert_output("${.output_encoding}", "utf-8");
    // UndefinedOutputFormat.INSTANCE.getName()
    t.assert_output("${.outputFormat}", "undefined");
    t.assert_output("${.output_format}", "undefined");
    t.assert_output("${.urlEscapingCharset}", "iso-8859-1");
    t.assert_output("${.url_escaping_charset}", "iso-8859-1");
    t.assert_output("${.currentNode!'-'}", "-");
    t.assert_output("${.current_node!'-'}", "-");
}

#[test]
fn camel_case_special_vars_in_error_message() {
    let mut t = TemplateTest::default();
    t.assert_error_contains("${.fooBar}", &["dataModel", "\\!data_model"]);
    t.assert_error_contains("${.foo_bar}", &["data_model", "\\!dataModel"]);
    // [2.4] If camel case will be the recommended style, then this need to be inverted:
    t.assert_error_contains("${.foo}", &["data_model", "\\!dataModel"]);

    t.assert_error_contains("<#if x><#elseIf y></#if>${.foo}", &["dataModel", "\\!data_model"]);
    t.assert_error_contains("<#if x><#elseif y></#if>${.foo}", &["data_model", "\\!dataModel"]);

    t.naming_convention = CAMEL_CASE_NAMING_CONVENTION;
    t.assert_error_contains("${.foo}", &["dataModel", "\\!data_model"]);
    t.naming_convention = LEGACY_NAMING_CONVENTION;
    t.assert_error_contains("${.foo}", &["data_model", "\\!dataModel"]);
}

#[test]
fn camel_case_setting_names() {
    let t = TemplateTest::default();
    t.assert_output("<#setting booleanFormat='Y,N'>${true} <#setting booleanFormat='+,-'>${true}", "Y +");
    t.assert_output("<#setting boolean_format='Y,N'>${true} <#setting boolean_format='+,-'>${true}", "Y +");

    // Still works inside ?interpret
    t.assert_output("<@r\"<#setting booleanFormat='Y,N'>${true}\"?interpret />", "Y");
}

#[test]
fn camel_case_ftl_header_parameters() {
    let mut t = TemplateTest::default();
    t.output_encoding = Some("utf-8".into());

    // HTMLOutputFormat.INSTANCE.getName() is "HTML".
    t.assert_output(
        &("<#ftl ".to_string()
            + "stripWhitespace=false "
            + "stripText=true "
            + "strictSyntax=true "
            + "outputFormat='"
            + "HTML"
            + "' "
            + "autoEsc=true "
            + "nsPrefixes={} "
            + ">\nx\n<#if true>\n${.outputFormat}\n</#if>\n"),
        "\nHTML\n",
    );

    t.assert_output(
        &("<#ftl ".to_string()
            + "strip_whitespace=false "
            + "strip_text=true "
            + "strict_syntax=true "
            + "output_format='"
            + "HTML"
            + "' "
            + "auto_esc=true "
            + "ns_prefixes={} "
            + ">\nx\n<#if true>\n${.output_format}\n</#if>\n"),
        "\nHTML\n",
    );

    t.assert_error_contains("<#ftl strip_text=true xmlns={}>", &["ns_prefixes", "\\!nsPrefixes"]);
    t.assert_error_contains("<#ftl stripText=true xmlns={}>", &["nsPrefixes"]);

    t.assert_error_contains("<#ftl stripWhitespace=true strip_text=true>", &["naming convention"]);
    t.assert_error_contains("<#ftl strip_whitespace=true stripText=true>", &["naming convention"]);
    t.assert_error_contains("<#ftl stripWhitespace=true>${.foo_bar}", &["naming convention"]);
    t.assert_error_contains("<#ftl strip_whitespace=true>${.fooBar}", &["naming convention"]);

    t.naming_convention = CAMEL_CASE_NAMING_CONVENTION;
    t.assert_error_contains("<#ftl strip_whitespace=true>", &["naming convention"]);
    t.assert_output("<#ftl stripWhitespace=true>${.outputEncoding}", "utf-8");

    t.naming_convention = LEGACY_NAMING_CONVENTION;
    t.assert_error_contains("<#ftl stripWhitespace=true>", &["naming convention"]);
    t.assert_output("<#ftl strip_whitespace=true>${.output_encoding}", "utf-8");

    t.naming_convention = AUTO_DETECT_NAMING_CONVENTION;
    t.assert_output("<#ftl stripWhitespace=true>${.outputEncoding}", "utf-8");
    t.assert_output("<#ftl encoding='iso-8859-1' stripWhitespace=true>${.outputEncoding}", "utf-8");
    t.assert_output("<#ftl stripWhitespace=true encoding='iso-8859-1'>${.outputEncoding}", "utf-8");
    t.assert_output("<#ftl encoding='iso-8859-1' strip_whitespace=true>${.output_encoding}", "utf-8");
    t.assert_output("<#ftl strip_whitespace=true encoding='iso-8859-1'>${.output_encoding}", "utf-8");
}

#[test]
fn camel_case_setting_names_in_error_messages() {
    let mut t = TemplateTest::default();
    t.assert_error_contains("<#setting fooBar=1>", &["booleanFormat", "\\!boolean_format"]);
    t.assert_error_contains("<#setting foo_bar=1>", &["boolean_format", "\\!booleanFormat"]);
    // [2.4] If camel case will be the recommended style, then this need to be inverted:
    t.assert_error_contains("<#setting foo=1>", &["boolean_format", "\\!booleanFormat"]);

    t.assert_error_contains("<#if x><#elseIf y></#if><#setting foo=1>", &["booleanFormat", "\\!boolean_format"]);
    t.assert_error_contains("<#if x><#elseif y></#if><#setting foo=1>", &["boolean_format", "\\!booleanFormat"]);

    t.naming_convention = CAMEL_CASE_NAMING_CONVENTION;
    t.assert_error_contains("<#setting foo=1>", &["booleanFormat", "\\!boolean_format"]);
    t.naming_convention = LEGACY_NAMING_CONVENTION;
    t.assert_error_contains("<#setting foo=1>", &["boolean_format", "\\!booleanFormat"]);
}

#[test]
fn camel_case_include_parameters() {
    let t = TemplateTest::default();
    t.assert_output("<#ftl stripWhitespace=true>[<#include 'noSuchTemplate' ignoreMissing=true>]", "[]");
    t.assert_output("<#ftl strip_whitespace=true>[<#include 'noSuchTemplate' ignore_missing=true>]", "[]");
    t.assert_error_contains(
        "<#ftl stripWhitespace=true>[<#include 'noSuchTemplate' ignore_missing=true>]",
        &["naming convention", "ignore_missing"],
    );
    t.assert_error_contains(
        "<#ftl strip_whitespace=true>[<#include 'noSuchTemplate' ignoreMissing=true>]",
        &["naming convention", "ignoreMissing"],
    );
}

#[test]
fn special_vars_has_both_naming_style() {
    assert_contains_both_naming_styles(&SPEC_VAR_NAMES.iter().copied().collect(), |_, _| {});
}

#[test]
fn camel_case_built_ins() {
    let t = TemplateTest::default();
    t.assert_output("${'x'?upperCase}", "X");
    t.assert_output("${'x'?upper_case}", "X");
}

#[test]
fn string_literal_interpolation() {
    let mut t = TemplateTest::default();
    assert_eq!(AUTO_DETECT_NAMING_CONVENTION, t.naming_convention);
    t.shared.push(("x".into(), SimpleScalar::model("x")));

    t.assert_output("${'-${x?upperCase}-'} ${x?upperCase}", "-X- X");
    t.assert_output("${x?upperCase} ${'-${x?upperCase}-'}", "X -X-");
    t.assert_output("${'-${x?upper_case}-'} ${x?upper_case}", "-X- X");
    t.assert_output("${x?upper_case} ${'-${x?upper_case}-'}", "X -X-");

    t.assert_error_contains(
        "${'-${x?upper_case}-'} ${x?upperCase}",
        &["naming convention", "legacy", "upperCase", "detection", "9"],
    );
    t.assert_error_contains(
        "${x?upper_case} ${'-${x?upperCase}-'}",
        &["naming convention", "legacy", "upperCase", "detection", "5"],
    );
    t.assert_error_contains("${'-${x?upperCase}-'} ${x?upper_case}", &["naming convention", "camel", "upper_case"]);
    t.assert_error_contains("${x?upperCase} ${'-${x?upper_case}-'}", &["naming convention", "camel", "upper_case"]);

    t.naming_convention = CAMEL_CASE_NAMING_CONVENTION;
    t.assert_output("${'-${x?upperCase}-'} ${x?upperCase}", "-X- X");
    t.assert_error_contains("${'-${x?upper_case}-'}", &["naming convention", "camel", "upper_case", "\\!detection"]);

    t.naming_convention = LEGACY_NAMING_CONVENTION;
    t.assert_output("${'-${x?upper_case}-'} ${x?upper_case}", "-X- X");
    t.assert_error_contains("${'-${x?upperCase}-'}", &["naming convention", "legacy", "upperCase", "\\!detection"]);
}

#[test]
fn eval_and_interpret() {
    let mut t = TemplateTest::default();
    assert_eq!(AUTO_DETECT_NAMING_CONVENTION, t.naming_convention);
    // The naming convention detected doesn't affect the enclosing template's naming convention.
    // - ?eval:
    t.assert_output("${\"'x'?upperCase\"?eval}${'x'?upper_case}", "XX");
    t.assert_output("${\"'x'?upper_case\"?eval}${'x'?upperCase}", "XX");
    t.assert_output("${'x'?upperCase}${\"'x'?upper_case\"?eval}", "XX");
    t.assert_error_contains(
        "${\"'x'\n?upperCase\n?is_string\"?eval}",
        &["naming convention", "camel", "upperCase", "is_string", "line 2", "line 3"],
    );
    // - ?interpret:
    t.assert_output("<@r\"${'x'?upperCase}\"?interpret />${'x'?upper_case}", "XX");
    t.assert_output("<@r\"${'x'?upper_case}\"?interpret />${'x'?upperCase}", "XX");
    t.assert_output("${'x'?upper_case}<@r\"${'x'?upperCase}\"?interpret />", "XX");
    t.assert_error_contains(
        "<@r\"${'x'\n?upperCase\n?is_string}\"?interpret />",
        &["naming convention", "camel", "upperCase", "is_string", "line 2", "line 3"],
    );

    // Will be inherited by ?eval-ed/?interpreted fragments:
    t.naming_convention = CAMEL_CASE_NAMING_CONVENTION;
    // - ?eval:
    t.assert_error_contains("${\"'x'?upper_case\"?eval}", &["naming convention", "camel", "upper_case"]);
    t.assert_output("${\"'x'?upperCase\"?eval}", "X");
    // - ?interpret:
    t.assert_error_contains("<@r\"${'x'?upper_case}\"?interpret />", &["naming convention", "camel", "upper_case"]);
    t.assert_output("<@r\"${'x'?upperCase}\"?interpret />", "X");

    // Again, will be inherited by ?eval-ed/?interpreted fragments:
    t.naming_convention = LEGACY_NAMING_CONVENTION;
    // - ?eval:
    t.assert_error_contains("${\"'x'?upperCase\"?eval}", &["naming convention", "legacy", "upperCase"]);
    t.assert_output("${\"'x'?upper_case\"?eval}", "X");
    // - ?interpret:
    t.assert_error_contains("<@r\"${'x'?upperCase}\"?interpret />", &["naming convention", "legacy", "upperCase"]);
    t.assert_output("<@r\"${'x'?upper_case}\"?interpret />", "X");
}

#[test]
fn camel_case_built_in_error_message() {
    let mut t = TemplateTest::default();
    t.assert_error_contains("${'x'?upperCasw}", &["upperCase", "\\!upper_case"]);
    t.assert_error_contains("${'x'?upper_casw}", &["upper_case", "\\!upperCase"]);
    // [2.4] If camel case will be the recommended style, then this need to be inverted:
    t.assert_error_contains("${'x'?foo}", &["upper_case", "\\!upperCase"]);

    t.assert_error_contains("<#if x><#elseIf y></#if> ${'x'?foo}", &["upperCase", "\\!upper_case"]);
    t.assert_error_contains("<#if x><#elseif y></#if>${'x'?foo}", &["upper_case", "\\!upperCase"]);

    t.naming_convention = CAMEL_CASE_NAMING_CONVENTION;
    t.assert_error_contains("${'x'?foo}", &["upperCase", "\\!upper_case"]);
    t.naming_convention = LEGACY_NAMING_CONVENTION;
    t.assert_error_contains("${'x'?foo}", &["upper_case", "\\!upperCase"]);
}

#[test]
fn built_ins_has_both_naming_style() {
    let names: HashSet<&str> = BUILT_INS.iter().map(|(n, _, _)| *n).collect();
    assert_contains_both_naming_styles(&names, |name1, name2| {
        let bi1 = BUILT_INS.iter().find(|(n, _, _)| *n == name1).map(|(_, _, class)| *class);
        let bi2 = BUILT_INS.iter().find(|(n, _, _)| *n == name2).map(|(_, _, class)| *class);
        assert!(bi1 == bi2, "\"{name1}\" and \"{name2}\" doesn't belong to the same BI object.");
    });
}

#[track_caller]
fn assert_contains_both_naming_styles(names: &HashSet<&str>, name_pair_assertion: impl Fn(&str, &str)) {
    let mut underscored_names_with_camel_case_pair = HashSet::new();
    for name in names {
        if identifier_naming_convention(name) == CAMEL_CASE_NAMING_CONVENTION {
            let underscored_name = correct_iso_bi_exceptions(&camel_case_to_underscored(name));
            assert!(
                names.contains(underscored_name.as_str()),
                "Missing underscored variation \"{underscored_name}\" for \"{name}\"."
            );
            assert!(underscored_names_with_camel_case_pair.insert(underscored_name.clone()));

            name_pair_assertion(name, &underscored_name);
        }
    }
    for name in names {
        if identifier_naming_convention(name) == LEGACY_NAMING_CONVENTION {
            assert!(
                underscored_names_with_camel_case_pair.contains(*name),
                "Missing camel case variation for \"{name}\"."
            );
        }
    }
}

fn correct_iso_bi_exceptions(underscored_name: &str) -> String {
    underscored_name.replace("_n_z", "_nz").replace("_f_z", "_fz")
}

/// `_CoreStringUtils.camelCaseToUnderscored`.
fn camel_case_to_underscored(camel_case_name: &str) -> String {
    let chars: Vec<char> = camel_case_name.chars().collect();
    let mut i = 0;
    while i < chars.len() && chars[i].is_lowercase() {
        i += 1;
    }
    if i == chars.len() {
        // No conversion needed
        return camel_case_name.to_string();
    }

    let mut sb: String = chars[..i].iter().collect();
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_uppercase() {
            sb.push('_');
            sb.push(c.to_ascii_lowercase());
        } else {
            sb.push(c);
        }
        i += 1;
    }
    sb
}

#[test]
fn camel_case_directives_non_strict() {
    let mut t = TemplateTest::default();
    t.strict_syntax = false;

    t.assert_output(
        "<list 1..4 as x><if x == 1>one <elseIf x == 2>two <elseif x == 3>three <else>other </if></list>",
        "one <elseIf x == 2>two other three other ",
    );
    t.assert_output(
        &("<escape x as x?upper_case>${'a'}<noEscape>${'b'}</noEscape></escape> ".to_string()
            + "<escape x as x?upper_case>${'a'}<noescape>${'b'}</noescape></escape>"),
        "A<noEscape>B</noEscape> Ab",
    );
    t.assert_output("<noParse>${1}</noParse> <noparse>${1}</noparse>", "<noParse>1</noParse> ${1}");
    t.assert_output(
        "<forEach x in 1..3>${x!'?'}</forEach> <foreach x in 1..3>${x}</foreach>",
        "<forEach x in 1..3>?</forEach> 123",
    );

    t.assert_output("<foreach x in 1..3>${x}</foreach> <#foreach x in 1..3>${x}</#foreach>", "123 123");
    t.assert_error_contains(
        "<foreach x in 1..3>${x}</foreach> <#forEach x in 1..3>${x}</#forEach>",
        &["naming convention", "legacy", "#forEach"],
    );
    t.assert_error_contains(
        "<#forEach x in 1..3>${x}</#forEach> <foreach x in 1..3>${x}</foreach>",
        &["naming convention", "camel", "foreach"],
    );

    camel_case_directives_on(&mut t);
}

#[test]
fn camel_case_directives() {
    camel_case_directives_on(&mut TemplateTest::default());
}

/// `camelCaseDirectives()` on the test's configuration (`camelCaseDirectivesNonStrict` calls it after its own part).
#[track_caller]
fn camel_case_directives_on(t: &mut TemplateTest) {
    camel_case_directives_squared(t, false);
    t.tag_syntax = TagSyntax::AutoDetect;
    camel_case_directives_squared(t, true);
}

#[track_caller]
fn camel_case_directives_squared(t: &TemplateTest, squared: bool) {
    t.assert_output(
        &sq(
            &("<#list 1..4 as x><#if x == 1>one <#elseIf x == 2>two <#elseIf x == 3>three ".to_string()
                + "<#else>more</#if></#list>"),
            squared,
        ),
        "one two three more",
    );
    t.assert_output(
        &sq(
            &("<#list 1..4 as x><#if x == 1>one <#elseif x == 2>two <#elseif x == 3>three ".to_string()
                + "<#else>more</#if></#list>"),
            squared,
        ),
        "one two three more",
    );

    t.assert_output(&sq("<#escape x as x?upperCase>${'a'}<#noEscape>${'b'}</#noEscape></#escape>", squared), "Ab");
    t.assert_output(&sq("<#escape x as x?upper_case>${'a'}<#noescape>${'b'}</#noescape></#escape>", squared), "Ab");

    t.assert_output(&sq("<#noParse></#noparse></#noParse>", squared), &sq("</#noparse>", squared));
    t.assert_output(&sq("<#noparse></#noParse></#noparse>", squared), &sq("</#noParse>", squared));

    t.assert_output(&sq("<#forEach x in 1..3>${x}</#forEach>", squared), "123");
    t.assert_output(&sq("<#foreach x in 1..3>${x}</#foreach>", squared), "123");
}

/// `squared(ftl, squared)`.
fn sq(ftl: &str, squared: bool) -> String {
    if squared { ftl.replace('<', "[").replace('>', "]") } else { ftl.to_string() }
}

#[test]
fn explicit_naming_convention() {
    let mut t = TemplateTest::default();
    explicit_naming_convention_squared(&mut t, false);
    explicit_naming_convention_squared(&mut t, true);
}

#[track_caller]
fn explicit_naming_convention_squared(t: &mut TemplateTest, squared: bool) {
    if squared {
        t.tag_syntax = TagSyntax::AutoDetect;
    }

    t.naming_convention = CAMEL_CASE_NAMING_CONVENTION;

    t.assert_error_contains(
        &sq("<#if true>t<#elseif false>f</#if>", squared),
        &["naming convention", "camel", "#elseif"],
    );
    t.assert_output(&sq("<#if true>t<#elseIf false>f</#if>", squared), "t");

    t.assert_error_contains(&sq("<#noparse>${x}</#noparse>", squared), &["naming convention", "camel", "#noparse"]);
    t.assert_output(&sq("<#noParse>${x}</#noParse>", squared), "${x}");

    t.assert_error_contains(
        &sq("<#escape x as -x><#noescape>${1}</#noescape></#escape>", squared),
        &["naming convention", "camel", "#noescape"],
    );
    t.assert_output(&sq("<#escape x as -x><#noEscape>${1}</#noEscape></#escape>", squared), "1");

    t.assert_error_contains(
        &sq("<#foreach x in 1..3>${x}</#foreach>", squared),
        &["naming convention", "camel", "#foreach"],
    );
    t.assert_output(&sq("<#forEach x in 1..3>${x}</#forEach>", squared), "123");

    // ---

    t.naming_convention = LEGACY_NAMING_CONVENTION;

    t.assert_error_contains(
        &sq("<#if true>t<#elseIf false>f</#if>", squared),
        &["naming convention", "legacy", "#elseIf"],
    );
    t.assert_output(&sq("<#if true>t<#elseif false>f</#if>", squared), "t");

    t.assert_error_contains(&sq("<#noParse>${x}</#noParse>", squared), &["naming convention", "legacy", "#noParse"]);
    t.assert_output(&sq("<#noparse>${x}</#noparse>", squared), "${x}");

    t.assert_error_contains(
        &sq("<#escape x as -x><#noEscape>${1}</#noEscape></#escape>", squared),
        &["naming convention", "legacy", "#noEscape"],
    );
    t.assert_output(&sq("<#escape x as -x><#noescape>${1}</#noescape></#escape>", squared), "1");

    t.assert_error_contains(
        &sq("<#forEach x in 1..3>${x}</#forEach>", squared),
        &["naming convention", "legacy", "#forEach"],
    );
    t.assert_output(&sq("<#foreach x in 1..3>${x}</#foreach>", squared), "123");
}

#[test]
fn inconsistent_auto_detected_naming_convention() {
    let t = TemplateTest::default();
    t.assert_error_contains("<#if x><#elseIf y><#elseif z></#if>", &["naming convention", "camel"]);
    t.assert_error_contains("<#if x><#elseif y><#elseIf z></#if>", &["naming convention", "legacy"]);
    t.assert_error_contains("<#if x><#elseIf y></#if><#noparse></#noparse>", &["naming convention", "camel"]);
    t.assert_error_contains("<#if x><#elseif y></#if><#noParse></#noParse>", &["naming convention", "legacy"]);
    t.assert_error_contains("<#if x><#elseif y><#elseIf z></#if>", &["naming convention", "legacy"]);
    t.assert_error_contains("<#escape x as x + 1><#noEscape></#noescape></#escape>", &["naming convention", "camel"]);
    t.assert_error_contains(
        "<#escape x as x + 1><#noEscape></#noEscape><#noescape></#noescape></#escape>",
        &["naming convention", "camel"],
    );
    t.assert_error_contains("<#escape x as x + 1><#noescape></#noEscape></#escape>", &["naming convention", "legacy"]);
    t.assert_error_contains(
        "<#escape x as x + 1><#noescape></#noescape><#noEscape></#noEscape></#escape>",
        &["naming convention", "legacy"],
    );
    t.assert_error_contains("<#forEach x in 1..3>${x}</#foreach>", &["naming convention", "camel"]);
    t.assert_error_contains(
        "<#forEach x in 1..3>${x}</#forEach><#foreach x in 1..3>${x}</#foreach>",
        &["naming convention", "camel"],
    );
    t.assert_error_contains("<#foreach x in 1..3>${x}</#forEach>", &["naming convention", "legacy"]);
    t.assert_error_contains(
        "<#foreach x in 1..3>${x}</#foreach><#forEach x in 1..3>${x}</#forEach>",
        &["naming convention", "legacy"],
    );

    t.assert_error_contains("${x?upperCase?is_string}", &["naming convention", "camel", "upperCase", "is_string"]);
    t.assert_error_contains("${x?upper_case?isString}", &["naming convention", "legacy", "upper_case", "isString"]);

    t.assert_error_contains(
        "<#setting outputEncoding='utf-8'>${x?is_string}",
        &["naming convention", "camel", "outputEncoding", "is_string"],
    );
    t.assert_error_contains(
        "<#setting output_encoding='utf-8'>${x?isString}",
        &["naming convention", "legacy", "output_encoding", "isString"],
    );

    t.assert_error_contains(
        "${x?isString}<#setting output_encoding='utf-8'>",
        &["naming convention", "camel", "isString", "output_encoding"],
    );
    t.assert_error_contains(
        "${x?is_string}<#setting outputEncoding='utf-8'>",
        &["naming convention", "legacy", "is_string", "outputEncoding"],
    );

    t.assert_error_contains(
        "${.outputEncoding}${x?is_string}",
        &["naming convention", "camel", "outputEncoding", "is_string"],
    );
    t.assert_error_contains(
        "${.output_encoding}${x?isString}",
        &["naming convention", "legacy", "output_encoding", "isString"],
    );

    t.assert_error_contains(
        "${x?upperCase}<#noparse></#noparse>",
        &["naming convention", "camel", "upperCase", "noparse"],
    );
    t.assert_error_contains(
        "${x?upper_case}<#noParse></#noParse>",
        &["naming convention", "legacy", "upper_case", "noParse"],
    );
}
