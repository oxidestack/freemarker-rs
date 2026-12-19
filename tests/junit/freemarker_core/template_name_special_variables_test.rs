//! `freemarker.core.TemplateNameSpecialVariablesTest` (`test/core/TemplateNameSpecialVariablesTest.java`):
//! `.template_name`, `.main_template_name` and `.current_template_name` across `#import`, `#include`, macro calls,
//! `#nested`, ad-hoc and `?interpret`ed templates.
//!
//! Ported 9 of 9 upstream methods; 9 pass.
//! `testArgumentBugWithMacro` and `testArgumentBugWithFunction` run their incompatible_improvements 2.3.27 iteration
//! (the bug every version below 2.3.28 has, Keycloak's 2.3.0 among them); the fixed 2.3.28 iteration is left out
//! (inventory: incompatible_improvements 2.3.28, which Keycloak never sets; freemarker-rs doesn't implement the fix).
//! `testMainTemplateName` and `testCurrentTemplateName` run all three of their break-point versions.
//! The inventory left out `testTemplateName2322` and `testTemplateName2323` (incompatible_improvements 2.3.22/2.3.23,
//! which Keycloak never sets); they are ported anyway, as they cost one version check in `.template_name`.

use freemarker::model::SimpleScalar;

use crate::template_test::{TemplateTest, V_2_3_0, V_2_3_22, V_2_3_23, V_2_3_27};

const BREAK_POINT_VERSIONS: [u32; 3] = [V_2_3_0, V_2_3_22, V_2_3_23];

/// `createTemplateLoader(specVar)`: the templates of a `StringTemplateLoader`.
fn create_template_loader(t: &mut TemplateTest, spec_var: &str) {
    t.add_template(
        "main.ftl",
        &[
            "In main: ${",
            spec_var,
            "}\n",
            "<#import 'imp.ftl' as i>",
            "In imp: ${inImp}\n",
            "In main: ${",
            spec_var,
            "}\n",
            "<@i.impM>${",
            spec_var,
            "}</@>\n",
            "<@i.impM2 />\n",
            "In main: ${",
            spec_var,
            "}\n",
            "<#include 'inc.ftl'>",
            "In main: ${",
            spec_var,
            "}\n",
            "<@incM>${",
            spec_var,
            "}</@>\n",
            "<@incM2 />\n",
            "In main: ${",
            spec_var,
            "}\n",
        ]
        .concat(),
    );
    t.add_template(
        "imp.ftl",
        &[
            "<#global inImp = ",
            spec_var,
            ">",
            "<#macro impM>",
            "${",
            spec_var,
            "}\n",
            "{<#nested>}",
            "</#macro>",
            "<#macro impM2>",
            "In imp call imp:\n",
            "<@impM>${",
            spec_var,
            "}</@>\n",
            "After: ${",
            spec_var,
            "}",
            "</#macro>",
        ]
        .concat(),
    );
    t.add_template(
        "inc.ftl",
        &[
            "In inc: ${",
            spec_var,
            "}\n",
            "In inc call imp:\n",
            "<@i.impM>${",
            spec_var,
            "}</@>\n",
            "<#macro incM>",
            "${",
            spec_var,
            "}\n",
            "{<#nested>}",
            "</#macro>",
            "<#macro incM2>",
            "In inc call imp:\n",
            "<@i.impM>${",
            spec_var,
            "}</@>",
            "</#macro>",
        ]
        .concat(),
    );
}

const PRINT_ALL_FTL: &str = "t=${.templateName}, ct=${.currentTemplateName!'-'}, mt=${.mainTemplateName!'-'}";

/// The class's configuration after `setup()` (`@Before`: `setWhitespaceStripping(false)`).
fn configuration() -> TemplateTest {
    let mut t = TemplateTest::new(V_2_3_0);
    t.whitespace_stripping = false;
    t
}

#[test]
fn test_template_name230() {
    let mut cfg = configuration();
    create_template_loader(&mut cfg, ".templateName");
    cfg.incompatible_improvements = V_2_3_0;
    assert_main_ftl_output(&cfg, false);
}

/// This IcI version was buggy.
#[test]
fn test_template_name2322() {
    let mut cfg = configuration();
    create_template_loader(&mut cfg, ".templateName");
    cfg.incompatible_improvements = V_2_3_22;
    assert_main_ftl_output(&cfg, true);
}

#[test]
fn test_template_name2323() {
    let mut cfg = configuration();
    create_template_loader(&mut cfg, ".templateName");
    cfg.incompatible_improvements = V_2_3_23;
    assert_main_ftl_output(&cfg, false);
}

#[test]
fn test_main_template_name() {
    let mut cfg = configuration();
    create_template_loader(&mut cfg, ".mainTemplateName");
    for ici in BREAK_POINT_VERSIONS {
        cfg.incompatible_improvements = ici;
        assert_main_ftl_output(&cfg, true);
    }
}

#[test]
fn test_current_template_name() {
    let mut cfg = configuration();
    create_template_loader(&mut cfg, ".currentTemplateName");
    for ici in BREAK_POINT_VERSIONS {
        cfg.incompatible_improvements = ici;
        cfg.assert_output_for_named(
            "main.ftl",
            &[
                "In main: main.ftl\n",
                "In imp: imp.ftl\n",
                "In main: main.ftl\n",
                "imp.ftl\n",
                "{main.ftl}\n",
                "In imp call imp:\n",
                "imp.ftl\n",
                "{imp.ftl}\n",
                "After: imp.ftl\n",
                "In main: main.ftl\n",
                "In inc: inc.ftl\n",
                "In inc call imp:\n",
                "imp.ftl\n",
                "{inc.ftl}\n",
                "In main: main.ftl\n",
                "inc.ftl\n",
                "{main.ftl}\n",
                "In inc call imp:\n",
                "imp.ftl\n",
                "{inc.ftl}\n",
                "In main: main.ftl\n",
            ]
            .concat(),
        );
    }
}

#[track_caller]
fn assert_main_ftl_output(cfg: &TemplateTest, all_main: bool) {
    let mut expected = [
        "In main: main.ftl\n",
        "In imp: imp.ftl\n",
        "In main: main.ftl\n",
        "main.ftl\n",
        "{main.ftl}\n",
        "In imp call imp:\n",
        "main.ftl\n",
        "{imp.ftl}\n",
        "After: main.ftl\n",
        "In main: main.ftl\n",
        "In inc: inc.ftl\n",
        "In inc call imp:\n",
        "inc.ftl\n",
        "{main.ftl}\n",
        "In main: main.ftl\n",
        "main.ftl\n",
        "{main.ftl}\n",
        "In inc call imp:\n",
        "main.ftl\n",
        "{main.ftl}\n",
        "In main: main.ftl\n",
    ]
    .concat();
    if all_main {
        expected = expected.replace("imp.ftl", "main.ftl");
        expected = expected.replace("inc.ftl", "main.ftl");
    }
    cfg.assert_output_for_named("main.ftl", &expected);
}

#[test]
fn test_in_adhoc_template() {
    let mut cfg = configuration();
    cfg.add_template("inc.ftl", &format!("Inc: {PRINT_ALL_FTL}"));

    // In nameless templates, the deprecated .templateName is "", but the new variables are missing values.
    cfg.assert_output_of_template(
        None,
        &format!("{PRINT_ALL_FTL}; <#include 'inc.ftl'>"),
        "t=, ct=-, mt=-; Inc: t=inc.ftl, ct=inc.ftl, mt=-",
    );

    cfg.assert_output_of_template(
        Some("foo.ftl"),
        &format!("{PRINT_ALL_FTL}; <#include 'inc.ftl'>"),
        "t=foo.ftl, ct=foo.ftl, mt=foo.ftl; Inc: t=inc.ftl, ct=inc.ftl, mt=foo.ftl",
    );
}

#[test]
fn test_in_interpret_template() {
    let mut cfg = configuration();
    cfg.shared.push(("t".into(), SimpleScalar::model(PRINT_ALL_FTL)));
    cfg.assert_output_of_template(
        Some("foo.ftl"),
        &format!("{PRINT_ALL_FTL}; <@t?interpret />"),
        &[
            "t=foo.ftl, ct=foo.ftl, mt=foo.ftl; ",
            "t=foo.ftl->anonymous_interpreted, ct=foo.ftl->anonymous_interpreted, mt=foo.ftl",
        ]
        .concat(),
    );
    cfg.assert_output_of_template(
        None,
        &format!("{PRINT_ALL_FTL}; <@t?interpret />"),
        &[
            "t=, ct=-, mt=-; ",
            "t=nameless_template->anonymous_interpreted, ct=nameless_template->anonymous_interpreted, mt=-",
        ]
        .concat(),
    );
    cfg.assert_output_of_template(
        Some("foo.ftl"),
        &format!("{PRINT_ALL_FTL}; <@[t,'bar']?interpret />"),
        &["t=foo.ftl, ct=foo.ftl, mt=foo.ftl; ", "t=foo.ftl->bar, ct=foo.ftl->bar, mt=foo.ftl"].concat(),
    );
}

#[test]
fn test_argument_bug_with_macro() {
    let mut cfg = configuration();
    cfg.add_template(
        "main.ftl",
        &[
            "<#include 'inc.ftl'>",
            "Before: ${.currentTemplateName}\n",
            "<@m p1=.currentTemplateName; x>",
            "Loop var: ${x}\n",
            "In nested: ${.currentTemplateName}\n",
            "</@>",
            "After: ${.currentTemplateName}",
        ]
        .concat(),
    );
    cfg.add_template(
        "inc.ftl",
        &[
            "<#macro m p1 p2=.currentTemplateName>",
            "p1: ${p1}\n",
            "p2: ${p2}\n",
            "Inside: ${.currentTemplateName}\n",
            "<#nested .currentTemplateName>",
            "</#macro>",
        ]
        .concat(),
    );

    for fixed in [false] {
        cfg.incompatible_improvements = V_2_3_27;
        cfg.assert_output_for_named(
            "main.ftl",
            &[
                "Before: main.ftl\n",
                "p1: ",
                if fixed { "main.ftl" } else { "inc.ftl" },
                "\n",
                "p2: inc.ftl\n",
                "Inside: inc.ftl\n",
                "Loop var: inc.ftl\n",
                "In nested: main.ftl\n",
                "After: main.ftl",
            ]
            .concat(),
        );
    }
}

#[test]
fn test_argument_bug_with_function() {
    let mut cfg = configuration();
    cfg.add_template("main.ftl", &["<#include 'inc.ftl'>", "${f(.currentTemplateName)}"].concat());
    cfg.add_template(
        "inc.ftl",
        &[
            "<#function f(p1, p2=.currentTemplateName)>",
            "<#return 'p1=${p1}, p2=${p2}, inside=${.currentTemplateName}'>",
            "</#function>",
        ]
        .concat(),
    );

    for fixed in [false] {
        cfg.incompatible_improvements = V_2_3_27;
        cfg.assert_output_for_named(
            "main.ftl",
            &["p1=", if fixed { "main.ftl" } else { "inc.ftl" }, ", p2=inc.ftl, inside=inc.ftl"].concat(),
        );
    }
}
