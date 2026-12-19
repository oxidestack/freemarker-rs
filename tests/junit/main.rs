//! Upstream's JUnit classes ported to Rust (docs/upstream-tests.md §4-§6).
//!
//! One module per upstream class, under a module per Java package (`freemarker.core` is `freemarker_core`), named
//! after the class in snake case; each Rust test keeps the upstream method's name in snake case and its template and
//! expected strings verbatim. A class's header states its ported/total upstream methods, how many pass, and names each
//! method not ported with the inventory's reason. A ported method that cannot pass yet is `#[ignore = "<reason>"]`, so
//! `cargo test` counts it as ignored and `--include-ignored` shows it red. Classes that extend `TemplateTest` use
//! [`template_test::TemplateTest`].

#[allow(dead_code)]
#[path = "../common/mod.rs"]
mod common;
#[allow(dead_code)]
mod monitored_template_loader;
#[allow(dead_code)]
mod template_test;

mod freemarker_cache {
    mod template_cache_test;
    mod template_name_format_test;
}

mod freemarker_core {
    mod absolute_template_name_bi_test;
    mod args_special_variable_test;
    mod arithmetic_engine_test;
    mod ast_based_error_messages_test;
    mod attempt_logging_test;
    mod break_and_continue_placement_test;
    mod c_and_cn_built_in_test;
    mod c_format_template_test;
    mod c_template_number_format_test;
    mod caller_template_name_test;
    mod camel_case_test;
    mod capturing_assignment_test;
    mod combined_markup_output_format_test;
    mod core_locale_utils_test;
    mod date_format_test;
    mod default_truncate_builtin_algorithm_test;
    mod encoding_override_test;
    mod end_tag_syntax_test;
    mod eval_json_built_in_test;
    mod extended_decimal_format_test;
    mod filter_bi_test;
    mod get_optional_template_test;
    mod header_parsing_test;
    mod html_output_format_test;
    mod include_and_import_test;
    mod interpolation_syntax_test;
    mod interpret_and_eval_template_name_test;
    mod interpret_setting_inheritance_test;
    mod iterator_issues_test;
    mod json_parser_test;
    mod lambda_parsing_test;
    mod lamda_and_escape_test;
    mod list_break_continue_test;
    mod list_errors_test;
    mod list_with_stream_like_builtins_test;
    mod map_bi_test;
    mod min_max_bi_test;
    mod misc_error_messages_test;
    mod null_transparency_test;
    mod number_bi_test;
    mod number_format_test;
    mod output_format_test;
    mod parse_time_parameter_bi_error_messages_test;
    mod parsing_error_messages_test;
    mod rtf_output_format_test;
    mod sequence_built_in_test;
    mod special_variable_test;
    mod sql_time_zone_test;
    mod string_literal_interpolation_test;
    mod tab_size_test;
    mod tag_syntax_variations_test;
    mod take_while_and_drop_while_bi_test;
    mod template_name_special_variables_test;
    mod truncate_built_in_test;
    mod type_error_messages_test;
    mod unclosed_comment_test;
    mod whitespace_stripping_test;
    mod with_args_built_in_test;
    mod xhtml_output_format_test;
    mod xml_output_format_test;
}

mod freemarker_ext_beans {
    mod common_supertype_for_unwrapping_hint_test;
    mod default_object_wrapper_member_access_policy_test;
    mod error_messages_test;
    mod get_property_name_from_reader_method_name_test;
    mod is_more_specific_parameter_type_test;
    mod misc_numerical_operations_test;
}

mod freemarker_template {
    mod actual_naming_convetion_test;
    mod actual_tag_syntax_test;
    mod configuration_test;
    mod custom_attribute_test;
    mod default_object_wrapper_test;
    mod exception_test;
    mod incude_from_nameless_test;
    mod template_lookup_strategy_test;
    mod template_not_found_message_test;
}

mod freemarker_template_utility {
    mod date_util_test;
    mod string_util_test;
}

mod freemarker_manual {
    mod absolute_template_name_bi_example;
    mod auto_escaping_example;
    mod with_args_examples;
    mod with_args_last_examples;
}

/// Each ported class with its ported and total upstream methods (its header names the rest), printed by
/// [`tally`] so that CI shows how much of each class is ported; how many pass is cargo's count for the module.
const CLASSES: &[(&str, usize, usize)] = &[
    ("freemarker.cache.TemplateCacheTest", 4, 9),
    ("freemarker.cache.TemplateNameFormatTest", 4, 5),
    ("freemarker.core.AbsoluteTemplateNameBITest", 1, 1),
    ("freemarker.core.ArgsSpecialVariableTest", 11, 11),
    ("freemarker.core.ArithmeticEngineTest", 6, 6),
    ("freemarker.core.ASTBasedErrorMessagesTest", 6, 6),
    ("freemarker.core.AttemptLoggingTest", 1, 3),
    ("freemarker.core.BreakAndContinuePlacementTest", 3, 3),
    ("freemarker.core.CallerTemplateNameTest", 10, 10),
    ("freemarker.core.CamelCaseTest", 16, 16),
    ("freemarker.core.CAndCnBuiltInTest", 5, 5),
    ("freemarker.core.CapturingAssignmentTest", 4, 4),
    ("freemarker.core.CFormatTemplateTest", 2, 3),
    ("freemarker.core.CombinedMarkupOutputFormatTest", 9, 12),
    ("freemarker.core.CoreLocaleUtilsTest", 1, 1),
    ("freemarker.core.CTemplateNumberFormatTest", 5, 5),
    ("freemarker.core.DateFormatTest", 5, 14),
    ("freemarker.core.DefaultTruncateBuiltinAlgorithmTest", 15, 16),
    ("freemarker.core.EncodingOverrideTest", 3, 3),
    ("freemarker.core.EndTagSyntaxTest", 2, 2),
    ("freemarker.core.EvalJsonBuiltInTest", 1, 1),
    ("freemarker.core.ExtendedDecimalFormatTest", 6, 6),
    ("freemarker.core.FilterBiTest", 7, 7),
    ("freemarker.core.GetOptionalTemplateTest", 7, 7),
    ("freemarker.core.HeaderParsingTest", 1, 1),
    ("freemarker.core.HTMLOutputFormatTest", 6, 9),
    ("freemarker.core.IncludeAndImportTest", 6, 12),
    ("freemarker.core.InterpolationSyntaxTest", 7, 7),
    ("freemarker.core.InterpretAndEvalTemplateNameTest", 2, 2),
    ("freemarker.core.InterpretSettingInheritanceTest", 3, 3),
    ("freemarker.core.IteratorIssuesTest", 4, 10),
    ("freemarker.core.JSONParserTest", 9, 9),
    ("freemarker.core.LambdaParsingTest", 1, 1),
    ("freemarker.core.LamdaAndEscapeTest", 2, 2),
    ("freemarker.core.ListBreakContinueTest", 2, 2),
    ("freemarker.core.ListErrorsTest", 9, 9),
    ("freemarker.core.ListWithStreamLikeBuiltinsTest", 2, 2),
    ("freemarker.core.MapBiTest", 8, 8),
    ("freemarker.core.MinMaxBITest", 3, 3),
    ("freemarker.core.MiscErrorMessagesTest", 6, 7),
    ("freemarker.core.NullTransparencyTest", 2, 2),
    ("freemarker.core.NumberBiTest", 2, 2),
    ("freemarker.core.NumberFormatTest", 3, 18),
    ("freemarker.core.OutputFormatTest", 24, 33),
    ("freemarker.core.ParseTimeParameterBIErrorMessagesTest", 2, 2),
    ("freemarker.core.ParsingErrorMessagesTest", 6, 6),
    ("freemarker.core.RTFOutputFormatTest", 5, 8),
    ("freemarker.core.SequenceBuiltInTest", 3, 3),
    ("freemarker.core.SpecialVariableTest", 4, 4),
    ("freemarker.core.SQLTimeZoneTest", 10, 10),
    ("freemarker.core.StringLiteralInterpolationTest", 6, 7),
    ("freemarker.core.TabSizeTest", 4, 4),
    ("freemarker.core.TagSyntaxVariationsTest", 1, 1),
    ("freemarker.core.TakeWhileAndDropWhileBiTest", 4, 4),
    ("freemarker.core.TemplateNameSpecialVariablesTest", 9, 9),
    ("freemarker.core.TruncateBuiltInTest", 8, 8),
    ("freemarker.core.TypeErrorMessagesTest", 2, 3),
    ("freemarker.core.UnclosedCommentTest", 2, 2),
    ("freemarker.core.WhitespaceStrippingTest", 3, 3),
    ("freemarker.core.WithArgsBuiltInTest", 18, 18),
    ("freemarker.core.XHTMLOutputFormatTest", 3, 4),
    ("freemarker.core.XMLOutputFormatTest", 3, 4),
    ("freemarker.ext.beans.CommonSupertypeForUnwrappingHintTest", 7, 11),
    ("freemarker.ext.beans.DefaultObjectWrapperMemberAccessPolicyTest", 4, 18),
    ("freemarker.ext.beans.ErrorMessagesTest", 2, 2),
    ("freemarker.ext.beans.GetPropertyNameFromReaderMethodNameTest", 1, 1),
    ("freemarker.ext.beans.IsMoreSpecificParameterTypeTest", 1, 2),
    ("freemarker.ext.beans.MiscNumericalOperationsTest", 1, 2),
    ("freemarker.manual.AbsoluteTemplateNameBIExample", 1, 1),
    ("freemarker.manual.AutoEscapingExample", 8, 8),
    ("freemarker.manual.WithArgsExamples", 1, 1),
    ("freemarker.manual.WithArgsLastExamples", 1, 1),
    ("freemarker.template.ActualNamingConvetionTest", 3, 3),
    ("freemarker.template.ActualTagSyntaxTest", 3, 3),
    ("freemarker.template.ConfigurationTest", 3, 58),
    ("freemarker.template.CustomAttributeTest", 3, 7),
    ("freemarker.template.DefaultObjectWrapperTest", 3, 24),
    ("freemarker.template.ExceptionTest", 2, 4),
    ("freemarker.template.IncudeFromNamelessTest", 1, 1),
    ("freemarker.template.TemplateLookupStrategyTest", 4, 7),
    ("freemarker.template.TemplateNotFoundMessageTest", 1, 7),
    ("freemarker.template.utility.DateUtilTest", 15, 15),
    ("freemarker.template.utility.StringUtilTest", 17, 21),
];

#[test]
fn tally() {
    let (mut ported, mut total) = (0, 0);
    for (class, p, t) in CLASSES {
        println!("junit: {class}: {p}/{t} methods ported");
        ported += p;
        total += t;
    }
    println!("junit: {} classes, {ported}/{total} upstream methods ported", CLASSES.len());
}

/// The module file of `class` (`freemarker.core.HTMLOutputFormatTest` is `freemarker_core/html_output_format_test.rs`).
fn class_file(class: &str) -> std::path::PathBuf {
    let (package, name) = class.rsplit_once('.').unwrap();
    let chars: Vec<char> = name.chars().collect();
    let mut snake = String::new();
    for (i, c) in chars.iter().enumerate() {
        let boundary = i > 0
            && c.is_ascii_uppercase()
            && (!chars[i - 1].is_ascii_uppercase() || chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase()));
        if boundary {
            snake.push('_');
        }
        snake.push(c.to_ascii_lowercase());
    }
    [env!("CARGO_MANIFEST_DIR"), "tests/junit", &package.replace('.', "_"), &format!("{snake}.rs")].iter().collect()
}

/// Each class's header says `Ported X of Y` with the X and Y of its [`CLASSES`] row.
#[test]
fn headers_agree_with_tally() {
    let header = regex::Regex::new(r"Ported (\d+) of (\d+) upstream methods").unwrap();
    let mut wrong = Vec::new();
    for (class, p, t) in CLASSES {
        let file = class_file(class);
        let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let found = header.captures(&text).map(|c| (c[1].parse::<usize>().unwrap(), c[2].parse::<usize>().unwrap()));
        if found != Some((*p, *t)) {
            wrong.push(format!("{class}: header {found:?}, tally ({p}, {t})"));
        }
    }
    assert!(wrong.is_empty(), "headers disagree with the tally:\n{}", wrong.join("\n"));
}
