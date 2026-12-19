//! `freemarker.core.InterpolationSyntaxTest` (`test/core/InterpolationSyntaxTest.java`): the legacy (`${}` and
//! `#{}`), dollar (`${}` only) and square bracket (`[=]`) interpolation syntaxes, in templates, string literals,
//! `?interpret` and `?eval`, and the legacy tag closing glitch (`<#if x]`) up to incompatible_improvements 2.3.27.
//!
//! Ported 7 of 7 upstream methods; 7 pass.
//! The inventory had the dollar and square bracket methods and halves out (`setInterpolationSyntax`, java-config);
//! freemarker-rs parses with `interpolation_syntax`, so every method is ported whole. `Template.dump` is the root
//! element's canonical form; freemarker-rs has it for interpolations only (`dump_interpolation`), and
//! `squareBracketInterpolationSyntaxTest`'s dumped template is a single interpolation.

use freemarker::lexer::InterpolationSyntax;
use freemarker::parser::TagSyntax;

use crate::template_test::{TemplateTest, V_2_3_27, V_2_3_28};

const LEGACY_INTERPOLATION_SYNTAX: InterpolationSyntax = InterpolationSyntax::Legacy;
const DOLLAR_INTERPOLATION_SYNTAX: InterpolationSyntax = InterpolationSyntax::Dollar;
const SQUARE_BRACKET_INTERPOLATION_SYNTAX: InterpolationSyntax = InterpolationSyntax::SquareBracket;

#[test]
fn legacy_interpolation_syntax_test() {
    let t = TemplateTest::default();
    // The default is: getConfiguration().setInterpolationSyntax(Configuration.LEGACY_INTERPOLATION_SYNTAX);

    t.assert_output("${1} #{1} [=1]", "1 1 [=1]");
    t.assert_output("${{'x': 1}['x']} #{{'x': 1}['x']} [={'x': 1}['x']]", "1 1 [={'x': 1}['x']]");

    t.assert_output("${'a[=1]b'}", "a[=1]b");
    t.assert_output("${'a${1}#{2}b'}", "a12b");
    t.assert_output("${'a${1}#{2}b[=3]'}", "a12b[=3]");

    t.assert_output("<@r'${1} #{1} [=1]'?interpret />", "1 1 [=1]");
    t.assert_output("${'\"${1} #{1} [=1]\"'?eval}", "1 1 [=1]");

    t.assert_output("<#setting booleanFormat='y,n'>${2>1}", "y"); // Not an error since 2.3.28
    t.assert_output("[#ftl][#setting booleanFormat='y,n']${2>1}", "y"); // Not an error since 2.3.28
}

#[test]
fn dollar_interpolation_syntax_test() {
    let mut t = TemplateTest::default();
    t.interpolation_syntax = DOLLAR_INTERPOLATION_SYNTAX;

    t.assert_output("${1} #{1} [=1]", "1 #{1} [=1]");
    t.assert_output("${{'x': 1}['x']} #{{'x': 1}['x']} [={'x': 1}['x']]", "1 #{{'x': 1}['x']} [={'x': 1}['x']]");

    t.assert_output("${'a[=1]b'}", "a[=1]b");
    t.assert_output("${'a${1}#{2}b'}", "a1#{2}b");
    t.assert_output("${'a${1}#{2}b[=3]'}", "a1#{2}b[=3]");

    t.assert_output("<@r'${1} #{1} [=1]'?interpret />", "1 #{1} [=1]");
    t.assert_output("${'\"${1} #{1} [=1]\"'?eval}", "1 #{1} [=1]");
}

#[test]
fn square_bracket_interpolation_syntax_test() {
    let mut t = TemplateTest::default();
    t.interpolation_syntax = SQUARE_BRACKET_INTERPOLATION_SYNTAX;

    t.assert_output("${1} #{1} [=1]", "${1} #{1} 1");
    t.assert_output("${{'x': 1}['x']} #{{'x': 1}['x']} [={'x': 1}['x']]", "${{'x': 1}['x']} #{{'x': 1}['x']} 1");

    t.assert_output("[=1]][=2]]", "1]2]");
    t.assert_output("[= 1 ][= <#-- c --> 2 <#-- c --> ]", "12");
    t.assert_output("[ =1]", "[ =1]");

    // Legacy tag closing glitch is not emulated with this:
    t.assert_error_contains("<#if [true][0]]></#if>", &["\"]\"", "nothing open"]);

    t.tag_syntax = TagSyntax::SquareBracket;
    t.assert_output("[#if [true][0]]>[/#if]", ">");
    t.assert_output("[=1][=2]${3}", "12${3}");
    t.tag_syntax = TagSyntax::AngleBracket;
    t.assert_output("[#ftl][#if [true][0]]>[/#if]", ">");
    t.assert_output("[#ftl][=1][=2]${3}", "12${3}");

    t.assert_output("[='a[=1]b']", "a1b");
    t.assert_output("[='a${1}#{2}b']", "a${1}#{2}b");
    t.assert_output("[='a${1}#{2}b[=3]']", "a${1}#{2}b3");

    t.assert_output("<@r'${1} #{1} [=1]'?interpret />", "${1} #{1} 1");
    t.assert_output("[='\"${1} #{1} [=1]\"'?eval]", "${1} #{1} 1");

    t.assert_error_contains("[=", &["end of file"]);
    t.assert_error_contains("[=1", &["unclosed \"[\""]);

    t.assert_output("<#setting booleanFormat='y,n'>[=2>1]", "y");
    t.assert_output("[#ftl][#setting booleanFormat='y,n'][=2>1]", "y");

    t.assert_output("[='[\\=1]']", "[=1]");
    t.assert_output("[='[\\=1][=2]']", "12"); // Usual legacy interpolation escaping glitch...
    t.assert_output("[=r'[=1]']", "[=1]");

    // `new Template(null, ...).dump(sw)`: the root element's canonical form; the root is the interpolation.
    let template = freemarker::parse("[= 1 + '[= 2 ]' ]", None, &t.parser_config()).expect("parses");
    assert_eq!("[=1 + \"[=2]\"]", template.root.dump_interpolation(true, false));
}

#[test]
fn square_bracket_tag_syntax_still_works() {
    let mut t = TemplateTest::default();
    t.tag_syntax = TagSyntax::SquareBracket;
    // Upstream loops over the three syntaxes without setting them; ported as written.
    for _syntax in [LEGACY_INTERPOLATION_SYNTAX, DOLLAR_INTERPOLATION_SYNTAX, SQUARE_BRACKET_INTERPOLATION_SYNTAX] {
        t.assert_output("[#if [true][0]]t[#else]f[/#if]", "t");
        t.assert_output("[@r'[#if [true][0]]t[#else]f[/#if]'?interpret /]", "t");
    }
}

#[test]
fn legacy_tag_syntax_glitch_still_works_test() {
    let bad_ftl1 = "<#if [true][0]]OK</#if>";
    let bad_ftl2 = "<#if true>OK</#if]";
    let bad_ftl3 = "<#assign x = 'OK'/]${x}";
    let bad_ftl4 = " <#t/]OK\n";

    let mut t = TemplateTest::default();
    t.incompatible_improvements = V_2_3_27;
    for syntax in [LEGACY_INTERPOLATION_SYNTAX, DOLLAR_INTERPOLATION_SYNTAX] {
        t.interpolation_syntax = syntax;
        t.assert_output(bad_ftl1, "OK");
        t.assert_output(bad_ftl2, "OK");
        t.assert_output(bad_ftl3, "OK");
        t.assert_output(bad_ftl4, "OK");
    }

    // Legacy tag closing glitch is not emulated with this:
    t.interpolation_syntax = SQUARE_BRACKET_INTERPOLATION_SYNTAX;
    t.assert_error_contains(bad_ftl1, &["\"]\""]);
    t.assert_error_contains(bad_ftl2, &["\"]\""]);
    t.assert_error_contains(bad_ftl3, &["\"]\""]);
    t.assert_error_contains(bad_ftl4, &["\"]\""]);

    t.interpolation_syntax = LEGACY_INTERPOLATION_SYNTAX;
    t.incompatible_improvements = V_2_3_28;
    t.assert_error_contains(bad_ftl1, &["\"]\""]);
    t.assert_error_contains(bad_ftl2, &["\"]\""]);
    t.assert_error_contains(bad_ftl3, &["\"]\""]);
    t.assert_error_contains(bad_ftl4, &["\"]\""]);
}

#[test]
fn error_messages_are_square_bracket_interpolation_syntax_aware_test() {
    let t = TemplateTest::default();
    t.assert_error_contains("<#if ${x}></#if>", &["${...}", "${myExpression}"]);
    t.assert_error_contains("<#if #{x}></#if>", &["#{...}", "#{myExpression}"]);
    t.assert_error_contains("<#if [=x]></#if>", &["[=...]", "[=myExpression]"]);
}

#[test]
fn unclosed_syntax_error_test() {
    let mut t = TemplateTest::default();
    t.assert_error_contains("${1", &["unclosed \"{\""]);

    t.interpolation_syntax = SQUARE_BRACKET_INTERPOLATION_SYNTAX;
    t.assert_error_contains("[=1", &["unclosed \"[\""]);
}
