//! `freemarker.core.AbsoluteTemplateNameBITest` (`test/core/AbsoluteTemplateNameBITest.java`):
//! `?absolute_template_name`, with and without a base name, in a nameless and in a named template.
//!
//! Ported 1 of 1 upstream methods; 1 passes.
//! `getConfiguration().removeTemplateFromCache("dir/f")` is a no-op here: the helper keeps no template cache.

use crate::template_test::TemplateTest;

#[test]
fn basics_test() {
    let mut t = TemplateTest::default();
    t.assert_output("${'a/b'?absolute_template_name}", "/a/b");
    t.assert_output("${'a/b/'?absolute_template_name}", "/a/b/");
    t.assert_output("${'foo://a/b'?absolute_template_name}", "foo://a/b");
    t.assert_output("${'/a/b'?absolute_template_name}", "/a/b");

    assert_output_of_dir_per_f(&mut t, "${'a/b'?absolute_template_name}", "/dir/a/b");
    assert_output_of_dir_per_f(&mut t, "${'a/b/'?absolute_template_name}", "/dir/a/b/");
    assert_output_of_dir_per_f(&mut t, "${'foo://a/b'?absolute_template_name}", "foo://a/b");
    assert_output_of_dir_per_f(&mut t, "${'/a/b'?absolute_template_name}", "/a/b");

    for base_name in ["dir/f", "/dir/f", "dir/", "/dir/"] {
        t.assert_output(&format!("${{'a/b'?absolute_template_name('{base_name}')}}"), "/dir/a/b");
        t.assert_output(&format!("${{'a/b/'?absolute_template_name('{base_name}')}}"), "/dir/a/b/");
        t.assert_output(&format!("${{'foo://a/b'?absolute_template_name('{base_name}')}}"), "foo://a/b");
        t.assert_output(&format!("${{'/a/b'?absolute_template_name('{base_name}')}}"), "/a/b");
    }

    t.assert_output("${'a/b'?absolute_template_name('schema://dir/f')}", "schema://dir/a/b");
    t.assert_output("${'a/b/'?absolute_template_name('schema://dir/f')}", "schema://dir/a/b/");
    t.assert_output("${'foo://a/b'?absolute_template_name('schema://dir/f')}", "foo://a/b");
    t.assert_output("${'/a/b'?absolute_template_name('schema://dir/f')}", "schema://a/b");
}

#[track_caller]
fn assert_output_of_dir_per_f(t: &mut TemplateTest, ftl: &str, expected_out: &str) {
    t.add_template("dir/f", ftl);
    t.assert_output_for_named("dir/f", expected_out);
}
