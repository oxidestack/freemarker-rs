#!/usr/bin/env python3
"""Writes tests/render/regexps.json: render cases for the string built-ins that take a java.util.regex pattern
(?matches and ?groups, the "r" flag of ?replace, ?split, ?keep_before/_after(_last), ?ensure_starts_with) and the
flags RegexpHelper.parseFlagString reads (i, m, s, c, r, f), with the parts of the Java pattern syntax whose meaning
differs from Rust regex crates (., ^, $, \\w \\d \\s, POSIX and Unicode classes, ASCII-only case folding, quoting,
inline flags, possessive quantifiers, back references), the replacement syntax of Matcher.replaceAll, Pattern.split,
and the errors of each. generators/record_render.py records what FreeMarker 2.3.32 renders.

Run from the repository root: python3 generators/regex_render_cases.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent

# [a, b, c] of a sequence, with null items shown as "null"; [m1|m2] of the matches of a ?matches result.
L = "<#macro l xs>[<#list xs as x>${x!'null'}<#if x_has_next>, </#if></#list>]</#macro>"
M = L + "<#macro m s p f=''><@l s?matches(p, f) /></#macro>"


def b(*exprs):
    """Boolean results of ?matches calls, one per line."""
    return "".join("${(" + e + ")?c}\n" for e in exprs)


CASES = [
    # ?matches: entire input, flags.
    ("matches-flags", b(r'"test"?matches("test")', r'"test"?matches("test", "")', r'"TEST"?matches("test")',
                        r'"TEST"?matches("test", "i")', r'"a\nb"?matches("a.b")', r'"a\nb"?matches("a.b", "s")',
                        r'"a\nb"?matches(r".*\n^b")', r'"a\nb"?matches(r".*\n^b", "m")',
                        r'"aB"?matches("a b", "c")', r'"ab"?matches("a b # comment", "c")',
                        r'"ab"?matches("a\\ b", "c")', r'"A b"?matches("a\\ B", "ci")')),
    ("matches-unknown-and-f-flags", b(r'"ab"?matches("ab", "f")', r'"ab"?matches("AB", "I")',
                                      r'"ab"?matches("AB", "xi")', r'"ab"?matches("ab", "r")')),
    ("matches-inline-flags", b(r'"AB"?matches("(?i)ab")', r'"aB"?matches("a(?i)b")', r'"Ab"?matches("(?i:a)b")',
                               r'"AB"?matches("(?i:a)b")', r'"AB"?matches("(?i)a(?-i)b")',
                               r'"a\nb"?matches("(?s)a.b")', r'"a\nb"?matches("a(?s:.)b")',
                               r'"ab"?matches("(?x) a b ")', r'"x\ny"?matches("(?m)x$\n^y")',
                               r'"AB"?matches("((?i)a)b")', r'"Ab"?matches("((?i)a)b")')),
    # Case-insensitive matching is ASCII-only without UNICODE_CASE.
    ("case-insensitive-ascii-only", b(r'"Ä"?matches("ä", "i")', r'"ä"?matches("Ä", "i")', r'"A"?matches("a", "i")',
                                      "\"\u212a\"?matches(\"k\", \"i\")", "\"\u017f\"?matches(\"s\", \"i\")",
                                      r'"Q"?matches("[a-z]", "i")', r'"q"?matches("[A-Z]", "i")',
                                      r'"É"?matches("[à-ÿ]", "i")', r'"x"?matches("[^X]", "i")',
                                      r'"Σ"?matches("σ", "i")', r'"_"?matches("[A-z]", "i")',
                                      r'"aA"?matches(r"(a)\1", "i")')),
    # Predefined classes are ASCII-only; . excludes every line terminator; POSIX classes are ASCII.
    ("predefined-classes", b(r'"é"?matches(r"\w")', r'"_"?matches(r"\w")', r'"é"?matches(r"\W")',
                             "\"\u0663\"?matches(r\"\\d\")", "\"\u0663\"?matches(r\"\\D\")",
                             "\"\u00a0\"?matches(r\"\\s\")", "\"\u000b\"?matches(r\"\\s\")",
                             "\"\u2003\"?matches(r\"\\S\")", r'"é"?matches(r"[\w]")', r'"é"?matches(r"[^\w]")',
                             r'"é"?matches(r"[\W\d]")', r'"a"?matches(r"[\W\d]")')),
    ("dot-and-line-terminators", b(r'"a\rb"?matches("a.b")', "\"a\u0085b\"?matches(\"a.b\")",
                                   "\"a\u2028b\"?matches(\"a.b\")", "\"a\u2029b\"?matches(\"a.b\")",
                                   r'"a\rb"?matches("a.b", "s")', "\"a\u0085b\"?matches(\"a.b\", \"s\")",
                                   r'"a\tb"?matches("a.b")', "\"a\U0001F600b\"?matches(\"a.b\")",
                                   "\"\U0001F600\"?matches(\"..\")")),
    ("posix-and-unicode-classes", b(r'"é"?matches(r"\p{Lower}")', r'"a"?matches(r"\p{Lower}")',
                                    r'"é"?matches(r"\p{Alpha}")', r'"!"?matches(r"\p{Punct}")',
                                    r'"«"?matches(r"\p{Punct}")', r'"é"?matches(r"\p{L}")',
                                    r'"é"?matches(r"\p{IsLatin}")', r'"é"?matches(r"\p{javaLowerCase}")',
                                    r'"É"?matches(r"\p{Lu}")', r'"é"?matches(r"\P{Alnum}")',
                                    r'"7"?matches(r"\p{XDigit}")', r'" "?matches(r"\p{Blank}")',
                                    r'"é"?matches(r"\p{IsAlphabetic}")', r'"x"?matches(r"\p{ASCII}")',
                                    r'"x"?matches(r"[\p{Upper}\p{Digit}]")', r'"Ä"?matches(r"\p{Upper}", "i")',
                                    r'"a"?matches(r"\p{Upper}", "i")')),
    ("anchors", "${'ab\\n'?keep_before('$', 'r')?length}|${'ab\\n'?keep_before(r'\\Z', 'r')?length}|"
                "${'ab\\n'?keep_before(r'\\z', 'r')?length}|${'ab\\r\\n'?keep_before('$', 'r')?length}|"
                "${'ab\\n\\n'?keep_before('$', 'r')?length}|${'a\\n'?matches('^', 'm')?size}|"
                "${'a\\nb'?matches('^', 'm')?size}|${'a\\rb\\r\\nc'?matches('^', 'm')?size}|"
                "${'a\\rb\\r\\nc'?matches('$', 'm')?size}|${'a\\x2028b'?matches('^.', 'm')?size}|"
                "${'xa'?matches(r'\\Aa')?size}|${'ab'?matches(r'\\Ga')?size}|${'aab'?matches(r'\\Ga')?size}|"
                "${'a\\n'?matches('a$')?c}|${'a\\n'?matches('a$\\n')?c}|${'a b'?replace(r'\\b', '|', 'r')}|"
                "${'é b'?replace(r'\\b', '|', 'r')}|${'ab'?replace(r'\\B', '|', 'r')}"),
    ("syntax", b(r'"a.b"?matches(r"a\Q.\Eb")', r'"axb"?matches(r"a\Q.\Eb")', r'"a.*"?matches(r"a\Q.*")',
                 r'"aaa"?matches("a*+a")', r'"aaa"?matches("(?>a*)a")', r'"aaab"?matches("a++b")',
                 r'"abab"?matches(r"(ab)\1")', r'"abab"?matches(r"(?<x>ab)\k<x>")', r'"A"?matches(r"\u0041")',
                 r'"A"?matches(r"\x41")', r'"A"?matches(r"\x{41}")', r'"A"?matches(r"\0101")',
                 r'"A"?matches(r"\101")', "\"\u001b\"?matches(r\"\\e\")", "\"\u0007\"?matches(r\"\\a\")",
                 r'"\t"?matches(r"\h")', "\"\u000b\"?matches(r\"\\v\")", "\"\u000a\"?matches(r\"\\v\")",
                 r'"a\r\nb"?matches(r"a\Rb")', r'"a\nb"?matches(r"a\Rb")', r'"b"?matches("[a-z&&[^aeiou]]")',
                 r'"e"?matches("[a-z&&[^aeiou]]")', r'"y"?matches("[a-c[x-z]]")', r'"-"?matches("[a-]")',
                 r'"]"?matches("[]a]")', r'"["?matches(r"[\[]")', r'"ab"?matches("a(?=b)b")',
                 r'"ab"?matches("(?<=a)b|ab")', r'"aa"?matches("a{2}")', r'"aaa"?matches("a{2,}?")',
                 "\"\u0001\"?matches(r\"\\cA\")")),
    # The matches of ?matches as a sequence/collection, and the groups.
    ("find-all", M + "<#assign s = 'Code without test coverage\\nis considered to be BROKEN'>"
     "<@m s 'c[a-z]*'/>|<@m s 'c[a-z]*' 'i'/>|<@m s '[a-z]+$' 'm'/>|<@m s '[a-z]+$' 'mi'/>|<@m s '[a-z]+$' 'i'/>|"
     "<@m s r'(c[a-z]*+).([a-z]++)' 'is'/>|<@m 'aaa' ''/>|<@m 'abc' 'x*'/>|<@m 'aaa' 'a*?'/>|<@m 'aaa' 'aa'/>"),
    ("find-groups", "<#list 'a1b2c'?matches(r'([a-z])(\\d)?') as m>${m}:<#list m?groups as g>${g!'null'};</#list> </#list>|"
     "<#assign e = 'x12'?matches(r'x(\\d)(\\d)')>${e?c} ${e?size} ${e?groups?size} ${e?groups?join(',')} "
     "${e[0]} ${e[0]?groups?join(',')}|<#assign n = 'b'?matches('(a)?b')>[${n?groups[1]}] ${n?groups?size} "
     "<#list n as m>[${m?groups[1]!'null'}]</#list>|<#assign f = 'x12'?matches(r'y(\\d)')>${f?c} ${f?groups?size} "
     "${f?size}|${'123'?matches(r'(\\d+?)')?groups?join(',')}|<#list '123'?matches(r'(\\d+?)') as m>${m}</#list>|"
     "${'ab'?matches('(?<first>a)(b)')?groups?join(',')}"),
    ("matches-as-values", "<#assign r = 'L1\\nL2'?matches('.+')>${r?size} ${r[1]} ${r?join('/')} "
     "<#list r as m>${m?is_string?c}${m?is_sequence?c}${m?length}</#list> ${r?is_boolean?c} ${r?is_sequence?c} "
     "${r?is_collection?c} ${r?is_enumerable?c} ${r?is_string?c} ${r?has_content?c} ${''?matches('x')?has_content?c} "
     "${r?first} ${r?last} ${r?reverse?join(',')} ${r?seq_contains('L2')?c}<#if r> then</#if>"
     "<#if 'a'?matches('b')><#else> else</#if> ${(r && true)?c} ${('x'?matches('x') == true)?c}"),
    ("matches-coercion", "<#setting boolean_format='True,False'><#setting number_format='0.#'>"
     + b("false?matches('[eslaF]+')", "1232?matches('[1-3]+')", "1.5?matches(r'1\\.5')",
         "'x'?matches('x', 'i')")),
    # ?replace with and without the r flag.
    ("replace", "<#setting boolean_format='True,False'>${'foobar'?replace('fo+', 'X')}|${'foobar'?replace('fo+', 'X', 'r')}|"
     "${'foobarfOo'?replace('fo+', 'X', 'ri')}|${'foobarfOo'?replace('fo+', 'X', 'rif')}|"
     "${'FoobarfOO'?replace('foo', 'X', 'i')}|${'FoobarfOO'?replace('foo', 'X', 'if')}|"
     "${'a.b.c'?replace('.', '-')}|${'a.b.c'?replace('.', '-', 'r')}|${'a.b.c'?replace('.', '-', 'rf')}|"
     "${'abc'?replace('', '-', 'r')}|${'abc'?replace('', '-')}|${'abc'?replace('x*', '-', 'r')}|"
     "${'abc'?replace('b*', '-', 'r')}|${'a\\nb'?replace('^', '>', 'rm')}|${'a\\nb\\n'?replace('$', '<', 'rm')}|"
     "${'ÄäA'?replace('ä', 'x', 'ri')}|${'ÄäA'?replace('ä', 'x', 'i')}|${false?replace('[abc]', 'A', 'r')}|"
     "${1232?replace('2', 'z', 'r')}|${'aaa'?replace('a*+', 'X', 'r')}"),
    ("replace-replacement-syntax", "${'john smith'?replace(r'(\\w+) (\\w+)', '$2, $1', 'r')}|"
     "${'ab'?replace('(a)(b)', '$0$0', 'r')}|${'ab'?replace('(a)(b)', r'\\$1', 'r')}|"
     "${'ab'?replace('(a)(b)', r'\\\\$1', 'r')}|${'ab'?replace('(?<x>a)', r'[${x}]', 'r')}|"
     "${'ab'?replace('(a)', '$10', 'r')}|${'abcdefghijk'?replace('(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)(k)', '$11-$10-$1', 'r')}|"
     "${'ab'?replace('a', '$', 'f')}|${'ab'?replace('a', r'\\x', 'r')}"),
    ("replace-supplementary", "${'a\U0001F600b'?replace('.', '[$0]', 'r')}|"
     # (Not "\U0001F600"?replace('', '-', 'r'): Java finds the empty match between the two UTF-16 halves of the
     # character and renders lone surrogates, which a Rust String cannot hold.)
     "${'x\U0001F600y'?keep_after('.', 'r')}|${'x\U0001F600y\U0001F600'?keep_before_last('\U0001F600', 'r')}|"
     "${'\U0001F600\U0001F600'?keep_after_last('.', 'r')}"),
    # ?split with and without the r flag (Pattern.split: trailing empty strings removed, no leading empty string for a
    # zero-width match at the start).
    ("split", L + "<#setting boolean_format='True,False'><@l 'fooXbarxbaaz'?split('X', 'r')/>|<@l 'fooXbarxbaaz'?split('X', 'ri')/>|"
     "<@l 'fooXXbarxxbaaz'?split('X+', 'i')/>|<@l 'fooXXbarxxbaaz'?split('X+', 'ri')/>|<@l 'a,b,,'?split(',', 'r')/>|"
     "<@l 'a,b,,'?split(',')/>|<@l ',a'?split(',', 'r')/>|<@l 'abc'?split('', 'r')/>|<@l 'abc'?split('')/>|"
     "<@l ''?split(',', 'r')/>|<@l ','?split(',', 'r')/>|<@l ',,'?split(',', 'r')/>|<@l 'a'?split('x', 'r')/>|"
     "<@l 'a1b22c'?split(r'\\d', 'r')/>|<@l 'a b  c'?split(' +', 'r')/>|<@l 'aXb'?split('x', 'rf')/>|"
     "<@l false?split('[ae]', 'r')/>|<@l 'a\\nb'?split('$', 'rm')/>|<@l 'a\\nb'?split('^', 'rm')/>|"
     "<@l 'a,b'?split(',', 'm')/>|<@l 'x'?split('(?=x)', 'r')/>|${'a,b'?split(',', 'r')?size}"),
    # ?keep_* with the r flag.
    ("keep", "${'FOObaar'?keep_before(r'([a-z])\\1', 'r')}|${'FOObaar'?keep_before(r'([a-z])\\1', 'ri')}|"
     "${'foo : bar'?keep_after(r'\\s*:\\s*', 'r')}|${'fo.o'?keep_before('.', 'r')}|${'fo.o'?keep_after('.', 'r')}|"
     "${'foobar'?keep_before('', 'r')}|${'foobar'?keep_after('', 'r')}|${'1a2b3'?keep_before_last('[ab]', 'r')}|"
     "${'aaabbxbabe'?keep_before_last('[ab]{3}', 'r')}|${'aaabbxbabe'?keep_after_last('[ab]{3}', 'r')}|"
     "${'xxxaaayyy'?keep_before_last('a+', 'r')}|${'xxxaaayyy'?keep_after_last('a+', 'r')}|"
     "${'foobar'?keep_before_last('', 'r')}|${'foobar'?keep_after_last('', 'r')}|${'aaa'?keep_before_last('aa', 'r')}|"
     "${'aaa'?keep_after_last('aa', 'r')}|${'ab'?keep_before_last('^', 'r')}|"
     "${'a\\nb'?keep_after_last('^', 'rm')}|${'ab'?keep_before('x', 'r')}|${'ab'?keep_after('x', 'r')}|"
     "${'aBc'?keep_after('b', 'i')}|${'aBc'?keep_after('b', 'ir')}|${'a.b'?keep_after('.', 'rs')}|"
     "${'a b'?keep_after(' b # x', 'rc')}|${'abcabc'?keep_after_last('(?<=a)b', 'r')}|"
     "${'abcabc'?keep_before_last('b(?=c)', 'r')}"),
    ("ensure-starts-with", "${'bacdef'?ensure_starts_with('[ab]{2}', 'ab')}|${'cacdef'?ensure_starts_with('[ab]{2}', 'ab')}|"
     "${'ABcdef'?ensure_starts_with('ab', 'ab!')}|${'ABcdef'?ensure_starts_with('ab', 'ab!', 'i')}|"
     "${'ABcdef'?ensure_starts_with('.b', 'ab', 'i')}|${'ABcdef'?ensure_starts_with('.b', 'ab', 'ri')}|"
     "${'example.com'?ensure_starts_with('[a-z]+://', 'http://')}|"
     "${'HTTP://x'?ensure_starts_with('[a-z]+://', 'http://', 'ir')}|${'xab'?ensure_starts_with('ab', '!')}|"
     "${'x'?ensure_starts_with('', '!')}|${'x'?ensure_starts_with('$', '!')}|${'ab'?ensure_starts_with('a', '!', '')}|"
     "${'ab'?ensure_starts_with('.', '!', 'f')}|${'.b'?ensure_starts_with('.', '!', 'if')}"),
    # Errors.
    ("err-keep-before-m-flag", "${'x'?keep_before('x', 'm')}"),
    ("err-keep-after-s-flag", "${'x'?keep_after('x', 's')}"),
    ("err-keep-after-last-c-flag", "${'x'?keep_after_last('x', 'c')}"),
    ("err-keep-before-last-flags-order", "${'x'?keep_before_last('x', 'csm')}"),
    ("err-ensure-starts-with-m-flag", "${'x'?ensure_starts_with('x', 'y', 'm')}"),
    ("err-ensure-starts-with-arg-count", "${'x'?ensure_starts_with('x', 'x', 'x', 'x')}"),
    ("lenient-replace-split-flags", "${'aXa'?replace('x', '-', 'mic')}|${'aXa'?split('x', 'smi')?join(',')}"),
    ("err-matches-no-args", "${'x'?matches()}"),
    ("err-matches-three-args", "${'x'?matches('x', '', '')}"),
    ("matches-number-arg", "${'1'?matches(1)?c}"),
    ("err-matches-print", "${'x'?matches('x')}"),
    ("err-matches-null-target", "${nothing?matches('x')}"),
    ("err-groups-of-string", "${'x'?groups}"),
    ("err-groups-of-null", "${nothing?groups}"),
    ("err-groups-of-failed-match", "${'x'?matches('(y)')?groups[1]}"),
    ("err-groups-of-failed-match-0", "${'x'?matches('y')?groups[0]}"),
    ("err-match-index", "${'x'?matches('x')[1]}"),
    ("err-malformed-unclosed-group", "${'x'?matches('(x')?c}"),
    ("err-malformed-unmatched-paren", "${'x'?matches('x)')?c}"),
    ("err-malformed-dangling", "${'x'?matches('*x')?c}"),
    ("err-malformed-class", "${'x'?replace('[x', '', 'r')}"),
    ("err-malformed-escape", "${'x'?split(r'\\', 'r')?size}"),
    ("err-malformed-bad-escape", "${'x'?matches(r'\\y')?c}"),
    ("err-malformed-backref-name", "${'x'?matches(r'\\k<n>')?c}"),
    ("err-malformed-keep", "${'x'?keep_after('(', 'r')}"),
    ("err-malformed-brace", "${'{'?matches('{')?c}"),
    ("err-malformed-brace-after", "${'a{'?matches('a{')?c}"),
    ("err-malformed-brace-no-min", "${'x'?matches('x{,2}')?c}"),
    ("err-keep-after-last-empty-match-at-end", "${'ab'?keep_after_last('$', 'r')}"),
    ("keep-before-last-empty-match-at-end", "${'ab'?keep_before_last('$', 'r')}|${'ab'?keep_before_last('x*', 'r')}"),
    ("err-replace-no-group", "${'ab'?replace('a', '$2', 'r')}"),
    ("err-replace-trailing-backslash", "${'ab'?replace('a', r'\\', 'r')}"),
    ("err-replace-bad-group-name", "${'ab'?replace('a', r'${n}', 'r')}"),
    ("err-replace-dollar-alone", "${'ab'?replace('a', '$', 'r')}"),
    ("err-replace-arg-count", "${'ab'?replace('a')}"),
    # ?lower_abc/?upper_abc, the rest of string-builtins3.
    ("abc", "${1?lower_abc} ${27?upper_abc} ${100?lower_abc} ${1.0?lower_abc} ${3?float?upper_abc}"),
    ("err-abc-zero", "${0?lower_abc}"),
    ("err-abc-negative", "${(-1)?upper_abc}"),
    ("err-abc-fraction", "${1.00001?lower_abc}"),
    ("err-abc-double-fraction", "${1.5?double?upper_abc}"),
    ("err-abc-too-big", "${2147483648?lower_abc}"),
    ("err-abc-long-too-big", "${2147483648?long?lower_abc}"),
    ("err-split-arg-count", "${'ab'?split('a', 'r', 'x')}"),
]


def main():
    cases = [{"name": n, "template": "t.ftl", "source": s} for n, s in CASES]
    names = [c["name"] for c in cases]
    assert len(set(names)) == len(names)
    path = ROOT / "tests/render/regexps.json"
    path.write_text(json.dumps(cases, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(cases)} cases -> {path.relative_to(ROOT)}")


main()
