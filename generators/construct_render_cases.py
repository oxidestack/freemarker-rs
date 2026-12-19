#!/usr/bin/env python3
"""Writes tests/render/constructs.json: render cases for the constructs a custom theme can write that no
TemplateTestSuite case covers:

- `#visit`/`#recurse`/`#fallback`: Keycloak puts no node in a data model and no template construct makes one, so only
  their failures on non-nodes (and outside a visit) are reachable.
- `#include encoding=`: templates read in another charset, inherited by what they include, and `#ftl encoding`.
- `#setting c_format` and what it changes: `?c`/`?cn` on numbers, strings and null, the `c` number format.
- Lambda built-ins `?filter`, `?map`, `?take_while`, `?drop_while` (lambdas, functions, methods), `?min`/`?max`.
- `?with_args`/`?with_args_last` on macros, functions and methods.
- `#setting classic_compatible`, which a theme can set: null printed and compared as "",
  non-booleans as conditions, missing macro parameters, null in literals and assignments, scalars listed as one item,
  booleans printed as "true"/"", root-based template names.
- Localized template lookup: `localized_lookup` is on in Keycloak's configuration, so a
  theme's `x_en.ftl` (the JVM's en_US) wins over `x.ftl`, and an `#include`/`#import` after `#setting locale` looks up
  that locale's variations.

generators/record_render.py records what FreeMarker 2.3.32 renders in Keycloak's JVM.
Run from the repository root: python3 generators/construct_render_cases.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
CASES = []
DIR = "tests/render/constructs"


def case(name, source, model=None, settings=None, template="t.ftl", dir=None):
    c = {"name": name, "template": template}
    if source is not None:
        c["source"] = source
    if model is not None:
        c["model"] = model
    if settings is not None:
        c["settings"] = settings
    if dir is not None:
        c["dir"] = dir
    CASES.append(c)


# ---- #visit / #recurse / #fallback ----
case("visit-string", "<#visit x>", {"x": "s"})
case("visit-missing", "<#visit x>")
case("visit-number-using", "<#visit 1 using 'nope.ftl'>")
case("visit-sequence-using-number", "<#visit x using 3>", {"x": [1]})
case("visit-hash", "<#visit x>", {"x": {"a": 1}})
case("visit-recovered", "<#attempt><#visit x><#recover>${.error}</#attempt>", {"x": 1})
case("visit-expression", "<#visit x?is_node?string('y','n')>", {"x": 1})
case("recurse-outside-visit", "a<#recurse>b")
case("recurse-string", "<#recurse x>", {"x": "s"})
case("recurse-missing", "<#recurse x>")
case("recurse-using-number", "<#recurse using 3>")
case("recurse-using-missing-lib", "<#recurse using 'nope.ftl'>")
case("recurse-using-missing-lib-list", "<#recurse using ['nope.ftl']>")
case("recurse-using-existing-lib", "<#recurse using 'latin1.ftl'>", dir=DIR)
case("recurse-hash-using-number", "<#recurse x using 3>", {"x": {"a": 1}})
case("fallback-outside-macro", "a<#fallback>b")
case("fallback-in-macro", "<#macro m>[<#fallback>]</#macro><@m/>")
case("fallback-in-uncalled-macro", "<#macro m>[<#fallback>]</#macro>ok")
case("node-missing", "${.node!'none'} ${.node???c}")
case("node-missing-error", "${.node}")

# ---- #include encoding= ----
case("include-default-utf8", "<#include 'utf8.ftl'>", dir=DIR)
case("include-latin1-as-utf8", "<#include 'latin1.ftl'>", dir=DIR)
case("include-latin1", "<#include 'latin1.ftl' encoding='ISO-8859-1'>", {"x": "y"}, dir=DIR)
case("include-latin1-alias", "<#include 'latin1.ftl' encoding='latin1'>", dir=DIR)
case("include-cp1251", "<#include 'cp1251.ftl' encoding='windows-1251'>", dir=DIR)
case("include-cp1251-lowercase", "<#include 'cp1251.ftl' encoding='Cp1251'>", dir=DIR)
case("include-utf16", "<#include 'utf16le.ftl' encoding='UTF-16'>", dir=DIR)
case("include-utf8-as-latin1", "<#include 'utf8.ftl' encoding='ISO-8859-1'>", dir=DIR)
case("include-inherits-encoding", "<#include 'nested-latin1.ftl' encoding='ISO-8859-1'>", dir=DIR)
case("include-declares-latin1", "<#include 'declares-latin1.ftl'>", dir=DIR)
case("include-declares-latin1-read-as-latin1", "<#include 'declares-latin1.ftl' encoding='ISO-8859-1'>", dir=DIR)
case("include-declares-utf8-read-as-latin1", "<#include 'declares-utf8.ftl' encoding='ISO-8859-1'>", dir=DIR)
case("include-encoding-expression", "<#assign e='ISO-8859'><#include 'latin1.ftl' encoding=e+'-1'>", dir=DIR)
case("include-unknown-encoding", "<#include 'latin1.ftl' encoding='no-such-charset'>", dir=DIR)
case("include-encoding-number", "<#include 'latin1.ftl' encoding=1>", dir=DIR)
case("include-encoding-and-parse", "<#include 'latin1.ftl' encoding='ISO-8859-1' parse=false>", dir=DIR)
case("import-latin1-with-include", "<#import 'nested-latin1.ftl' as n>[${n?is_hash?c}]", dir=DIR)

# ---- #setting c_format ----
NUMS = ("${1?c} ${(-1.5)?c} ${0.0000123?c} ${12345678.9?c} ${e20?c} ${em10?c} ${'1e20'?number?c} ${123456789012345678901234567890?c} "
        "${i?c} ${l?c} ${d?c} ${dw?c} ${big?c} ${small?c} ${inf?c} ${ninf?c} ${nan?c} ${dbig?c} ${dsmall?c} "
        "${dmid?c} ${neg0?c}")
NUM_MODEL = {"i": 7, "l": 12345678901, "d": 0.1, "dw": 3.0, "big": 123456789012345678901234567890,
             "small": 0.000012345, "dbig": 1.5e300, "dsmall": 1.25e-5, "dmid": 12345678.25, "neg0": -0.0, "e20": 1e20, "em10": 1e-10}
NUM_EXPR = ("<#assign inf = 'INF'?number ninf = '-INF'?number nan = 'NaN'?number>" + NUMS +
            "\n${'a\"b\\'c</d>\\x0007\\x2028<!e]]>'?c} ${'x'?c} ${''?c} ${true?c} ${false?c} ${missing?cn}|${missing!?cn}"
            "\n<#setting number_format='c'>${1.5} ${inf} ${d} ${nan}"
            "\n<#setting number_format='computer'>${ninf} ${-2.50}"
            "\n<#setting boolean_format='c'>${true} ${false?string}")
for fmt in [None, "legacy", "JavaScript or JSON", "JSON", "JavaScript", "Java", "XS"]:
    pre = "" if fmt is None else f"<#setting c_format='{fmt}'>"
    case(f"c-format-{(fmt or 'unset').replace(' ', '-').lower()}", pre + NUM_EXPR, NUM_MODEL)
case("c-format-default", "<#setting c_format='default'>${1?c}")
case("c-format-default-upper", "<#setting c_format='DEFAULT'>${1?c}")
case("c-format-lowercase-json", "<#setting c_format='json'>${1?c}")
case("c-format-custom", "<#setting c_format='@nope'>${1?c}")
case("c-format-unknown", "<#setting c_format='nope'>${1?c}")
case("c-format-camel-case", "<#setting cFormat='XS'>${'<a>'?c} ${missing?cn}|")
case("c-format-switch-back",
     "<#assign nan = 'NaN'?number><#setting c_format='Java'>${nan?c} <#setting number_format='c'>${nan}"
     " <#setting c_format='XS'>${nan?c} ${nan} <#setting c_format='legacy'>${nan?c} ${nan}")
case("c-format-in-macro-is-global",
     "<#macro m><#setting c_format='JSON'></#macro><@m/>${'x'?c} ${'INF'?number?c}")
case("c-format-string-escapes",
     "<#list ['JavaScript or JSON', 'JSON', 'JavaScript', 'Java', 'XS', 'legacy'] as f><#setting c_format=f>"
     "${f}: ${'\\x0000\\x001F\\x007F\\x00A0 \\\\ \\'q\\' \\\"q\\\" </ <? ]]> --> \\xD7FF'?c}\n</#list>")
case("c-format-non-string-target", "<#setting c_format='JSON'>${[1]?c}")
case("cn-unset", "${missing?cn} ${1?cn}")

# ---- lambdas ----
SEQ = {"xs": ["a", "b", "c", "bb"], "ns": [1, 5, 3, 2, 4], "mixed": [3, 1.5, 2], "empty": [],
       "hash": {"a": 1, "b": 2}, "seqWithNull": ["a", None, "b"]}
case("filter-lambda", "${xs?filter(x -> x?starts_with('b'))?join(',')}", SEQ)
case("filter-parenthesized", "${ns?filter((n) -> n > 2)?join(',')}", SEQ)
case("filter-function", "<#function big n><#return n gt 2></#function>${ns?filter(big)?join(',')}", SEQ)
case("filter-method", "${xs?filter(m)?join(',')}", dict(SEQ, m={"$method": {"a": True, "b": False, "c": True, "bb": False}}))
case("filter-empty", "[${empty?filter(x -> true)?join(',')}]", SEQ)
case("filter-list", "<#list ns?filter(n -> n % 2 == 1) as n>${n}<#sep>,</#list>", SEQ)
case("filter-list-else", "<#list ns?filter(n -> n > 9) as n>${n}<#else>none</#list>", SEQ)
case("filter-assign", "<#assign odd = ns?filter(n -> n % 2 == 1)>${odd?size} ${odd[0]} ${odd?join(',')}", SEQ)
case("filter-index", "${ns?filter(n -> n > 1)[1]}", SEQ)
case("filter-null-elements", "${seqWithNull?filter(x -> x??)?join(',')} ${seqWithNull?filter(x -> !x??)?size}", SEQ)
case("filter-lambda-scope", "<#assign x = 'outer'>${xs?filter(x -> x == 'a')?join(',')} ${x}", SEQ)
case("filter-chain", "${ns?filter(n -> n > 1)?map(n -> n * 10)?filter(n -> n < 45)?join(',')}", SEQ)
case("filter-string-literal-seq", "${['x', 'y', 'xz']?filter(s -> s?contains('x'))?join(',')}")
case("filter-range", "${(1..10)?filter(n -> n % 3 == 0)?join(',')}")
case("filter-hash", "${hash?filter(x -> true)?join(',')}", SEQ)
case("filter-number-target", "${1?filter(it -> true)}")
case("filter-non-callable", "${[]?filter(1)}")
case("filter-lambda-returns-number", "${['x']?filter(it -> 1)}")
case("filter-function-no-params", "<#function f></#function>${['x']?filter(f)}")
case("filter-function-three-params", "<#function f x y z></#function>${['x']?filter(f)}")
case("filter-function-returns-nothing", "<#function f x></#function>${['x']?filter(f)}")
case("filter-macro", "<#macro m x></#macro>${['x']?filter(m)}")
case("filter-no-params", "${[]?filter(() -> true)}")
case("filter-two-params", "${[]?filter((i, j) -> true)}")
case("filter-no-args", "${[]?filter()}")
case("filter-two-args", "${[]?filter(x -> true, x -> true)}")
case("filter-lambda-outside-builtin", "<#assign f = x -> x>")
case("filter-lambda-error", "${ns?filter(n -> n?upper_case)?join(',')}", SEQ)
case("map-lambda", "${xs?map(x -> x?upper_case)?join(',')}", SEQ)
case("map-function", "<#function sq n><#return n * n></#function>${ns?map(sq)?join(',')}", SEQ)
case("map-method", "${xs?map(m)?join(',')}", dict(SEQ, m={"$method": {"$echo": True}}))
case("map-to-null", "<#list xs?map(x -> missing) as y>[${y!'null'}]</#list>", SEQ)
case("map-to-null-join", "${xs?map(x -> missing)?join(',')}", SEQ)
case("map-index", "${ns?map(n -> n + 1)[2]} ${ns?map(n -> n + 1)?size}", SEQ)
case("map-numbers-format", "${mixed?map(n -> n / 2)?join(' ')}", SEQ)
case("map-to-sequences", "<#list ns?map(n -> [n, n])?first as x>${x}</#list>", SEQ)
case("map-error", "${xs?map(x -> x + 1 - 1)?join(',')}", SEQ)
case("map-function-two-params", "<#function f x y><#return x></#function>${['x']?map(f)?join(',')}")
case("map-number-target", "${1?map(x -> x)}")
case("map-sequence-builtins", "${ns?map(n -> n * 2)?reverse?join(',')} ${ns?map(n -> n)?sort?join(',')}", SEQ)
case("take-while", "${ns?take_while(n -> n != 3)?join(',')}", SEQ)
case("take-while-camel", "${ns?takeWhile(n -> n < 9)?join(',')}", SEQ)
case("take-while-none", "[${ns?take_while(n -> n > 9)?join(',')}]", SEQ)
case("drop-while", "${ns?drop_while(n -> n != 3)?join(',')}", SEQ)
case("drop-while-camel", "[${ns?dropWhile(n -> n < 9)?join(',')}]", SEQ)
case("drop-while-all", "${ns?drop_while(n -> n > 9)?join(',')}", SEQ)
case("take-drop-list", "<#list xs?drop_while(x -> x == 'a') as x>${x}</#list> "
     "<#list xs?take_while(x -> x != 'c') as x>${x}</#list>", SEQ)
case("take-while-error", "${ns?take_while(n -> 'x')?join(',')}", SEQ)
case("drop-while-string-target", "${'abc'?drop_while(c -> true)}")
case("take-while-function", "<#function f x><#return x?length lt 2></#function>${xs?take_while(f)?join(',')}", SEQ)

# Laziness: what a lazily generated result computes, and when its failures surface.
case("lazy-list-break", "<#list ns?map(n -> (n == 3)?then(missing, n)) as n>${n}<#if n == 5><#break></#if></#list>", SEQ)
case("lazy-list-break-filter", "<#list ns?filter(n -> (n == 3)?then(missing, true)) as n>${n}<#break></#list>", SEQ)
case("lazy-size-map-no-transform", "${xs?map(x -> missing)?size}", SEQ)
case("lazy-size-filter-transforms", "${xs?filter(x -> missing)?size}", SEQ)
case("lazy-size-limit", "${(ns?filter(n -> (n == 5)?then(true, missing))?size > 0)?c}", SEQ)
case("lazy-size-limit-reversed", "${(0 < ns?filter(n -> (n == 1)?then(true, missing))?size)?c}", SEQ)
case("lazy-size-no-limit", "${(ns?filter(n -> (n == 1)?then(true, missing))?size > n)?c}", dict(SEQ, n=0))
case("lazy-first-filter", "${ns?filter(n -> (n < 4)?then(n > 4, true))?first} ${ns?map(n -> (n == 1)?then(n, missing))?first}", SEQ)
case("lazy-seq-contains-early", "${ns?map(n -> (n > 5)?then(missing, n))?seq_contains(5)?c}", SEQ)
case("lazy-index", "${ns?map(n -> (n > 5)?then(missing, n * 10))[1]} [${ns?filter(n -> n > 1)[9]!'none'}]", SEQ)
case("lazy-take-while-stops", "${ns?take_while(n -> (n < 4)?then(true, false))?join(',')} "
     "${ns?take_while(n -> n == 1)?map(n -> n * 2)?join(',')}", SEQ)
case("lazy-function-output", "<#function f n>[f${n}]<#return n></#function><#list ns?map(f) as n>(${n})</#list>", SEQ)
case("lazy-has-next-filter", "<#list ns?filter(n -> n != 4) as n>${n}<#sep>,</#sep></#list>", SEQ)
case("lazy-list-items", "<#list ns?filter(n -> n > 2)>[<#items as n>${n}<#sep> </#items>]<#else>none</#list>", SEQ)
case("lazy-list-hash-vars", "<#list ns?filter(n -> n > 2) as k, v>${k}</#list>", SEQ)
case("lazy-sequence", "<#assign s = ns?filter(n -> n > 2)?sequence>${s?size} ${s[1]} ${s?is_sequence?c}", SEQ)
case("lazy-parenthesized", "${(ns?filter(n -> n > 2))?join(',')} ${((ns?map(n -> n + 1)))?size}", SEQ)
case("eager-errors-unwrapped", "<#assign x = xs?map(x -> missing)>", SEQ)
case("eager-of-lazy", "<#assign x = ns?filter(n -> n?is_string)?map(n -> n)>", SEQ)
case("eager-type", "${ns?filter(n -> true)?is_sequence?c} ${ns?filter(n -> true)?is_collection?c}", SEQ)
case("eager-hash-keys", "<#assign k = hash?keys?filter(x -> true)>${k?join(',')}", SEQ)
case("lazy-hash-keys", "${hash?keys?filter(x -> true)?join(',')} ${hash?values?map(x -> x * 2)?size}", SEQ)
case("lambda-null-hides-outer", "<#assign x = 'outer'>${seqWithNull?map(x -> x!'n')?join(',')}", SEQ)
case("lambda-in-macro", "<#macro m p><#list ns?filter(n -> n > p) as n>${n}</#list></#macro><@m p=3 />", SEQ)
case("lambda-escape", "<#escape x as x?html>${['<a>', 'b']?filter(x -> x?length > 1)?join(',')}</#escape>")

# ---- ?min / ?max ----
case("min-max", "${ns?min} ${ns?max} ${mixed?min} ${mixed?max}", SEQ)
case("min-max-strings", "${xs?min}", SEQ)
case("min-max-empty", "[${empty?min!'none'}] [${empty?max!'none'}]", SEQ)
case("min-max-empty-error", "${empty?min}", SEQ)
case("min-max-nulls", "${[missing!, 2, missing!, 1]?min} ${seqWithNull?filter(x -> x??)?max}", SEQ)
case("min-max-all-null", "[${seqWithNull?map(x -> missing)?max!'none'}]", SEQ)
case("min-max-lambda-chain", "${ns?filter(n -> n > 1)?min} ${ns?map(n -> -n)?max}", SEQ)
case("min-max-mixed-types", "${[1, 'a']?max}")
case("min-max-number-target", "${1?min}")
case("min-max-hash-target", "${hash?max}", SEQ)
case("min-max-range", "${(3..7)?min} ${(3..7)?max}")
case("min-max-dates", "${['2021'?date('yyyy'), '2020'?date('yyyy')]?min?string('yyyy')}")
case("min-max-booleans", "${[true, false]?min}")
case("min-max-equal", "${[2, 2.0]?min} ${[2.0, 2]?max}")

# ---- ?with_args / ?with_args_last ----
WA = ("<#macro m a b=2 others...>[a=${a} b=${b}<#list others as k, v> ${k}=${v}</#list>]</#macro>"
      "<#macro p a b=2 others...>(a=${a} b=${b}<#list others as v> ${v}</#list>)</#macro>"
      "<#function f a b=2 others...><#return 'a=${a} b=${b} n=${others?size}'></#function>")
case("with-args-macro-named", WA + "<@m?with_args({'a': 1, 'c': 3}) /> <@m?with_args({'b': 5}) a=1 />")
case("with-args-macro-named-override", WA + "<@m?with_args({'a': 1, 'b': 5}) b=9 />")
case("with-args-last-macro-named", WA + "<@m?with_args_last({'a': 1, 'c': 3}) d=4 /> <@m?with_args({'c': 3}) a=1 d=4 />")
case("with-args-macro-positional", WA + "<@p?with_args([1, 2, 3]) /> <@p?with_args([1, 2]) 7 8 />")
case("with-args-last-macro-positional", WA + "<@p?with_args_last([1, 2]) 7 8 /> <@p?with_args_last([3]) 7 />")
case("with-args-function", WA + "${f?with_args([1])()} ${f?with_args([1, 2, 3])(4, 5)} ${f?with_args_last([1])(9)}")
case("with-args-function-named", WA + "${f?with_args({'a': 1})()}")
case("with-args-method", "${m?with_args(['x', 'y'])('z')} ${m?with_args_last(['x'])('z')}",
     {"m": {"$method": {"$echo": True}}})
case("with-args-method-named", "${m?with_args({'a': 1})()}", {"m": {"$method": {"$echo": True}}})
case("with-args-args-var", "<#macro d x y>${x}${y}</#macro><#macro w others...><@d?with_args(.args) /></#macro>"
     "<@w x=1 y=2 />")
case("with-args-args-var-positional", "<#macro d x y>${x}${y}</#macro><#macro w others...><@d?with_args(.args) /></#macro>"
     "<@w 1 2 />")
case("with-args-args-var-function", "<#function g a b><#return a + b></#function>"
     "<#function w others...><#return g?with_args(.args)()></#function>${w(1, 2)}")
case("with-args-macro-call-positional-into-named", WA + "<@m?with_args({'a': 1}) 5 />")
case("with-args-macro-positional-into-no-catch-all", "<#macro q a>${a}</#macro><@q?with_args([1, 2]) />")
case("with-args-macro-unknown-named", "<#macro q a>${a}</#macro><@q?with_args({'a': 1, 'z': 2}) />")
case("with-args-wrong-type-target", "${'x'?with_args([1])}")
case("with-args-wrong-arg", WA + "<@m?with_args(1) />")
case("with-args-no-arg", WA + "<@m?with_args() />")
case("with-args-two-args", WA + "<@m?with_args([1], [2]) />")
case("with-args-hash-non-string-keys", WA + "<@m?with_args(h) />", {"h": {"a": 1}})
case("with-args-function-as-directive", WA + "<@f?with_args([1]) />")
case("with-args-macro-as-function", WA + "${m?with_args([1])()}")
case("with-args-nested", "<#macro n a>[${a}<#nested a * 2>]</#macro><@n?with_args({'a': 3}); x>${x}</@n>")
case("with-args-end-tag", "<#macro n a>[${a}<#nested>]</#macro><@n?with_args({'a': 3})>b</@n?with_args>")
case("with-args-chained", WA + "<@p?with_args([1])?with_args([2]) />")
case("with-args-is-method", WA + "${m?with_args([1])?is_method?c} ${m?with_args([1])?is_macro?c} "
     "${m?with_args([1])?is_directive?c} ${f?with_args([1])?is_method?c}")
case("with-args-catch-all-collision", "<#macro q a others...>${a}<#list others as k, v>${k}=${v}</#list></#macro>"
     "<@q?with_args({'a': 1, 'b': 2}) b=3 />")
case("with-args-sequence-into-named-only", "<#macro q a b>${a}${b}</#macro><@q?with_args([1]) b=2 />")
case("with-args-named-into-positional-call", "<#function q a b><#return a + b></#function>${q?with_args({'a': 1})(2)}")

# ---- classic_compatible ----
CC = "<#setting classic_compatible=true>"
case("classic-null-interpolation", CC + "[${x}] [${x.y.z}] [${x['k']}] [${h[x]!'d'}] [${'a' + x}] [${x + 'b'}]",
     {"h": {"": "empty-key"}})
case("classic-null-off", "<#setting classic_compatible=false>${x}")
case("classic-comparisons", CC + "${(x == '')?c} ${(x != 'a')?c} ${(n == s)?c} ${(n < s)?c} ${(t == st)?c} "
     "${(n == x)?c} ${(n > x)?c}", {"n": 1, "s": "2", "t": True, "st": "true"})
case("classic-conditions", CC + "<#if x>t<#else>f</#if> <#if ''>t<#else>f</#if> <#if 's'>t<#else>f</#if> "
     "<#if []>t<#else>f</#if> <#if [1]>t<#else>f</#if> <#if 0>t<#else>f</#if> <#if {}>t<#else>f</#if> "
     "${x???c} ${(!x)?c} ${(x && true)?c}")
case("classic-booleans", CC + "[${true}] [${false}] [${'' + false}] [${'' + true}] [${false?string}] [${b}]",
     {"b": False})
case("classic-mode2-booleans", "<#setting classic_compatible=2>[${true}] [${false}] [${b}]", {"b": False})
case("classic-list", CC + "<#list x as i>${i}</#list>|<#list 's' as i>${i}</#list>|<#list 3 as i>${i}${i?has_next?c}"
     "</#list>|<#list 'a' as i>${i}<#break>z</#list>|<#list 'a'>[<#items as i>${i}</#items>]</#list>|"
     "<#list x as i>${i}<#else>empty</#list>")
case("classic-macro-params", CC + "<#assign b = 22><#macro m a b c>${a!'A'} ${b!'B'} ${c!'C'}</#macro>"
     "<@m 1 x x/>|<@m a=1/>|<#function f p q><#return (p!'P') + (q!'Q')></#function>${f(1, x)}")
case("classic-macro-default-null", CC + "<#macro m a=x>[${a!'n'}]</#macro><@m/>")
case("classic-literals", CC + "<#assign l = [1, x, 2]>${l?size} <#list l as i>${i!'n'} </#list>"
     "<#assign h = {'a': x, 'b': 2}>${h?size} ${h.a!'n'} ${h?keys?join(',')}")
case("classic-assignment", CC + "<#assign a = x>[${a}] ${a?is_string?c}<#assign n = 1><#assign n = n + x>[${n}]"
     "<#assign n += x>[${n}]<#assign y += 'q'>[${y}]")
case("classic-assignment-numeric", CC + "<#assign x -= 1>")
case("classic-assignment-increment", CC + "<#assign x++>")
case("classic-arithmetic", CC + "${x - 1}")
case("classic-method-arg", CC + "${'abc'?substring(x)}")
case("classic-root-based-include", CC + "<#include 'classic/outer.ftl'>", dir=DIR)
case("relative-include", "<#include 'classic/outer.ftl'>", dir=DIR)
case("classic-escaped", CC + "<#assign s = '<b>'>[${x}] [${s}] [${x?no_esc}] [${'<' + x}]")
case("classic-hash-key-null", CC + "${h[x]}", {"h": {"a": 1}})
for v in ["yes", "Y", "f", "1", "+2", "0", "3", "-1", "maybe", "\"true\""]:
    case("classic-setting-" + v.replace("\"", "q").replace("+", "plus"),
         "<#setting classic_compatible='" + v + "'>[${x}]")

# ---- localized lookup ----
case("localized-main", None, template="localized.ftl", dir=DIR)
case("localized-include", "<#include 'localized.ftl'>|<#setting locale='de_AT'><#include 'localized.ftl'>|"
     "<#setting locale='de_CH'><#include 'localized.ftl'>|<#setting locale='fr_FR'><#include 'localized.ftl'>|"
     "<#setting locale='en_GB'><#include 'localized.ftl'>", dir=DIR)
case("localized-import", "<#import 'localized-lib.ftl' as a><@a.m/>|<#setting locale='de'>"
     "<#import 'localized-lib.ftl' as b><@b.m/>", dir=DIR)
case("localized-names-and-error", "<#setting locale='de_DE'><#include 'localized-err.ftl'>", dir=DIR)
case("localized-no-extension", "<#include 'localized-noext'>", dir=DIR)
case("localized-missing", "<#setting locale='de_DE'><#include 'localized-none.ftl'>", dir=DIR)

(ROOT / "tests/render/constructs.json").write_text(json.dumps(CASES, indent=1, ensure_ascii=False) + "\n",
                                                    encoding="utf-8")
print(f"{len(CASES)} cases -> tests/render/constructs.json")
