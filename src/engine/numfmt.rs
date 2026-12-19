//! Number formats as `Environment.getTemplateNumberFormatWithoutCache` gives them at incompatible_improvements
//! 2.3.0: `c`/`computer` is `LegacyCFormat`'s 2.3.20 format; any other format string goes to
//! `JavaTemplateNumberFormatFactory` (`number`, `currency`, `percent`: the locale's `NumberFormat` instances; anything
//! else: `ExtendedDecimalFormatParser`, a `DecimalFormat` pattern optionally followed by `;;` or a second `;` and
//! `name=value` parameters). `DecimalFormat`, its symbols and the locale data come from java-compat-rs, with Keycloak's
//! JDK 21 data (`LocaleData::FullJdk21`).

use std::cell::RefCell;
use std::collections::HashMap;

use java_compat::lang::JValue;
use java_compat::text::{DecimalFormat, DecimalFormatSymbols, Locale, LocaleData, NumberFormat, RoundingMode};

use crate::number::Number;

/// `StringUtil.deduceLocale`: language, country and variant separated by `,`, `_` or space (empty tokens skipped),
/// one pair of enclosing `"` removed; with Keycloak's JDK 21 locale data.
pub fn deduce_locale(input: &str) -> Locale {
    let input = if input.starts_with('"') && input.len() >= 2 { &input[1..input.len() - 1] } else { input };
    let mut tokens = input.split([',', '_', ' ']).filter(|t| !t.is_empty());
    let lang = tokens.next().unwrap_or("");
    let country = tokens.next().unwrap_or("");
    let variant = tokens.next().unwrap_or("");
    jdk21(Locale::new(lang, country, variant))
}

/// `locale` with the locale data of Keycloak 26.5.3's JDK 21.
pub fn jdk21(locale: Locale) -> Locale {
    locale.with_data(LocaleData::FullJdk21)
}

/// The JVM default locale in Keycloak's image (en_US), FreeMarker's default `locale` setting.
pub fn default_locale() -> Locale {
    jdk21(Locale::us())
}

/// The `c_format` setting: one of `StandardCFormats` (a template can't name a custom one). What `?c`/`?cn` and the
/// `c` number format produce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CFormat {
    /// `LegacyCFormat`, the default below incompatible_improvements 2.3.32 (Keycloak's 2.3.0). Its number format
    /// follows the configuration's incompatible_improvements, held here (`getLegacyNumberFormat(iciVersion)`): from
    /// 2.3.21 the prototype spells infinity `INF` instead of `∞`.
    Legacy(u32),
    JavaScriptOrJson,
    Json,
    JavaScript,
    Java,
    Xs,
}

impl CFormat {
    /// `LegacyCFormat.INSTANCE` in a configuration of incompatible_improvements `ici`.
    pub fn legacy(ici: u32) -> CFormat {
        CFormat::Legacy(ici)
    }

    /// `Configuration.getDefaultCFormat`: "JavaScript or JSON" from incompatible_improvements 2.3.32, `legacy` below.
    pub fn default_for(ici: u32) -> CFormat {
        if ici >= 2_003_032 { CFormat::JavaScriptOrJson } else { CFormat::legacy(ici) }
    }

    /// The number format of the `c`/`computer` number format string
    /// (`Environment.getCTemplateNumberFormatWithPre2331IcIBug`): below incompatible_improvements 2.3.31 the legacy
    /// c format's number format is its 2.3.20 one, as `?c` was before 2.3.21 ("emulate old bug").
    pub fn with_pre_2_3_31_bug(self) -> CFormat {
        match self {
            CFormat::Legacy(ici) if ici < 2_003_031 => CFormat::Legacy(2_003_020),
            c => c,
        }
    }

    /// `StandardCFormats.STANDARD_C_FORMATS.get(name)` (case-sensitive), in a configuration of incompatible_improvements
    /// `ici`.
    pub fn standard(name: &str, ici: u32) -> Option<CFormat> {
        Some(match name {
            "JavaScript or JSON" => CFormat::JavaScriptOrJson,
            "JSON" => CFormat::Json,
            "JavaScript" => CFormat::JavaScript,
            "Java" => CFormat::Java,
            "XS" => CFormat::Xs,
            "legacy" => CFormat::legacy(ici),
            _ => return None,
        })
    }

    /// `getTemplateNumberFormat(env).formatToPlainText`: `LegacyCFormat`'s 2.3.0 `DecimalFormat`, else
    /// `CTemplateNumberFormat` with the format's infinity and NaN spellings.
    pub fn format_number(self, n: &Number) -> String {
        let (inf, ninf, nan) = match self {
            CFormat::Legacy(ici) => return crate::engine::builtins::format_c(n, ici >= 2_003_021),
            CFormat::JavaScriptOrJson | CFormat::Json | CFormat::JavaScript => ("Infinity", "-Infinity", "NaN"),
            CFormat::Java => match n {
                Number::Float(_) => ("Float.POSITIVE_INFINITY", "Float.NEGATIVE_INFINITY", "Float.NaN"),
                _ => ("Double.POSITIVE_INFINITY", "Double.NEGATIVE_INFINITY", "Double.NaN"),
            },
            CFormat::Xs => ("INF", "-INF", "NaN"),
        };
        c_template_number_format(n, inf, ninf, nan)
    }

    /// `formatString(s, env)`: the string as a literal of the format's language.
    pub fn format_string(self, s: &str) -> String {
        use crate::engine::builtins::{java_string_enc, js_string_enc_full};
        match self {
            CFormat::Legacy(_) | CFormat::JavaScriptOrJson => js_string_enc_full(s, true, true, Some('"')),
            CFormat::Json => js_string_enc_full(s, false, true, Some('"')),
            CFormat::JavaScript => js_string_enc_full(s, true, false, Some('"')),
            CFormat::Java => format!("\"{}\"", java_string_enc(s)),
            // XML auto-escaping is assumed to do the rest.
            CFormat::Xs => s.to_string(),
        }
    }

    /// `getNullString()`.
    pub fn null_string(self) -> &'static str {
        if self == CFormat::Xs { "" } else { "null" }
    }
}

/// The `c_format` the `c` number format stands for when it is the `number_format` setting: `Environment`'s cached
/// default number format (`cachedTemplateNumberFormat`), resolved with the current `c_format` on first use and kept
/// until the `number_format` is set again (`setCFormat` doesn't drop it).
pub fn default_c_format(number_format: &str, cache: &std::cell::Cell<Option<CFormat>>, current: CFormat) -> CFormat {
    if number_format != "c" && number_format != "computer" {
        return current;
    }
    match cache.get() {
        Some(c) => c,
        None => {
            cache.set(Some(current));
            current
        }
    }
}

/// `CTemplateNumberFormat.formatToPlainText`.
fn c_template_number_format(n: &Number, inf: &str, ninf: &str, nan: &str) -> String {
    use crate::number::{BigDecimal, double_to_string, float_to_string};
    match n {
        Number::Double(d) => {
            let d = *d;
            if d == f64::INFINITY {
                return inf.into();
            }
            if d == f64::NEG_INFINITY {
                return ninf.into();
            }
            if d.is_nan() {
                return nan.into();
            }
            if d.floor() == d {
                if d.abs() <= 9007199254740992.0 {
                    return (d as i64).to_string();
                }
            } else {
                let abs = d.abs();
                // `BigDecimal.valueOf(n)` is `new BigDecimal(Double.toString(n))`.
                if abs < 1e-3 && abs > 1e-7 {
                    return BigDecimal::parse(&double_to_string(d)).unwrap().to_java_string();
                }
                if abs >= 1e7 {
                    return BigDecimal::parse(&double_to_string(d)).unwrap().to_plain_string();
                }
            }
            remove_redundant_dot0(&double_to_string(d))
        }
        Number::Float(f) => {
            let f = *f;
            if f == f32::INFINITY {
                return inf.into();
            }
            if f == f32::NEG_INFINITY {
                return ninf.into();
            }
            if f.is_nan() {
                return nan.into();
            }
            if f.floor() == f {
                if f.abs() <= 16777216f32 {
                    return (f as i64).to_string();
                }
            } else {
                let abs = f.abs();
                if abs < 1e-3f32 && abs > 1e-7f32 {
                    return BigDecimal::parse(&float_to_string(f)).unwrap().to_java_string();
                }
            }
            remove_redundant_dot0(&float_to_string(f))
        }
        Number::BigDecimal(bd) => {
            let bd = bd.strip_trailing_zeros();
            if bd.scale <= 0 && bd.scale > -100 { bd.to_plain_string() } else { bd.to_java_string() }
        }
        _ => n.to_java_string(),
    }
}

/// `CTemplateNumberFormat.removeRedundantDot0`: "1.0" to "1", "1.0E20" to "1E20".
fn remove_redundant_dot0(s: &str) -> String {
    if let Some(i) = s.find('.') {
        let rest = &s[i + 1..];
        if let Some(after) = rest.strip_prefix('0') {
            if after.is_empty() {
                return s[..i].to_string();
            }
            if after.starts_with('E') {
                return format!("{}{}", &s[..i], after);
            }
        }
    }
    s.to_string()
}

/// A resolved number format.
#[derive(Clone)]
pub enum NumFormat {
    /// `c` / `computer`: the `c_format`'s number format.
    C(CFormat),
    /// A `JavaTemplateNumberFormat`.
    Java(DecimalFormat),
}

const CACHE_LIMIT: usize = 1024;

thread_local! {
    /// `JavaTemplateNumberFormatFactory.GLOBAL_FORMAT_CACHE`, flushed when it reaches 1024 entries.
    static CACHE: RefCell<HashMap<(String, Locale), DecimalFormat>> = RefCell::new(HashMap::new());
}

/// The format for a format string in a locale (`getTemplateNumberFormatWithoutCache`), in a configuration of
/// incompatible_improvements `ici`; `Err` is the `TemplateValueFormatException`'s message. freemarker-rs has no
/// `custom_number_formats`, so from 2.3.24 a format string of `@` and a letter names an undefined custom format;
/// before, it is a `DecimalFormat` pattern as any other.
pub fn number_format(format: &str, locale: &Locale, c: CFormat, ici: u32) -> Result<NumFormat, String> {
    let mut chars = format.chars();
    if ici >= 2_003_024 && chars.next() == Some('@') && chars.next().is_some_and(char::is_alphabetic) {
        let name: String = format[1..].chars().take_while(|&c| c != ' ' && c != '_').collect();
        return Err(format!("No custom number format was defined with name {}", crate::lexer::jquote(&name)));
    }
    if format == "c" || format == "computer" {
        return Ok(NumFormat::C(c.with_pre_2_3_31_bug()));
    }
    let key = (format.to_string(), locale.clone());
    if let Some(f) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return Ok(NumFormat::Java(f));
    }
    let f = match format {
        "number" => NumberFormat::number_instance(locale),
        "currency" => NumberFormat::currency_instance(locale),
        "percent" => NumberFormat::percent_instance(locale),
        _ => ExtendedParser::parse(format, locale)?,
    };
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= CACHE_LIMIT {
            c.clear();
        }
        c.insert(key, f.clone());
    });
    Ok(NumFormat::Java(f))
}

/// The `java.lang.Number` a `DecimalFormat.format(Object)` receives.
pub fn to_jvalue(n: &Number) -> JValue {
    match n {
        Number::Byte(v) => JValue::Int(*v as i32),
        Number::Short(v) => JValue::Int(*v as i32),
        Number::Int(v) => JValue::Int(*v),
        Number::Long(v) => JValue::Long(*v),
        Number::Float(v) => JValue::Float(*v),
        Number::Double(v) => JValue::Double(*v),
        Number::BigInteger(v) => JValue::BigInteger(v.to_string().into()),
        Number::BigDecimal(v) => JValue::BigDecimal(v.to_java_string().into()),
    }
}

impl NumFormat {
    /// `formatToPlainText`; `Err` is the `UnformattableValueException`'s message (an `ArithmeticException` of
    /// `RoundingMode.UNNECESSARY`).
    pub fn format(&self, n: &Number) -> Result<String, String> {
        match self {
            NumFormat::C(c) => Ok(c.format_number(n)),
            NumFormat::Java(f) => f.format(&to_jvalue(n)).map_err(|e| {
                format!(
                    "This format can't format the {} number. Reason: {}",
                    n.to_java_string(),
                    e.message.unwrap_or_default()
                )
            }),
        }
    }
}

/// `NumericalOutput`'s format (`#{x}`, `#{x; m1M2}`): the locale's number instance without grouping, with the
/// interpolation's fraction digits (0 to 50 without them).
pub fn numerical(n: &Number, min: i32, max: i32, locale: &Locale) -> String {
    let mut f = NumberFormat::number_instance(locale);
    f.set_minimum_fraction_digits(min);
    f.set_maximum_fraction_digits(max);
    f.set_grouping_used(false);
    f.format(&to_jvalue(n)).unwrap_or_default()
}

/// `ExtendedDecimalFormatParser.parse(formatString, locale)`: a `DecimalFormat` pattern optionally followed by `;;`
/// (or a second `;`) and `name=value` parameters. `Err` is the exception's message (a `java.text.ParseException`,
/// or the `IllegalArgumentException` of a malformed standard pattern).
pub fn extended_decimal_format(format: &str, locale: &Locale) -> Result<DecimalFormat, String> {
    ExtendedParser::parse(format, locale)
}

/// `ExtendedDecimalFormatParser`.
struct ExtendedParser<'a> {
    src: Vec<char>,
    text: &'a str,
    pos: usize,
    locale: &'a Locale,
    symbols: DecimalFormatSymbols,
    rounding_mode: Option<RoundingMode>,
    multiplier: Option<i32>,
}

const PARAM_NAMES: [&str; 15] = [
    "currencyCode",
    "decimalSeparator",
    "exponentSeparator",
    "groupingSeparator",
    "infinity",
    "minusSign",
    "monetaryDecimalSeparator",
    "multipier",
    "multiplier",
    "nan",
    "perMill",
    "percent",
    "roundingMode",
    "zeroDigit",
    // Not in PARAM_HANDLERS (applied last), so not listed as a legal name.
    "currencySymbol",
];

impl<'a> ExtendedParser<'a> {
    fn parse(format: &'a str, locale: &Locale) -> Result<DecimalFormat, String> {
        let mut p = ExtendedParser {
            src: format.chars().collect(),
            text: format,
            pos: 0,
            locale,
            symbols: DecimalFormatSymbols::new(locale),
            rounding_mode: None,
            multiplier: None,
        };
        let std_pattern = p.fetch_standard_pattern();
        p.skip_ws();
        p.parse_extension()?;
        let mut f = DecimalFormat::new(&std_pattern, &p.symbols).map_err(|e| e.message.unwrap_or_default())?;
        if let Some(m) = p.rounding_mode {
            f.set_rounding_mode(m);
        }
        if let Some(m) = p.multiplier {
            f.set_multiplier(m);
        }
        Ok(f)
    }

    fn fetch_standard_pattern(&mut self) -> String {
        let ln = self.src.len();
        let mut pos = self.pos;
        let mut semicolons = 0;
        let mut quoted = false;
        while pos < ln {
            let c = self.src[pos];
            if c == ';' && !quoted {
                semicolons += 1;
                if semicolons == 2 {
                    break;
                }
            } else if c == '\'' {
                if quoted {
                    if pos + 1 < ln && self.src[pos + 1] == '\'' {
                        pos += 1;
                    } else {
                        quoted = false;
                    }
                } else {
                    quoted = true;
                }
            }
            pos += 1;
        }
        let std: String = if semicolons < 2 {
            self.text.to_string()
        } else {
            let end = if self.src[pos - 1] == ';' { pos - 1 } else { pos };
            self.src[..end].iter().collect()
        };
        if pos < ln {
            pos += 1;
        }
        self.pos = pos;
        std
    }

    fn parse_extension(&mut self) -> Result<(), String> {
        let ln = self.src.len();
        if self.pos == ln {
            return Ok(());
        }
        let mut currency_symbol = None;
        loop {
            let name_pos = self.pos;
            let Some(name) = self.fetch_name() else { return Err(self.expected("name")) };
            self.skip_ws();
            if !self.fetch_char('=') {
                return Err(self.expected("\"=\""));
            }
            self.skip_ws();
            let value_pos = self.pos;
            let Some(value) = self.fetch_value()? else { return Err(self.expected("value")) };
            let param_end = self.pos;
            if name == "currencySymbol" {
                currency_symbol = Some(value);
            } else if PARAM_NAMES[..14].contains(&name.as_str()) {
                if let Err(m) = self.handle(&name, &value) {
                    let _ = value_pos;
                    return Err(format!(
                        "{} is an invalid value for the \"{name}\" parameter: {m}",
                        crate::lexer::jquote(&value)
                    ));
                }
            } else {
                let _ = name_pos;
                let mut legal: Vec<&str> = PARAM_NAMES[..14].to_vec();
                legal.sort();
                return Err(format!(
                    "Unsupported parameter name, {}. The supported names are: {}",
                    crate::lexer::jquote(&name),
                    legal.join(", ")
                ));
            }
            self.skip_ws();
            if self.fetch_char(',') {
                self.skip_ws();
            } else {
                if self.pos == ln {
                    break;
                }
                if self.pos == param_end {
                    return Err(self.expected("parameter separator whitespace or comma"));
                }
            }
        }
        if let Some(s) = currency_symbol {
            self.symbols.currency_symbol = s;
        }
        Ok(())
    }

    fn handle(&mut self, name: &str, value: &str) -> Result<(), String> {
        let one_char = || {
            let mut cs = value.encode_utf16();
            match (cs.next(), cs.next()) {
                (Some(c), None) => {
                    char::from_u32(c as u32).ok_or_else(|| "Must contain exactly 1 character.".to_string())
                }
                _ => Err("Must contain exactly 1 character.".to_string()),
            }
        };
        let s = &mut self.symbols;
        match name {
            "roundingMode" => {
                self.rounding_mode = Some(match value {
                    "up" => RoundingMode::Up,
                    "down" => RoundingMode::Down,
                    "ceiling" => RoundingMode::Ceiling,
                    "floor" => RoundingMode::Floor,
                    "halfDown" => RoundingMode::HalfDown,
                    "halfEven" => RoundingMode::HalfEven,
                    "halfUp" => RoundingMode::HalfUp,
                    "unnecessary" => RoundingMode::Unnecessary,
                    _ => {
                        return Err(
                            "Should be one of: up, down, ceiling, floor, halfDown, halfEven, unnecessary".into()
                        );
                    }
                })
            }
            "multiplier" | "multipier" => {
                self.multiplier = Some(java_parse_int(value).ok_or_else(|| "Malformed integer.".to_string())?)
            }
            "decimalSeparator" => s.decimal_separator = one_char()?,
            "monetaryDecimalSeparator" => s.monetary_decimal_separator = one_char()?,
            "groupingSeparator" => s.grouping_separator = one_char()?,
            "exponentSeparator" => s.exponent_separator = value.to_string(),
            "minusSign" => {
                s.minus_sign = one_char()?;
                s.minus_sign_text = s.minus_sign.to_string();
            }
            "infinity" => s.infinity = value.to_string(),
            "nan" => s.nan = value.to_string(),
            "percent" => {
                s.percent = one_char()?;
                s.percent_text = s.percent.to_string();
            }
            "perMill" => {
                s.per_mill = one_char()?;
                s.per_mill_text = s.per_mill.to_string();
            }
            "zeroDigit" => s.zero_digit = one_char()?,
            "currencyCode" => {
                let currency = java_compat::util::Currency::get_instance(value)
                    .ok_or_else(|| "Not a known ISO 4217 code.".to_string())?;
                s.set_currency(&currency, self.locale);
            }
            _ => unreachable!("{name} is in PARAM_NAMES"),
        }
        Ok(())
    }

    fn skip_ws(&mut self) {
        while self.pos < self.src.len() && matches!(self.src[self.pos], ' ' | '\t' | '\r' | '\n' | '\u{a0}') {
            self.pos += 1;
        }
    }

    fn fetch_char(&mut self, c: char) -> bool {
        if self.pos < self.src.len() && self.src[self.pos] == c {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn fetch_name(&mut self) -> Option<String> {
        let start = self.pos;
        let mut first = true;
        while self.pos < self.src.len() {
            let c = self.src[self.pos];
            if first {
                if !is_java_identifier_start(c) {
                    break;
                }
                first = false;
            } else if !is_java_identifier_part(c) {
                break;
            }
            self.pos += 1;
        }
        if first { None } else { Some(self.src[start..self.pos].iter().collect()) }
    }

    fn fetch_value(&mut self) -> Result<Option<String>, String> {
        let ln = self.src.len();
        let start = self.pos;
        let mut opened: Option<char> = None;
        let mut unescape = false;
        while self.pos < ln {
            let c = self.src[self.pos];
            if c == '\'' || c == '"' {
                match opened {
                    None => {
                        if start != self.pos {
                            return Err(format!(
                                "The {c} character can only be used for quoting values, but it was in the middle of an \
                                 non-quoted value."
                            ));
                        }
                        opened = Some(c);
                    }
                    Some(q) if q == c => {
                        if self.pos + 1 < ln && self.src[self.pos + 1] == q {
                            self.pos += 1;
                            unescape = true;
                        } else {
                            let s: String = self.src[start + 1..self.pos].iter().collect();
                            self.pos += 1;
                            let doubled: String = [q, q].iter().collect();
                            return Ok(Some(if unescape { s.replace(&doubled, &q.to_string()) } else { s }));
                        }
                    }
                    Some(_) => {}
                }
            } else if opened.is_none() && !is_java_identifier_part(c) {
                break;
            }
            self.pos += 1;
        }
        if let Some(q) = opened {
            return Err(format!("The {q} quotation wasn't closed when the end of the source was reached."));
        }
        Ok(if start == self.pos { None } else { Some(self.src[start..self.pos].iter().collect()) })
    }

    /// `newExpectedSgParseException`.
    fn expected(&self, thing: &str) -> String {
        let mut ln = self.src.len();
        while ln > 0 && is_java_whitespace(self.src[ln - 1]) {
            ln -= 1;
        }
        let quotation = if self.pos < ln {
            let q_end = self.pos + 10;
            Some(if q_end >= ln {
                self.src[self.pos..ln].iter().collect::<String>()
            } else {
                self.src[self.pos..q_end - 5].iter().collect::<String>() + "[...]"
            })
        } else {
            None
        };
        format!(
            "Expected a(n) {thing} at position {} (0-based), but {}",
            self.pos,
            match quotation {
                None => "reached the end of the input.".to_string(),
                Some(q) => format!("found: {q}"),
            }
        )
    }
}

/// `Integer.valueOf(String)`.
fn java_parse_int(s: &str) -> Option<i32> {
    let digits = s.strip_prefix(['-', '+']).unwrap_or(s);
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// `Character.isJavaIdentifierStart` (letters, `$`, `_`, currency and connector punctuation, letter numbers).
fn is_java_identifier_start(c: char) -> bool {
    c.is_alphabetic() || c == '$' || c == '_' || matches!(c, '\u{a2}'..='\u{a5}' | '\u{203f}' | '\u{2040}')
}

/// `Character.isJavaIdentifierPart`.
fn is_java_identifier_part(c: char) -> bool {
    is_java_identifier_start(c)
        || c.is_numeric()
        || matches!(c, '\u{0}'..='\u{8}' | '\u{e}'..='\u{1b}' | '\u{7f}'..='\u{9f}')
}

/// `Character.isWhitespace`.
fn is_java_whitespace(c: char) -> bool {
    (c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}')) || matches!(c, '\u{1c}'..='\u{1f}')
}
