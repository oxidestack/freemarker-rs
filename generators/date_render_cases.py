#!/usr/bin/env python3
"""Writes tests/render/dates.json: render cases for the date/time features a Keycloak theme template can reach under
Keycloak's configuration (the JVM's en_US locale and GMT time zone, no date formats set): date values made from strings
(?date/?time/?datetime with a pattern, .xs or .iso) or numbers (?number_to_*), .now, interpolation with the
date_format/time_format/datetime_format settings, ?string with DateFormat styles, SimpleDateFormat patterns and the
iso/xs formats, the ?iso_* built-ins, the time_zone setting with fixed offsets and IANA zones (DST), comparisons and
sorting, and the errors of each. generators/record_render.py records what FreeMarker 2.3.32 renders.

Run from the repository root: python3 generators/date_render_cases.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent

# A fixed instant (2002-11-15T14:54:13.023Z) and one in northern summer, made the way a template can make them.
D = "<#assign d = '2002-11-15T14:54:13.023Z'?datetime.xs><#assign s = '2021-07-04T23:05:09Z'?datetime.xs>"

CASES = [
    # Interpolation with the default (medium) styles, in GMT.
    ("interp-datetime", D + "${d}|${s}"),
    ("interp-date-time", D + "${d?date}|${d?time}|${s?date}|${s?time}"),
    ("interp-in-ftl-escaping", D + "<#setting datetime_format=\"'<'yyyy'&'\">${d}"),
    ("concat", D + "${'at ' + d + '.'}|${d?date + ''}"),
    # DateFormat styles.
    ("styles-datetime", D + "<#list ['short', 'medium', 'long', 'full'] as a><#list ['short', 'medium', 'long', 'full'] as b>"
     "${a}_${b}=${d?string[a + '_' + b]}\n</#list></#list>"),
    ("styles-single", D + "${d?string.short}|${d?string.medium}|${d?string.long}|${d?string.full}"),
    ("styles-date", D + "${d?date?string.short}|${d?date?string.medium}|${d?date?string.long}|${d?date?string.full}"),
    ("styles-time", D + "${d?time?string.short}|${d?time?string.medium}|${d?time?string.long}|${d?time?string.full}"),
    ("styles-empty-and-underscores", D + "[${d?string['']}] [${d?string['short__long']}] [${d?date?string['long_short']}]"),
    # SimpleDateFormat patterns.
    ("patterns", D + "${d?string('yyyy-MM-dd HH:mm:ss.SSS')}|${d?string('EEE, d MMM yyyy HH:mm:ss Z')}|"
     "${d?string(\"h:mm a, EEEE, MMMM d, ''yy\")}|${d?string('G yyyyy.MMMMM.dd GGG hh:mm aaa')}|"
     "${d?string('K:mm a, z')}|${d?string('zzzz XXX X Z')}|${d?string('D w W F E u k H')}"),
    ("patterns-literal-quotes", D + "${d?string(\"'Today is' EEEE 'o''clock'\")}"),
    ("pattern-bracket-and-call", D + "${d?string['dd/MM/yyyy']}=${d?string('dd/MM/yyyy')}"),
    # The date format settings.
    ("settings-patterns", D + "<#setting date_format='dd.MM.yyyy'><#setting time_format='HH:mm'>"
     "<#setting datetime_format='dd.MM.yyyy HH:mm:ss'>${d}|${d?date}|${d?time}"),
    ("settings-styles", D + "<#setting date_format='long'><#setting time_format='short'>"
     "<#setting datetime_format='full_short'>${d}|${d?date}|${d?time}"),
    ("settings-iso-xs", D + "<#setting datetime_format='iso'><#setting date_format='xs'><#setting time_format='iso m'>"
     "${d}|${d?date}|${d?time}"),
    ("string-default-is-captured", D + "<#setting datetime_format='yyyy'><#assign x = d?string>"
     "<#setting datetime_format='MM'>${x}|${d?string}"),
    # ISO and XML Schema formats.
    ("iso-formats", D + "<#list ['iso', 'iso_nz', 'iso_fz', 'iso_u', 'iso_s', 'iso_m', 'iso_h', 'iso_ms', 'iso_s_u', "
     "'xs', 'xs_nz', 'xs_fz', 'xs_u', 'xs_ms', 'xs_s'] as f>${f}=${d?string[f]}|${d?date?string[f]}|${d?time?string[f]}\n</#list>"),
    ("iso-builtins", D + "${d?iso_utc}|${d?iso_utc_ms}|${d?iso_utc_m}|${d?iso_utc_h}|${d?iso_utc_nz}|${d?iso_utc_fz}|"
     "${d?iso_local}|${d?iso_local_ms_nz}|${d?date?iso_utc}|${d?time?iso_local}"),
    ("iso-builtins-camel-case", "<#assign d = '2002-11-15T14:54:13.023Z'?datetime.xs>${d?isoUtcMsNZ}|${d?isoUtcFZ}|"
     "${d?isoLocalHNZ}|${d?isoMNZ('UTC')}|${d?isoMs('GMT+02')}"),
    ("iso-zone-arg", D + "${d?iso('UTC')}|${d?iso_ms('Europe/Berlin')}|${d?iso_m('GMT+05:30')}|${d?iso_h_nz('America/New_York')}"
     "|${s?iso('America/New_York')}|${s?time?iso('Asia/Tokyo')}"),
    # Time zones.
    ("time-zones", D + "<#list ['GMT', 'UTC', 'GMT+01', 'GMT-05:30', 'Europe/Berlin', 'America/New_York', "
     "'Asia/Kolkata', 'JVM default', 'default', 'No/Such'] as z><#setting time_zone=z>"
     "${z}: ${d} ${d?string('z Z XXX')} ${s?iso_local} ${s?string('zzzz')}\n</#list>"),
    ("dst-transition", "<#setting time_zone='America/New_York'>"
     "${'2021-03-14T06:59:59Z'?datetime.xs?iso_local} ${'2021-03-14T07:00:00Z'?datetime.xs?iso_local} "
     "${'2021-03-14 02:30'?datetime('yyyy-MM-dd HH:mm')?iso_local} ${'2021-11-07 01:30'?datetime('yyyy-MM-dd HH:mm')?iso_utc}"),
    # Parsing.
    ("parse-patterns", "${'2010-05-15 22:38:05:23 +0200'?datetime('yyyy-MM-dd HH:mm:ss:S Z')?iso_utc_ms}|"
     "${'10/30/1998 GMT+04:00'?date('MM/dd/yyyy z')?iso_utc}|${'19:30'?time('HH:mm')?iso_utc}|"
     "${'Fri, 15 Nov 2002 14:54:13 GMT'?datetime('EEE, dd MMM yyyy HH:mm:ss z')?long}"),
    ("parse-default-formats", "${'Nov 15, 2002'?date?iso_utc}|${'2:54:13\u202fPM'?time?iso_utc}|"
     "<#setting datetime_format='yyyy-MM-dd HH:mm'>${'2002-11-15 14:54'?datetime?iso_utc}"),
    ("parse-iso-xs", "${'2002-11-15'?date.iso?iso_utc}|${'20021115'?date.iso?iso_utc}|${'14:54:13.5Z'?time.xs?iso_utc_ms}|"
     "${'2002-11-15T14:54:13+02:00'?datetime.xs?iso_utc}|${'2002-11-15T14'?datetime.iso?iso_utc}|"
     "${'2002-11-15T24:00:00'?datetime.xs?iso_utc}|${'-0001-01-01'?date.xs?iso_utc}"),
    ("parse-call-forms", "${'2002-11-15'?date('yyyy-MM-dd')?iso_utc}|${'2002-11-15'?date['yyyy-MM-dd']?iso_utc}|"
     "${'2002-11-15'?date.xs?iso_utc}|${'2002-11-15'?date('xs')?iso_utc}|${'Nov 15, 2002'?date()?is_date_only?c}"),
    ("err-parse-no-arg-call", "${'2002-11-15'?date()?is_date_only?c}"),
    # Types and conversions.
    ("type-builtins", D + "${d?is_datetime?c} ${d?date?is_date_only?c} ${d?time?is_time?c} ${d?is_unknown_date_like?c} "
     "${d?is_date?c} ${d?is_date_like?c} ${d?date_if_unknown?is_datetime?c} ${.now?is_datetime?c} ${'x'?is_date?c}"),
    ("number-to-date", "${1305575275540?number_to_datetime?iso_utc_ms}|${1305575275540?number_to_date?iso_utc}|"
     "${1305575275540?number_to_time?iso_utc_ms}|${0?number_to_datetime}|${(-1)?number_to_datetime?iso_utc_ms}|"
     "${1.5?number_to_datetime?long}|${2.5?number_to_datetime?long}"),
    ("long-of-date", D + "${d?long}|${d?date?long}|${d?long?c}"),
    ("compare-and-sort", D + "${(d < s)?c} ${(d == d?datetime)?c} ${(d?date == d?date)?c} "
     "<#list [s, d, '1999-01-01T00:00:00Z'?datetime.xs]?sort as x>${x?iso_utc} </#list>"
     "<#list [{'w': s}, {'w': d}]?sort_by('w') as x>${x.w?iso_utc} </#list>"
     "${[d, s]?seq_contains(s)?c} ${[d, s]?seq_index_of(s)}"),
    ("date-of-date", D + "${d?datetime?iso_utc}|${d?date?date?iso_utc}|${d?time?time?iso_utc}"),
    ("join-and-string-builtins", D + "<#setting datetime_format='yyyy'>${[d, s]?join(', ')}|${d?string?length}|"
     "${'x' + d?date?string('MM')}"),
    # upstream's dateformat-java.ftl in en_US (Keycloak's locale), with its date-time made from a string.
    ("dateformat-java-en", D + "<#setting time_zone='GMT'><#setting datetime_format=''>${d}\n${d?string}\n"
     "${d?string['']}\n${d?date?string['']}\n${d?time?string['']}\n"
     "<#setting datetime_format='EEE, dd MMM yyyyy HH:mm:ss z'>${d}\n${d?string['EEE, dd MMM yyyy HH:mm:ss z']}\n"
     "${d?string.yyyy}\n<#setting datetime_format='yyyy'><#assign x = d?string><#setting datetime_format='MM'>${x}"),
    ("camel-case-settings", D + "<#setting timeZone='GMT+03'><#setting dateFormat='yyyy'><#setting timeFormat='HH'>"
     "<#setting datetimeFormat='iso'>${d}|${d?date}|${d?time}"),
    ("sql-time-zone-setting", D + "<#setting sql_date_and_time_time_zone='GMT+05'>${d?iso_local}|${d?date?string.xs}|"
     "<#setting sql_date_and_time_time_zone='null'>${d?time?iso_local}"),
    # Errors.
    ("err-cannot-convert", D + "${d?date?time}"),
    ("err-cannot-convert-time", D + "${d?time?datetime}"),
    ("err-unparsable", "${'x'?date}"),
    ("err-unparsable-ascii-space-time", "${'2:54:13 PM'?time}"),
    ("err-unparsable-pattern", "${'2002-11-15'?datetime('yyyy-MM-dd HH:mm')}"),
    ("err-unparsable-xs", "${'2002-11-15 14:54'?datetime.xs}"),
    ("err-unparsable-iso", "${'2002-11-15X'?datetime.iso}"),
    ("err-iso-feb-30", "${'2002-02-30'?date.iso}"),
    ("err-xs-year-0", "${'0000-01-01'?date.xs}"),
    ("err-bad-pattern", D + "${d?string('qqq')}"),
    ("err-bad-pattern-parse", "${'2002'?date('qqq')}"),
    ("err-bad-setting", D + "<#setting date_format='qqq'>${d?date}"),
    ("err-bad-setting-string", D + "<#setting datetime_format='qqq'>${d?string}"),
    ("err-bad-setting-parse", "<#setting time_format='qqq'>${'x'?time}"),
    ("err-bad-iso-format", D + "${d?string.xs_q}"),
    ("err-iso-format-options", D + "<#list ['xs_fz_nz', 'xs_u_fu', 'xs_s_ms', 'xss', 'iso h', 'xs h', 'iso_n', 'iso_fz_fu'] as f>"
     "<#attempt>${d?string[f]}<#recover>${f}: ${.error?keep_before('\n')}\n</#attempt></#list>"),
    ("err-iso-no-such-zone", D + "${d?iso('no such zone')}"),
    ("err-iso-arg-type", D + "${d?iso(1)}"),
    ("err-iso-arg-count", D + "${d?iso()}"),
    ("err-iso-non-date", "${'x'?iso_utc}"),
    ("err-iso-null", "${nothing?iso_utc}"),
    ("err-number-to-date-overflow", "${9999991305575275540?number_to_datetime}"),
    ("err-number-to-date-non-number", "${'x'?number_to_date}"),
    ("err-date-null", "${nothing?date}"),
    ("err-date-of-list", "${[1]?date}"),
    ("err-string-arg-count", D + "${d?string('a', 'b')}"),
    ("err-date-arg-count", "${'x'?date('a', 'b')}"),
    ("err-compare-types", D + "${(d == d?date)?c}"),
    ("err-seq-index-of-types", D + "${[d?date]?seq_index_of(d)}"),
    ("err-sort-mixed", D + "${[d, 1]?sort?size}"),
    ("err-plus-date", D + "${d + 1}"),
]


def main():
    cases = [{"name": n, "template": "t.ftl", "source": s} for n, s in CASES]
    path = ROOT / "tests/render/dates.json"
    path.write_text(json.dumps(cases, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(cases)} cases -> {path.relative_to(ROOT)}")


main()
