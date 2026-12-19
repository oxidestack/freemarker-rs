//! `freemarker.core.ListWithStreamLikeBuiltinsTest` (`test/core/ListWithStreamLikeBuiltinsTest.java`): the scope of
//! lambdas in a lazily listed `?map` result, and the laziness `#list` enables.
//!
//! Ported 2 of 2 upstream methods; 2 pass.

use crate::template_test::TemplateTest;

/// `createConfiguration()`: number_format "0.####", boolean_format "c".
fn t() -> TemplateTest {
    let mut t = TemplateTest::default();
    t.number_format = Some("0.####".into());
    t.boolean_format = Some("c".into());
    t
}

#[test]
fn test_lambda_scope() {
    let t = t();
    // Loop variables aren't visible during the lazy result generation:
    t.assert_output("<#list (1..3)?map(p -> p * 10 + it!'-') as it>${it}<#sep>, </#list>", "10-, 20-, 30-");
    t.assert_output("<#list (1..3)?map(p -> p * 10 + it_has_next!'-') as it>${it}<#sep>, </#list>", "10-, 20-, 30-");
    t.assert_output(
        "<#list (1..3)?map(p -> p * 10 + it!'-')><#items as it>${it}<#sep>, </#items></#list>",
        "10-, 20-, 30-",
    );

    // #else scope wasn't messed up
    t.assert_output("<#list []?map(p -> p) as it>${it}<#else>${it_has_next!'-'}</#list>", "-");
}

#[test]
fn test_list_enables_laziness() {
    let t = t();
    // #list enables lazy evaluation:
    t.assert_output(
        concat!(
            "",
            "<#assign s = ''>",
            "<#function tenTimes(x)><#assign s += '${x}->'><#return x * 10></#function>",
            "<#list (1..3)?map(tenTimes) as x>",
            "<#assign s += x>",
            "<#sep><#assign s += ', '>",
            "</#list>",
            "${s}"
        ),
        "1->10, 2->20, 3->30",
    );
    // Most other context causes eager behavior:
    t.assert_output(
        concat!(
            "",
            "<#assign s = ''>",
            "<#function tenTimes(x)><#assign s += '${x}->'><#return x * 10></#function>",
            "<#assign xs = (1..3)?map(tenTimes)>",
            "<#list xs as x>",
            "<#assign s += x>",
            "<#sep><#assign s += ', '>",
            "</#list>",
            "${s}"
        ),
        "1->2->3->10, 20, 30",
    );

    // ?map-s can be chained and all is "streaming":
    t.assert_output(
        concat!(
            "",
            "<#assign s = ''>",
            "<#function tenTimes(x)><#assign s += '${x}->'><#return x * 10></#function>",
            "<#list (1..3)?map(tenTimes)?map(tenTimes)?map(tenTimes) as x>",
            "<#assign s += x>",
            "<#sep><#assign s += ', '>",
            "</#list>",
            "${s}"
        ),
        "1->10->100->1000, 2->20->200->2000, 3->30->300->3000",
    );

    // Rest of the elements not consumed after #break:
    t.assert_output(
        concat!(
            "",
            "<#assign s = ''>",
            "<#function tenTimes(x)><#assign s += '${x}->'><#return x * 10></#function>",
            "<#list (1..3)?map(tenTimes) as x>",
            "<#assign s += x>",
            "<#sep><#assign s += ', '>",
            "<#if x == 20><#break></#if>",
            "</#list>",
            "${s}"
        ),
        "1->10, 2->20, ",
    );
}
