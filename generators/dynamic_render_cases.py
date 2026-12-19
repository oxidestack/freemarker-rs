#!/usr/bin/env python3
"""Writes tests/render/dynamic.json: render cases for FreeMarker's dynamic templates and transforms: ?interpret,
?eval and ?eval_json, #transform and <@transform>, and ?new of the TemplateModel classes FreeMarker ships in
freemarker.template.utility (StandardCompress, HtmlEscape, XmlEscape, NormalizeNewlines, CaptureOutput) under the
default (unrestricted) new_builtin_class_resolver, with the errors of each. The TransformHashWrapper cases use
upstream's test model (freemarker.test.templatesuite.models.TransformHashWrapper and the classes it needs), which
reference/reference.sh compiles from upstream/src/test/java. generators/record_render.py records what FreeMarker
2.3.32 renders.

Run from the repository root: python3 generators/dynamic_render_cases.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent

U = "freemarker.template.utility."
HTML = f'<#assign html = "{U}HtmlEscape"?new()>'
XML = f'<#assign xml = "{U}XmlEscape"?new()>'
COMPRESS = f'<#assign compress = "{U}StandardCompress"?new()>'
NL = f'<#assign nl = "{U}NormalizeNewlines"?new()>'
CAPTURE = f'<#assign capture = "{U}CaptureOutput"?new()>'
THW = '<#assign utility = "freemarker.test.templatesuite.models.TransformHashWrapper"?new()>'
TEXT = "<a href=\"x?y=1&z=2\">'q'</a>"

# (name, source[, template name]); the template name defaults to t.ftl (HTML output format, auto-escaping).
CASES = [
    # ?new of the utility classes, and what the results are.
    ("new-html-escape", HTML + "<@html>" + TEXT + "</@html>|<#transform html>" + TEXT + "</#transform>"),
    ("new-html-escape-txt", HTML + "<@html>" + TEXT + " ${'<&>'}</@html>", "t.txt"),
    ("new-html-escape-auto-escaped", HTML + "<#assign v = '<b>'><@html>${v}</@html>"),
    ("new-xml-escape", XML + "<@xml>" + TEXT + "</@xml>", "t.txt"),
    ("new-normalize-newlines", NL + "<@nl>\n\na\r\nb\rc\n</@nl>|<@nl>x</@nl>|<@nl></@nl>|<@nl>\n</@nl>|", "t.txt"),
    ("new-normalize-newlines-first-line", NL + "<@nl>  \na\n\n\nb</@nl>|", "t.txt"),
    ("new-compress", COMPRESS + "<@compress>\n  a   b\n\n  c \r\n d\re\t\tf  \n</@compress>|", "t.txt"),
    ("new-compress-single-line", COMPRESS + "<@compress single_line=true>\n  a   b\n\n  c \r\n d\re  \n</@compress>|",
     "t.txt"),
    ("new-compress-single-line-false", COMPRESS + "<@compress single_line=false>a \n b</@compress>|", "t.txt"),
    ("new-compress-buffer-size", COMPRESS + "<@compress buffer_size=8>" + " word" * 20 + "\n end  \n</@compress>|"
     + "<@compress buffer_size=3>a b\nc</@compress>|", "t.txt"),
    ("new-compress-unicode-whitespace", COMPRESS + "<@compress>a   b c\u001fd\u000be\u0085f</@compress>|",
     "t.txt"),
    ("new-compress-transform-directive", COMPRESS + "<#transform compress>\n x  y \n</#transform>|"
     "<#transform compress single_line=true>\n x \n y \n</#transform>|", "t.txt"),
    ("new-compress-nested", COMPRESS + HTML + "<@compress><@html>  <p   >a  \"b\"</p >  </@html>\n</@compress>|",
     "t.txt"),
    ("new-compress-empty", COMPRESS + "[<@compress/>][<@compress></@compress>][<@compress>   </@compress>]", "t.txt"),
    ("new-capture-output", CAPTURE + "<@capture var='x'>a${1+1}</@capture>[${x}]"
     "<#macro m><@capture local='y'>loc</@capture>[${y}]</#macro><@m/>"
     "<@capture global='g'>glob</@capture>[${g}]", "t.txt"),
    ("new-capture-output-namespace", CAPTURE + "<@capture var='x' namespace=.namespace>ns</@capture>[${x}]", "t.txt"),
    ("new-builtins-on-transforms", HTML + "${html?is_transform?c} ${html?is_directive?c} ${html?is_method?c} "
     "${html?is_macro?c} ${'x'?is_transform?c}", "t.txt"),
    ("new-same-class-twice", HTML + '<#assign h2 = "freemarker.template.utility.HtmlEscape"?new()>'
     "<@html><</@html><@h2>></@h2>", "t.txt"),
    ("new-function-reused", f'<#assign c = "{U}HtmlEscape"?new><#assign a = c()><#assign b = c()><@a>&</@a><@b>"</@b>',
     "t.txt"),
    # TransformHashWrapper (upstream's test model, transforms.ftl).
    ("thw-scalar", THW + "<p>${utility}</p>"),
    ("thw-html-escape", THW + "<#transform utility.htmlEscape>\n<p>${utility}</p>\n</#transform>"),
    ("thw-compress", THW + "<#transform utility.compress>\n<p    >This tests the compress transformation</p >\n"
     "</#transform>\n<@utility.compress>\n<#transform utility.htmlEscape>\n<p    >This tests the compress "
     "transformation</p >\n</#transform>\n</@utility.compress>"),
    ("thw-nested-instantiated", THW + HTML + "<#transform html>\n<#transform utility.compress>\n<p    >This tests "
     "the compress transformation</p >\n</#transform>\n</#transform>"),
    ("thw-escape-method", THW + "<#transform utility.escape( \"xml\" )>\n<p>This isn't a valid XML string.</p>\n"
     "</#transform>\n<#transform utility.escape( \"html\" )>\n<p>This isn't a valid HTML string.</p>\n</#transform>"),
    ("thw-special-method", THW + "".join(
        f"<#transform utility.special( {args} )>\nComment: *\n\nquotes: \"This isn't a test\".\namps: Fish & Chips.\n"
        "tags: <p>Fish &amp; Chips.</p>\n</#transform>\n"
        for args in ['"This is a comment"', '"This is a second comment", "quote"',
                     '"This is a third comment", "ampersand", "quote"', '"tag", utility'])),
    ("thw-is-transform", THW + "${utility.htmlEscape?is_transform?c} ${utility.escape?is_method?c} "
     "${utility?is_hash?c} ${utility?is_string?c}", "t.txt"),
    # ?new errors.
    ("err-new-class-not-found", '${"no.such.Clazz"?new()}'),
    ("err-new-class-not-found-assign", '<#assign x = "com.example.Foo"?new>'),
    ("err-new-not-template-model", '${"java.lang.String"?new()}'),
    ("err-new-arg-count", f'<#assign h = "{U}HtmlEscape"?new(1)>'),
    ("err-new-arg-count-2", f'<#assign h = "{U}StandardCompress"?new("a", "b")>'),
    ("new-compress-int-arg", f'<#assign c = "{U}StandardCompress"?new(100)><@c> a  b </@c>|', "t.txt"),
    ("new-compress-fraction-arg", f'<#assign c = "{U}StandardCompress"?new(100.5)><@c> a  b </@c>|', "t.txt"),
    ("err-new-compress-string-arg", f'<#assign c = "{U}StandardCompress"?new("x")>'),
    ("err-new-compress-boolean-arg", f'<#assign c = "{U}StandardCompress"?new(true)>'),
    ("err-new-compress-null-arg", f'<#assign c = "{U}StandardCompress"?new(nosuch!)>'),
    ("err-new-capture-arg", f'<#assign c = "{U}CaptureOutput"?new(1, 2)>'),
    ("err-new-not-string", "${1?new()}"),
    ("err-new-utility-unknown", f'${{"{U}NoSuchThing"?new()}}'),
    ("err-new-bean-model", '${"freemarker.ext.beans.StringModel"?new()}'),
    # Transform errors.
    ("err-compress-buffer-size", COMPRESS + "<@compress buffer_size='x'>a</@compress>"),
    ("err-compress-single-line", COMPRESS + "<@compress single_line='x'>a</@compress>"),
    ("err-transform-not-transform", "<#assign x = 1><#transform x>a</#transform>"),
    ("err-transform-missing", "<#transform nosuch>a</#transform>"),
    ("err-transform-string", "<#transform 'abc'>a</#transform>"),
    ("transform-loop-vars", HTML + "<@html; x>a</@html>"),
    ("transform-positional", HTML + "<@html 1>a</@html>"),
    ("err-transform-in-interpolation", HTML + "${html}"),
    ("err-transform-body-error", HTML + "<@html>a${nosuch}b</@html>"),
    ("err-capture-no-var", CAPTURE + "<@capture>a</@capture>"),
    ("err-capture-two-params", CAPTURE + "<@capture var='a' local='b'>a</@capture>"),
    ("err-capture-not-string", CAPTURE + "<@capture var=1>a</@capture>"),
    ("err-capture-local-outside-macro", CAPTURE + "<@capture local='a'>a</@capture>"),
    ("err-capture-namespace-local", CAPTURE + "<@capture local='a' namespace=.namespace>a</@capture>"),
    ("err-capture-namespace-not-ns", CAPTURE + "<@capture var='a' namespace=1>a</@capture>"),
    ("attempt-transform", HTML + "<#attempt><@html>a<${nosuch}</@html><#recover>recovered</#attempt>"),
    # ?interpret (interpret.ftl and variations).
    ("interpret-suite", '<#global x=["a", "b", "c"]>\n<#global templateSource = r"<#foreach y in x>${y}</#foreach>">\n'
     "<#transform templateSource?interpret>def</#transform>\n<#transform [templateSource]?interpret>def</#transform>\n"
     '<#transform [templateSource,"id"]?interpret>def</#transform>\n\n'
     "<#assign t = '<#macro m>M</#macro>'?interpret><@t /><@m/>", "t.txt"),
    ("interpret-nested", "<#assign v = 1><@r'(<@r\"${v}\"?interpret/>)'?interpret/>", "t.txt"),
    ("interpret-call", "<#assign v = '<b>'><@r'${v}|'?interpret/><#outputformat 'plainText'><@r'${v}|'?interpret/>"
     "</#outputformat><#noautoesc><@r'${v}|'?interpret/></#noautoesc>"),
    ("interpret-txt", "<#assign v = '<b>'><@r'${v}|'?interpret/>", "t.txt"),
    ("interpret-template-name", "<@r'${.template_name}|${.main_template_name}|${.current_template_name!\"-\"}|'"
     "?interpret/><#assign t = [r'${.template_name}', 'myid']?interpret><@t/>", "t.txt"),
    ("interpret-variables", "<#assign a = 1><@'<#assign a = a + 1><#global g = 2><#assign l = 3>'?interpret/>"
     "${a} ${g} ${l}", "t.txt"),
    ("interpret-in-macro", "<#macro m p><@r'${p}<#assign q = 5>${q}'?interpret/>[${q}]</#macro><@m p='x'/>", "t.txt"),
    ("err-interpret-local-in-macro", "<#macro m p><@r'<#local q = 5>'?interpret/></#macro><@m p='x'/>", "t.txt"),
    ("interpret-square-syntax", "[#ftl][#assign t = '[#if true]sq[/#if]<#if true>ang</#if>'?interpret][@t/]", "t.txt"),
    ("interpret-square-parent-angle-child", "[#ftl][@'<#if true>a</#if>'?interpret/]", "t.txt"),
    ("interpret-whitespace", "<@'\n  <#if true>\n    x\n  </#if>\n'?interpret/>|", "t.txt"),
    ("interpret-seq-number-id", "<#assign t = [r'${.template_name}', 2]?interpret><@t/>", "t.txt"),
    ("interpret-is-transform", "${'x'?interpret?is_transform?c} ${'x'?interpret?is_directive?c}", "t.txt"),
    ("interpret-include", "<#assign t = '<#include \"inc.ftl\">'?interpret><@t/>", "t.txt"),
    ("interpret-sequence-single", "<#assign t = [r'a${1}b']?interpret><@t/>", "t.txt"),
    ("interpret-not-a-tag", "<@'<#if>'?interpret/>"),
    ("err-interpret-parse", "<@'<#if x>'?interpret/>"),
    ("err-interpret-parse-named", "<#assign t = ['\n\n  <#else>', 'nm']?interpret>"),
    ("err-interpret-parse-unclosed", "<#assign t = 'a<#list x as y>'?interpret>"),
    ("err-interpret-runtime", "<@r'${nosuch}'?interpret/>"),
    ("err-interpret-runtime-txt", "<@r'${nosuch}'?interpret/>", "t.txt"),
    ("err-interpret-runtime-assign", "<#assign t = r'a\n  ${1 + \"x\" * 2}'?interpret><#transform t></#transform>"),
    ("err-interpret-runtime-named", "<#assign t = [r'a\n${1 + nosuch}', 'named']?interpret><@t/>"),
    ("err-interpret-not-string", "<#assign t = 1?interpret>"),
    ("err-interpret-hash", "<#assign t = {}?interpret>"),
    ("err-interpret-empty-seq", "<#assign t = []?interpret>"),
    ("err-interpret-as-string", "${'x'?interpret}"),
    ("err-interpret-nested-runtime", "<@r'<@r\"${nosuch}\"?interpret/>'?interpret/>"),
    # The rest of string-builtins1.ftl (whose locale lines are covered by the locale work): ?j_string escapes in lower-case hexadecimal.
    ("string-builtins1-j-string", "[${'\\x1\\x1A\\x20\\x7F'?j_string}] [${'\\x1\\x1A'?js_string}] "
     "[${'\\x1\\x1A'?json_string}]", "t.txt"),
    # ?eval.
    ("eval-basic", "<#assign a = 'foo', b = 'bar', c = '(a+b)?upper_case'>${c?eval} ${'1 + 2'?eval} "
     "${'[1, 2, 3]'?eval?size} ${'{\"k\": 1}'?eval.k} ${'true'?eval?c}", "t.txt"),
    ("eval-markup", "<#assign v = '<b>'>${'v'?eval}|${'\"<i>\"'?eval}|${'\"<i>\"?no_esc'?eval}"),
    ("eval-in-macro-local", "<#macro m><#local x = 7>${'x * 2'?eval}</#macro><@m/>", "t.txt"),
    ("eval-whitespace", "${' 1 '?eval} ${'\n2\n'?eval}", "t.txt"),
    ("err-eval-parse", "${'1 +'?eval}"),
    ("err-eval-parse-2", "${'(1'?eval}"),
    ("err-eval-parse-multiline", "${'1 +\n\n*'?eval}"),
    ("err-eval-lexer", "${'1 # 2'?eval}"),
    ("err-eval-runtime", "${'nosuch'?eval}"),
    ("err-eval-runtime-nested", "${'1 + nosuch.x'?eval}"),
    ("err-eval-runtime-type", "${'\"a\" * 2'?eval}"),
    ("eval-number", "${1?eval}"),
    ("err-eval-trailing", "${'1 2'?eval}"),
    ("eval-closing-paren", "${'1) + (2'?eval}"),
    ("err-eval-directive", "${'<#if true>'?eval}"),
    # ?eval_json.
    ("eval-json-values", "<#assign j = '{\"a\": 1, \"b\": [true, false, null, 1.5, -2e3, \"s\\\\u0041\\\\n\"], "
     "\"c\": {}}'?eval_json>${j.a} ${j.b[0]?c} ${j.b[1]?c} ${j.b[2]???c} ${j.b[3]} ${j.b[4]} ${j.b[5]}|"
     "${j.c?size} ${j?keys?join(',')}", "t.txt"),
    ("eval-json-numbers", "<#list ['0', '-0', '1', '-1', '2147483647', '2147483648', '9223372036854775807', "
     "'9223372036854775808', '1.0', '1e2', '1E-2', '0.1', '123456789012345678901234567890'] as s>"
     "${s?eval_json?c}|</#list>", "t.txt"),
    ("eval-json-whitespace-and-comments", "${' \\t\\n\\r[ 1 , 2 ] '?eval_json?size}", "t.txt"),
    ("eval-json-string-escapes", "${'\"\\\\\" \\\\\\\\ \\\\/ \\\\b \\\\f \\\\n \\\\r \\\\t \\\\u00e9\"'?eval_json?length}",
     "t.txt"),
    ("eval-json-is", "<#assign j = '[{}, [], \"s\", 1, true]'?eval_json>${j?is_sequence?c} ${j[0]?is_hash_ex?c} "
     "${j[1]?is_sequence?c} ${j[2]?is_string?c} ${j[3]?is_number?c} ${j[4]?is_boolean?c}", "t.txt"),
    ("eval-json-key-order", "${'{\"z\": 1, \"a\": 2, \"m\": 3}'?eval_json?keys?join(',')}", "t.txt"),
    ("eval-json-duplicate-key", "${'{\"a\": 1, \"a\": 2}'?eval_json.a}", "t.txt"),
    ("err-eval-json-trailing", "${'[1] x'?eval_json}"),
    ("err-eval-json-unclosed", "${'[1, 2'?eval_json}"),
    ("err-eval-json-bad-token", "${'{a: 1}'?eval_json}"),
    ("err-eval-json-trailing-comma", "${'[1, ]'?eval_json}"),
    ("err-eval-json-bad-escape", "${'\"\\\\x\"'?eval_json}"),
    ("err-eval-json-empty", "${''?eval_json}"),
    ("err-eval-json-leading-zero", "${'01'?eval_json}"),
    ("err-eval-json-control-char", "${'\"a\\tb\"'?eval_json}"),
    ("err-eval-json-multiline", "${'{\\n\"a\": 1,\\n\"b\" 2}'?eval_json}"),
    ("eval-json-number", "${1?eval_json}"),
    ("err-eval-json-hash", "${{}?eval_json}"),
    ("err-eval-hash", "${{}?eval}"),
    ("err-eval-json-unclosed-string", "${'\"abc'?eval_json}"),
    ("err-eval-json-bad-literal", "${'tru'?eval_json}"),
    ("err-eval-json-bad-number", "${'-'?eval_json}"),
]


def main():
    cases = []
    for c in CASES:
        name, source = c[0], c[1]
        template = c[2] if len(c) > 2 else "t.ftl"
        case = {"name": name, "template": template, "source": source}
        if name == "interpret-include":
            case["dir"] = "tests/render/dynamic"
        cases.append(case)
    names = [c["name"] for c in cases]
    assert len(set(names)) == len(names)
    path = ROOT / "tests/render/dynamic.json"
    path.write_text(json.dumps(cases, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(cases)} cases -> {path.relative_to(ROOT)}")


main()
