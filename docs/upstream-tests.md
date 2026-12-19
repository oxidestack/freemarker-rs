# FreeMarker 2.3.32's own tests: what this port must pass

The verdict for every `TemplateTestSuite` case and every JUnit class of FreeMarker 2.3.32 under Keycloak 26.5.3's
configuration. It is the classification `tests/templatesuite_render.rs` takes its `EXCLUDED` reasons from. Paths starting `services/` are
in Keycloak 26.5.3's source (`upstream/keycloak` in keycloak-rs), not in this repository.

## Current state of the template suite

`cargo test --test templatesuite_render -- --show-output` prints the measured tally; at an earlier change
(2026-10-21) it is `templatesuite: 84/128 pass, 0 fail, 44 excluded`:

- The 84 in-scope cases (§3, verdict *run*) run at incompatible_improvements 2.3.0 under their own settings
  (`strict_syntax`, `locale`, `classic_compatible`, `input_encoding` with `clear_encoding_map`, `output_encoding`,
  `url_escaping_charset`, a DefaultObjectWrapper at 2.3.20, with sorted methods for the `overloaded-methods-2-*-dow`
  cases and their `OverloadedMethods2` fixture). All 84 pass.
- The 44 out-of-scope cases (§3, verdict *out*: the 37 the setting-based skip list held, plus `bean-maps`,
  `dateformat-java`, `number-format`, `new-defaultresolver`, `transforms`, `xmlns2` and `xml-ns_prefix-scope`) are
  pinned as `exclude <reason>` in `tests/templatesuite_render.txt` and counted apart from failures.

The "Pin at c4cc18b" column and the owners in §3 are the state when the inventory was written; the pin file is the
current one.

---

Status: research, 2026-10-14. Sources, all read-only:

- FreeMarker v2.3.32: `upstream/`. Paths starting `test:` are under
  `upstream/src/test/java/freemarker/`, `main:` under `upstream/src/main/java/freemarker/`, `testcases.xml` is
  `upstream/src/test/resources/freemarker/test/templatesuite/testcases.xml`, `*.ftl` / `expected/*.txt` are in that
  directory's `templates/` / `expected/`, and `FTL.jj` is `upstream/src/main/javacc/FTL.jj`.
- Keycloak 26.5.3: `upstream/keycloak` in this repository (paths start `services/`).
- freemarker-rs at `c4cc18b`: `tests/templatesuite_render.rs` and its pins `tests/templatesuite_render.txt`.

The verdict vocabulary, used for every case and class below:

- **run**: a `TemplateTestSuite` case, run end to end (its template, data model and `expected/` output) by
  freemarker-rs's `tests/templatesuite_render.rs`; **run (under its configuration)** means the harness must apply the
  case's `<setting>` first.
- **ported** / **ported (partial)**: a JUnit class, ported to Rust with its template strings and expected outputs
  verbatim. Partial means only the methods (or assertions) the reason names are in scope.
- **out of scope**: excluded, with the reason. The tally counts these separately from failures.

## 1. Counts (the ticket's figures corrected)

- `testcases.xml` has **128** `<testCase>` elements (`testcases.xml:56-313`); `rg -c '<testCase'` says 129 because
  `<testCases>` matches too.
- Upstream's build runs `**/*Test.java` and `**/*TestSuite.java` minus `**/Abstract*.java` (`upstream/build.xml:427-433`).
  The ticket's "178 `*Test.java`" counted `*Test*.java`. The repository has **153** `*Test.java` files (`core/` 80,
  `template/` 25, `ext/` 39, `cache/` 6, `manual/` 1, `test/` 2). Three of them are abstract bases, not tests:
  `test/TemplateTest.java:55`, `manual/ExamplesTest.java:36` and `ext/beans/AbstractParallelIntrospectionTest.java:28`
  (the build's `Abstract*` exclusion catches only the last). `test/utility/FileTestCase.java` and
  `test/templatesuite/TemplateTestCase.java` are the suite's own plumbing. Eleven other classes have `@Test` methods but are never run by the build because
  their names don't end in `Test`: `core/TemplateLevelSettings.java:58`, `ext/beans/BeansWrapperBasics.java:37`,
  `ext/beans/MethodUtilTest2.java:35`, and the eight `manual/*Example(s).java`. So this inventory covers **161
  concrete JUnit classes** (150 run by the build, 11 not) with 924 test methods (`@Test` plus JUnit 3 public no-argument `test*`
  methods), plus `TemplateTestSuite`.
- The ticket's per-directory figures (`core/` 80 ... `test/` 2) are `*Test.java` counts that include the base classes.

## 2. The yardstick: Keycloak's configuration and what a theme can reach

Keycloak builds a new `Configuration` for each template (`services/src/main/java/org/keycloak/theme/freemarker/DefaultFreeMarkerProvider.java:57-67`):

- `new Configuration()` gives `incompatible_improvements` **2.3.0** (`main:template/Configuration.java:486`, `602-603`).
  Anything that shows only at ici >= 2.3.1 is out of scope. ici 2.3.19 and 2.3.20 are distinct template-language
  versions, not equal to 2.3.0 (`main:template/Template.java:345-354`).
- The object wrapper is `ObjectWrapper.DEFAULT_WRAPPER`, a `DefaultObjectWrapper` at 2.3.0
  (`main:template/Configuration.java:3726-3728`, `main:template/ObjectWrapper.java:66`). It copies Maps into
  `SimpleHash` and collections into `SimpleSequence` (no adapters before 2.3.22,
  `main:template/DefaultObjectWrapper.java:222-238`), and it wraps everything else with `BeansWrapper` logic
  (`main:template/DefaultObjectWrapper.java:272-287`). `BeansWrapper` treats every ici below 2.3.21 as 2.3.0
  (`main:ext/beans/BeansWrapper.java:888-895`), and so does the DOW below 2.3.22
  (`main:template/DefaultObjectWrapper.java:450-455`). So a DOW or BeansWrapper configured at 2.3.20 behaves exactly
  like Keycloak's.
- `*.ftl` templates get `HTMLOutputFormat` (`DefaultFreeMarkerProvider.java:62-64`). Templates load through a
  `URLTemplateLoader` subclass (`:70-87`) with explicit encoding `"UTF-8"` (`:67`), through `TemplateCache` with
  localized lookup on (`main:template/Configuration.java:549`).
- The other defaults stay: `strict_syntax` true (`Configuration.java:548`), angle-bracket tag syntax (`:557`),
  auto-detected naming convention (`:559`), `new_builtin_class_resolver` UNRESTRICTED
  (`main:core/Configurable.java:477`), `api_builtin_enabled` false (`:485`), the default template exception handler
  (`:461`), and the JVM's locale and time zone.
- Keycloak's Java code touches the FreeMarker API only through `Configuration`, `Template`, `HTMLOutputFormat`,
  `URLTemplateLoader`, `TemplateMethodModelEx`/`TemplateModelException` (six method models such as
  `services/src/main/java/org/keycloak/theme/beans/MessageFormatterMethod.java:40`) and
  `SimpleScalar`/`SimpleNumber`/`SimpleDate` (`MessageFormatterMethod.java:29-31`, `:73-77`). The data model is POJO
  beans, Maps (`properties` is a `java.util.Properties`), Lists, strings, numbers, booleans and `java.util.Date`, e.g.
  `services/src/main/java/org/keycloak/forms/login/freemarker/FreeMarkerLoginFormsProvider.java:427-436`, `:494-509`
  and `services/src/main/java/org/keycloak/email/freemarker/beans/EventBean.java:37`.

What a custom theme can reach through templates alone:

- `<#setting>` takes only `boolean_format`, `c_format`, `classic_compatible`, `date_format`, `datetime_format`,
  `locale`, `number_format`, `output_encoding`, `sql_date_and_time_time_zone`, `time_format`, `time_zone` and
  `url_escaping_charset` (`main:core/PropertySetting.java:43-67`).
- The `#ftl` header can set `encoding` (`FTL.jj:4523`; it forces a re-read in that charset), `strip_whitespace`,
  `strip_text`, **`strict_syntax`** (`FTL.jj:4535`; e.g. `transforms.ftl:1` is `<#ftl strict_syntax=false>`),
  `auto_esc`, `output_format` (`FTL.jj:4537-4546`), `ns_prefixes` and `attributes`. A leading `[#ftl]` switches the
  template to square-bracket tags even under the angle-bracket default (`FTL.jj:884-888`).
- `?new` works on any `TemplateModel` class under the UNRESTRICTED resolver. That includes FreeMarker's utility
  transforms (`StandardCompress`, `HtmlEscape`, `NormalizeNewlines`, ...), which are in scope. It also includes
  `freemarker.template.utility.ObjectConstructor`, which instantiates an arbitrary Java class
  (`main:template/utility/ObjectConstructor.java:41-50`), `Execute`, which runs an OS command
  (`main:template/utility/Execute.java:84`), and `JythonRuntime`. Those three need a JVM (or a shell) and are **out
  of scope**. They are a divergence to record (see patch-queue).
- A template cannot reach other object wrappers or wrapper settings, `incompatible_improvements`,
  `api_builtin_enabled`, the class resolver, custom number/date formats, template configurations, `auto_import` /
  `auto_include`, `interpolation_syntax`, other template loaders, or XML DOM nodes. Keycloak never puts a DOM node in a
  data model, and no template-visible construct makes one. So `NodeModel`, XPath and the `ext/dom` tests are out, and
  `#visit`/`#recurse`/`#fallback` can only ever fail on a non-node in a Keycloak deployment.

## 3. TemplateTestSuite: the 128 cases

The suite runs every case at ici `min` (2.3.0) and `max` unless the case names its own list
(`test:test/templatesuite/TemplateTestSuite.java:103-116`, `:246-264`). freemarker-rs runs the 2.3.0 pass, which is
Keycloak's, under the suite's fixed locale (en_US) and time zone (GMT+1) (`test:test/templatesuite/TemplateTestCase.java:141-146`).
Per-case data models are built at `test:test/templatesuite/TemplateTestCase.java:205-454`.

Result: **85 run** (73 already run plus 12 skipped cases that run under their configuration) and **43 out of
scope** (37 skipped plus 6 that run today: `bean-maps`, `xmlns2`, `xml-ns_prefix-scope`, `new-defaultresolver`,
`transforms`, and `dateformat-java`, put out on 2026-10-15). At `c4cc18b`, 40 of the 85 pass. The **owner** column (now empty) named the change that made a failing in-scope
case pass.

Effects on the case lists: one loses `bean-maps`, `xmlns2` and `xml-ns_prefix-scope` (they are out), and its
in-scope list drops to 9. another loses `transforms` and `new-defaultresolver` (they need Jython / `ObjectConstructor`).
The HtmlEscape / TransformHashWrapper / StandardCompress parts of `transforms` should become `reference/` vectors
under the first pass. The 12 skipped-but-in-scope cases are listed below.

| Case | Line | Pin at c4cc18b | Verdict | Owner | Reason |
|---|---|---|---|---|---|
| `api-builtins` | testcases.xml:56 | skip | out | - | `api_builtin_enabled=true`: Keycloak leaves it false (Configurable.java:485) and `#setting` cannot set it (PropertySetting.java:43-67); also a DOW 2.3.22 wrapper |
| `api-builtins[#endTN]-bw` | testcases.xml:62 | skip | out | - | `api_builtin_enabled=true` with `BeansWrapper(2.3.0)`: neither reachable (Configurable.java:485, PropertySetting.java:43-67) |
| `arithmetic` | testcases.xml:68 | pass | run | - | in scope, passes at c4cc18b |
| `assignments` | testcases.xml:69 | pass | run | - | in scope, passes at c4cc18b |
| `bean-maps` | testcases.xml:70 | fail | out | - | data model built by seven `Java7MembersOnlyBeansWrapper`s with non-default exposure levels and `simpleMapWrapper` (TemplateTestCase.java:210-247); Keycloak's DOW 2.3.0 copies every Map into SimpleHash (DefaultObjectWrapper.java:235-238) |
| `beans` | testcases.xml:71 | skip | out | - | plain `BeansWrapper` with static/enum models and a `ResourceBundleModel` (TemplateTestCase.java:249-262); Keycloak wraps with DefaultObjectWrapper 2.3.0, which copies Maps into SimpleHash (DefaultObjectWrapper.java:235-238) and exposes no statics |
| `boolean` | testcases.xml:74 | pass | run | - | in scope, passes at c4cc18b |
| `charset-in-header` | testcases.xml:75 | skip | run (under its configuration) | - | `<#ftl encoding="ISO-8859-2">` re-read (FTL.jj:4523) is reachable from a custom theme; the config only changes the default encoding (Keycloak passes UTF-8, DefaultFreeMarkerProvider.java:67) |
| `comment` | testcases.xml:78 | pass | run | - | in scope, passes at c4cc18b |
| `comparisons` | testcases.xml:79 | pass | run | - | in scope, passes at c4cc18b |
| `compress` | testcases.xml:80 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?new is not supported by fr |
| `then-builtin` | testcases.xml:81 | pass | run | - | in scope, passes at c4cc18b |
| `dateformat-java` | testcases.xml:82 | fail | out | - | oracle on JDK 21 differs from upstream's Java 8 expected file: the real 2.3.32 under Keycloak's JDK 21 renders CLDR U+202F (narrow no-break space) before AM/PM where `expected/dateformat-java.txt` has a space; it also needs `#setting locale="hu_hu"` (the locale work plus java-compat-rs locale data). The en_US lines are covered by freemarker-rs render vectors `dateformat-java-en`/`styles-*` |
| `dateformat-iso-like` | testcases.xml:83 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?datetime is not supported  |
| `dateformat-iso-bi` | testcases.xml:84 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?datetime is not supported  |
| `dateformat-iso-bi-ici-2.3.21` | testcases.xml:87 | skip | out | - | incompatible_improvements `2.3.21, max` only; Keycloak runs 2.3.0 (Configuration.java:486); `dateformat-iso-bi` covers 2.3.0 |
| `dateparsing` | testcases.xml:90 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: #setting datetime_format="G yyyy-MM-dd H |
| `default` | testcases.xml:91 | pass | run | - | in scope, passes at c4cc18b |
| `default-xmlns` | testcases.xml:92 | skip | out | - | XML: a DOM `NodeModel` (TemplateTestCase.java:325-328); Keycloak never puts a DOM node in a data model and a template cannot make one |
| `encoding-builtins` | testcases.xml:95 | pass | run | - | in scope, passes at c4cc18b |
| `encoding-builtins[#endTN]-ici-2.3.20` | testcases.xml:98 | skip | out | - | ici `2.3.20, max` only; `encoding-builtins` covers 2.3.0 |
| `escapes` | testcases.xml:101 | pass | run | - | in scope, passes at c4cc18b |
| `hashliteral` | testcases.xml:102 | pass | run | - | in scope, passes at c4cc18b |
| `non-strict-syntax` | testcases.xml:105 | skip | run (under its configuration) | - | a template can switch strict syntax off itself with `<#ftl strict_syntax=false>` (FTL.jj:4535; transforms.ftl:1), so the non-strict parser is reachable; the config flag is that switch's default |
| `identifier-non-ascii` | testcases.xml:108 | pass | run | - | in scope, passes at c4cc18b |
| `identifier-escaping` | testcases.xml:109 | pass | run | - | in scope, passes at c4cc18b |
| `import` | testcases.xml:110 | pass | run | - | in scope, passes at c4cc18b |
| `include` | testcases.xml:113 | pass | run | - | in scope, passes at c4cc18b |
| `include2` | testcases.xml:114 | fail | run | - | in scope, fails at c4cc18b: output differs: |
| `interpret` | testcases.xml:117 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: #transform is not supported by freemarke |
| `iterators` | testcases.xml:118 | pass | run | - | in scope, passes at c4cc18b |
| `lastcharacter` | testcases.xml:119 | pass | run | - | in scope, passes at c4cc18b |
| `list` | testcases.xml:120 | fail | run | - | in scope, fails at c4cc18b: freemarker.core.InvalidReferenceException: The following has evaluated to null o |
| `list[#endTN]-collectionAdapter` | testcases.xml:121 | skip | out | - | DefaultObjectWrapper 2.3.22 container adapters; Keycloak's 2.3.0 wrapper copies (DefaultObjectWrapper.java:222-238); the base case `list` runs |
| `list2` | testcases.xml:124 | fail | run | - | in scope, fails at c4cc18b: freemarker.core.InvalidReferenceException: The following has evaluated to null o |
| `list2[#endTN]-collectionAdapter` | testcases.xml:125 | skip | out | - | DOW 2.3.22 adapters (as above); `list2` runs |
| `list3` | testcases.xml:128 | fail | run | - | in scope, fails at c4cc18b: freemarker.core.InvalidReferenceException: The following has evaluated to null o |
| `list3[#endTN]-collectionAdapter` | testcases.xml:129 | skip | out | - | DOW 2.3.22 adapters (as above); `list3` runs |
| `list-bis` | testcases.xml:132 | pass | run | - | in scope, passes at c4cc18b |
| `list-bis[#endTN]-collectionAdapter` | testcases.xml:133 | skip | out | - | DOW 2.3.22 adapters (as above); `list-bis` runs |
| `listhash` | testcases.xml:136 | fail | run | - | in scope, fails at c4cc18b: freemarker.core.InvalidReferenceException: The following has evaluated to null o |
| `listhashliteral[#endTN]-ici-2.3.20` | testcases.xml:137 | pass | run | - | in scope, passes at c4cc18b |
| `listhashliteral[#endTN]-ici-2.3.21` | testcases.xml:140 | skip | out | - | ici `2.3.21, max` only; the `-ici-2.3.20` variant covers 2.3.0 |
| `listliteral` | testcases.xml:143 | pass | run | - | in scope, passes at c4cc18b |
| `localization` | testcases.xml:144 | skip | run (under its configuration) | - | localized template lookup (`localization_en_AU.ftl`) under the Configuration locale; Keycloak keeps `localized_lookup` on (Configuration.java:549) with the JVM default locale |
| `loopvariable` | testcases.xml:147 | pass | run | - | in scope, passes at c4cc18b |
| `macros` | testcases.xml:148 | pass | run | - | in scope, passes at c4cc18b |
| `macros2` | testcases.xml:149 | pass | run | - | in scope, passes at c4cc18b |
| `macros-return` | testcases.xml:150 | pass | run | - | in scope, passes at c4cc18b |
| `multimodels` | testcases.xml:151 | fail | run | - | in scope, fails at c4cc18b: freemarker.core.InvalidReferenceException: The following has evaluated to null o |
| `nested` | testcases.xml:152 | pass | run | - | in scope, passes at c4cc18b |
| `newlines1` | testcases.xml:153 | pass | run | - | in scope, passes at c4cc18b |
| `newlines2` | testcases.xml:154 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?new is not supported by fr |
| `noparse` | testcases.xml:155 | pass | run | - | in scope, passes at c4cc18b |
| `number-format` | testcases.xml:156 | fail | out | - | oracle on JDK 21 differs from upstream's Java 8 expected file: CLDR fr_FR groups with U+202F where expected/number-format.txt has U+00A0, and `c`'s NaN is "NaN" where the ici 2.3.0 branch asserts U+FFFD; proved by freemarker-rs render vector `locales/upstream-number-format` (2026-10-15) |
| `number-literal` | testcases.xml:159 | skip | run (under its configuration) | - | `locale` is template-settable (PropertySetting.java:55); needs fr_FR number formats (java-compat-rs) and the `SimpleTestMethod` fixture |
| `numerical-cast` | testcases.xml:162 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?date is not supported by f |
| `output-encoding1` | testcases.xml:163 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?url is not supported by fr |
| `output-encoding2` | testcases.xml:164 | skip | run (under its configuration; passes since the locale work) | - | `output_encoding` and `url_escaping_charset` are template-settable (PropertySetting.java:58-59, 66-67) |
| `output-encoding3` | testcases.xml:167 | skip | run (under its configuration; passes since the locale work) | - | as `output-encoding2` |
| `precedence` | testcases.xml:170 | pass | run | - | in scope, passes at c4cc18b |
| `range-ici-2.3.20` | testcases.xml:171 | pass | run | - | in scope, passes at c4cc18b |
| `range-ici-2.3.21` | testcases.xml:174 | skip | out | - | ici `2.3.21, max` only; `range-ici-2.3.20` covers 2.3.0 |
| `range-lazy` | testcases.xml:177 | skip | out | - | ici 2.3.22 only (lazy evaluation) |
| `recover` | testcases.xml:180 | pass | run | - | in scope, passes at c4cc18b |
| `root` | testcases.xml:181 | pass | run | - | in scope, passes at c4cc18b |
| `setting` | testcases.xml:182 | fail | run | - | in scope; after the 2026-10-15 locale work it stops at `<#setting classic_compatible=true>` (setting.ftl:37), the classic-compatible work |
| `sequence-builtins[#endTN]-with-BeansWrapper` | testcases.xml:183 | skip | out | - | plain BeansWrapper; the DefaultObjectWrapper variant (Keycloak's) runs |
| `sequence-builtins[#endTN]-with-DefaultObjectWrapper` | testcases.xml:186 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?time is not supported by f |
| `sequence-builtins[#endTN]-with-DefaultObjectWrapper-collAdapters` | testcases.xml:189 | skip | out | - | DOW 2.3.22 adapters; the DefaultObjectWrapper variant runs |
| `sequence-builtins[#endTN]-with-SimpleObjectWrapper` | testcases.xml:192 | skip | out | - | SimpleObjectWrapper; the DefaultObjectWrapper variant runs |
| `simplehash-char-key` | testcases.xml:195 | fail | run | - | in scope, fails at c4cc18b: freemarker.core.InvalidReferenceException: The following has evaluated to null o |
| `strictinheader` | testcases.xml:196 | skip | run (under its configuration) | - | tests `<#ftl strict_syntax=...>` against the config default, as `non-strict-syntax` |
| `existence-operators` | testcases.xml:199 | fail | run | - | in scope, fails at c4cc18b: freemarker.test.utility.AssertationFailedInTemplateException: Assertion failed: |
| `string-builtins1` | testcases.xml:200 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?interpret is not supported |
| `string-builtins2` | testcases.xml:203 | pass | run | - | in scope, passes at c4cc18b |
| `string-builtins3` | testcases.xml:204 | fail | run | - | in scope, fails at c4cc18b: freemarker.template.TemplateModelException: Regular expression flags are not sup |
| `string-builtins-regexps` | testcases.xml:205 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?matches is not supported b |
| `string-builtins-regexps-matches` | testcases.xml:206 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?matches is not supported b |
| `stringbimethods` | testcases.xml:207 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?time is not supported by f |
| `stringliteral` | testcases.xml:208 | pass | run | - | in scope, passes at c4cc18b |
| `if` | testcases.xml:209 | pass | run | - | in scope, passes at c4cc18b |
| `switch` | testcases.xml:210 | fail | run | - | in scope, fails at c4cc18b: freemarker.test.utility.AssertationFailedInTemplateException: Failure is not lik |
| `switch-builtin` | testcases.xml:211 | pass | run | - | in scope, passes at c4cc18b |
| `transforms` | testcases.xml:212 | fail | out | - | its expected output includes Jython output (`<transform jython>`, transforms.ftl:104; expected/transforms.txt:68) via `JythonRuntime?new`; the HtmlEscape / TransformHashWrapper parts belong in `reference/` vectors under 0461 |
| `type-builtins` | testcases.xml:213 | fail | run | - | in scope, fails at c4cc18b: freemarker.core.InvalidReferenceException: The following has evaluated to null o |
| `type-builtins[#endTN]-ici-2.3.21` | testcases.xml:216 | skip | out | - | ici `2.3.21, 2.3.23` only; `type-builtins` covers 2.3.0 |
| `type-builtins[#endTN]-ici-2.3.24` | testcases.xml:219 | skip | out | - | ici `2.3.24, max` only |
| `date-type-builtins` | testcases.xml:222 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?is_unknown_date_like is no |
| `url` | testcases.xml:223 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?url is not supported by fr |
| `var-layers` | testcases.xml:224 | pass | run | - | in scope, passes at c4cc18b |
| `variables` | testcases.xml:225 | pass | run | - | in scope, passes at c4cc18b |
| `whitespace-trim` | testcases.xml:226 | pass | run | - | in scope, passes at c4cc18b |
| `wstrip-in-header` | testcases.xml:227 | pass | run | - | in scope, passes at c4cc18b |
| `xml-fragment` | testcases.xml:228 | skip | out | - | XML: a DOM `NodeModel` (TemplateTestCase.java:354-360), unreachable from Keycloak |
| `xmlns1` | testcases.xml:231 | skip | out | - | XML: a DOM `NodeModel` (TemplateTestCase.java:361-364), unreachable from Keycloak |
| `xmlns2` | testcases.xml:234 | fail | out | - | XML: a DOM `NodeModel` (TemplateTestCase.java:365-368), unreachable from Keycloak; runs at the default wrapper but still needs W3C DOM + XPath |
| `xmlns3` | testcases.xml:235 | skip | out | - | XML: a DOM `NodeModel` (TemplateTestCase.java:369-372), unreachable from Keycloak |
| `xmlns4` | testcases.xml:238 | skip | out | - | XML: a DOM `NodeModel` (TemplateTestCase.java:369-372), unreachable from Keycloak |
| `xmlns5` | testcases.xml:241 | skip | out | - | XML: a DOM `NodeModel` (TemplateTestCase.java:373-376), unreachable from Keycloak |
| `xml-ns_prefix-scope` | testcases.xml:244 | fail | out | - | XML: a DOM `NodeModel` (TemplateTestCase.java:377-380), unreachable from Keycloak |
| `hashconcat` | testcases.xml:245 | pass | run | - | in scope, passes at c4cc18b |
| `new-defaultresolver` | testcases.xml:246 | fail | out | - | the default (UNRESTRICTED) resolver is Keycloak's, but the case's output comes from `ObjectConstructor` building `java.lang.String` (new-defaultresolver.ftl:21, ObjectConstructor.java:50): arbitrary JVM classes |
| `new-unrestricted` | testcases.xml:247 | skip | out | - | `ObjectConstructor?new` instantiates an arbitrary Java class (ObjectConstructor.java:41-50); no JVM in a Rust engine |
| `new-safer` | testcases.xml:250 | skip | out | - | `new_builtin_class_resolver=safer`: Keycloak keeps UNRESTRICTED (Configurable.java:477) and templates cannot set it |
| `new-allowsnothing` | testcases.xml:253 | skip | out | - | `new_builtin_class_resolver=allows_nothing`, unreachable as `new-safer` |
| `new-optin` | testcases.xml:256 | skip | out | - | opt-in class resolver with trusted templates, unreachable as `new-safer` |
| `specialvars` | testcases.xml:262 | skip | run (under its configuration) | - | `.locale`, `.lang`, `.url_escaping_charset`, `.output_encoding` under settings a template can set |
| `number-to-date` | testcases.xml:265 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?iso_utc_ms is not supporte |
| `varargs` | testcases.xml:266 | fail | run | - | in scope, fails at c4cc18b: freemarker.core.InvalidReferenceException: The following has evaluated to null o |
| `classic-compatible` | testcases.xml:267 | skip | run (under its configuration) | - | `classic_compatible` is template-settable (PropertySetting.java:49-50); the `beanTrue`/`beansArray` fixtures are BeansWrapper-built (TemplateTestCase.java:442-446), port them as fixtures |
| `classic-compatible-mode2` | testcases.xml:270 | skip | run (under its configuration) | - | as `classic-compatible` (mode 2) |
| `boolean-formatting` | testcases.xml:273 | fail | run | - | in scope, fails at c4cc18b: freemarker.test.utility.AssertationFailedInTemplateException: Failure is not lik |
| `number-math-builtins` | testcases.xml:274 | pass | run | - | in scope, passes at c4cc18b |
| `string-builtin-coercion` | testcases.xml:275 | fail | run | - | in scope, fails at c4cc18b: freemarker.core._MiscTemplateException: The built-in ?matches is not supported b |
| `string-builtins-ici-2.3.20` | testcases.xml:276 | skip | out | - | ici 2.3.20 only (template language 2.3.20, Template.java:345-354) |
| `string-builtins-ici-2.3.19` | testcases.xml:279 | skip | out | - | ici 2.3.19 only: 2.3.19 is its own template language version, not 2.3.0 (Template.java:348-353) |
| `overloaded-methods-23bc` | testcases.xml:283 | fail | run | - | in scope, fails at c4cc18b: freemarker.core.InvalidReferenceException: The following has evaluated to null o |
| `overloaded-methods-2-inc-bwici-2.3.20` | testcases.xml:286 | skip | out | - | plain BeansWrapper (2.3.20, sorted methods): the template's `dow=false` branches (overloaded-methods-2-common.ftl:21) are unreachable; the `-dow` variants cover Keycloak's wrapper |
| `overloaded-methods-2-desc-bwici-2.3.20` | testcases.xml:289 | skip | out | - | plain BeansWrapper, as the `-inc-` case |
| `overloaded-methods-2-bwici-2.3.21[#endTN]-inc` | testcases.xml:292 | skip | out | - | BeansWrapper at 2.3.21: post-2.3.21 overload resolution (BeansWrapper.java:888-895); Keycloak resolves in 2.3.0 mode |
| `overloaded-methods-2-bwici-2.3.21[#endTN]-desc` | testcases.xml:295 | skip | out | - | as `-inc` (2.3.21 overload resolution) |
| `overloaded-methods-2-inc-bwici-2.3.20[#endTN]-dow` | testcases.xml:298 | skip | run (under its configuration) | - | DefaultObjectWrapper at 2.3.20 normalizes to Keycloak's 2.3.0 (DefaultObjectWrapper.java:450-455, BeansWrapper.java:888-895); the sorted-method subclass only fixes Java reflection order, which a Rust fixture fixes by construction |
| `overloaded-methods-2-desc-bwici-2.3.20[#endTN]-dow` | testcases.xml:301 | skip | run (under its configuration) | - | as the `-inc-` variant |
| `overloaded-methods-2-bwici-2.3.21[#endTN]-inc-dow` | testcases.xml:304 | skip | out | - | DOW at 2.3.21 overload resolution (BeansWrapper.java:888-895) |
| `overloaded-methods-2-bwici-2.3.21[#endTN]-desc-dow` | testcases.xml:307 | skip | out | - | DOW at 2.3.21 overload resolution |
| `overloaded-methods-2-bwici-2.3.21[#endTN]-inc-dow-2.3.22` | testcases.xml:310 | skip | out | - | DOW at 2.3.22 (adapters + 2.3.21 overloads) |
| `overloaded-methods-2-bwici-2.3.21[#endTN]-desc-dow-2.3.22` | testcases.xml:313 | skip | out | - | DOW at 2.3.22 (adapters + 2.3.21 overloads) |

### The 49 skipped cases, by the setting that skips them

| Setting (`testcases.xml`) | Cases | Verdict |
|---|---|---|
| `object_wrapper` other than Keycloak's (BeansWrapper, SimpleObjectWrapper, DOW 2.3.22, `*Inc*`/`*Desc*` 2.3.21) | 24 | out (22), except the two `overloaded-methods-2-*-bwici-2.3.20[#endTN]-*-dow` cases, which run: a DOW at 2.3.20 is Keycloak's 2.3.0 wrapper |
| `api_builtin_enabled=true` | 2 | out |
| `incompatible_improvements` without 2.3.0 | 9 | out |
| `new_builtin_class_resolver` | 4 | out (`new-unrestricted` needs `ObjectConstructor`; the others are resolvers Keycloak never sets) |
| `strict_syntax=N` | 2 | run: `<#ftl strict_syntax=...>` reaches the same parser mode |
| `locale` (en_AU, fr_FR) | 2 | run |
| `output_encoding` / `url_escaping_charset` | 3 (`output-encoding2`, `output-encoding3`, `specialvars`) | run |
| `classic_compatible` | 2 | run |
| `clear_encoding_map` + `input_encoding` | 1 (`charset-in-header`) | run |

That is 12 run and 37 out. Each case's reason is in the table above.

## 4. JUnit classes: the 161 classes

**83 in scope** (54 ported whole, 29 partial: the A2-A10 ports found 23 classes the inventory had split portable whole; counts re-derived from the ported files' headers, 2026-10-28; the ports cover 411 of the 595 upstream methods of the 83 classes) and **78 out of scope**. The *Area* column names the session-sized
area of §6. Classification was read from each class's configuration (`setUp`, `createConfiguration`, ici, object
wrapper, custom formats) and a sample of its methods. Partial classes list their in-scope methods. The method-level
split is the port's starting point, not a promise: a port session confirms it method by method.

### `core/` (81 classes)

| Class | Tests | Verdict | Area | Reason | Citation |
|---|---|---|---|---|---|
| `AbsoluteTemplateNameBITest.java` | 1 | ported | A2 | ?absolute_template_name at default ici 2.3.0; StringTemplateLoader is only the test harness for named templates | `test:core/AbsoluteTemplateNameBITest.java:42` |
| `ArgsSpecialVariableTest.java` | 11 | ported | A4 | .args in macros/functions (defaults, catch-all, errors) at default ici 2.3.0 | `test:core/ArgsSpecialVariableTest.java:35` |
| `ArithmeticEngineTest.java` | 6 | ported | A9 | 6 of 6: the 5 compareNumbers* methods and toNumberTest; toNumberTest's CONSERVATIVE_ENGINE assertions left out (freemarker-rs has only the default BIGDECIMAL_ENGINE; arithmetic_engine is never set, java-config) | `test:core/ArithmeticEngineTest.java:35` |
| `ASTBasedErrorMessagesTest.java` | 6 | ported | A5 | invalid-reference and pre-2.3.21 overload-selection error messages at default ici 2.3.0 (POJO method overloads under DOW 2.3.0) | `test:core/ASTBasedErrorMessagesTest.java:32` |
| `ASTTest.java` | 11 | out of scope | - | java-api: compares internal ASTPrinter dumps (.ast files), no template-visible output | `test:core/ASTTest.java:91` |
| `AttemptLoggingTest.java` | 3 | ported (partial) | A4 | standardConfigTest only (#attempt/#recover output with default reporter; log entry checked manually); customConfigTest and dontReportSuppressedExceptionsTest need Java-set AttemptExceptionReporter/TemplateExceptionHandler | `test:core/AttemptLoggingTest.java:40` |
| `BooleanFormatEnvironmentCachingTest.java` | 1 | out of scope | - | java-config: expected output depends on a Java-registered CustomCFormat (conf.setCFormat(CustomCFormat.INSTANCE)) that no template can set | `test:core/BooleanFormatEnvironmentCachingTest.java:35` |
| `BreakAndContinuePlacementTest.java` | 3 | ported | A4 | 3 of 3: testValidPlacements, testInvalidPlacements and both ici halves of testInvalidPlacementMacroLoophole (2.3.22 output "12"; the 2.3.23 parse-time error is in freemarker-rs's parser) | `test:core/BreakAndContinuePlacementTest.java:37` |
| `CallerTemplateNameTest.java` | 10 | ported | A4 | .caller_template_name incl. include/import/localized lookup; class sets ici 2.3.28 but the variable is not ici-gated (main:core/BuiltinVariable.java:264) | `test:core/CallerTemplateNameTest.java:32` |
| `CamelCaseTest.java` | 16 | ported | A6 | 16 of 16: the inventory had camelCaseDirectivesNonStrict (strict_syntax=false), explicitNamingConvention, the setNamingConvention tails of three methods and the AUTO_DETECT_TAG_SYNTAX half of camelCaseDirectives out as java-config; freemarker-rs parses with strict_syntax, naming_convention and tag_syntax, so every method is ported whole | `test:core/CamelCaseTest.java:298` |
| `CAndCnBuiltInTest.java` | 5 | ported | A9 | ?c/?cn on numbers/strings/booleans/null; keep only the ici 2.3.20 (=2.3.0) iteration of testWithNumber (2.3.21+ branches are ici-only), testWithNonNumber identical across ici; testCFormatsWithString c_format values are <#setting c_format>-settable | `test:core/CAndCnBuiltInTest.java:72` |
| `CanonicalFormTest.java` | 5 | out of scope | - | java-api: Template.dump canonical-form output, not observable from templates | `test:core/CanonicalFormTest.java:63` |
| `CapturingAssignmentTest.java` | 4 | ported | A4 | capturing #assign/#global/#local incl. outputFormat='HTML' header, default ici 2.3.0 | `test:core/CapturingAssignmentTest.java:41` |
| `CFormatTemplateTest.java` | 3 | ported (partial) | A9 | 2 of 3: testStringFormat, testUnsafeSetting (c_format via <#setting>); testBooleanAndNullFormat out (sets the test's own Java CustomCFormat subclass; a template can name only the standard c formats, java-config) | `test:core/CFormatTemplateTest.java:38` |
| `CoercionToTextualTest.java` | 7 | out of scope | - | java-config: @Before registers custom_number_formats/custom_date_formats (@G, @HI) and number/datetime formats every assertion depends on | `test:core/CoercionToTextualTest.java:124` |
| `CombinedMarkupOutputFormatTest.java` | 12 | ported (partial) | A1 | 9 methods (testName, testOutputMO/MO2/MO3, testOutputString/String2, testGetMarkup, testConcat, testEscaplePlainText): combined formats arise from nested <#outputformat> (main/javacc/FTL.jj:4044); testFromPlainTextByEscaping, testFromMarkup, testGetMimeType check Java model internals | `test:core/CombinedMarkupOutputFormatTest.java:32` |
| `ConfigurableTest.java` | 5 | out of scope | - | java-api: reflection over setting-name lists and *_KEY static fields | `test:core/ConfigurableTest.java:44` |
| `CoreLocaleUtilsTest.java` | 1 | ported | A2 | ported because the inventory lists it (one small function); the inventory said getLessSpecificLocale "drives localized template lookup". It doesn't: `_CoreLocaleUtils.getLessSpecificLocale` is used only by `AliasTemplateNumberFormatFactory`/`AliasTemplateDateFormatFactory` (custom format aliases, java-config); template lookup truncates `Locale.toString()` at `_` (`TemplateLookupStrategy.DEFAULT_2_3_0`). By the inventory's own rules it would be out of scope | `test:core/CoreLocaleUtilsTest.java:35` |
| `CTemplateNumberFormatTest.java` | 5 | ported | A9 | JSON c_format number rendering, reachable via <#setting c_format='JSON'> + ?c | `test:core/CTemplateNumberFormatTest.java:105` |
| `DateFormatTest.java` | 14 | ported (partial) | A10 | 5 of 14: testWrongFormatStrings and testUnknownDateType whole; in part testUnknownCustomFormat (its messages, not the UndefinedCustomFormatException cause-class assertion), testIcIAndEscaping (the half after setCustomDateFormats(emptyMap()), at ici 2.3.23 and 2.3.24) and testEnvironmentGetters (the closing assertErrorContains calls; the rest is Environment Java API); out: testCustomFormat, testLocaleChange, testTimeZoneChange, testCustomParameterized, testAlieses, testAlieses2, testZeroArgDateBI, testAppMetaRoundtrip (custom_date_formats, TemplateConfiguration, java-config) and testNullInModel (a Java TemplateDateModel returning null) | `test:core/DateFormatTest.java:61` |
| `DefaultTruncateBuiltinAlgorithmTest.java` | 16 | ported (partial) | A7 | 15 of 16: every algorithm and helper method backing ?truncate*, the UNICODE/EMPTY_TERMINATOR instances, testTruncateIllegalArguments and testStandardInstanceSettings included; testConstructorIllegalArguments out (a null defaultTerminator, java-api) | `test:core/DefaultTruncateBuiltinAlgorithmTest.java:111` |
| `DirectiveCallPlaceTest.java` | 3 | out of scope | - | java-api: TemplateDirectiveModel DirectiveCallPlace custom-data caching/positions; Keycloak supplies only TemplateMethodModelEx | `test:core/DirectiveCallPlaceTest.java:51` |
| `EncodingOverrideTest.java` | 3 | ported | A2 | testExactMarchingCharset, testReallyDiffCharset, testCaseDiffCharset (<#ftl encoding> vs default UTF-8). the inventory excluded testCaseDiffCharset for the `"utf-8"` default-encoding spelling, but testReallyDiffCharset, which it keeps, sets the same `"utf-8"`; ported (3/3) | `test:core/EncodingOverrideTest.java:38` |
| `EndTagSyntaxTest.java` | 2 | ported | A4 | </@name> end-tag matching incl. ?with_args; class sets ici 2.3.29 but the check is not ici-gated; auto_include only defines the macro (inline it) | `test:core/EndTagSyntaxTest.java:48` |
| `EnvironmentCustomStateTest.java` | 1 | out of scope | - | java-api: Environment.get/setCustomState | `test:core/EnvironmentCustomStateTest.java:36` |
| `EnvironmentGetTemplateVariantsTest.java` | 3 | out of scope | - | java-api: Environment.getTemplate/getCurrentTemplate/getMainTemplate read from a Java TemplateDirectiveModel | `test:core/EnvironmentGetTemplateVariantsTest.java:215` |
| `EvalJsonBuiltInTest.java` | 1 | ported | A7 | ?eval_json at default ici 2.3.0 | `test:core/EvalJsonBuiltInTest.java:33` |
| `ExtendedDecimalFormatTest.java` | 6 | ported | A9 | extended number_format syntax (;; roundingMode, groupingSeparator...) settable via <#setting number_format>/?string(fmt); Java DecimalFormat comparisons need materialized expected outputs | `test:core/ExtendedDecimalFormatTest.java:284` |
| `FilterBiTest.java` | 7 | ported | A8 | 7 of 7: the class's DOW 2.3.28 Lists are sequences under freemarker-rs's 2.3.0 wrap too; testNonSequenceInput's ImmutableSet is a DefaultNonListCollectionAdapter as that wrapper (forceLegacyNonListCollections=false) makes it; testSequenceAndCollectionTarget's model is a Rust model that is both a sequence and a collection | `test:core/FilterBiTest.java:56` |
| `GetOptionalTemplateTest.java` | 7 | ported | A2 | .get_optional_template incl. parse/encoding options and relative paths; Multi/ByteArray loaders are only harness | `test:core/GetOptionalTemplateTest.java:49` |
| `HeaderParsingTest.java` | 1 | ported | A6 | #ftl header whitespace handling; keep the whitespace-stripping-on half (Java setWhitespaceStripping(false) half out); [#ftl] variants work under default angle-bracket syntax (main/javacc/FTL.jj:884-888) | `test:core/HeaderParsingTest.java:40` |
| `HTMLOutputFormatTest.java` | 9 | ported (partial) | A1 | 6 methods (testOutputMO, testOutputString, testGetMarkup, testConcat, testEscaplePlainText, testIsEmpty) = Keycloak's HTML escaping; testFromPlainTextByEscaping, testFromMarkup, testGetMimeType check Java model internals | `test:core/HTMLOutputFormatTest.java:37` |
| `IncludeAndImportConfigurableLayersTest.java` | 6 | out of scope | - | java-config: auto_import/auto_include across Configuration, TemplateConfiguration and Environment layers | `test:core/IncludeAndImportConfigurableLayersTest.java:39` |
| `IncludeAndImportTest.java` | 12 | ported (partial) | A4 | 6 of 12: includeSameTwice, importSameTwice, importInMainCreatesGlobal, importInMainCreatesGlobalBugfix (both the ici 2.3.0 and 2.3.24 halves), autoIncludeAndAutoImport (auto_include/auto_import), lookupSrategiesAreNotConsideredProperly; out: lazyImportBasics, lazyImportAndLocale, lazyAutoImportSettings, lazyAutoImportMixedWithManualImport, lazyImportErrors (lazy_imports/lazy_auto_imports, java-config) and lazilyInitializingNamespaceOverridesAll (Java reflection) | `test:core/IncludeAndImportTest.java:74` |
| `InterpolationSyntaxTest.java` | 7 | ported | A6 | 7 of 7: the inventory had the dollar and square-bracket methods and halves out (setInterpolationSyntax, java-config); freemarker-rs parses with interpolation_syntax, so every method is ported whole | `test:core/InterpolationSyntaxTest.java:39` |
| `InterpretAndEvalTemplateNameTest.java` | 2 | ported | A4 | 2 of 2: testInterpret230 (.current/.main_template_name and relative #include inside ?interpret/?eval) and testInterpret2326 (the same body at ici 2.3.26) | `test:core/InterpretAndEvalTemplateNameTest.java:39` |
| `InterpretSettingInheritanceTest.java` | 3 | ported | A6 | 3 of 3, every block: the inventory had the SQUARE/AUTO_DETECT tag syntax and whitespace_stripping=false blocks out (java-config); freemarker-rs parses with tag_syntax and whitespace_stripping | `test:core/InterpretSettingInheritanceTest.java:48` |
| `IteratorIssuesTest.java` | 10 | ported (partial) | A8 | testHasContentAndListDOW230, testListAndHasContentDOW230 (Iterator under DOW 2.3.0); the 8 BeansWrapper / DOW 2.3.23 variants are object-wrapper | `test:core/IteratorIssuesTest.java:129` |
| `JSONParserTest.java` | 9 | ported | A7 | JSON parser backing ?eval_json (objects, lists, strings, numbers, errors) | `test:core/JSONParserTest.java:44` |
| `LambdaParsingTest.java` | 1 | ported | A8 | lambda operator precedence in ?filter | `test:core/LambdaParsingTest.java:30` |
| `LamdaAndEscapeTest.java` | 2 | ported | A8 | #escape placeholder substitution vs lambda params | `test:core/LamdaAndEscapeTest.java:30` |
| `LazilyGeneratedCollectionTest.java` | 12 | out of scope | - | jvm: asserts Java-side access traces ([iterator][hasNext][get n]) of Monitored* TemplateModel fixtures, at ici 2.3.29 + DOW 2.3.28 non-legacy collections; nothing template-visible under Keycloak | `test:core/LazilyGeneratedCollectionTest.java:51` |
| `LegacyFMParserConstructorsTest.java` | 2 | out of scope | - | java-api: calls FMParser constructors / createExpressionParser directly, no template output | `test:core/LegacyFMParserConstructorsTest.java:27` |
| `ListBreakContinueTest.java` | 2 | ported | A4 | #break/#continue in #list over sequence and hash, ici-independent; the ImmutableSet (collection) and NonEx2Hash data variants collapse to SimpleSequence/SimpleHash under DOW 2.3.0 but expected outputs are the same | `test:core/ListBreakContinueTest.java:48` |
| `ListErrorsTest.java` | 9 | ported | A5 | 9 of 9: valid/invalid #list/#items/#sep/?index parse and runtime errors at ici 2.3.0, and testNonEx2NonStringKey with Listables.NonEx2MapAdapter reproduced as a Rust model | `test:core/ListErrorsTest.java:37` |
| `ListWithStreamLikeBuiltinsTest.java` | 2 | ported | A8 | lambda scope and #list laziness of ?map at ici 2.3.0; only number_format/boolean_format set, both template-settable | `test:core/ListWithStreamLikeBuiltinsTest.java:40` |
| `MapBiTest.java` | 8 | ported | A8 | 8 of 8: ?map with lambda/function/bean method, number and bean elements, lazy built-ins, error messages; testNonSequenceInput's ImmutableSet is a DefaultNonListCollectionAdapter as the class's DOW 2.3.28 (forceLegacyNonListCollections=false) makes it | `test:core/MapBiTest.java:72` |
| `MinMaxBITest.java` | 3 | ported | A8 | ?min/?max at ici-independent semantics; drop the DefaultIterableAdapter (exposeAsSeq=false) half of basicsTest (object-wrapper); right-unbounded-range error is ici-independent (main:core/BuiltInsForSequences.java:929) | `test:core/MinMaxBITest.java:64` |
| `MiscErrorMessagesTest.java` | 7 | ported (partial) | A5 | 6 of 7 in scope (string index, {}[10] ?api hint text, arithmetic line number, ++/+= scope messages, assign-in namespace errors); wrongTemplateNameFormat out: sets TemplateNameFormat.DEFAULT_2_4_0 (java-config) | `test:core/MiscErrorMessagesTest.java:35` |
| `NullTransparencyTest.java` | 2 | ported | A8 | 2 of 2: lambda args and loop-variable null fallback on the 2.3.0 DOW (Lists/Maps with nulls), both with the default fallback_on_null_loop_variable=true and after setFallbackOnNullLoopVariable(false) | `test:core/NullTransparencyTest.java:83` |
| `NumberBiTest.java` | 2 | ported | A7 | 2 of 2: ?number?c at the class's ici 2.3.21, the INF/-Infinity/NaN expectations included (LegacyCFormat's 2.3.21 prototype) | `test:core/NumberBiTest.java:55` |
| `NumberFormatTest.java` | 18 | ported (partial) | A9 | 3 of 18, each in part: testCFormatOfSpecialNumbers (its template assertions at every ici; the deprecated Environment.getCNumberFormat() assertion is Java API), testIcIAndEscaping (the half after setCustomNumberFormats(emptyMap())), testUnknownCustomFormat (its messages, not the cause class); the other 15 need custom_number_formats, AliasTemplateNumberFormatFactory/TemplateConfiguration, Environment Java API or a Java TemplateNumberModel returning null (java-config). The human-audience NaN is JDK 21's `NaN` | `test:core/NumberFormatTest.java:59` |
| `ObjectBuilderSettingsTest.java` | 22 | out of scope | - | java-config: _ObjectBuilderSettingEvaluator Java-API expressions for configuring objects from setting strings; templates cannot reach it | `test:core/ObjectBuilderSettingsTest.java:67` |
| `OptInTemplateClassResolverTest.java` | 4 | out of scope | - | java-config: OptInTemplateClassResolver; Keycloak uses UNRESTRICTED new_builtin_class_resolver | `test:core/OptInTemplateClassResolverTest.java:53` |
| `OutputFormatTest.java` | 33 | ported (partial) | A1 | 24 of 33 in scope (#ftl outputFormat/autoEsc headers, #outputformat/#autoesc/#noautoesc, ?esc/?no_esc/?markup_string, MO concat, interpolation in string literals, banned built-ins incl. ici 2.3.0 loop; testNumericalInterpolation and testOutputFormatDirective minus custom 'dummy' format); out: testOutputFormatSettingLayers, testStandardFileExtensions*, x4, testAutoEscapingSettingLayers, testUnparsedTemplate, testMixedContent, testAutoEscPolicy (template configurations, cfg output_format/auto_escaping_policy, custom OFs, ici 2.3.24 .ftlh/.ftlx); base cfg is ici 2.3.24 but asserted behaviour is ici-independent | `test:core/OutputFormatTest.java:1037` |
| `ParseTimeParameterBIErrorMessagesTest.java` | 2 | ported | A5 | ?then/?switch parse-time parameter errors at ici 2.3.0 | `test:core/ParseTimeParameterBIErrorMessagesTest.java:34` |
| `ParsingErrorMessagesTest.java` | 6 | ported | A5 | 6 of 6: both tag syntaxes of every assertErrorContainsAS, testNestingErrors and the setInterpolationSyntax variants (freemarker-rs parses with tag_syntax and interpolation_syntax; cfg ici 2.3.21) | `test:core/ParsingErrorMessagesTest.java:41` |
| `RTFOutputFormatTest.java` | 8 | ported (partial) | A1 | 5 of 8 (testOutputMO, testOutputString, testGetMarkup, testConcat, testEscaplePlainText): the RTF escaping a template reaches with `<#outputformat "RTF">` / `<#ftl output_format="RTF">` (main/javacc/FTL.jj:4546); testFromPlainTextByEscaping, testFromMarkup, testGetMimeType check Java model internals (as HTMLOutputFormatTest) | `test:core/RTFOutputFormatTest.java:37` |
| `SequenceBuiltInTest.java` | 3 | ported | A8 | 3 of 3: testWithSequence ((11..)?sequence at ici 2.3.23 included), testWithCollection and testWithCollectionEx through freemarker-rs's DefaultIterableAdapter/DefaultNonListCollectionAdapter | `test:core/SequenceBuiltInTest.java:90` |
| `SettingDirectiveTest.java` | 1 | out of scope | - | java-api: checks PropertySetting.SETTING_NAMES is sorted | `test:core/SettingDirectiveTest.java:32` |
| `SpecialVariableTest.java` | 4 | ported | A9 | 4 of 4: testNamesSorted, testVersion, testIncompationImprovements, testAutoEsc with every auto_escaping_policy and the PlainText cfg output format | `test:core/SpecialVariableTest.java:47` |
| `SQLTimeZoneTest.java` | 10 | ported | A10 | 10 of 10: freemarker-rs models java.sql.Date/Time/Timestamp and sql_date_and_time_time_zone, so the java.sql columns are ported too (cfg ici 2.3.21); the JVM default time zone of the two testWithDefaultTZ* methods is replaced by an explicit time_zone GMT+02 (what the configuration then holds) | `test:core/SQLTimeZoneTest.java:142` |
| `StringLiteralInterpolationTest.java` | 7 | ported (partial) | A6 | 6 of 7: basics, legacy escaping/length glitches, errors, #escape, iciInheritanceBugFixed first half (ici 2.3.23 = 2.3.0 broken behaviour; 2.3.24 half out); markup out: needs custom_number_formats '@G' (java-config) | `test:core/StringLiteralInterpolationTest.java:36` |
| `TabSizeTest.java` | 4 | ported | A5 | 4 of 4: column numbers in parse errors, ?eval, ?interpret and string-literal interpolation at the default tab_size=8 and the setTabSize(1/4/16) halves (TemplateTest::tab_size) | `test:core/TabSizeTest.java:44` |
| `TagSyntaxVariationsTest.java` | 1 | ported | A6 | 1 of 1 (JUnit 3 TestCase whose only test method is `test()`; the inventory counted the private test(cfg, template, expected) helper too): every permutation, cfgBuggy (2.3.0) and cfgFixed (ici 2.3.19) under ANGLE_BRACKET, SQUARE_BRACKET and AUTO_DETECT tag_syntax | `test:core/TagSyntaxVariationsTest.java:64` |
| `TakeWhileAndDropWhileBiTest.java` | 4 | ported | A8 | ?takeWhile/?dropWhile with lambdas over Lists (sequences under any DOW), snake_case names | `test:core/TakeWhileAndDropWhileBiTest.java:98` |
| `TemplateConfigurationTest.java` | 20 | out of scope | - | java-config: TemplateConfiguration objects and their setting merge/apply API | `test:core/TemplateConfigurationTest.java:308` |
| `TemplateConfigurationWithTemplateCacheTest.java` | 6 | out of scope | - | java-config: TemplateConfigurationFactory applied through TemplateCache (encoding, locale, attributes) | `test:core/TemplateConfigurationWithTemplateCacheTest.java:126` |
| `TemplateLevelSettings.java` | 1 | out of scope | - | java-api: Template.setBooleanFormat on cached included/imported templates, comparing ici 2.3.21 vs 2.3.22; not run by build | `test:core/TemplateLevelSettings.java:98` |
| `TemplateNameSpecialVariablesTest.java` | 9 | ported | A2 | 9 of 9 (the inventory kept 7/9 and only the 2.3.0 iteration of the version loops; testTemplateName2322/2323 and all three loop versions are ported and pass, one version check in `.template_name`): testTemplateName230, testTemplateName2322/2323, testMainTemplateName/testCurrentTemplateName, testInAdhocTemplate and testInInterpretTemplate (named-template parts), testArgumentBugWith*; fixture sets whitespace_stripping=false (java-config, templates likely unaffected) and uses StringTemplateLoader for include/import | `test:core/TemplateNameSpecialVariablesTest.java:91` |
| `TemplateTransformModelTest.java` | 4 | out of scope | - | java-api: test-only TemplateTransformModel/TransformControl writer implementations (close/onError, ici 2.3.26/2.3.27); Keycloak hands no transforms | `test:core/TemplateTransformModelTest.java:41` |
| `TemplatGetEncodingTest.java` | 1 | out of scope | - | java-api: Template.getEncoding and cache identity with default_encoding ISO-8859-2 | `test:core/TemplatGetEncodingTest.java:50` |
| `ThreadInterruptingSupportTest.java` | 1 | out of scope | - | jvm: Thread.interrupt of a running template | `test:core/ThreadInterruptingSupportTest.java:83` |
| `TruncateBuiltInTest.java` | 8 | ported | A7 | 8 of 8: ?truncate/_c/_w/_m variants under HTML output format, as Keycloak's *.ftl, and the setTruncateBuiltinAlgorithm halves of testSettingHasEffect and testDifferentMarkupSeparatorSetting (TemplateTest::truncate_builtin_algorithm) | `test:core/TruncateBuiltInTest.java:52` |
| `TypeErrorMessagesTest.java` | 3 | ported (partial) | A5 | 2 of 3: testNumericalBinaryOperator, testGetterMistake (BeanModel method hints); testXMLTypeMismarches out (xml-dom) | `test:core/TypeErrorMessagesTest.java:56` |
| `UncheckedExceptionHandlingTest.java` | 4 | out of scope | - | java-api: Java exception classes thrown by test TemplateMethodModelEx/TemplateDirectiveModel, wrap_unchecked_exceptions setting and ici 2.3.26/2.3.27 | `test:core/UncheckedExceptionHandlingTest.java:57` |
| `UnclosedCommentTest.java` | 2 | ported | A6 | 2 of 2: testLegacyBehavior (ici 2.3.20 = 2.3.0) and testFixedBehavior (ici 2.3.21; freemarker-rs parses with incompatible_improvements) | `test:core/UnclosedCommentTest.java:46` |
| `WhitespaceStrippingTest.java` | 3 | ported | A6 | 3 of 3: stripped and non-stripped (setWhitespaceStripping(false)) expectations of every method (cfg ici 2.3.21) | `test:core/WhitespaceStrippingTest.java:40` |
| `WithArgsBuiltInTest.java` | 18 | ported | A4 | 18 of 18: ?with_args/?with_args_last on macros, functions, bean methods (callables.ftl auto-included as upstream's createConfiguration does); testLegacyMethod and testTemplateDirectiveModel/WithArgsLast too, their test-class Java models reproduced as Rust models (MethodModel::wants_strings, DirectiveModel) | `test:core/WithArgsBuiltInTest.java:92` |
| `XHTMLOutputFormatTest.java` | 4 | ported (partial) | A1 | 3 of 4 (testOutputMO, testOutputString, testEscaplePlainText): XHTML escaping reachable via `<#outputformat "XHTML">` (main/javacc/FTL.jj:4546); testGetMimeType is Java-only | `test:core/XHTMLOutputFormatTest.java:36` |
| `XMLOutputFormatTest.java` | 4 | ported (partial) | A1 | 3 of 4 (testOutputMO, testOutputString, testEscaplePlainText): XML escaping reachable via `<#outputformat "XML">` (main/javacc/FTL.jj:4546); testGetMimeType is Java-only | `test:core/XMLOutputFormatTest.java:36` |

### `template/` (25 classes)

| Class | Tests | Verdict | Area | Reason | Citation |
|---|---|---|---|---|---|
| `ActualNamingConvetionTest.java` | 3 | ported | A6 | 3 of 3: every row, the explicit LEGACY/CAMEL_CASE setNamingConvention rows included (freemarker-rs parses with naming_convention); asserted via the getActualNamingConvention getter | `test:template/ActualNamingConvetionTest.java:60` |
| `ActualTagSyntaxTest.java` | 3 | ported | A6 | 3 of 3: every row, the AUTO_DETECT and SQUARE_BRACKET cfg rows included (freemarker-rs parses with tag_syntax) | `test:template/ActualTagSyntaxTest.java:38` |
| `ConfigurationTest.java` | 58 | ported (partial) | A5 | 3 of 58 (a JUnit 3 TestCase, so every public test* method runs: 58, not the 21 @Test annotations the inventory counted): testShowErrorTips (default half: the message contains "Tip:"; setShowErrorTips(false) half out), testApiBuiltinEnabled (?api fails naming api_builtin_enabled at ici 2.3.0 and 2.3.22; setAPIBuiltinEnabled(true) half out), testSetBooleanFormat ("yes,no"/"c"; the Java-setter comma error out); the other 55 are Java Configuration API, ici defaults, other loaders, template configurations, custom formats, MemberAccessPolicy, setting-name tables | `test:template/ConfigurationTest.java:1460` |
| `CustomAttributeTest.java` | 7 | ported (partial) | A6 | 3 in scope: testFtlHeader, testFtl2Header, testFtl3Header (#ftl attributes={...} header parse and value conversion; values read back through the Java getter); testStringKey, testRemoveFromEmptySet, testObjectKey, testScopes are CustomAttribute Java API (java-api) | `test:template/CustomAttributeTest.java:102` |
| `DefaultObjectWrapperTest.java` | 24 | ported (partial) | A3 | 3 of 24, at the DOW 2.3.0 (OW0) or ici-independent rows only: testIteratorWrapping (OW0: Iterator wrapped as SimpleCollection, "can be listed only once"), testCharKeyFallback (OW0 iteration: Map<Character> reached by 1-char key, "String key" error for TreeMap), testLegacyNonListCollectionWrapping (upstream wraps with OW22; a non-List collection becomes a SimpleSequence at 2.3.0 just the same, which is what is ported); everything else is DOW >= 2.3.22 adapters, iterable_support, builder/ici breakpoints, DOM/Jython wrapping (object-wrapper) | `test:template/DefaultObjectWrapperTest.java:68` |
| `ExceptionTest.java` | 4 | ported (partial) | A5 | 2 of 4 in scope: testTemplateExceptionLocationInformation (localized lookup foo_en.ftl, error line/column and message naming source), testParseExceptionLocationInformation (ici 2.3.21 but ici-independent parse error location/message); testParseExceptionSerializable and testTemplateErrorSerializable out (jvm: Java serialization) | `test:template/ExceptionTest.java:71` |
| `GetSourceTest.java` | 1 | out of scope | - | java-api: Template.getSource and setTabSize, no template-visible output | `test:template/GetSourceTest.java:39` |
| `IncudeFromNamelessTest.java` | 1 | ported | A2 | #include relative and /absolute paths and #import from a nameless template resolve against the root, ici 2.3.0 | `test:template/IncudeFromNamelessTest.java:36` |
| `JavaCCExceptionAsEOFFixTest.java` | 4 | out of scope | - | jvm: IOException/RuntimeException/Error thrown by a java.io.Reader during parse | `test:template/JavaCCExceptionAsEOFFixTest.java:90` |
| `MistakenlyPublicImportAPIsTest.java` | 1 | out of scope | - | java-api: Template.getImports/addImport and Environment.setVariable of Namespace objects | `test:template/MistakenlyPublicImportAPIsTest.java:44` |
| `MistakenlyPublicMacroAPIsTest.java` | 3 | out of scope | - | java-api: Template.getMacros/addMacro copying Macro objects between templates | `test:template/MistakenlyPublicMacroAPIsTest.java:41` |
| `NullConfigurationTest.java` | 1 | out of scope | - | java-api: deprecated Template constructor without Configuration (NPE regression) | `test:template/NullConfigurationTest.java:30` |
| `SimpleObjectWrapperTest.java` | 5 | out of scope | - | object-wrapper: SimpleObjectWrapper, not Keycloak's DefaultObjectWrapper | `test:template/SimpleObjectWrapperTest.java:49` |
| `StaticObjectWrappersTest.java` | 1 | out of scope | - | java-api: asserts ObjectWrapper static constants are non-null | `test:template/StaticObjectWrappersTest.java:30` |
| `TemplateConstructorsTest.java` | 1 | out of scope | - | java-api: Template constructor overloads, getName/getSourceName/getEncoding | `test:template/TemplateConstructorsTest.java:45` |
| `TemplateLanguageVersionTest.java` | 1 | out of scope | - | java-api: Template.getTemplateLanguageVersion getter per ici; no template-visible output | `test:template/TemplateLanguageVersionTest.java:56` |
| `TemplateLookupStrategyTest.java` | 7 | ported (partial) | A2 | 4 of 7 in scope: testDefaultStrategy (default localized lookup order, _xx_YY suffixes, name normalization; the inventory dropped the `setLocalizedLookup(false)` rows as java-config; freemarker-rs has `Configuration::localized_lookup` already (template suite), so they are kept), testAcquisition (* acquisition paths), testNonparsed (parse=false lookup, reachable via #include parse=false), testParseError (error names the localized source); testSetSetting, testCustomStrategy, testCustomLookupCondition out (java-config: custom TemplateLookupStrategy) | `test:template/TemplateLookupStrategyTest.java:88` |
| `TemplateNotFoundMessageTest.java` | 7 | ported (partial) | A5 | 1 of 7 in scope: testOtherMessageDetails at ici 2.3.0 (not-found reasons: ../ above root, null char, backslash warning, "normalized" x/y; custom lookup strategy and custom lookup condition parts out); per-loader messages (File/Class/Webapp/String/Multi) and default-loader message out (java-config) | `test:template/TemplateNotFoundMessageTest.java:115` |
| `utility/ConstantsTest.java` | 1 | out of scope | - | java-api: Constants.EMPTY_HASH put into the data model from Java; Keycloak never passes it | `test:template/utility/ConstantsTest.java:32` |
| `utility/DateUtilTest.java` | 15 | ported | A10 | ISO 8601/XML Schema date formatting and parsing behind ?iso_*, date_format "iso"/"xs", ?date/?time/?datetime parsing, and time_zone name parsing (<#setting time_zone>); runs with default TZ Europe/Prague; testParseXSDateTimeFTLAndJavax compares against javax DatatypeFactory, expected values must be materialized | `test:template/utility/DateUtilTest.java:68` |
| `utility/DeepUnwrapTest.java` | 1 | out of scope | - | java-api: DeepUnwrap.unwrap of a TemplateHashModelEx2 built with DOW 2.3.27 | `test:template/utility/DeepUnwrapTest.java:38` |
| `utility/NumberUtilTest.java` | 3 | out of scope | - | java-api: internal NumberUtil helpers (getSignum, isBigDecimalInteger, toIntExact) with no direct template-visible output | `test:template/utility/NumberUtilTest.java:33` |
| `utility/StringUtilTest.java` | 21 | ported (partial) | A7 | 17 of 21 in scope: JS/JSON string escaping (?js_string, ?json_string, c_format string quoting), HTML/XHTML/XML/RTF escaping (output formats, ?html etc.), jQuote/jQuoteNoXSS (error messages), FTL string literal enc/dec (string literal parsing); out: testSameStringsReturned (object identity), testTrim, testIsTrimmedToEmpty (internal char[] helpers), testGlobToRegularExpression (template-configuration matchers only) | `test:template/utility/StringUtilTest.java:46` |
| `utility/TemplateModelUtilTest.java` | 5 | out of scope | - | java-api: TemplateModelUtil key-value-pair iterators over DOW 2.3.28 DefaultMapAdapter and custom TemplateHashModelEx; Java utility API | `test:template/utility/TemplateModelUtilTest.java:46` |
| `VersionTest.java` | 10 | out of scope | - | java-api: freemarker.template.Version parsing/comparison | `test:template/VersionTest.java:33` |

### `cache/` (6 classes)

| Class | Tests | Verdict | Area | Reason | Citation |
|---|---|---|---|---|---|
| `FileTemplateLoaderTest.java` | 5 | out of scope | - | java-config: FileTemplateLoader (security checks, case-sensitivity emulation); Keycloak uses a URLTemplateLoader subclass | `test:cache/FileTemplateLoaderTest.java:42` |
| `MultiTemplateLoaderTest.java` | 3 | out of scope | - | java-config: MultiTemplateLoader/StringTemplateLoader stickiness; Keycloak never uses MultiTemplateLoader | `test:cache/MultiTemplateLoaderTest.java:40` |
| `TemplateCacheTest.java` | 9 | ported (partial) | A2 | 4 of 9 in scope: testManualRemovalI18ed (localized lookup order 1_en_US/1_en/1 only; removeTemplateFromCache is Java API), testWrongEncodingReload and testEncodingSelection (localized lookup + #ftl encoding header override; per-locale setEncoding is Java config), testTemplateNameFormatExceptionAndBackwardCompatibility (2.3.0 name format: "../x" is not-found, 2.4 half out); cached-exception/not-found, manual removal, update delay, StrongCacheStorage and ici-2.3.21 URLConnection caching (ClassTemplateLoader) are out | `test:cache/TemplateCacheTest.java:175` |
| `TemplateConfigurationFactoryTest.java` | 6 | out of scope | - | java-config: TemplateConfigurationFactory / template configurations, never set by Keycloak | `test:cache/TemplateConfigurationFactoryTest.java:35` |
| `TemplateNameFormatTest.java` | 5 | ported (partial) | A2 | 4 of 5 in scope: testToRootBasedName, testNormalizeRootBasedName, testRootBasedNameToAbsoluteName (DEFAULT_2_3_0 assertions only; include/import relative path resolution and normalization), testBackslashNotSpecialWith23 (backslash not special + localized lookup names under default format); DEFAULT_2_4_0 assertions and testBackslashNotAllowedWith24 out (java-config template_name_format) | `test:cache/TemplateNameFormatTest.java:47` |
| `TemplateSourceMatcherTest.java` | 7 | out of scope | - | java-config: PathGlob/FileName/Extension/Regex matchers exist only for template configurations, which Keycloak never sets | `test:cache/TemplateSourceMatcherTest.java:31` |

### `manual/` (8 classes)

| Class | Tests | Verdict | Area | Reason | Citation |
|---|---|---|---|---|---|
| `AbsoluteTemplateNameBIExample.java` | 1 | ported | A2 | not-run by Ant (not *Test.java); exercises ?absolute_template_name(.caller_template_name), .get_optional_template, t.exists/t.include with relative, ../ and / include paths; carry dir/*.ftl and .out verbatim | `test:manual/AbsoluteTemplateNameBIExample.java:29` |
| `AutoEscapingExample.java` | 8 | ported | A1 | not-run by Ant (not *Test.java); HTML auto-escaping, ?no_esc/?esc/?markup_string, #outputformat HTML/XML/RTF, capture, string literal/concat escaping; ExamplesTest runs at ici 2.3.32 and .ftlh relies on recognize_standard_file_extensions, but the escaping asserted is ici-independent (Keycloak's *.ftl are HTML output format) | `test:manual/ExamplesTest.java:42` |
| `ConfigureOutputFormatExamples.java` | 1 | out of scope | - | java-config: not-run by Ant (not *Test.java); output format assigned via setTemplateConfigurations/ConditionalTemplateConfigurationFactory and properties files | `test:manual/ConfigureOutputFormatExamples.java:50` |
| `CustomFormatsExample.java` | 3 | out of scope | - | java-config: not-run by Ant (not *Test.java); custom_number_formats/custom_date_formats (@price, @base, @ua) registered from Java | `test:manual/CustomFormatsExample.java:49` |
| `GettingStartedExample.java` | 1 | out of scope | - | java-api: not-run by Ant (not *Test.java) and not an ExamplesTest; ClassTemplateLoader demo that prints to System.out with no assertion | `test:manual/GettingStartedExample.java:47` |
| `TemplateConfigurationExamples.java` | 3 | out of scope | - | java-config: not-run by Ant (not *Test.java); TemplateConfiguration factories, per-pattern encoding/output format, setSharedVariable and properties files | `test:manual/TemplateConfigurationExamples.java:49` |
| `WithArgsExamples.java` | 1 | ported | A4 | not-run by Ant (not *Test.java); ?with_args(.args) macro delegation; ici-independent | `test:manual/WithArgsExamples.java:31` |
| `WithArgsLastExamples.java` | 1 | ported | A4 | not-run by Ant (not *Test.java); ?with_args/?with_args_last on functions and macros with catch-all params, .args listing; ici-independent | `test:manual/WithArgsLastExamples.java:31` |

### `test/` (1 classes)

| Class | Tests | Verdict | Area | Reason | Citation |
|---|---|---|---|---|---|
| `RuntimeEnvironmentReporterTest.java` | 1 | out of scope | - | jvm: logs Java runtime environment, no assertion | `test:test/RuntimeEnvironmentReporterTest.java:34` |

### `ext/` (40 classes)

| Class | Tests | Verdict | Area | Reason | Citation |
|---|---|---|---|---|---|
| `beans/BeansAPINewInstanceTest.java` | 1 | out of scope | - | java-api: tests _BeansAPI.newInstance constructor selection at a 2.3.21 BeansWrapper; ?new goes through BeansWrapper.newInstance instead, and only for TemplateModel classes | `test:ext/beans/BeansAPINewInstanceTest.java:28` |
| `beans/BeansWrapperBasics.java` | 1 | out of scope | - | java-api: checks that BeansWrapper products return an APIModel from getAPI() (?api support), but api_builtin_enabled is false in Keycloak; also setSimpleMapWrapper; not-run (Ant only runs *Test.java/*TestSuite.java, build.xml:427-433) | `test:ext/beans/BeansWrapperBasics.java:40` |
| `beans/BeansWrapperCachesTest.java` | 1 | out of scope | - | jvm: introspection-cache invalidation when wrapper settings or a MethodAppearanceFineTuner change | `test:ext/beans/BeansWrapperCachesTest.java:38` |
| `beans/BeansWrapperMiscTest.java` | 3 | out of scope | - | object-wrapper: booleansTest wraps Boolean with a plain BeansWrapper (BooleanModel hash, exposure levels; DOW makes TemplateBooleanModel instead); java8Indexed* run at ici 2.3.26/2.3.27 and cover JVM indexed-property introspection | `test:ext/beans/BeansWrapperMiscTest.java:57` |
| `beans/BeansWrapperReadOnlyTest.java` | 2 | out of scope | - | java-api: setters of wrapper objects that are write-protected (read-only) must throw | `test:ext/beans/BeansWrapperReadOnlyTest.java:47` |
| `beans/BeansWrapperSingletonsTest.java` | 4 | out of scope | - | jvm: BeansWrapperBuilder/DefaultObjectWrapperBuilder equality, singleton caching per class loader, and memory release | `test:ext/beans/BeansWrapperSingletonsTest.java:59` |
| `beans/CommonSupertypeForUnwrappingHintTest.java` | 11 | ported (partial) | A3 | in scope: the pre-2.3.21 (buggy) overloaded unwrapping-hint supertype rules testSame, testInterfaces, testArrayAndOther, testBuggyInterfaces, testArrayAndDifferentArrayBuggy, testBuggyPrimitive, testBuggyMisc (7 of 11; buggy = BeansWrapper 2.3.20, the mode Keycloak's ici 2.3.0 uses; the class has 11 test methods, the 3 private testSame/testInterfaces/testArrayAndOther(oms) helpers are not tests); the *Fixed* methods and the `fixed` calls of the three shared helpers (2.3.21 bugfixed) are out (ici) | `test:ext/beans/CommonSupertypeForUnwrappingHintTest.java:32` |
| `beans/DefaultMemberAccessPolicyTest.java` | 7 | out of scope | - | jvm: unit tests of DefaultMemberAccessPolicy rules on JDK classes (Thread, Class, ClassLoader, Method, URL) through reflection; no template involved | `test:ext/beans/DefaultMemberAccessPolicyTest.java:37` |
| `beans/DefaultObjectWrapperMemberAccessPolicyTest.java` | 18 | ported (partial) | A3 | in scope (4): testMethodsWithDefaultMemberAccessPolicy, testFieldsWithDefaultMemberAccessPolicy, testGenericGetWithDefaultMemberAccessPolicy, testToString2. These cover what a default DOW exposes on a POJO: methods and static methods, getX both as property and as method, no public fields, get(String) as generic getter, toString. The default policy does not depend on ici (main:ext/beans/DefaultMemberAccessPolicy.java:58-62), so the DOW 2.3.30 used is fine. Out: the custom/whitelist/legacy-policy, EXPOSE_ALL, exposeFields, statics and ?api methods (object-wrapper), and the Thread blacklist and constructor-policy methods (jvm) | `test:ext/beans/DefaultObjectWrapperMemberAccessPolicyTest.java:56` |
| `beans/EnumModelsTest.java` | 1 | out of scope | - | java-api: BeansWrapper.getEnumModels() hash and clearClassIntrospectionCache; templates only reach it if Java puts it in the data model, which Keycloak never does | `test:ext/beans/EnumModelsTest.java:43` |
| `beans/ErrorMessagesTest.java` | 2 | ported | A3 | POJO bean error messages, both at BeansWrapper ici 2.3.0 (same POJO wrapping as Keycloak's DOW 2.3.0): a getter that throws ("existing sub-variable"), and passing markup_output to String/Date/overloaded/varargs POJO methods (the "?markup_string" Tip, "No compatible overloaded"). The markupOutputParameter loop also runs at 2.3.24; port only its 2.3.0 pass | `test:ext/beans/ErrorMessagesTest.java:42` |
| `beans/FineTuneMethodAppearanceTest.java` | 4 | out of scope | - | object-wrapper: DefaultObjectWrapper subclasses that override finetuneMethodAppearance, plus setExposeFields(true) | `test:ext/beans/FineTuneMethodAppearanceTest.java:55` |
| `beans/GetPropertyNameFromReaderMethodNameTest.java` | 1 | ported | A3 | bean property names derived from reader method names (getFoo->foo, getFOo->FOo, isFoo only for boolean); this decides which property names templates see on Keycloak POJO beans, independent of ici | `test:ext/beans/GetPropertyNameFromReaderMethodNameTest.java:29` |
| `beans/IsApplicableTest.java` | 4 | out of scope | - | ici: every ArgumentTypes is built with bugfixed=true (2.3.21+ overload mode) | `test:ext/beans/IsApplicableTest.java:39` |
| `beans/IsMoreSpecificParameterTypeTest.java` | 2 | ported (partial) | A3 | 1 of 2: testBuggy, the pre-2.3.21 overload specificity that Keycloak's ici 2.3.0 uses (called with bugfixed=false at main:ext/beans/OverloadedMethodsSubset.java:253); its second half passes bugfixed=true, as upstream does, and is kept verbatim; testFixed is out (ici, 2.3.21 mode) | `test:ext/beans/IsMoreSpecificParameterTypeTest.java:66` |
| `beans/Java8BeansWrapperBridgeMethodsTest.java` | 3 | out of scope | - | jvm: JVM bridge methods and default methods during class introspection, at BeansWrapper 2.3.26 | `test:ext/beans/Java8BeansWrapperBridgeMethodsTest.java:50` |
| `beans/Java8BeansWrapperTest.java` | 2 | out of scope | - | jvm: whether Java 8 interface default methods show up as bean members (setTreatDefaultMethodsAsBeanMembers); this is reflection-level introspection, while Rust beans declare their members explicitly | `test:ext/beans/Java8BeansWrapperTest.java:39` |
| `beans/Java9InstrospectorBugWorkaroundTest.java` | 1 | out of scope | - | jvm: workaround for a Java 9 java.beans.Introspector bug on java.nio.file.Path | `test:ext/beans/Java9InstrospectorBugWorkaroundTest.java:34` |
| `beans/LegacyDefaultMemberAccessPolicyTest.java` | 3 | out of scope | - | jvm: unit tests of LegacyDefaultMemberAccessPolicy (not the default policy) on JDK classes | `test:ext/beans/LegacyDefaultMemberAccessPolicyTest.java:30` |
| `beans/MemberAccessMonitoringTest.java` | 1 | out of scope | - | object-wrapper: a DefaultObjectWrapper subclass at 2.3.30 with a custom monitoring MemberAccessPolicy | `test:ext/beans/MemberAccessMonitoringTest.java:51` |
| `beans/MemberSelectorListMemberAccessPolicyTest.java` | 13 | out of scope | - | object-wrapper: Whitelist/Blacklist MemberSelectorList policy parsing and matching (MemberAccessPolicy customization) | `test:ext/beans/MemberSelectorListMemberAccessPolicyTest.java:30` |
| `beans/MethodMatcherTest.java` | 4 | out of scope | - | jvm: the reflection MethodMatcher behind the member-selector policies | `test:ext/beans/MethodMatcherTest.java:32` |
| `beans/MethodUtilTest.java` | 3 | out of scope | - | jvm: @TemplateAccessible annotation inheritance, which only feeds WhitelistMemberAccessPolicy | `test:ext/beans/MethodUtilTest.java:33` |
| `beans/MethodUtilTest2.java` | 7 | out of scope | - | jvm: getMethodWithClosestNonSubReturnType, a reflection helper of ClassIntrospector; not-run (Ant only runs *Test.java/*TestSuite.java, build.xml:427-433) | `test:ext/beans/MethodUtilTest2.java:37` |
| `beans/MiscNumericalOperationsTest.java` | 2 | ported (partial) | A3 | 1 of 2: testForceUnwrappedNumberToType, the static numeric coercion of a template number to a POJO method's numeric parameter type, called with bugfixed=false; its OverloadedNumberUtil.IntegerBigDecimal row and seven RationalNumber rows are left out (Number subclasses a host cannot hand freemarker-rs). Out: testForceNumberArgumentsToParameterTypes (OverloadedFixArgsMethods at 2.3.21 bugfixed, ici) | `test:ext/beans/MiscNumericalOperationsTest.java:39` |
| `beans/ModelCacheTest.java` | 2 | out of scope | - | jvm: on/off model cache identity of the wrapper (setUseModelCache) | `test:ext/beans/ModelCacheTest.java:36` |
| `beans/OverloadedNumberUtilTest.java` | 9 | out of scope | - | ici: NumberWithFallbackType coercions and conversion prices are used only in 2.3.21 bugfixed overload mode (main:ext/beans/ArgumentTypes.java:577, OverloadedMethodsSubset.java:113) | `main:ext/beans/ArgumentTypes.java:577` |
| `beans/ParameterListPreferabilityTest.java` | 8 | out of scope | - | ici: compareParameterListPreferability is always called with ArgumentTypes(args, true), i.e. 2.3.21 bugfixed mode | `test:ext/beans/ParameterListPreferabilityTest.java:420` |
| `beans/PrallelObjectIntrospectionTest.java` | 0 | out of scope | - | jvm: multithreaded introspection stress test (no counted methods; inherits from AbstractParallelIntrospectionTest) | `test:ext/beans/PrallelObjectIntrospectionTest.java:25` |
| `beans/PrallelStaticIntrospectionTest.java` | 0 | out of scope | - | jvm: multithreaded statics introspection stress test (no counted methods; inherits from AbstractParallelIntrospectionTest) | `test:ext/beans/PrallelStaticIntrospectionTest.java:25` |
| `beans/StaticModelsTest.java` | 1 | out of scope | - | java-api: BeansWrapper.getStaticModels() hash and cache clearing; Keycloak never puts statics in the data model | `test:ext/beans/StaticModelsTest.java:43` |
| `beans/TypeFlagsTest.java` | 7 | out of scope | - | ici: TypeFlags are computed only in 2.3.21 bugfixed overload mode (main:ext/beans/OverloadedMethodsSubset.java:113,320); the test runs at BeansWrapper 2.3.21 | `test:ext/beans/TypeFlagsTest.java:46` |
| `dom/DOMConvenienceStaticsTest.java` | 7 | out of scope | - | xml-dom: NodeModel/DOM convenience statics; Keycloak never puts a DOM node in the data model | `test:ext/dom/DOMConvenienceStaticsTest.java:26` |
| `dom/DOMSiblingTest.java` | 11 | out of scope | - | xml-dom: sibling navigation of a DOM NodeModel | `test:ext/dom/DOMSiblingTest.java:24` |
| `dom/DOMTest.java` | 5 | out of scope | - | xml-dom: NodeModel wrapping of DOM documents | `test:ext/dom/DOMTest.java:27` |
| `jsp/RealServletContainertTest.java` | 17 | out of scope | - | servlet-jsp: JSP taglib support in a real servlet container | `test:ext/jsp/RealServletContainertTest.java:67` |
| `jsp/TaglibMethodUtilTest.java` | 1 | out of scope | - | servlet-jsp: parsing JSP taglib function signatures | `test:ext/jsp/TaglibMethodUtilTest.java:28` |
| `jsp/TLDParsingTest.java` | 1 | out of scope | - | servlet-jsp: TLD file parsing | `test:ext/jsp/TLDParsingTest.java:52` |
| `servlet/FreemarkerServletTest.java` | 4 | out of scope | - | servlet-jsp: FreemarkerServlet | `test:ext/servlet/FreemarkerServletTest.java:52` |
| `servlet/InitParamParserTest.java` | 3 | out of scope | - | servlet-jsp: parsing FreemarkerServlet init params | `test:ext/servlet/InitParamParserTest.java:37` |

## 5. How each kind runs

- **TemplateTestSuite cases** run end to end in `tests/templatesuite_render.rs`: the upstream `templates/` and
  `expected/` files are used unmodified, the data model is the Rust port of `TemplateTestCase.setUp`
  (`test:test/templatesuite/TemplateTestCase.java:188-454`) with Rust fixtures for `freemarker.test.templatesuite.models.*`,
  and the `assert`/`assertEquals`/`assertFails`/`noOutput` directives come from `test:test/utility/`. An out-of-scope
  case stays in the pin file as `exclude <reason>`, and the tally prints it apart from `fail`.
- **JUnit classes** are ported. Most of the in-scope ones extend `test:test/TemplateTest.java:55`, whose
  `assertOutput(ftl, expected)`, `assertErrorContains(ftl, ...)` and `addTemplate(name, ftl)` map onto one small Rust
  helper over freemarker-rs's `Configuration::keycloak` plus a string loader. Each ported test keeps the upstream
  method name and carries its template and expected strings verbatim, and the file header states ported/total methods. The few non-`TemplateTest` classes in scope (`CoreLocaleUtilsTest`, `JSONParserTest`,
  `StringUtilTest`, `DateUtilTest`, `GetPropertyNameFromReaderMethodNameTest`, the `ext/beans` overload helpers)
  test internal functions. They port as Rust unit tests of the equivalent function, kept only where the function
  decides template-visible output (testing seam 5: Rust unit tests of the equivalent function).
- The `manual/*Example(s)` classes (`test:manual/ExamplesTest.java`) read `*.ftl` + `*.ftl.out` pairs under
  `upstream/src/test/resources/freemarker/manual/`. They can run end to end like the template suite, though
  upstream's own build never runs them.

## 6. In-scope JUnit classes grouped into areas (proposed work areas, in priority order)

Priority follows Keycloak's exposure: HTML auto-escaping and template loading come first, because every stock and
custom theme uses them. Bean access (Keycloak's data model) and the directives come next. Lambdas, numbers and dates
come last, because they wait on java-compat-rs ( `DecimalFormat`/`SimpleDateFormat`). Each area is one
session (40-80 upstream methods, many of them one-line `assertOutput`s). `*` marks a partial class.

1. **A1: output formats and auto-escaping**: 7 classes, 78 upstream methods (in-scope share smaller for partial classes). `CombinedMarkupOutputFormatTest`*, `HTMLOutputFormatTest`*, `OutputFormatTest`*, `RTFOutputFormatTest`*, `XHTMLOutputFormatTest`*, `XMLOutputFormatTest`*, `AutoEscapingExample`.
2. **A2: template loading, names and localized lookup**: 10 classes, 44 upstream methods (in-scope share smaller for partial classes). `AbsoluteTemplateNameBITest`, `CoreLocaleUtilsTest`, `EncodingOverrideTest`, `GetOptionalTemplateTest`, `TemplateNameSpecialVariablesTest`, `TemplateCacheTest`*, `TemplateNameFormatTest`*, `AbsoluteTemplateNameBIExample`, `IncudeFromNamelessTest`, `TemplateLookupStrategyTest`*.
3. **A3: bean wrapping, properties and pre-2.3.21 overloads**: 7 classes, 60 upstream methods (in-scope share smaller for partial classes). `DefaultObjectWrapperTest`*, `CommonSupertypeForUnwrappingHintTest`*, `DefaultObjectWrapperMemberAccessPolicyTest`*, `ErrorMessagesTest`, `GetPropertyNameFromReaderMethodNameTest`, `IsMoreSpecificParameterTypeTest`*, `MiscNumericalOperationsTest`*. Note: shares fixtures with 0463.
4. **A4: directives, macros, include/import and ?with_args**: 12 classes, 69 upstream methods (in-scope share smaller for partial classes). `ArgsSpecialVariableTest`, `AttemptLoggingTest`*, `BreakAndContinuePlacementTest`, `CallerTemplateNameTest`, `CapturingAssignmentTest`, `EndTagSyntaxTest`, `IncludeAndImportTest`*, `InterpretAndEvalTemplateNameTest`, `ListBreakContinueTest`, `WithArgsBuiltInTest`, `WithArgsExamples`, `WithArgsLastExamples`. Note: WithArgsBuiltInTest covers the area's ?with_args.
5. **A5: error messages**: 10 classes, 106 upstream methods (in-scope share smaller for partial classes). `ASTBasedErrorMessagesTest`, `ListErrorsTest`, `MiscErrorMessagesTest`*, `ParseTimeParameterBIErrorMessagesTest`, `ParsingErrorMessagesTest`, `TabSizeTest`, `TypeErrorMessagesTest`*, `ConfigurationTest`*, `ExceptionTest`*, `TemplateNotFoundMessageTest`*.
6. **A6: parser, syntax and header settings**: 11 classes, 53 upstream methods (in-scope share smaller for partial classes). `CamelCaseTest`, `HeaderParsingTest`, `InterpolationSyntaxTest`, `InterpretSettingInheritanceTest`, `StringLiteralInterpolationTest`*, `TagSyntaxVariationsTest`, `UnclosedCommentTest`, `WhitespaceStrippingTest`, `ActualNamingConvetionTest`, `ActualTagSyntaxTest`, `CustomAttributeTest`*.
7. **A7: string built-ins, ?eval_json and escaping utilities**: 6 classes, 57 upstream methods (in-scope share smaller for partial classes). `DefaultTruncateBuiltinAlgorithmTest`*, `EvalJsonBuiltInTest`, `JSONParserTest`, `NumberBiTest`, `TruncateBuiltInTest`, `StringUtilTest`*.
8. **A8: lambdas and sequence built-ins**: 10 classes, 42 upstream methods (in-scope share smaller for partial classes). `FilterBiTest`, `IteratorIssuesTest`*, `LambdaParsingTest`, `LamdaAndEscapeTest`, `ListWithStreamLikeBuiltinsTest`, `MapBiTest`, `MinMaxBITest`, `NullTransparencyTest`, `SequenceBuiltInTest`, `TakeWhileAndDropWhileBiTest`. Note: the area asks for FilterBiTest, MapBiTest, MinMaxBITest and TakeWhileAndDropWhileBiTest (here) and WithArgsBuiltInTest (A4); porting them covers the area's lambdas and `?with_args`.
9. **A9: numbers, ?c and number formats**: 7 classes, 47 upstream methods (in-scope share smaller for partial classes). `ArithmeticEngineTest`, `CAndCnBuiltInTest`, `CFormatTemplateTest`*, `CTemplateNumberFormatTest`, `ExtendedDecimalFormatTest`, `NumberFormatTest`*, `SpecialVariableTest`. Note: after the locale work (java-compat-rs DecimalFormat).
10. **A10: dates and time zones**: 3 classes, 39 upstream methods (in-scope share smaller for partial classes). `DateFormatTest`*, `SQLTimeZoneTest`, `DateUtilTest`. Note: after the dates work.

Out-of-scope reasons, by count of the 78 classes: Java API with no template-visible behaviour 30 (e.g.
`test:template/VersionTest.java:33`), JVM introspection/threads/serialization 17, configuration Keycloak never sets and
templates cannot set 14 (template configurations, custom formats, other loaders, class resolvers), non-Keycloak object
wrappers or MemberAccessPolicy customisation 5, ici >= 2.3.21 overload machinery 4 (`test:ext/beans/TypeFlagsTest.java:46`),
servlet/JSP 5 (`ext/servlet`, `ext/jsp`) and XML DOM 3 (`ext/dom`).
