#!/usr/bin/env python3
"""Writes tests/render/locales.json: render cases for the `locale` setting and URL escaping.

- Number formats in every locale Keycloak 26.5.3 ships theme messages for (themes/.../theme.properties `locales`,
  under the names Keycloak and templates use them), plus the template suite's locales: the `number_format` default
  ("number"), `currency`, `percent`, Java patterns, scientific notation, ExtendedDecimalFormatParser's parameters,
  `#{...}`, NaN and infinities, `.locale` and `.lang`, `?upper_case`/`?lower_case`.
- Number format errors (malformed patterns, unknown parameters).
- The `currencyCode` parameter in every one of those locales, and unknown codes.
- Date formats in every one of those locales (styles, text fields, zone names, parsing back), and in locales this port
  has no date data for (numeric fields only work; text fields and styles are a known gap).
- `?url`/`?url_path` with `url_escaping_charset`, `output_encoding` and explicit charsets, and their errors.
- upstream's number-format.ftl with its assertions turned into output (the case can't pass on Keycloak's JDK 21:
  see tests/templatesuite_render.rs OUT_OF_SCOPE).

generators/record_render.py records what FreeMarker 2.3.32 renders in Keycloak's JVM.
Run from the repository root: python3 generators/locale_render_cases.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent

# themes/src/main/resources-community/theme/base/{login,account,email,admin}/theme.properties `locales`, plus the
# underscore forms, and the template suite's own locales.
KEYCLOAK_LOCALES = ["ar", "az", "ca", "cs", "da", "de", "el", "en", "es", "eu", "fa", "fr", "fi", "hr", "hu", "it",
                    "ja", "ka", "kk", "ko", "ky", "lt", "lv", "nl", "no", "pl", "pt", "pt-BR", "ro", "ru", "sk", "sl",
                    "sv", "th", "tr", "uk", "zh-CN", "zh-TW", "pt_BR", "zh_CN", "zh_TW"]
SUITE_LOCALES = ["en_US", "en_AU", "fr_FR", "de_DE", "es_ES", "tr_TR", "hu_HU", "de_CH", "ar_SA", "nb_NO"]

NUMBERS = """<#setting locale="{loc}">
${{.locale}} ${{.lang}}
${{1234567}} ${{-1234567.891}} ${{0.5}} ${{n}} ${{d}} ${{l}} ${{big}} ${{1234567.8915}}
${{(-1234567.891)?string.currency}} ${{0.256?string.percent}} ${{(-0.256)?string.percent}} ${{12?string.number}}
${{1234567.891?string("#,##0.00")}} ${{(-1234.5)?string("0.###E0")}} ${{0.000123?string("##0.##E0")}}
${{2.5?string("0;;roundingMode=halfUp")}} ${{(-1234.5)?string(",##0.0;; decimalSeparator='|' groupingSeparator=_")}}
${{1234.5?string("0.0#;; multiplier=100, minusSign='~'")}} ${{(-1)?string("0;; minusSign='~'")}}
#{{1234.5678; m2M3}} #{{-0.5}} #{{d}}
${{"NaN"?number}} ${{"INF"?number}} ${{"-INF"?number}} ${{"NaN"?number?c}} ${{1234567.891?c}}
<#setting number_format="0.00">${{-1234.5}} <#setting number_format=",##0.##">${{1234567.891}}
<#setting number_format="percent">${{0.5}} <#setting number_format="currency">${{1.5}} <#setting number_format="c">${{1234.5}}
${{"title i I \\x0130 \\x0131"?upper_case}} ${{"TITLE I I\\x0307 \\x0130 J\\x0301"?lower_case}} ${{"i"?c_upper_case}}
"""

CASES = []


def case(name, source, model=None, settings=None):
    c = {"name": name, "template": "t.ftl", "source": source}
    if model is not None:
        c["model"] = model
    if settings is not None:
        c["settings"] = settings
    CASES.append(c)


MODEL = {"n": 1234567, "d": -9876.54321, "l": 9007199254740993, "big": 123456789012345678901234567890}
for loc in KEYCLOAK_LOCALES + SUITE_LOCALES:
    case("numbers-" + loc, NUMBERS.format(loc=loc), MODEL)

# Locale setting values as StringUtil.deduceLocale reads them.
case("locale-forms", "".join(
    '<#setting locale="%s">[${.locale}|${.lang}|${1234.5}]\n' % v
    for v in ["de", "de_DE", "de DE", "de,DE", "_DE", "de__POSIX", "DE_de", "\\\"de_AT\\\"", "es_ES_Traditional_WIN",
              "", "x", "iw_IL", "no_NO_NY"]))
case("locale-from-configuration", "${.locale} ${1234.5} ${.locale_object} ${.locale_object?is_string?c}",
     settings={"locale": "de_CH"})

# Number format errors.
for name, src in [
    ("err-bad-pattern-setting", '<#setting number_format="0.0.0">${1}'),
    ("err-bad-pattern-string", '${1?string("#,##0.0.0")}'),
    ("err-bad-pattern-string-key", '${1?string["0.0.0"]}'),
    ("err-unknown-parameter", '${1?string("0;; foo=1")}'),
    ("err-bad-rounding-mode", '${1?string("0;; roundingMode=near")}'),
    ("err-bad-multiplier", '${1?string("0;; multiplier=x")}'),
    ("err-two-char-separator", '${1?string("0;; decimalSeparator=ab")}'),
    ("err-missing-equals", '${1?string("0;; roundingMode")}'),
    ("err-unclosed-quote", '${1?string("0;; nan=\'x")}'),
    ("err-bad-pattern-default-string", '<#setting number_format="0.0.0">${1?string("0")}'),
    ("err-bad-pattern-join", '<#setting number_format="0.0.0">${[1, 2]?join(", ")}'),
    ("err-rounding-unnecessary", '${1.5?string("0;; roundingMode=unnecessary")}'),
]:
    case(name, src)
# The currencyCode parameter (Currency.getInstance, DecimalFormatSymbols.setCurrency): the code's symbol in the
# template's locale, the international symbol (\u00a4\u00a4), currencySymbol applied after it, and bad codes.
CURRENCY_CODES = """<#setting locale="{loc}">${{1234.565?string("\u00a4#,##0.00;; currencyCode=EUR")}} \
${{(-1234.5)?string("\u00a4\u00a4 #,##0.00;; currencyCode=JPY")}} ${{0.5?string("#,##0.00 \u00a4;; currencyCode=USD")}} \
${{1?string("\u00a40;; currencyCode=CHF")}} ${{1?string("\u00a40;; currencyCode=GBP")}} ${{1?string("\u00a40;; currencyCode=CAD")}} \
${{1?string("\u00a40;; currencyCode=XXX")}} ${{1?string("\u00a40;; currencyCode=BRL")}} ${{1?string("\u00a40;; currencyCode=CNY")}} \
${{1?string("\u00a40;; currencyCode=RUB, currencySymbol=R")}} ${{1?string("\u00a4\u00a40 \u00a4;; currencySymbol=R currencyCode=BHD")}} \
<#setting number_format="\u00a4 #,##0.##;; currencyCode=KRW">${{1234.5}}
"""
for loc in KEYCLOAK_LOCALES + SUITE_LOCALES:
    case("currency-code-" + loc, CURRENCY_CODES.format(loc=loc))
case("err-unknown-currency-code", '${1?string("0;; currencyCode=EURO")}')
case("err-lower-case-currency-code", '${1?string("0;; currencyCode=eur")}')
case("err-currency-code-setting", '<#setting number_format="0;; currencyCode=ABC">${1}')
case("integer-is-a-pattern", '${12?string("integer")} <#setting number_format="integer">${3}')

# Dates in every locale: the DateFormat styles, every text field (months standing alone in LLLL), zone names in winter
# and summer, the locale's digits and week data, and texts parsed back.
DATES = """<#setting locale="{loc}"><#setting time_zone="Europe/Paris"><#assign d = '2026-01-15T13:05:09.123Z'?datetime.xs>\
<#assign s = '2026-07-04T06:05:09Z'?datetime.xs><#assign b = '-0001-12-31T00:00:00Z'?datetime.xs>
${{d}}|${{s}}|${{d?string.short}}|${{d?string.long}}|${{d?string.full}}|${{s?string.short_full}}|${{s?string.long_medium}}
${{d?date}}|${{d?date?string.short}}|${{d?date?string.long}}|${{d?date?string.full}}
${{d?time}}|${{s?time?string.short}}|${{s?time?string.long}}|${{s?time?string.full}}
<#list [d, s, b] as x>${{x?string("G GGGG yyyy|M MMM MMMM|L LLL LLLL|EEE EEEE|d hh HH a|D w W F Y u|z zzzz Z")}}
</#list><#list 1..12 as m><#assign x = ("2026-" + (m?string("00")) + "-03")?date("yyyy-MM-dd")>\
${{x?string("LLLL LLL|d MMMM|d MMM|EEEE EEE")}};</#list>
<#assign t = d?string("EEEE, d MMMM yyyy G HH:mm")>${{t?datetime("EEEE, d MMMM yyyy G HH:mm")?iso_utc}} \
<#assign t = s?string("d MMM yyyy h:mm a")>${{t?datetime("d MMM yyyy h:mm a")?iso_utc}} \
<#assign t = s?string("LLLL yyyy")>${{t?date("LLLL yyyy")?iso_utc}} ${{d?string.full?datetime.full?iso_utc}}
"""
for loc in KEYCLOAK_LOCALES + SUITE_LOCALES:
    case("dates-" + loc, DATES.format(loc=loc))

# upstream's dateformat-java.ftl in hu_HU (the rest of that case can't pass on Keycloak's JDK 21: CLDR 42 puts U+202F
# before AM/PM where upstream's expected file has Java 8's space).
case("dateformat-java-hu", '<#setting time_zone="GMT"><#setting locale="hu_hu"><#setting datetime_format="long_long">'
     '${"2002-11-15T14:54:13Z"?datetime.xs} ${"2002-11-15T14:54:13Z"?datetime.xs?string.full_full}')

# Dates in a locale without date data in this port (Hebrew; th_TH, whose JDK calendar is Buddhist): numeric fields are
# locale-neutral; text fields and styles are not supported.
case("dates-numeric-in-he", '<#setting locale="he_IL">${"2020-01-02 13:04"?datetime("yyyy-MM-dd HH:mm")?string("dd.MM.yyyy HH:mm")}')
case("dates-text-in-he", '<#setting locale="he_IL">${"2020-01-02"?date("yyyy-MM-dd")?string("d MMMM yyyy")}')
case("dates-style-in-th-TH", '<#setting locale="th_TH">${"2020-01-02"?date("yyyy-MM-dd")?string.medium}')
case("dates-style-in-th", '<#setting locale="th">${"2020-01-02"?date("yyyy-MM-dd")?string.medium}')
case("dates-numeric-in-de", '<#setting locale="de_DE">${"2020-01-02 13:04"?datetime("yyyy-MM-dd HH:mm")?string("dd.MM.yyyy HH:mm")}')
case("dates-text-in-de", '<#setting locale="de_DE">${"2020-01-02"?date("yyyy-MM-dd")?string("d MMMM yyyy")}')
case("dates-style-in-de", '<#setting locale="de_DE">${"2020-01-02"?date("yyyy-MM-dd")?string.medium}')
case("dates-numeric-in-ar", '<#setting locale="ar">${"2020-01-02"?date("yyyy-MM-dd")?string("yyyy")}')
case("dates-text-in-fr", '<#setting locale="fr_FR">${"2020-01-02"?date("yyyy-MM-dd")?string("EEEE d MMMM yyyy")}')

# Case conversion in Turkish, Azeri and Lithuanian.
case("case-conversion", "".join(
    '<#setting locale="%s">[${"istanbul I\\x0130 \\x0131i"?upper_case}|${"ISTANBUL I\\x0307 I\\x0130 \\x0131i"?lower_case}'
    '|${"\\x0130I"?c_lower_case}|${"i\\x0307 j\\x0307"?upper_case}|${"I\\x0300 J\\x0301 \\x012E\\x0303 \\x00CC\\x00CD\\x0128 I"?lower_case}]\n' % l
    for l in ["en", "tr", "tr_TR", "az", "lt", "lt_LT", "de"]))

# URL escaping.
case("url-no-charset", "${'a b'?url}")
case("url-safe-without-charset", "${'abc'?url} ${'a/b'?url_path}")
case("url-explicit-charsets", "".join(
    "${s?url('%s')}\n${s?url_path('%s')}\n" % (c, c)
    for c in ["UTF-8", "utf-8", "ISO-8859-1", "iso-8859-1", "latin1", "US-ASCII", "UTF-16", "UTF-16BE", "UTF-16LE",
              "UTF-32", "windows-1251", "Cp1252", "ISO-8859-2", "ISO-8859-15", "KOI8-R", "Shift_JIS", "GB18030"]),
     {"s": "a/báb?c/x;y=1 ~!*'()_-. ő€яあ\U0001F600"})
case("url-legacy-cjk-charsets", "${s?url('EUC-JP')}\n${s?url('Big5')}", {"s": "a/báb?c/x;y=1 ~!*'()_-. ő€яあ\U0001F600"})
case("url-setting", "<#setting url_escaping_charset='ISO-8859-1'>${.url_escaping_charset} ${'\\x00E1 \\x0151'?url} "
     "<#setting url_escaping_charset='UTF-8'>${'\\x00E1'?url} ${'\\x00E1'?url('UTF-16')}")
case("url-output-encoding", "<#setting output_encoding='ISO-8859-1'>${.output_encoding} ${.url_escaping_charset!'-'} "
     "${'\\x00E1'?url} <#setting url_escaping_charset='UTF-8'>${'\\x00E1'?url}")
case("url-configuration-charset", "${'\\x00E1 x'?url} ${.url_escaping_charset}", settings={"url_escaping_charset": "UTF-8"})
case("url-lazy", "<#assign u = '\\x00E1'?url><#setting url_escaping_charset='UTF-8'>${u} "
     "<#setting url_escaping_charset='ISO-8859-1'>${u}")
case("url-camel-case", "${'a/\\x00E1'?urlPath('UTF-8')}")
case("err-url-unknown-charset", "${'\\x00E1'?url('no-such-charset')}")
case("err-url-unknown-setting-charset", "<#setting url_escaping_charset='no-such-charset'>${'\\x00E1'?url}")
case("err-url-arg-count", "${'\\x00E1'?url('UTF-8', 'x')}")
case("err-url-path-arg-count", "${'\\x00E1'?url_path()}")
case("url-in-html", "<#ftl output_format='HTML'><#setting url_escaping_charset='UTF-8'>${'<a&>'?url}")

# upstream's number-format.ftl at incompatible_improvements 2.3.0, its assertions printing their operands.
NUMBER_FORMAT = (ROOT / "upstream/src/test/resources/freemarker/test/templatesuite/templates/number-format.ftl")
src = NUMBER_FORMAT.read_text(encoding="utf-8")
src = src[src.index("-->") + 4:]
case("upstream-number-format",
     "<#macro assertEquals expected actual>[${actual}|${expected}]\n</#macro>" + src,
     {"iciIntValue": 2003000, "int": 1, "double": 1.0, "double2": 1.000000000000001, "double3": 1e-16,
      "double4": -1e-16, "bigDecimal": 1, "bigDecimal2": 1e-16})

(ROOT / "tests/render/locales.json").write_text(json.dumps(CASES, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print(f"{len(CASES)} cases -> tests/render/locales.json")
