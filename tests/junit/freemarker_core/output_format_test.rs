//! `freemarker.core.OutputFormatTest` (`test/core/OutputFormatTest.java`): output formats and auto-escaping as
//! templates see them: `#ftl output_format`/`auto_esc`, `#outputformat`, `#autoesc`/`#noautoesc`,
//! `?esc`/`?no_esc`/`?markup_string`, markup output values in concatenation and string literals, and the built-ins
//! and directives banned while auto-escaping.
//!
//! Ported 24 of 33 upstream methods; 24 pass.
//! `testNumericalInterpolation` and `testOutputFormatDirective` are ported without their assertions on the custom
//! `dummy` output format (`DummyOutputFormat`, registered with `setRegisteredCustomOutputFormats`, which Keycloak
//! never does); the unregistered-`dummy` error of the latter is kept.
//! Not ported (inventory: configuration Keycloak never sets and templates cannot set: template configurations,
//! `output_format`/`auto_escaping_policy` layering, custom output formats, incompatible_improvements 2.3.24's
//! `.ftlh`/`.ftlx` recognition as a setting under test): `testOutputFormatSettingLayers`,
//! `testStandardFileExtensions`, `testStandardFileExtensionsSettingOverriding`,
//! `testStandardFileExtensionsWithConstructor`, `testStandardFileExtensionsFormatterImplOverriding`,
//! `testAutoEscapingSettingLayers`, `testUnparsedTemplate` (`Template.getPlainTextTemplate`, a Java API),
//! `testMixedContent` and `testAutoEscPolicy` (custom output formats).
//!
//! The class's configuration (`createConfiguration`) is incompatible_improvements 2.3.24, so `*.ftlh`/`*.ftlx` names
//! select HTML/XML; the asserted escaping doesn't depend on incompatible_improvements.

use std::rc::Rc;

use freemarker::OutputFormat;
use freemarker::ast::AutoEscapingPolicy;
use freemarker::model::{Model, SimpleScalar};

use crate::template_test::{TemplateTest, V_2_3_0, V_2_3_24};

/// `createConfiguration()`.
fn template_test() -> TemplateTest {
    let mut t = TemplateTest::new(V_2_3_24);
    t.template_configurations.push(("*.xml".into(), OutputFormat::Xml));
    let mo = |of: OutputFormat, plain: Option<&str>, markup: Option<&str>| -> Model {
        Rc::new(match (plain, markup) {
            (Some(p), _) => of.from_plain_text_by_escaping(p),
            (_, Some(m)) => of.from_markup(m),
            _ => unreachable!(),
        })
    };
    t.shared.push(("rtfPlain".into(), mo(OutputFormat::Rtf, Some("\\par a & b"), None)));
    t.shared.push(("rtfMarkup".into(), mo(OutputFormat::Rtf, None, Some("\\par c"))));
    t.shared.push(("htmlPlain".into(), mo(OutputFormat::Html, Some("a < {h'}"), None)));
    t.shared.push(("htmlMarkup".into(), mo(OutputFormat::Html, None, Some("<p>c"))));
    t.shared.push(("xmlPlain".into(), mo(OutputFormat::Xml, Some("a < {x'}"), None)));
    t.shared.push(("xmlMarkup".into(), mo(OutputFormat::Xml, None, Some("<p>c</p>"))));
    t
}

#[test]
fn test_numerical_interpolation() {
    let t = template_test();
    // The two assertions on the custom `dummy` output format are not ported (see the header).
    t.assert_output("<#ftl outputFormat='plainText'>#{1.5}", "1.5");
    t.assert_output("<#ftl outputFormat='HTML'>#{1.5}", "1.5");
    t.assert_output("#{1.5}", "1.5");
}

#[test]
fn test_undefined_output_format() {
    let t = template_test();
    t.assert_output("${'a < b'}; ${htmlPlain}; ${htmlMarkup}", "a < b; a &lt; {h&#39;}; <p>c");
    t.assert_error_contains("${'x'?esc}", &["undefined", "escaping", "?esc"]);
    t.assert_error_contains("${'x'?noEsc}", &["undefined", "escaping", "?noEsc"]);
}

#[test]
fn test_plain_text_output_format() {
    let t = template_test();
    t.assert_output("<#ftl outputFormat='plainText'>${'a < b'}; ${htmlPlain}", "a < b; a < {h'}");
    t.assert_error_contains("<#ftl outputFormat='plainText'>${htmlMarkup}", &["plainText", "HTML", "conversion"]);
    t.assert_error_contains("<#ftl outputFormat='plainText'>${'x'?esc}", &["plainText", "escaping", "?esc"]);
    t.assert_error_contains("<#ftl outputFormat='plainText'>${'x'?noEsc}", &["plainText", "escaping", "?noEsc"]);
}

#[test]
fn test_auto_escaping_on_mos() {
    let mut t = template_test();
    for auto_esc in 0..2 {
        let common_auto_esc_ftl = "<#ftl outputFormat='HTML'>${'&'}";
        if auto_esc == 0 {
            // Cfg default is autoEscaping true
            t.assert_output(common_auto_esc_ftl, "&amp;");
        } else {
            t.auto_escaping_policy = AutoEscapingPolicy::Disable;
            t.assert_output(common_auto_esc_ftl, "&");
        }

        t.assert_output(
            &("<#ftl outputFormat='RTF'>".to_string() + "${rtfPlain} ${rtfMarkup} " + "${htmlPlain} " + "${xmlPlain}"),
            &("\\\\par a & b \\par c ".to_string() + "a < \\{h'\\} " + "a < \\{x'\\}"),
        );
        t.assert_output(
            &("<#ftl outputFormat='HTML'>".to_string()
                + "${htmlPlain} ${htmlMarkup} "
                + "${xmlPlain} "
                + "${rtfPlain}"),
            &("a &lt; {h&#39;} <p>c ".to_string() + "a &lt; {x&#39;} " + "\\par a &amp; b"),
        );
        t.assert_output(
            &("<#ftl outputFormat='XML'>".to_string() + "${xmlPlain} ${xmlMarkup} " + "${htmlPlain} " + "${rtfPlain}"),
            &("a &lt; {x&apos;} <p>c</p> ".to_string() + "a &lt; {h&apos;} " + "\\par a &amp; b"),
        );
        t.assert_error_contains("<#ftl outputFormat='RTF'>${htmlMarkup}", &["output format", "RTF", "HTML"]);
        t.assert_error_contains("<#ftl outputFormat='RTF'>${xmlMarkup}", &["output format", "RTF", "XML"]);
        t.assert_error_contains("<#ftl outputFormat='HTML'>${rtfMarkup}", &["output format", "HTML", "RTF"]);
        t.assert_error_contains("<#ftl outputFormat='HTML'>${xmlMarkup}", &["output format", "HTML", "XML"]);
        t.assert_error_contains("<#ftl outputFormat='XML'>${rtfMarkup}", &["output format", "XML", "RTF"]);
        t.assert_error_contains("<#ftl outputFormat='XML'>${htmlMarkup}", &["output format", "XML", "HTML"]);

        for has_header in 0..2 {
            t.assert_output(
                &((if has_header == 1 { "<#ftl outputFormat='undefined'>" } else { "" }).to_string()
                    + "${xmlPlain} ${xmlMarkup} "
                    + "${htmlPlain} ${htmlMarkup} "
                    + "${rtfPlain} ${rtfMarkup}"),
                &("a &lt; {x&apos;} <p>c</p> ".to_string() + "a &lt; {h&#39;} <p>c " + "\\\\par a & b \\par c"),
            );
        }
    }
}

#[test]
fn test_string_literals_use_undefined_of() {
    let mut t = template_test();
    let expected_out = "&amp; (&) &amp;";
    let ftl = "<#ftl outputFormat='XML'>${'&'} ${\"(${'&'})\"?noEsc} ${'&'}";

    t.assert_output(ftl, expected_out);

    t.add_template("t.xml", ftl);
    t.assert_output_for_named("t.xml", expected_out);
}

#[test]
fn test_string_literal_interpolation() {
    let t = template_test();
    // `new Template(null, ..., cfg).getOutputFormat()` is XML:
    let parsed = freemarker::parse(
        "<#ftl outputFormat='XML'>${'&'} ${\"(${'&'})\"?noEsc}",
        None,
        &freemarker::ParserConfig { incompatible_improvements: V_2_3_24, ..Default::default() },
    )
    .unwrap();
    assert_eq!(OutputFormat::Xml, parsed.output_format);

    t.assert_output("${.outputFormat} ${'${.outputFormat}'} ${.outputFormat}", "undefined undefined undefined");
    t.assert_output(
        "<#ftl outputFormat='HTML'>${.outputFormat} ${'${.outputFormat}'} ${.outputFormat}",
        "HTML HTML HTML",
    );
    t.assert_output(
        "${.outputFormat} <#outputFormat 'XML'>${'${.outputFormat}'}</#outputFormat> ${.outputFormat}",
        "undefined XML undefined",
    );
    t.assert_output("${'foo ${xmlPlain}'}", "foo a &lt; {x&apos;}");
    t.assert_output("${'${xmlMarkup}'}", "<p>c</p>");
    t.assert_error_contains("${'${\"x\"?esc}'}", &["?esc", "undefined"]);
    t.assert_output(
        "<#ftl outputFormat='XML'>${'${xmlMarkup?esc} ${\"<\"?esc} ${\">\"} ${\"&amp;\"?noEsc}'}",
        "<p>c</p> &lt; &gt; &amp;",
    );
}

#[test]
fn test_string_bis_fail() {
    let t = template_test();
    t.assert_error_contains("<#ftl outputFormat='HTML'>${'<b>foo</b>'?esc?upperCase}", &["string", "markup_output"]);
}

#[test]
fn test_concat_with_mos() {
    let t = template_test();
    t.assert_output(
        "${'\\'' + htmlMarkup} ${htmlMarkup + '\\''} ${htmlMarkup + htmlMarkup}",
        "&#39;<p>c <p>c&#39; <p>c<p>c",
    );
    t.assert_output(
        "${'\\'' + htmlPlain} ${htmlPlain + '\\''} ${htmlPlain + htmlPlain}",
        "&#39;a &lt; {h&#39;} a &lt; {h&#39;}&#39; a &lt; {h&#39;}a &lt; {h&#39;}",
    );
    t.assert_error_contains("<#ftl outputFormat='XML'>${'\\'' + htmlMarkup}", &["HTML", "XML", "conversion"]);
    t.assert_error_contains("${xmlMarkup + htmlMarkup}", &["HTML", "XML", "Conversion", "common"]);
    t.assert_output("${xmlMarkup + htmlPlain}", "<p>c</p>a &lt; {h&apos;}");
    t.assert_output("${xmlPlain + htmlMarkup}", "a &lt; {x&#39;}<p>c");
    t.assert_output("${xmlPlain + htmlPlain}", "a &lt; {x&apos;}a &lt; {h&apos;}");
    t.assert_output("${xmlPlain + htmlPlain + '\\''}", "a &lt; {x&apos;}a &lt; {h&apos;}&apos;");
    t.assert_output("${htmlPlain + xmlPlain + '\\''}", "a &lt; {h&#39;}a &lt; {x&#39;}&#39;");
    t.assert_output("${xmlPlain + htmlPlain + '\\''}", "a &lt; {x&apos;}a &lt; {h&apos;}&apos;");
    t.assert_output(
        "<#ftl outputFormat='XML'>${htmlPlain + xmlPlain + '\\''}",
        "a &lt; {h&apos;}a &lt; {x&apos;}&apos;",
    );
    t.assert_output("<#ftl outputFormat='RTF'>${htmlPlain + xmlPlain + '\\''}", "a < \\{h'\\}a < \\{x'\\}'");
    t.assert_output("<#ftl outputFormat='XML'>${'\\'' + htmlPlain}", "&apos;a &lt; {h&apos;}");
    t.assert_output("<#ftl outputFormat='HTML'>${'\\'' + htmlPlain}", "&#39;a &lt; {h&#39;}");
    t.assert_output("<#ftl outputFormat='HTML'>${'\\'' + xmlPlain}", "&#39;a &lt; {x&#39;}");
    t.assert_output("<#ftl outputFormat='RTF'>${'\\'' + xmlPlain}", "'a < \\{x'\\}");

    t.assert_output("<#assign x = '\\''><#assign x += xmlMarkup>${x}", "&apos;<p>c</p>");
    t.assert_output("<#assign x = xmlMarkup><#assign x += '\\''>${x}", "<p>c</p>&apos;");
    t.assert_output("<#assign x = xmlMarkup><#assign x += htmlPlain>${x}", "<p>c</p>a &lt; {h&apos;}");
    t.assert_error_contains(
        "<#assign x = xmlMarkup><#assign x += htmlMarkup>${x}",
        &["HTML", "XML", "Conversion", "common"],
    );
}

#[test]
fn test_block_assignment() {
    let t = template_test();
    for d in ["assign", "global", "local"] {
        let common_ftl = "<#macro m>".to_string()
            + "<#"
            + d
            + " x><p>${'&'}</#"
            + d
            + ">${x?isString?c} ${x} ${'&'} "
            + "<#"
            + d
            + " x></#"
            + d
            + ">${x?isString?c}"
            + "</#macro><@m />";
        t.assert_output(&common_ftl, "true <p>& & true");
        t.assert_output(&("<#ftl outputFormat='HTML'>".to_string() + &common_ftl), "false <p>&amp; &amp; false");
    }
}

#[test]
fn test_special_variables() {
    let mut t = template_test();
    let common_ftl = "${.outputFormat} ${.autoEsc?c}";

    t.add_template("t.ftlx", common_ftl);
    t.assert_output_for_named("t.ftlx", "XML true");

    t.add_template("t.ftlh", common_ftl);
    t.assert_output_for_named("t.ftlh", "HTML true");

    t.add_template("t.ftl", common_ftl);
    t.assert_output_for_named("t.ftl", "undefined false");

    t.add_template("tX.ftl", &("<#ftl outputFormat='XML'>".to_string() + common_ftl));
    t.add_template("tX.ftlx", common_ftl);
    t.assert_output_for_named("t.ftlx", "XML true");

    t.add_template("tN.ftl", &("<#ftl outputFormat='RTF' autoEsc=false>".to_string() + common_ftl));
    t.assert_output_for_named("tN.ftl", "RTF false");

    t.assert_output("${.output_format} ${.auto_esc?c}", "undefined false");
}

#[test]
fn test_esc_and_no_esc_bi_basics() {
    let mut t = template_test();
    let common_ftl = "${'<x>'} ${'<x>'?esc} ${'<x>'?noEsc}";
    t.add_template("t.ftlh", common_ftl);
    t.add_template("t-noAuto.ftlh", &("<#ftl autoEsc=false>".to_string() + common_ftl));
    t.add_template("t.ftl", common_ftl);
    t.assert_output_for_named("t.ftlh", "&lt;x&gt; &lt;x&gt; <x>");
    t.assert_output_for_named("t-noAuto.ftlh", "<x> &lt;x&gt; <x>");
    t.assert_error_contains_for_named("t.ftl", &["output format", "undefined"]);
}

#[test]
fn test_esc_and_no_esc_bis_on_mos() {
    let t = template_test();
    let xml_hdr = "<#ftl outputFormat='XML'>";

    t.assert_output(
        &(xml_hdr.to_string() + "${'&'?esc?esc} ${'&'?esc?noEsc} ${'&'?noEsc?esc} ${'&'?noEsc?noEsc}"),
        "&amp; &amp; & &",
    );

    for bi in ["esc", "noEsc"] {
        t.assert_output(&(xml_hdr.to_string() + "${rtfPlain?" + bi + "}"), "\\par a &amp; b");
        t.assert_output(&(xml_hdr.to_string() + "<#setting numberFormat='0.0'>${1?" + bi + "}"), "1.0");
        t.assert_output(
            &(xml_hdr.to_string() + "<#setting booleanFormat='&y,&n'>${true?" + bi + "}"),
            if bi == "esc" { "&amp;y" } else { "&y" },
        );
        t.assert_error_contains(
            &(xml_hdr.to_string() + "${rtfMarkup?" + bi + "}"),
            &[&format!("?{bi}"), "output format", "RTF", "XML"],
        );
        t.assert_error_contains(&(xml_hdr.to_string() + "${noSuchVar?" + bi + "}"), &["noSuchVar", "null or missing"]);
        t.assert_error_contains(
            &(xml_hdr.to_string() + "${[]?" + bi + "}"),
            &[&format!("?{bi}"), "xpected", "string", "sequence"],
        );
    }
}

#[test]
fn test_markup_string_bi() {
    let t = template_test();
    t.assert_output("${htmlPlain?markupString} ${htmlMarkup?markupString}", "a &lt; {h&#39;} <p>c");
    t.assert_error_contains("${noSuchVar?markupString}", &["noSuchVar", "null or missing"]);
    t.assert_error_contains("${'x'?markupString}", &["xpected", "markup output", "string"]);
}

#[test]
fn test_output_format_directive() {
    let t = template_test();
    t.assert_output(
        &("${.outputFormat}${'\\''} ".to_string()
            + "<#outputFormat 'HTML'>"
            + "${.outputFormat}${'\\''} "
            + "<#outputFormat 'XML'>${.outputFormat}${'\\''}</#outputFormat> "
            + "${.outputFormat}${'\\''} "
            + "</#outputFormat>"
            + "${.outputFormat}${'\\''}"),
        "undefined' HTML&#39; XML&apos; HTML&#39; undefined'",
    );
    t.assert_output(
        &("<#ftl output_format='XML'>".to_string()
            + "${.output_format}${'\\''} "
            + "<#outputformat 'HTML'>${.output_format}${'\\''}</#outputformat> "
            + "${.output_format}${'\\''}"),
        "XML&apos; HTML&#39; XML&apos;",
    );

    // Custom format:
    t.assert_error_contains("<#outputFormat 'dummy'></#outputFormat>", &["dummy", "nregistered"]);
    // Registering the custom `dummy` format and using it is not ported (see the header).

    // Parse-time param expression:
    t.assert_output("<#outputFormat 'plain' + 'Text'>${.outputFormat}</#outputFormat>", "plainText");
    t.assert_error_contains("<#outputFormat 'plain' + someVar + 'Text'></#outputFormat>", &["someVar", "parse-time"]);
    t.assert_error_contains("<#outputFormat 'plainText'?upperCase></#outputFormat>", &["?upperCase", "parse-time"]);
    t.assert_error_contains("<#outputFormat true></#outputFormat>", &["string", "boolean"]);

    // Naming convention:
    t.assert_error_contains(
        "<#outputFormat 'HTML'></#outputformat>",
        &["convention", "#outputFormat", "#outputformat"],
    );
    t.assert_error_contains(
        "<#outputformat 'HTML'></#outputFormat>",
        &["convention", "#outputFormat", "#outputformat"],
    );

    // Empty block:
    t.assert_output(
        &("${.output_format} ".to_string() + "<#outputformat 'HTML'></#outputformat>" + "${.output_format}"),
        "undefined undefined",
    );

    // WS stripping:
    t.assert_output(
        &("${.output_format}\n".to_string()
            + "<#outputformat 'HTML'>\n"
            + "  x\n"
            + "</#outputformat>\n"
            + "${.output_format}"),
        "undefined\n  x\nundefined",
    );
}

#[test]
fn test_auto_esc_and_no_auto_esc_directives() {
    let mut t = template_test();
    t.assert_output(
        &("<#ftl outputFormat='XML'>".to_string()
            + "${.autoEsc?c}${'&'} "
            + "<#noAutoEsc>"
            + "${.autoEsc?c}${'&'} "
            + "<#autoEsc>${.autoEsc?c}${'&'}</#autoEsc> "
            + "${.autoEsc?c}${'&'} "
            + "</#noAutoEsc>"
            + "${.autoEsc?c}${'&'}"),
        "true&amp; false& true&amp; false& true&amp;",
    );
    t.assert_output(
        &("<#ftl auto_esc=false output_format='XML'>".to_string()
            + "${.auto_esc?c}${'&'} "
            + "<#autoesc>${.auto_esc?c}${'&'}</#autoesc> "
            + "${.auto_esc?c}${'&'}"),
        "false& true&amp; false&",
    );

    // Bad came case:
    t.assert_error_contains("<#noAutoesc></#noAutoesc>", &["Unknown directive"]);
    t.assert_error_contains("<#noautoEsc></#noautoEsc>", &["Unknown directive"]);

    t.output_format = OutputFormat::Xml;

    // Empty block:
    t.assert_output(&("${.auto_esc?c} ".to_string() + "<#noautoesc></#noautoesc>" + "${.auto_esc?c}"), "true true");

    // WS stripping:
    t.assert_output(
        &("${.auto_esc?c}\n".to_string() + "<#noautoesc>\n" + "  x\n" + "</#noautoesc>\n" + "${.auto_esc?c}"),
        "true\n  x\ntrue",
    );

    // Naming convention:
    t.assert_error_contains("<#autoEsc></#autoesc>", &["convention", "#autoEsc", "#autoesc"]);
    t.assert_error_contains("<#autoesc></#autoEsc>", &["convention", "#autoEsc", "#autoesc"]);
    t.assert_error_contains("<#noAutoEsc></#noautoesc>", &["convention", "#noAutoEsc", "#noautoesc"]);
    t.assert_error_contains("<#noautoesc></#noAutoEsc>", &["convention", "#noAutoEsc", "#noautoesc"]);
}

#[test]
fn test_explicit_auto_esc_banned_for_non_markup() {
    let t = template_test();
    // While this restriction is technically unnecessary, we can catch a dangerous and probably common user
    // misunderstanding.
    t.assert_error_contains("<#ftl autoEsc=true>", &["can't do escaping", "undefined"]);
    t.assert_error_contains("<#ftl outputFormat='plainText' autoEsc=true>", &["can't do escaping", "plainText"]);
    t.assert_error_contains("<#ftl autoEsc=true outputFormat='plainText'>", &["can't do escaping", "plainText"]);
    t.assert_output("<#ftl autoEsc=true outputFormat='HTML'>", "");
    t.assert_output("<#ftl outputFormat='HTML' autoEsc=true>", "");
    t.assert_output("<#ftl autoEsc=false>", "");

    t.assert_error_contains("<#autoEsc></#autoEsc>", &["can't do escaping", "undefined"]);
    t.assert_error_contains(
        "<#ftl outputFormat='plainText'><#autoEsc></#autoEsc>",
        &["can't do escaping", "plainText"],
    );
    t.assert_output("<#ftl outputFormat='plainText'><#outputFormat 'XML'><#autoEsc></#autoEsc></#outputFormat>", "");
    t.assert_output("<#ftl outputFormat='HTML'><#autoEsc></#autoEsc>", "");
    t.assert_output("<#noAutoEsc></#noAutoEsc>", "");
}

#[test]
fn test_dynamic_parsing_bis_inhertic_context_output_format() {
    let mut t = template_test();
    // Dynamic parser BI-s are supposed to use the parserConfiguration of the calling template, and ignore anything
    // inside the calling template itself. Except, the outputFormat has to come from the calling lexical context.

    let common_ftl = "Eval: ${'.outputFormat'?eval}; ".to_string()
        + "Interpret: <#assign ipd = r\"${.outputFormat} ${'{&}'}\"?interpret><@ipd/>";
    t.add_template("t.ftlh", &common_ftl);
    t.add_template("t2.ftlh", &("<#outputFormat 'RTF'>".to_string() + &common_ftl + "</#outputFormat>"));

    t.assert_output_for_named("t.ftlh", "Eval: HTML; Interpret: HTML {&amp;}");
    t.assert_output_for_named("t2.ftlh", "Eval: RTF; Interpret: RTF \\{&\\}");
    t.assert_output(&common_ftl, "Eval: undefined; Interpret: undefined {&}");
    t.assert_output(
        &("<#ftl outputFormat='RTF'>".to_string()
            + &common_ftl
            + "\n"
            + "<#outputFormat 'XML'>"
            + &common_ftl
            + "</#outputFormat>"),
        &("Eval: RTF; Interpret: RTF \\{&\\}\n".to_string() + "Eval: XML; Interpret: XML {&amp;}"),
    );

    // parser.autoEscapingPolicy is inherited too:
    t.assert_output(
        &("<#ftl autoEsc=false outputFormat='XML'>".to_string() + &common_ftl + " ${'.autoEsc'?eval?c}"),
        "Eval: XML; Interpret: XML {&} false",
    );
    t.assert_output(
        &("<#ftl outputFormat='XML'>".to_string()
            + "<#noAutoEsc>"
            + &common_ftl
            + " ${'.autoEsc'?eval?c}</#noAutoEsc>"),
        "Eval: XML; Interpret: XML {&} false",
    );
    t.assert_output(
        &("<#ftl autoEsc=false outputFormat='XML'>".to_string()
            + "<#noAutoEsc>"
            + &common_ftl
            + " ${'.autoEsc'?eval?c}</#noAutoEsc>"),
        "Eval: XML; Interpret: XML {&} false",
    );
    t.assert_output(
        &("<#ftl autoEsc=false outputFormat='XML'>".to_string()
            + "<#autoEsc>"
            + &common_ftl
            + " ${'.autoEsc'?eval?c}</#autoEsc>"),
        "Eval: XML; Interpret: XML {&amp;} true",
    );
    t.assert_output(
        "${.outputFormat}<#assign ftl='<#ftl outputFormat=\\'RTF\\'>$\\{.outputFormat}'> <@ftl?interpret/>",
        "undefined RTF",
    );
    t.assert_output(
        &("${.outputFormat}<#outputFormat 'RTF'>".to_string()
            + "<#assign ftl='$\\{.outputFormat}'> <@ftl?interpret/> ${'.outputFormat'?eval}"
            + "</#outputFormat>"),
        "undefined RTF RTF",
    );
}

#[test]
fn test_banned_bis_when_auto_escaping() {
    let mut t = template_test();
    for bi_name in ["html", "xhtml", "rtf", "xml"] {
        for ici in [V_2_3_0, V_2_3_24] {
            t.incompatible_improvements = ici;

            let common_ftl = "${'x'?".to_string() + bi_name + "}";
            t.assert_output(&common_ftl, "x");
            t.assert_error_contains(
                &("<#ftl outputFormat='HTML'>".to_string() + &common_ftl),
                &[&format!("?{bi_name}"), "HTML", "double-escaping"],
            );
            t.assert_error_contains(
                &("<#ftl outputFormat='HTML'>${'${\"x\"?".to_string() + bi_name + "}'}"),
                &[&format!("?{bi_name}"), "HTML", "double-escaping"],
            );
            t.assert_output(&("<#ftl outputFormat='plainText'>".to_string() + &common_ftl), "x");
            t.assert_output(&("<#ftl outputFormat='HTML' autoEsc=false>".to_string() + &common_ftl), "x");
            t.assert_output(
                &("<#ftl outputFormat='HTML'><#noAutoEsc>".to_string() + &common_ftl + "</#noAutoEsc>"),
                "x",
            );
            t.assert_output(
                &("<#ftl outputFormat='HTML'><#outputFormat 'plainText'>".to_string()
                    + &common_ftl
                    + "</#outputFormat>"),
                "x",
            );
        }
    }
}

#[test]
fn test_legacy_escaper_bis_bypass_mos() {
    let t = template_test();
    t.assert_output("${htmlPlain?html} ${htmlMarkup?html}", "a &lt; {h&#39;} <p>c");
    t.assert_error_contains("${xmlPlain?html}", &["?html", "string", "markup_output", "XML"]);
    t.assert_error_contains("${xmlMarkup?html}", &["?html", "string", "markup_output", "XML"]);
    t.assert_error_contains("${rtfPlain?html}", &["?html", "string", "markup_output", "RTF"]);
    t.assert_error_contains("${rtfMarkup?html}", &["?html", "string", "markup_output", "RTF"]);

    t.assert_output("${htmlPlain?xhtml} ${htmlMarkup?xhtml}", "a &lt; {h&#39;} <p>c");
    t.assert_error_contains("${xmlPlain?xhtml}", &["?xhtml", "string", "markup_output", "XML"]);
    t.assert_error_contains("${xmlMarkup?xhtml}", &["?xhtml", "string", "markup_output", "XML"]);
    t.assert_error_contains("${rtfPlain?xhtml}", &["?xhtml", "string", "markup_output", "RTF"]);
    t.assert_error_contains("${rtfMarkup?xhtml}", &["?xhtml", "string", "markup_output", "RTF"]);

    t.assert_output("${xmlPlain?xml} ${xmlMarkup?xml}", "a &lt; {x&apos;} <p>c</p>");
    t.assert_output("${htmlPlain?xml} ${htmlMarkup?xml}", "a &lt; {h&#39;} <p>c");
    t.assert_error_contains("${rtfPlain?xml}", &["?xml", "string", "markup_output", "RTF"]);
    t.assert_error_contains("${rtfMarkup?xml}", &["?xml", "string", "markup_output", "RTF"]);

    t.assert_output("${rtfPlain?rtf} ${rtfMarkup?rtf}", "\\\\par a & b \\par c");
    t.assert_error_contains("${xmlPlain?rtf}", &["?rtf", "string", "markup_output", "XML"]);
    t.assert_error_contains("${xmlMarkup?rtf}", &["?rtf", "string", "markup_output", "XML"]);
    t.assert_error_contains("${htmlPlain?rtf}", &["?rtf", "string", "markup_output", "HTML"]);
    t.assert_error_contains("${htmlMarkup?rtf}", &["?rtf", "string", "markup_output", "HTML"]);
}

#[test]
fn test_banned_directives_when_auto_escaping() {
    let t = template_test();
    let common_ftl = "<#escape x as x?html>x</#escape>";
    t.assert_output(common_ftl, "x");
    t.assert_error_contains(
        &("<#ftl outputFormat='HTML'>".to_string() + common_ftl),
        &["escape", "HTML", "double-escaping"],
    );
    t.assert_output(&("<#ftl outputFormat='plainText'>".to_string() + common_ftl), "x");
    t.assert_output(&("<#ftl outputFormat='HTML' autoEsc=false>".to_string() + common_ftl), "x");
    t.assert_output(&("<#ftl outputFormat='HTML'><#noAutoEsc>".to_string() + common_ftl + "</#noAutoEsc>"), "x");
    t.assert_output(
        &("<#ftl outputFormat='HTML'><#outputFormat 'plainText'>".to_string() + common_ftl + "</#outputFormat>"),
        "x",
    );
}

#[test]
fn test_combined_output_formats() {
    let mut t = template_test();
    t.assert_output("<#outputFormat 'XML{HTML}'>${'\\''}</#outputFormat>", "&amp;#39;");
    t.assert_output(
        "<#outputFormat 'HTML{RTF{XML}}'>${'<a=\\'{}\\' />'}</#outputFormat>",
        "&amp;lt;a=&amp;apos;\\{\\}&amp;apos; /&amp;gt;",
    );

    let common_ftl = "${'\\''} <#outputFormat '{HTML}'>${'\\''}</#outputFormat>";
    let common_output = "&apos; &amp;#39;";
    t.assert_output(&("<#outputFormat 'XML'>".to_string() + common_ftl + "</#outputFormat>"), common_output);
    t.assert_output(&("<#ftl outputFormat='XML'>".to_string() + common_ftl), common_output);
    t.add_template("t.ftlx", common_ftl);
    t.assert_output_for_named("t.ftlx", common_output);

    let undefined = OutputFormat::Undefined.name();
    let plain_text = OutputFormat::PlainText.name();
    t.assert_error_contains_class(common_ftl, "ParseException", &["{...}", "markup", &undefined]);
    t.assert_error_contains_class(
        &("<#ftl outputFormat='plainText'>".to_string() + common_ftl),
        "ParseException",
        &["{...}", "markup", &plain_text],
    );
    t.assert_error_contains_class(
        "<#ftl outputFormat='RTF'><#outputFormat '{plainText}'></#outputFormat>",
        "ParseException",
        &["{...}", "markup", &plain_text],
    );
    t.assert_error_contains_class(
        "<#ftl outputFormat='RTF'><#outputFormat '{noSuchFormat}'></#outputFormat>",
        "ParseException",
        &["noSuchFormat", "registered"],
    );
    t.assert_error_contains_class(
        "<#outputFormat 'noSuchFormat{HTML}'></#outputFormat>",
        "ParseException",
        &["noSuchFormat", "registered"],
    );
    t.assert_error_contains_class(
        "<#outputFormat 'HTML{noSuchFormat}'></#outputFormat>",
        "ParseException",
        &["noSuchFormat", "registered"],
    );
}

#[test]
fn test_has_content_bi() {
    let t = template_test();
    t.assert_output("${htmlMarkup?hasContent?c} ${htmlPlain?hasContent?c}", "true true");
    t.assert_output("<#ftl outputFormat='HTML'>${''?esc?hasContent?c} ${''?noEsc?hasContent?c}", "false false");
}

#[test]
fn test_missing_variables() {
    let t = template_test();
    for ftl in [
        "${noSuchVar}",
        "<#ftl outputFormat='XML'>${noSuchVar}",
        "<#ftl outputFormat='XML'>${noSuchVar?esc}",
        "<#ftl outputFormat='XML'>${'x'?esc + noSuchVar}",
    ] {
        t.assert_error_contains_class(ftl, "InvalidReferenceException", &["noSuchVar", "null or missing"]);
    }
}

#[test]
fn test_is_markup_output_bi() {
    let mut t = template_test();
    t.add_to_data_model("m1", Rc::new(OutputFormat::Html.from_plain_text_by_escaping("x")));
    t.add_to_data_model("m2", Rc::new(OutputFormat::Html.from_markup("x")));
    t.add_to_data_model("s", SimpleScalar::model("x"));
    t.assert_output("${m1?isMarkupOutput?c} ${m2?isMarkupOutput?c} ${s?isMarkupOutput?c}", "true true false");
    t.assert_output("${m1?is_markup_output?c}", "true");
}
