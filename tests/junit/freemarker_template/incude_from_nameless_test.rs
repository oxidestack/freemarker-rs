//! `freemarker.template.IncudeFromNamelessTest` (`test/template/IncudeFromNamelessTest.java`, JUnit 3): `#include`
//! and `#import` in a nameless template resolve relative and `/`-absolute names against the root.
//!
//! Ported 1 of 1 upstream methods; 1 passes.
//! `new Configuration()` (incompatible_improvements 2.3.0) with a `StringTemplateLoader`, `new Template(null, ...)`
//! processed with a `null` data model: the `TemplateTest` helper at 2.3.0 does the same (its locale and time zone
//! defaults don't reach this output).

use crate::template_test::{TemplateTest, V_2_3_0};

#[test]
fn test() {
    let mut cfg = TemplateTest::new(V_2_3_0);
    cfg.add_template("i.ftl", "[i]");
    cfg.add_template("sub/i.ftl", "[sub/i]");
    cfg.add_template("import.ftl", "<#assign x = 1>");

    cfg.assert_output_of_template(
        None,
        concat!(
            "<#include 'i.ftl'>\n",
            "<#include '/i.ftl'>\n",
            "<#include 'sub/i.ftl'>\n",
            "<#include '/sub/i.ftl'>",
            "<#import 'import.ftl' as i>${i.x}"
        ),
        "[i][i][sub/i][sub/i]1",
    );
}
