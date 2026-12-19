//! `freemarker.core.TagSyntaxVariationsTest` (`test/core/TagSyntaxVariationsTest.java`, a JUnit 3 `TestCase`):
//! generated templates, some deliberately wrong, under each `tag_syntax`, with the 2.3.0 parser bugs (`cfgBuggy`,
//! `new Configuration()`) and without them (`cfgFixed`, incompatible_improvements 2.3.19).
//!
//! Ported 1 of 1 upstream methods (`test`); 1 passes.
//! The inventory counted 2 methods (the private `test(cfg, template, expected)` helper is not a test) and had the
//! cfgFixed, SQUARE_BRACKET and AUTO_DETECT permutations out (java-config); freemarker-rs parses with
//! `incompatible_improvements` and `tag_syntax`, so every permutation is ported.

use freemarker::parser::TagSyntax;

use crate::template_test::{TemplateTest, V_2_3_0};

/// `Configuration.VERSION_2_3_19`.
const V_2_3_19: u32 = 2_003_019;

const HDR_ANG: &str = "<#ftl>";
const IF_ANG: &str = "<#if true>i</#if>";
const IF_OUT: &str = "i";
const ASSIGN_ANG: &str = "<#assign x = 1>a";
const ASSIGN_OUT: &str = "a";
const WRONG_ANG: &str = "<#wrong>";
const WRONGC_ANG: &str = "</#wrong>";
const CUST_ANG: &str = "<@compress> z </@>";
const CUST_OUT: &str = "z";

fn squarify(s: &str) -> String {
    s.replace('<', "[").replace('>', "]")
}

#[test]
fn test() {
    let (hdr_squ, if_squ, assign_squ) = (squarify(HDR_ANG), squarify(IF_ANG), squarify(ASSIGN_ANG));
    let (wrong_squ, wrongc_squ, cust_squ) = (squarify(WRONG_ANG), squarify(WRONGC_ANG), squarify(CUST_ANG));

    let mut cfg_buggy = TemplateTest::new(V_2_3_0);
    let mut cfg_fixed = TemplateTest::new(V_2_3_19);

    // Permutations
    for if_or_assign in 0..2 {
        let dir_ang = if if_or_assign == 0 { IF_ANG } else { ASSIGN_ANG };
        let dir_squ: &str = if if_or_assign == 0 { &if_squ } else { &assign_squ };
        let dir_out = if if_or_assign == 0 { IF_OUT } else { ASSIGN_OUT };

        // Permutations
        for ang_or_squ in 0..2 {
            let syntax = if ang_or_squ == 0 { TagSyntax::AngleBracket } else { TagSyntax::SquareBracket };
            cfg_buggy.tag_syntax = syntax;
            cfg_fixed.tag_syntax = syntax;

            let dir_xxx = if ang_or_squ == 0 { dir_ang } else { dir_squ };
            let cust_xxx: &str = if ang_or_squ == 0 { CUST_ANG } else { &cust_squ };
            let hdr_xxx: &str = if ang_or_squ == 0 { HDR_ANG } else { &hdr_squ };
            let wrong_xxx: &str = if ang_or_squ == 0 { WRONG_ANG } else { &wrong_squ };
            let wrongc_xxx: &str = if ang_or_squ == 0 { WRONGC_ANG } else { &wrongc_squ };

            check(&cfg_buggy, &(dir_xxx.to_string() + cust_xxx), Some(&(dir_out.to_string() + CUST_OUT)));
            check(&cfg_fixed, &(dir_xxx.to_string() + cust_xxx), Some(&(dir_out.to_string() + CUST_OUT)));

            // Permutations
            for wrong_or_wrongc in 0..2 {
                let wrongx_xxx = if wrong_or_wrongc == 0 { wrong_xxx } else { wrongc_xxx };

                // Bug: initial unknown # tags are treated as static text
                check(&cfg_buggy, &format!("{wrongx_xxx}{dir_xxx}"), Some(&format!("{wrongx_xxx}{dir_out}")));
                check(&cfg_fixed, &format!("{wrongx_xxx}{dir_xxx}"), None);

                // Bug: same as above
                check(
                    &cfg_buggy,
                    &format!("{wrongx_xxx}{wrongx_xxx}{dir_xxx}"),
                    Some(&format!("{wrongx_xxx}{wrongx_xxx}{dir_out}")),
                );

                check(&cfg_buggy, &format!("{dir_xxx}{wrongx_xxx}"), None);
                check(&cfg_fixed, &format!("{dir_xxx}{wrongx_xxx}"), None);

                check(&cfg_buggy, &format!("{hdr_xxx}{wrongx_xxx}"), None);
                check(&cfg_fixed, &format!("{hdr_xxx}{wrongx_xxx}"), None);

                check(&cfg_buggy, &format!("{cust_xxx}{wrongx_xxx}{dir_xxx}"), None);
                check(&cfg_fixed, &format!("{cust_xxx}{wrongx_xxx}{dir_xxx}"), None);
            } // for wrongc
        } // for squ

        cfg_buggy.tag_syntax = TagSyntax::AutoDetect;
        cfg_fixed.tag_syntax = TagSyntax::AutoDetect;
        for perm in 0..4 {
            // All 4 permutations
            let wrong_xxx: &str = if (perm & 1) == 0 { WRONG_ANG } else { &wrong_squ };
            let dir_xxx = if (perm & 2) == 0 { dir_ang } else { dir_squ };

            // Bug: Auto-detection ignores unknown # tags
            check(&cfg_buggy, &format!("{wrong_xxx}{dir_xxx}"), Some(&format!("{wrong_xxx}{dir_out}")));
            check(&cfg_fixed, &format!("{wrong_xxx}{dir_xxx}"), None);

            // Bug: same as above
            check(
                &cfg_buggy,
                &format!("{wrong_xxx}{wrong_xxx}{dir_xxx}"),
                Some(&format!("{wrong_xxx}{wrong_xxx}{dir_out}")),
            );
        } // for perm

        // Permutations
        for ang_or_squ_start in 0..2 {
            let hdr_xxx: &str = if ang_or_squ_start == 0 { HDR_ANG } else { &hdr_squ };
            let cust_xxx: &str = if ang_or_squ_start == 0 { CUST_ANG } else { &cust_squ };
            let wrong_yyy: &str = if ang_or_squ_start != 0 { WRONG_ANG } else { &wrong_squ };
            let dir_xxx = if ang_or_squ_start == 0 { dir_ang } else { dir_squ };
            let dir_yyy = if ang_or_squ_start != 0 { dir_ang } else { dir_squ };

            for cfg in [&cfg_buggy, &cfg_fixed] {
                check(
                    cfg,
                    &format!("{cust_xxx}{wrong_yyy}{dir_xxx}"),
                    Some(&format!("{CUST_OUT}{wrong_yyy}{dir_out}")),
                );
            }
            for cfg in [&cfg_buggy, &cfg_fixed] {
                check(cfg, &format!("{hdr_xxx}{wrong_yyy}{dir_xxx}"), Some(&format!("{wrong_yyy}{dir_out}")));
            }
            for cfg in [&cfg_buggy, &cfg_fixed] {
                check(
                    cfg,
                    &format!("{cust_xxx}{wrong_yyy}{dir_yyy}"),
                    Some(&format!("{CUST_OUT}{wrong_yyy}{dir_yyy}")),
                );
            }
            for cfg in [&cfg_buggy, &cfg_fixed] {
                check(cfg, &format!("{hdr_xxx}{wrong_yyy}{dir_yyy}"), Some(&format!("{wrong_yyy}{dir_yyy}")));
            }
            for cfg in [&cfg_buggy, &cfg_fixed] {
                check(cfg, &format!("{dir_xxx}{wrong_yyy}{dir_yyy}"), Some(&format!("{dir_out}{wrong_yyy}{dir_yyy}")));
            }
        } // for squStart
    } // for assign
}

/// `test(cfg, template, expected)`: `new Template("string", template, cfg)` processed with `new Object()`;
/// `expected` `None` means a parse error is expected.
#[track_caller]
fn check(cfg: &TemplateTest, template: &str, expected: Option<&str>) {
    let r = cfg.get_output_of_template(Some("string"), template);
    match (r, expected) {
        (Err(e), None) if e.class == "freemarker.core.ParseException" => {}
        (Err(e), Some(_)) if e.class == "freemarker.core.ParseException" => {
            panic!("Couldn't create Template from {template:?}: {}", e.message)
        }
        (Err(e), _) => panic!("{template:?} failed with {}:\n{}", e.class, e.message),
        (Ok(_), None) => panic!("Template parsing should have fail for {template:?}"),
        (Ok(out), Some(expected)) => assert_eq!(out, expected, "{template:?}"),
    }
}
