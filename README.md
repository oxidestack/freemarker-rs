# freemarker-rs

A port of Apache FreeMarker 2.3.32, faithful to its rendering output and error messages.

`upstream/` is the original source, pinned to tag `v2.3.32` (`b28f1f17`) and read-only. Its grammar is
`src/main/javacc/FTL.jj`; its template test suite, which this crate's tests read, is
`src/test/resources/freemarker/test/templatesuite/`. Built for keycloak-rs (an ADR there), which needs output
byte-identical to what Keycloak 26.5.3 renders: Keycloak themes are FreeMarker templates, users ship their own, and
only a real engine renders them as Keycloak does.

## Configuration ported

Keycloak's, not FreeMarker's newest defaults: `DefaultFreeMarkerProvider` builds a `new Configuration()` per template
(`incompatible_improvements` 2.3.0 and every other default), sets `HTMLOutputFormat` for names ending in `.ftl`, loads
through a `URLTemplateLoader` over the theme, and reads templates as UTF-8. Templates are looked up localized
(`localized_lookup` stays on): `login.ftl` is first sought as `login_en_US.ftl` and `login_en.ftl` in the JVM's en_US,
and an `#include`/`#import` after `#setting locale` seeks that locale's variations. A template can switch
`classic_compatible` on (`#setting classic_compatible=true` or `=2`): null and missing values then print and compare
as "", booleans print as "true"/"", non-booleans are conditions (non-empty is true), lists and hashes take nulls, a
scalar lists as one item, missing macro parameters stay unset, and template names are all root-based.

## Status

The parser and the engine that renders its tree are ported, first for every
construct Keycloak's own themes use; see "Engine" below.

`freemarker::parse(source, name, &ParserConfig::keycloak(name))` reads a template as `new Template(...)` does and
returns its element tree after FreeMarker's post-parse cleanup (white-space stripping, `#t`/`#lt`/`#rt`), or the
`ParseException` FreeMarker would throw, with its message, line and column:

- `src/jj.rs` is generated (`generators/gen_jj.py`): JavaCC 6.1.2, the version FreeMarker's build uses, run on
  `FTL.jj`; its token kinds, `tokenImage`, `jj_la1` masks and look-ahead scanners, checked against the compiled
  parser in `freemarker-2.3.32.jar` by reflection (`--check`).
- `src/lexer.rs` is the token manager: the rules of each lexical state, matched over UTF-16 code units as JavaCC
  matches them (longest match, the rule declared first on a tie), the `TOKEN_MGR_DECLS` actions and `TokenMgrError`s.
- `src/parser.rs` is the generated `FMParser`, production by production with its semantic actions and checks, keeping
  the `jj_la1` sites and look-aheads so an unexpected token lists the same expected tokens; `src/error.rs` renders
  `ParseException.getMessage()`; `src/cleanup.rs` is `postParseCleanup`.
- `src/builtins.rs` is generated (`generators/gen_builtins.py`) from the JAR: the built-in names with their parse-time
  category, the `#setting` names and the special variable names.

Tests compare with what the real 2.3.32 does, recorded with the reference harness and committed under
`tests/golden/`: `generators/record_parse.py` records whether each template parses and the exact message when it
doesn't (upstream's template suite under Keycloak's configuration and with an undefined output format, Keycloak
26.5.3's 112 theme templates copied under `tests/keycloak-themes/`, and the inline error vectors
`generators/parse_error_cases.py` writes to `tests/parse_errors.json`); `generators/record_tree.py` records the
element tree of every one that parses (classes, nesting, positions, text after white-space stripping).

## Engine

`Configuration::keycloak(loader).process(name, data_model)` is `cfg.getTemplate(name, "UTF-8")` followed by
`template.process(dataModel, out)` under Keycloak's configuration: the output, or the `TemplateException` FreeMarker
would throw, with its class and `getMessage()` (description, blamed expression with its source text, tips, and the
terse FTL stack trace).

- `src/model.rs`: the data model. `TemplateModel` has one facet per FreeMarker interface (scalar, number, boolean,
  date, sequence, collection, hash/hash-ex/hash-ex2, method, directive, node, markup output); a host exposes its beans
  by implementing the facets that apply, as `DefaultObjectWrapper` exposes Java beans (getters as hash keys, public
  methods as methods). `SimpleScalar`, `SimpleNumber`, `SimpleSequence`, `SimpleHash`, ... are FreeMarker's own.
- `src/beans.rs`: Java objects as `DefaultObjectWrapper`/`BeansWrapper` expose them at incompatible_improvements
  2.3.0. A host describes an object's class (getters and public methods with their Java parameter types, as `Bean`)
  and gets `StringModel`, `SimpleMethodModel` and `OverloadedMethodsModel` behaviour: arguments unwrapped to the
  parameter types as `BeansWrapper.tryUnwrapTo` does before 2.3.21, overloads and varargs chosen with the pre-2.3.21
  rules, results wrapped back (collections and arrays into `SimpleSequence`s, maps into `SimpleHash`es that also find
  `Character` keys, iterators into collections listable once), the wrapper's error messages, and overloaded
  constructors for `?new`. The adapters a host can build directly: `DefaultIterableAdapter`,
  `DefaultNonListCollectionAdapter` and `DefaultIteratorAdapter` (`IteratorCollection::adapt`). Models that are `AdapterTemplateModel`s or `WrapperTemplateModel`s unwrap to their Java
  object, and a model passed as it is keeps its FreeMarker class (`Serializable` where FreeMarker's is).
- `src/number.rs`: `java.lang.Number`s, `BigDecimal` and the BigDecimal arithmetic engine (number literals and every
  arithmetic result are `BigDecimal`s; division at scale 12, HALF_UP), `Double.toString`, and `LegacyCFormat`'s
  `0.################` (`?c`; infinity is `∞` at incompatible_improvements 2.3.0, `INF` from 2.3.21), HALF_EVEN with
  the JDK's tie breaking for doubles.
- `src/engine/numfmt.rs`: every other number format, as `Environment.getTemplateNumberFormat` gives it: `number`,
  `currency`, `percent` and `ExtendedDecimalFormatParser` patterns (with their `;;` parameters, `currencyCode` through
  java-compat-rs's recorded `Currency`) in the `locale`
  setting, through java-compat-rs's `DecimalFormat` with Keycloak's JDK 21 locale data; `#{...}`; `StringUtil.deduceLocale`;
  the standard `c_format`s (`Configuration::c_format`, by default `legacy` below incompatible_improvements 2.3.32 and
  "JavaScript or JSON" from it). There are no `custom_number_formats`: from 2.3.24 a `@name` format string is an
  undefined custom format.
- `src/engine/url.rs`: `?url`/`?url_path` (`StringUtil.URLEnc`), the effective URL escaping charset
  (`url_escaping_charset`, else `output_encoding`) and Java charsets (encoding_rs for the legacy single- and multi-byte
  ones whose Java and WHATWG encoders agree; Java's EUC-JP and Big5 encoders from java-compat-rs, recorded from the JDK;
  decoding those two is not carried), encoding and decoding.
- `src/engine/mod.rs`: `Environment` (namespaces, global/data-model/shared variables, loop and macro-local contexts,
  `#import`/`#include` with relative names and `*` acquisition, the instruction stack) and the directives. Templates
  are read in a charset (`TemplateLoader::load_in`, `getReader(source, encoding)`): `Configuration::encoding` for the
  processed one, `#include encoding=`, else the including template's; a `#ftl encoding` that declares another charset
  has the template read again in that one, as `TemplateCache` does.
- `src/engine/eval.rs`: expressions, `EvalUtil`'s coercions, comparisons, HTML auto-escaping and markup output values.
- `src/engine/builtins.rs`: the built-ins; `src/engine/truncate.rs`: `?truncate` and its variants
  (`DefaultTruncateBuiltinAlgorithm`, the `truncate_builtin_algorithm` setting); `src/engine/error.rs` and
  `src/engine/describe.rs`: the exception messages.
- `src/string_util.rs`: `StringUtil`'s escaping and quoting functions under their upstream names.

Dates and times are ported (`src/engine/dates.rs`, `src/date_util.rs`): date values (`SimpleDate`, with the
`java.sql` classes a host may wrap), `?date`/`?time`/`?datetime` on dates and strings (with a pattern, `.xs`, `.iso`),
`?string` with `DateFormat` styles (`short`, `medium_long`, ...), `SimpleDateFormat` patterns and the `iso`/`xs` formats,
the `?iso_*` built-ins and `?iso(zone)`, the date type built-ins, `?number_to_*`, `.now`, and the `date_format`,
`time_format`, `datetime_format`, `time_zone` and `sql_date_and_time_time_zone` settings (Keycloak's: empty formats, the
JVM's GMT zone), with FreeMarker's error messages. `DateFormat`/`SimpleDateFormat`, `TimeZone` and the locale data come
from java-compat-rs (see "Java text formatting").

Regular expressions are ported (`src/engine/builtins.rs`): `?matches` and `?groups`, the `r` flag of `?replace`,
`?split`, `?keep_before`/`?keep_after`(`_last`) and `?ensure_starts_with`, and the `i`, `m`, `s`, `c`, `f` flags, as
`RegexpHelper` does them. `java.util.regex` syntax and semantics come from java-compat-rs's `regex` module (JDK 21,
shared with velocity-rs; `src/engine/regex.rs` re-exports it), a parser of Java's pattern syntax (its
`PatternSyntaxException` messages) that translates each pattern into fancy-regex's, spelling out what differs: line
terminators of `.`, `^`, `$`, ASCII-only `\w`/`\d`/`\s`/`\b`, POSIX classes and case folding, Java's property names,
`Matcher.replaceAll` replacement syntax and `Pattern.split`. Its known gaps are listed at the top of that module.

Dynamic templates and transforms are ported (`src/engine/dynamic.rs`, `src/engine/utility.rs`): `?interpret`, `?eval`,
`?eval_json` (`JSONParser`), `#transform` and `<@transform>` (`TransformModel`), and `?new` under the default,
unrestricted `new_builtin_class_resolver`. `Configuration.classes` is the class path `?new` sees: FreeMarker's own
`HtmlEscape`, `XmlEscape`, `NormalizeNewlines`, `StandardCompress` and `CaptureOutput`, plus whatever a host registers.
Any other class fails as a missing one (`ClassNotFoundException`). That covers `Execute`, `ObjectConstructor` and
`JythonRuntime`, and existing Java classes that are not `TemplateModel`s, which FreeMarker rejects with another message.

Locales are ported for numbers, dates and case: `#setting locale` (`.locale`, `.lang`,
`.locale_object`), number and date formats in any locale of Keycloak's theme languages (CLDR data as Keycloak's JDK 21
has it: month, weekday and era names, standalone months, `DateFormat` styles, zone names, week data, digits), and in
languages the JDK has no data for, `?upper_case`/`?lower_case` with Java's Turkish, Azeri and Lithuanian rules, and
`.time_zone`. Date formatting in another language the JDK has (Hebrew, Hindi, ...) and in `th_TH` (a Buddhist calendar
in the JDK) fails as not supported unless the pattern has only numeric fields (and the locale ASCII digits).

Constructs beyond the stock themes (`src/engine/streams.rs`): the lambda built-ins
`?filter`, `?map`, `?take_while` and `?drop_while` with lambdas, functions and methods, and the lazily generated results
they give where FreeMarker allows them (`#list`, `?join`, `?first`, `?size` with its counting limit, `?seq_*`,
`?sequence`, `?min`/`?max`, `[index]`, another lambda built-in): elements are generated as the consumer pulls them,
and a failing transformation surfaces as "Failed to transform element" where the element is consumed; `?min`/`?max`;
`?with_args`/`?with_args_last` on macros, functions, methods and directives, with `.args`; `#setting c_format` and what
it changes (`?c`/`?cn` on numbers, strings and null, the `c` number format); `#include encoding=`; template names
as `TemplateNameFormat.DEFAULT_2_3_0` resolves and normalizes them, `?absolute_template_name`,
`.get_optional_template`, `.caller_template_name`, and `Configuration::get_template` (localized lookup, acquisition,
`#ftl encoding` re-read, `parse=false`). `#visit`,
`#recurse` and `#fallback` fail as FreeMarker fails on a non-node or outside a visit (Keycloak's data model has no
nodes and no template construct makes one), and `.node` is null.

Not ported yet (each fails with a "not supported by freemarker-rs yet" error): `?api`, visiting a host's own
`TemplateNodeModel` (it only answers `?is_node`), XML node wrapping, the 2.3.21+ overload resolution and non-default
object wrappers, the bean methods of `.locale_object`.
`java.text.Collator` (string `==` and `?sort`) is approximated after the JDK's default rules.

## Reference harness

`reference/reference.sh` renders cases (a JSON array on stdin; format at the top of `reference/Reference.java`) with
the real `freemarker-2.3.32.jar` inside `quay.io/keycloak/keycloak:26.5.3`, so the JVM, locale, time zone and jars are
Keycloak's own, under Keycloak's configuration. It needs Docker and a local `javac` (the image has only a JRE).
A case with `"parseOnly": true` is only loaded (parsed), and `"settings"` apply Configuration settings on top of
Keycloak's. `reference/templatesuite.py [name ...]` proves it: it renders template-suite templates and compares them with
upstream's `expected/` files as upstream's `FileTestCase` does.

## Java text formatting

`number_format`, `?string(...)` and `MessageFormat`-style formatting need Java's `DecimalFormat` and `MessageFormat`
semantics (HALF_EVEN rounding, the JDK's pattern grammar and locale data, its quoting rules). No crate of the
ecosystem gives those: ICU-based crates follow CLDR/ICU, which differs from the JDK in exactly these details. They come
from [java-compat-rs](https://github.com/oxidestack/java-compat-rs) (`src/text/decimal.rs`, `src/text/message.rs`),
through the sibling path `java-compat = { package = "java-compat-rs", path = "../java-compat-rs" }`. That resolves wherever both repositories sit
side by side, and as `crates/freemarker-rs` next to a `crates/java-compat-rs` submodule in a superproject (keycloak-rs
has that layout). A git dependency was rejected: a path keeps the two crates' revisions in step in the superproject.

The engine depends on it since dates: `SimpleDateFormat`, the `DateFormat` styles,
`TimeZone` (IANA zones from chrono-tz) and the en_US locale data, and since locales every number format but `?c`:
`DecimalFormat`, `NumberFormat` and the number locale data. java-compat-rs reproduces JDK 26, Keycloak runs JDK 21: the
engine selects JDK 21 where java-compat-rs carries both (`LocaleData::FullJdk21` for number data, recorded from the
Keycloak image; `Jdk::V21` for lenient date parsing); where a difference remains, `tests/render.rs` pins the case in
`KNOWN_DIFFERENCES`.

## Tests

`cargo test` (needs `git submodule update --init`). Rendering is compared with the real 2.3.32 too:
`generators/record_render.py` records each suite under `tests/render/` (`basics`: directives, built-ins, operators,
formatting; `errors`: exception messages; `keycloak`: driver templates that call the macros of the login macro files
Keycloak's `login.ftl` imports, written by `generators/keycloak_render_cases.py`, with stub beans; `dates`: the date and
time features, written by `generators/date_render_cases.py`; `regexps`: the regular expression built-ins and flags and
Java's pattern syntax, written by `generators/regex_render_cases.py`; `dynamic`: `?interpret`, `?eval`, `?eval_json`,
transforms and `?new`, written by `generators/dynamic_render_cases.py`, with upstream's `TransformHashWrapper` test model,
which `reference/reference.sh` compiles from `upstream/src/test/java` and `tests/common/test_models.rs` ports; `locales`:
number formats in every locale Keycloak ships messages for, locale setting forms, number format errors, case
conversion and URL escaping, written by `generators/locale_render_cases.py`; `constructs`: lambda built-ins and their
laziness, `?min`/`?max`, `?with_args`, `#setting c_format`, `#setting classic_compatible`, `#include encoding=` and
localized template lookup over the files in `tests/render/constructs/` and `#visit`/`#recurse`/`#fallback` failures,
written by
`generators/construct_render_cases.py`; `overloaded2`: upstream's two `overloaded-methods-2-*-bwici-2.3.20` templates
replayed under `DefaultObjectWrapperInc2003020`/`Desc2003020` with every call's result or full error printed, on
upstream's `OverloadedMethods2`, which `reference/OverloadedMethods2Model.java` hands to the template and
`tests/common/overloaded_methods_2.rs` ports) and `tests/render.rs` replays them. `tests/templatesuite_render.rs` runs
upstream's template suite at incompatible_improvements 2.3.0 with TemplateTestCase's directives and data model (its
test models, `freemarker.test.templatesuite.models.*`, ported in `tests/common/suite_models.rs`), each case under its
own settings, against the status list `tests/templatesuite_render.txt`: `pass`, `fail <reason>`, or
`exclude <reason>` for the cases out of scope for Keycloak, whose reasons come from the verdicts in
`docs/upstream-tests.md` (a copy of keycloak-rs's FreeMarker test inventory). The list only guards against
regressions: a green run means every case still does what the list says, not that the suite passes. The measured state
is printed as a tally (`templatesuite: <pass>/<total> pass, <fail> fail, <excluded> excluded`, and
`<agree>/<total> as FreeMarker 2.3.32` for the parse suites); `cargo test -- --show-output` shows it, as CI does.

`tests/junit/` ports upstream's JUnit classes (`docs/upstream-tests.md` §4-§6), one
module per class under a module per Java package (`freemarker_core/output_format_test.rs` is
`freemarker.core.OutputFormatTest`), with the upstream method names and their templates and expected strings verbatim.
Each class's header states its ported/total methods, how many pass, and the reason for each method not ported; a ported
method that cannot pass yet is `#[ignore = "<reason>"]`. Classes that extend `TemplateTest` use
`tests/junit/template_test.rs` (`assert_output`, `assert_error_contains`, `add_template`, ... over `Configuration`).
Ported so far: area A1, output formats and auto-escaping (7 classes, 58 of 78 methods, all passing), and area A2,
template loading, names and localized lookup (10 classes, 35 of 44 methods, all passing; cache and lookup tests use
`tests/junit/monitored_template_loader.rs`); the `tally` test
prints `junit: <class>: <ported>/<total> methods ported`.

CI runs on GitHub Actions; the workflow for this repository is still to be added (it needs `java-compat-rs`
checked out next to it).
