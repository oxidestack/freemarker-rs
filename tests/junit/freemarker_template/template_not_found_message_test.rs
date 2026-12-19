//! `freemarker.template.TemplateNotFoundMessageTest` (`test/template/TemplateNotFoundMessageTest.java`): the details of
//! a `TemplateNotFoundException` message for names the default template name format rejects or normalizes.
//!
//! Ported 1 of 7 upstream methods; 1 passes.
//! - `testOtherMessageDetails`: its six default-configuration blocks (incompatible_improvements 2.3.0, an empty
//!   `StringTemplateLoader`); the custom `TemplateLookupStrategy` block and the `getTemplate(..., customLookupCondition
//!   "example.com", ...)` block are out (java-config / java-api: freemarker-rs carries only the default lookup strategy
//!   and no custom lookup condition).
//!
//! Not ported (java-config: each asserts the `toString()` of a Java template loader, or the class-loader based
//! default loader, in the message): testFileTemplateLoader, testClassTemplateLoader, testWebappTemplateLoader,
//! testStringTemplateLoader, testMultiTemplateLoader, testDefaultTemplateLoader.

use freemarker::engine::Configuration;

use crate::template_test::{TemplateTest, V_2_3_0};

/// `failWith(name, cfg)`: `cfg.getTemplate(name)` has to throw a `TemplateNotFoundException`; its message.
#[track_caller]
fn fail_with(name: &str, cfg: &Configuration) -> String {
    match cfg.get_template(name, None, None, true, false) {
        Ok(_) => panic!("fail(): {name:?} was found"),
        Err(e) => {
            assert_eq!(e.error.class, "freemarker.template.TemplateNotFoundException", "{}", e.error.message);
            e.error.message
        }
    }
}

/// `containsStringIgnoringCase`.
fn contains_ignoring_case(s: &str, sub: &str) -> bool {
    s.to_lowercase().contains(&sub.to_lowercase())
}

#[test]
fn test_other_message_details() {
    let cfg = TemplateTest::new(V_2_3_0).configuration();

    {
        let err_msg = fail_with("../x", &cfg);
        assert!(
            contains_ignoring_case(&err_msg, "reason") && contains_ignoring_case(&err_msg, "root directory"),
            "{err_msg}"
        );
    }
    {
        let err_msg = fail_with("x\u{0}y", &cfg);
        assert!(
            contains_ignoring_case(&err_msg, "reason") && contains_ignoring_case(&err_msg, "null character"),
            "{err_msg}"
        );
    }
    {
        let err_msg = fail_with("x\\y", &cfg);
        assert!(
            contains_ignoring_case(&err_msg, "warning") && contains_ignoring_case(&err_msg, "backslash"),
            "{err_msg}"
        );
    }
    {
        let err_msg = fail_with("x/./y", &cfg);
        assert!(contains_ignoring_case(&err_msg, "normalized") && contains_ignoring_case(&err_msg, "x/y"), "{err_msg}");
    }
    {
        let err_msg = fail_with("/x/y", &cfg);
        assert!(!contains_ignoring_case(&err_msg, "normalized"), "{err_msg}");
    }
    {
        let err_msg = fail_with("x/y", &cfg);
        assert!(!contains_ignoring_case(&err_msg, "normalized"), "{err_msg}");
        assert!(!contains_ignoring_case(&err_msg, "lookup strategy"), "{err_msg}");
    }
}
