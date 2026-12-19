//! Date/time formatting and parsing as `Environment` does it: the `date_format`, `time_format`, `datetime_format`,
//! `time_zone` and `sql_date_and_time_time_zone` settings, the `TemplateDateFormat`s their format strings name
//! (`JavaTemplateDateFormatFactory`: `DateFormat` styles and `SimpleDateFormat` patterns from java-compat-rs;
//! `ISOTemplateDateFormatFactory` / `XSTemplateDateFormatFactory`: `iso ...` and `xs ...`), the environment's
//! format cache, and the lazy models of `?string` on a date (`DateFormatter`) and `?date`/`?time`/`?datetime` on a
//! string (`DateParser`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use java_compat::text::{DateFormat, Jdk, Locale, SimpleDateFormat};
use java_compat::util::TimeZone;

use crate::date_util::{
    self, ACCURACY_HOURS, ACCURACY_MILLISECONDS, ACCURACY_MILLISECONDS_FORCED, ACCURACY_MINUTES, ACCURACY_SECONDS,
};
use crate::engine::error::{Blame, Desc, Tip};
use crate::lexer::jquote;
use crate::model::*;

/// `_MessageUtil.UNKNOWN_DATE_TO_STRING_ERROR_MESSAGE`.
pub const UNKNOWN_DATE_TO_STRING_ERROR_MESSAGE: &str = "Can't convert the date-like value to string because it isn't \
                                                        known if it's a date (no time part), time or date-time value.";
/// `_MessageUtil.UNKNOWN_DATE_TYPE_ERROR_TIP`.
pub const UNKNOWN_DATE_TYPE_ERROR_TIP: &str = "Use ?date, ?time, or ?datetime to tell FreeMarker the exact type.";
/// The second of `_MessageUtil.UNKNOWN_DATE_TO_STRING_TIPS`.
pub const UNKNOWN_DATE_STRING_PATTERN_TIP: &str = "If you need a particular format only once, use ?string(pattern), \
                                                   like ?string('dd.MM.yyyy HH:mm:ss'), to specify which fields to \
                                                   display. ";

/// `TemplateDateModel.TYPE_NAMES`.
pub fn date_type_name(t: DateType) -> &'static str {
    match t {
        DateType::Unknown => "UNKNOWN",
        DateType::Time => "TIME",
        DateType::Date => "DATE",
        DateType::DateTime => "DATETIME",
    }
}

/// `UnknownDateTypeFormattingUnsupportedException` or another `TemplateValueFormatException` (its message).
#[derive(Debug, Clone)]
pub enum FormatError {
    UnknownDateType,
    Invalid(String),
    /// A format this port can't reproduce (a locale without date data); the message.
    Unsupported(String),
}

/// A `TemplateDateFormat`.
pub enum TemplateDateFormat {
    /// `JavaTemplateDateFormat` (a `DateFormat` of the format's own; parsing a zone name changes its zone, as the
    /// JDK's does).
    Java(RefCell<SimpleDateFormat>),
    /// `ISOTemplateDateFormat` (`xs: false`) / `XSTemplateDateFormat`.
    IsoLike(IsoLike),
}

pub struct IsoLike {
    xs: bool,
    date_type: DateType,
    zoneless_input: bool,
    time_zone: TimeZone,
    /// `null` means UTC unless the input is zoneless.
    force_utc: Option<bool>,
    show_zone_offset: Option<bool>,
    accuracy: i32,
}

impl TemplateDateFormat {
    /// `Environment.getTemplateDateFormatWithoutCache` without the custom formats (Keycloak defines none; the `@`
    /// names from incompatible_improvements 2.3.24 are rejected by [`DateState::format_for`]).
    pub fn new(
        format_string: &str,
        date_type: DateType,
        locale: &Locale,
        time_zone: &TimeZone,
        zoneless_input: bool,
    ) -> Result<TemplateDateFormat, FormatError> {
        let b = format_string.as_bytes();
        if b.len() > 1 && b[0] == b'x' && b[1] == b's' {
            return IsoLike::new(format_string, 2, true, date_type, zoneless_input, time_zone).map(Self::IsoLike);
        }
        if b.len() > 2 && b[0] == b'i' && b[1] == b's' && b[2] == b'o' {
            return IsoLike::new(format_string, 3, false, date_type, zoneless_input, time_zone).map(Self::IsoLike);
        }
        java_date_format(date_type, format_string, locale, time_zone).map(|f| Self::Java(RefCell::new(f)))
    }

    /// `formatToPlainText`.
    pub fn format(&self, millis: i64) -> String {
        match self {
            Self::Java(f) => f.borrow_mut().format(millis),
            Self::IsoLike(f) => f.format(millis),
        }
    }

    /// `parse(s, dateType)`; `Err` is the `UnparsableValueException`'s message.
    pub fn parse(&self, s: &str, date_type: DateType) -> Result<i64, String> {
        match self {
            Self::Java(f) => f.borrow_mut().parse_checked(s).map_err(|e| e.message.unwrap_or_default()),
            Self::IsoLike(f) => f.parse(s, date_type),
        }
    }

    /// `getDescription`.
    pub fn description(&self) -> String {
        match self {
            Self::Java(f) => f.borrow().to_pattern(),
            Self::IsoLike(f) => f.description().to_string(),
        }
    }
}

/// `JavaTemplateDateFormatFactory.getJavaDateFormat`.
fn java_date_format(
    date_type: DateType,
    name_or_pattern: &str,
    locale: &Locale,
    tz: &TimeZone,
) -> Result<SimpleDateFormat, FormatError> {
    // StringTokenizer(nameOrPattern, "_"): empty tokens are skipped.
    let mut tok = name_or_pattern.split('_').filter(|t| !t.is_empty());
    let tok1_style = match tok.next() {
        Some(t) => parse_date_style_token(t),
        None => Some(2), // DateFormat.DEFAULT (MEDIUM)
    };
    let mut j_format = None;
    let unsupported = || {
        Err(FormatError::Unsupported(format!(
            "Date formatting in the {} locale is not supported by freemarker-rs yet.",
            jquote(&locale.to_string())
        )))
    };
    // java-compat-rs carries the date data of every JDK locale of Keycloak's theme languages, English and French;
    // in other languages (and th_TH, whose JDK calendar is Buddhist) only locale-neutral patterns format as the JDK's.
    if !java_compat::text::has_date_data(locale)
        && (tok1_style.is_some() || !locale_neutral_pattern(name_or_pattern, locale))
    {
        return unsupported();
    }
    if let Some(s1) = tok1_style {
        let r = match date_type {
            DateType::Unknown => return Err(FormatError::UnknownDateType),
            DateType::Time => Some(DateFormat::time_instance(s1, locale, tz)),
            DateType::Date => Some(DateFormat::date_instance(s1, locale, tz)),
            DateType::DateTime => {
                let s2 = match tok.next() {
                    Some(t) => parse_date_style_token(t),
                    None => Some(s1),
                };
                s2.map(|s2| DateFormat::date_time_instance(s1, s2, locale, tz))
            }
        };
        if let Some(r) = r {
            j_format = Some(r.map_err(|e| FormatError::Invalid(e.message.unwrap_or_default()))?);
        }
    }
    let f = match j_format {
        Some(f) => f,
        None => SimpleDateFormat::new(name_or_pattern, locale, tz).map_err(|e| {
            FormatError::Invalid(e.message.unwrap_or_else(|| "Invalid SimpleDateFormat pattern".into()))
        })?,
    };
    // Keycloak 26.5.3 runs OpenJDK 21: lenient parsing matches space separators exactly.
    Ok(f.with_jdk(Jdk::V21))
}

/// Whether a `SimpleDateFormat` pattern formats the same with root date data as with the locale's own: no text
/// fields (era, month names, weekday names, AM/PM, zone names), and the locale's digits are ASCII.
fn locale_neutral_pattern(pattern: &str, locale: &Locale) -> bool {
    let ascii_digits = java_compat::text::DecimalFormatSymbols::new(locale).zero_digit == '0';
    let chars: Vec<char> = pattern.chars().collect();
    let mut quoted = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            quoted = !quoted;
            i += 1;
            continue;
        }
        if quoted || !c.is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let mut n = 1;
        while i + n < chars.len() && chars[i + n] == c {
            n += 1;
        }
        let text = match c {
            'G' | 'E' | 'a' | 'z' => true,
            'M' | 'L' => n >= 3,
            _ => false,
        };
        if text || !ascii_digits {
            return false;
        }
        i += n;
    }
    true
}

/// `DateFormat.SHORT` (3), `MEDIUM` (2), `LONG` (1), `FULL` (0).
fn parse_date_style_token(t: &str) -> Option<i32> {
    match t {
        "short" => Some(3),
        "medium" => Some(2),
        "long" => Some(1),
        "full" => Some(0),
        _ => None,
    }
}

const XS_LESS_THAN_SECONDS_ACCURACY_ERROR_MESSAGE: &str =
    "Less than seconds accuracy isn't allowed by the XML Schema format";

impl IsoLike {
    /// `ISOLikeTemplateDateFormat`'s constructor: parses the options after the `iso`/`xs` prefix.
    fn new(
        format_string: &str,
        parsing_start: usize,
        xs: bool,
        date_type: DateType,
        zoneless_input: bool,
        time_zone: &TimeZone,
    ) -> Result<IsoLike, FormatError> {
        if date_type == DateType::Unknown {
            return Err(FormatError::UnknownDateType);
        }
        let invalid = |m: String| Err(FormatError::Invalid(m));
        let s: Vec<char> = format_string.chars().collect();
        let ln = s.len();
        let mut after_separator = false;
        let mut i = parsing_start;
        let mut accuracy = ACCURACY_MILLISECONDS;
        let mut show_zone_offset: Option<bool> = None;
        let mut force_utc: Option<bool> = Some(false);
        while i < ln {
            let c = s[i];
            i += 1;
            if c == '_' || c == ' ' {
                after_separator = true;
                continue;
            }
            if !after_separator {
                return invalid(format!("Missing space or \"_\" before \"{c}\" (at char pos. {i})."));
            }
            match c {
                'h' | 'm' | 's' => {
                    if accuracy != ACCURACY_MILLISECONDS {
                        return invalid(format!(
                            "Character \"{c}\" is unexpected as accuracy was already specified earlier (at char pos. \
                             {i})."
                        ));
                    }
                    match c {
                        'h' => {
                            if xs {
                                return invalid(XS_LESS_THAN_SECONDS_ACCURACY_ERROR_MESSAGE.into());
                            }
                            accuracy = ACCURACY_HOURS;
                        }
                        'm' => {
                            if i < ln && s[i] == 's' {
                                i += 1;
                                accuracy = ACCURACY_MILLISECONDS_FORCED;
                            } else {
                                if xs {
                                    return invalid(XS_LESS_THAN_SECONDS_ACCURACY_ERROR_MESSAGE.into());
                                }
                                accuracy = ACCURACY_MINUTES;
                            }
                        }
                        _ => accuracy = ACCURACY_SECONDS,
                    }
                }
                'f' if i < ln && s[i] == 'u' => {
                    if force_utc != Some(false) {
                        return invalid("The UTC usage option was already set earlier.".into());
                    }
                    i += 1;
                    force_utc = Some(true);
                }
                'f' | 'n' => {
                    if show_zone_offset.is_some() {
                        return invalid(format!(
                            "Character \"{c}\" is unexpected as zone offset visibility was already specified earlier. \
                             (at char pos. {i})."
                        ));
                    }
                    if i < ln && s[i] == 'z' {
                        i += 1;
                        show_zone_offset = Some(c == 'f');
                    } else {
                        return invalid(format!("\"{c}\" must be followed by \"z\" (at char pos. {i})."));
                    }
                }
                'u' => {
                    if force_utc != Some(false) {
                        return invalid("The UTC usage option was already set earlier.".into());
                    }
                    force_utc = None;
                }
                _ => {
                    return invalid(format!(
                        "Unexpected character, {}. Expected the beginning of one of: h, m, s, ms, nz, fz, u (at char \
                         pos. {i}).",
                        jquote(&c.to_string())
                    ));
                }
            }
            after_separator = false;
        }
        Ok(IsoLike {
            xs,
            date_type,
            zoneless_input,
            time_zone: time_zone.clone(),
            force_utc,
            show_zone_offset,
            accuracy,
        })
    }

    fn format(&self, millis: i64) -> String {
        let date_part = self.date_type != DateType::Time;
        let time_part = self.date_type != DateType::Date;
        let offset_part = self.show_zone_offset.unwrap_or(!self.zoneless_input);
        let use_utc = self.force_utc.unwrap_or(!self.zoneless_input);
        let tz = if use_utc { date_util::utc() } else { self.time_zone.clone() };
        if self.xs {
            date_util::date_to_xs_string(millis, date_part, time_part, offset_part, self.accuracy, &tz)
        } else {
            date_util::date_to_iso8601_string(
                millis,
                date_part,
                time_part,
                time_part && offset_part,
                self.accuracy,
                &tz,
            )
        }
    }

    fn parse(&self, s: &str, date_type: DateType) -> Result<i64, String> {
        let tz = if self.force_utc != Some(false) { date_util::utc() } else { self.time_zone.clone() };
        match (date_type, self.xs) {
            (DateType::Date, true) => date_util::parse_xs_date(s, &tz),
            (DateType::Date, false) => date_util::parse_iso8601_date(s, &tz),
            (DateType::Time, true) => date_util::parse_xs_time(s, &tz),
            (DateType::Time, false) => date_util::parse_iso8601_time(s, &tz),
            (_, true) => date_util::parse_xs_date_time(s, &tz),
            (_, false) => date_util::parse_iso8601_date_time(s, &tz),
        }
    }

    fn description(&self) -> &'static str {
        match (self.date_type, self.xs) {
            (DateType::Date, false) => "ISO 8601 (subset) date",
            (DateType::Time, false) => "ISO 8601 (subset) time",
            (DateType::DateTime, false) => "ISO 8601 (subset) date-time",
            (DateType::Date, true) => "W3C XML Schema date",
            (DateType::Time, true) => "W3C XML Schema time",
            (DateType::DateTime, true) => "W3C XML Schema dateTime",
            _ => "<error: wrong format dateType>",
        }
    }
}

/// The date settings of an environment and its format cache (`cachedTempDateFormatArray` /
/// `cachedTempDateFormatsByFmtStrArray`), shared with the lazy models built-ins return (they hold the `Environment`
/// in FreeMarker).
pub struct DateState {
    pub locale: Locale,
    pub time_zone: TimeZone,
    /// `sql_date_and_time_time_zone`; `None` is `null` (the same as `time_zone`).
    pub sql_time_zone: Option<TimeZone>,
    pub date_format: String,
    pub time_format: String,
    pub datetime_format: String,
    /// The configuration's `incompatible_improvements` (2.3.0 until the environment sets it): from 2.3.24 a format
    /// string of `@` and a letter names a custom format.
    pub incompatible_improvements: u32,
    cache: HashMap<(String, DateType, bool, bool), Rc<TemplateDateFormat>>,
}

pub type Dates = Rc<RefCell<DateState>>;

impl DateState {
    pub fn new(
        time_zone: TimeZone,
        sql_time_zone: Option<TimeZone>,
        date_format: String,
        time_format: String,
        datetime_format: String,
    ) -> DateState {
        DateState {
            locale: Locale::us(),
            time_zone,
            sql_time_zone,
            date_format,
            time_format,
            datetime_format,
            incompatible_improvements: 2_003_000,
            cache: HashMap::new(),
        }
    }

    /// Drops the cached formats (a setting they depend on changed).
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    /// The format string of the setting for a date type, with the setting's name.
    pub fn setting_for(&self, t: DateType) -> (&'static str, &str) {
        match t {
            DateType::Time => ("time_format", &self.time_format),
            DateType::Date => ("date_format", &self.date_format),
            DateType::DateTime => ("datetime_format", &self.datetime_format),
            DateType::Unknown => ("???", "???"),
        }
    }

    /// `shouldUseSQLDTTimeZone(isSQLDateOrTimeClass(dateClass))`.
    fn use_sql_tz(&self, class: DateClass) -> bool {
        class.is_sql_date_or_time() && self.sql_time_zone.as_ref().is_some_and(|z| *z != self.time_zone)
    }

    /// The zone the `?iso_local` built-ins use: `shouldUseSQLDTTZ(date.getClass())`.
    pub fn zone_for(&self, class: DateClass) -> TimeZone {
        if self.use_sql_tz(class) { self.sql_time_zone.clone().unwrap() } else { self.time_zone.clone() }
    }

    /// `getTemplateDateFormat(dateType, dateClass)`: the format the settings give for a date type.
    pub fn default_format(&mut self, t: DateType, class: DateClass) -> Result<Rc<TemplateDateFormat>, FormatError> {
        if t == DateType::Unknown {
            return Err(FormatError::UnknownDateType);
        }
        let fs = self.setting_for(t).1.to_string();
        self.format_for(&fs, t, class)
    }

    /// `getTemplateDateFormat(formatString, dateType, dateClass)`.
    pub fn format_for(
        &mut self,
        format_string: &str,
        t: DateType,
        class: DateClass,
    ) -> Result<Rc<TemplateDateFormat>, FormatError> {
        let zoneless = class.is_sql_date_or_time();
        let sql_tz = self.use_sql_tz(class);
        let key = (format_string.to_string(), t, zoneless, sql_tz);
        if let Some(f) = self.cache.get(&key) {
            return Ok(f.clone());
        }
        // `'@'` + letter (`isIcI2324OrLater() || hasCustomFormats()`): freemarker-rs has no `custom_date_formats`, so
        // the name is always undefined (`UndefinedCustomFormatException`).
        let mut chars = format_string.chars();
        if self.incompatible_improvements >= 2_003_024
            && chars.next() == Some('@')
            && chars.next().is_some_and(char::is_alphabetic)
        {
            let name: String = format_string[1..].chars().take_while(|&c| c != ' ' && c != '_').collect();
            return Err(FormatError::Invalid(format!("No custom date format was defined with name {}", jquote(&name))));
        }
        let tz = if sql_tz { self.sql_time_zone.clone().unwrap() } else { self.time_zone.clone() };
        let f = Rc::new(TemplateDateFormat::new(format_string, t, &self.locale, &tz, zoneless)?);
        self.cache.insert(key, f.clone());
        Ok(f)
    }
}

/// `_MessageUtil.newCantFormatUnknownTypeDateException` (a `_TemplateModelException`).
pub fn unknown_type_desc<'a>(blame: Option<&Blame>) -> Desc<'a> {
    let mut d = Desc::new(UNKNOWN_DATE_TO_STRING_ERROR_MESSAGE);
    if let Some(b) = blame {
        d = d.blame_detached(b);
    }
    d.tip(UNKNOWN_DATE_TYPE_ERROR_TIP).tip(Tip::Text(UNKNOWN_DATE_STRING_PATTERN_TIP.into()))
}

/// The description of a malformed date format setting (`getTemplateDateFormat(int, Class, Expression, boolean)`).
pub fn malformed_setting_desc<'a>(state: &DateState, t: DateType, reason: &str) -> Desc<'a> {
    let (name, value) = state.setting_for(t);
    Desc::parts(vec![
        "The value of the \"".into(),
        name.into(),
        "\" FreeMarker configuration setting is a malformed date/time/datetime format string: ".into(),
        jquote(value),
        ". Reason given: ".into(),
        reason.into(),
    ])
}

/// The description of a format string that names no format (`getTemplateDateFormat(String, int, Class, ...)`).
pub fn bad_format_string_desc<'a>(format_string: &str, reason: &str, formatter: Option<&Blame>) -> Desc<'a> {
    let d = Desc::parts(vec![
        "Can't create date/time/datetime format based on format string ".into(),
        jquote(format_string),
        ". Reason given: ".into(),
        reason.into(),
    ]);
    match formatter {
        Some(b) => d.blame_detached(b),
        None => d,
    }
}

/// A date with the format the settings give its type, for formatting without an expression to blame (`?join`'s
/// items); `Err` is the `TemplateModelException`.
pub fn format_with_settings(dates: &Dates, d: &dyn DateModel) -> ModelResult<String> {
    let millis = d.get_as_millis()?;
    let t = d.date_type();
    let f = dates.borrow_mut().default_format(t, d.date_class());
    match f {
        Ok(f) => Ok(f.format(millis)),
        Err(FormatError::UnknownDateType) => Err(model_error(unknown_type_desc(None))),
        Err(FormatError::Invalid(reason)) => {
            Err(ModelError::new(malformed_setting_desc(&dates.borrow(), t, &reason).render(None, false)))
        }
        Err(FormatError::Unsupported(m)) => Err(ModelError::new(m)),
    }
}

fn model_error(d: Desc) -> ModelError {
    ModelError::core(d.render(None, false))
}

/// The lazy result of `?string` on a date: a string (the default format), a hash and a method of format strings.
pub struct DateFormatter {
    pub millis: i64,
    pub date_type: DateType,
    pub class: DateClass,
    /// `None` for a date of unknown type (the error comes when the string is asked for).
    /// `Err`: a format this port can't reproduce, refused only when used (FreeMarker builds it eagerly).
    pub default_format: Option<Result<Rc<TemplateDateFormat>, String>>,
    pub dates: Dates,
    pub target: Blame,
    pub formatter: Blame,
    cached: RefCell<Option<String>>,
}

impl DateFormatter {
    pub fn new(
        millis: i64,
        date_type: DateType,
        class: DateClass,
        default_format: Option<Result<Rc<TemplateDateFormat>, String>>,
        dates: Dates,
        target: Blame,
        formatter: Blame,
    ) -> DateFormatter {
        DateFormatter { millis, date_type, class, default_format, dates, target, formatter, cached: RefCell::new(None) }
    }

    /// `formatWith(key)`: `env.formatDateToPlainText(dateModel, key, target, stringBI, true)`.
    fn format_with(&self, key: &str) -> ModelResult<Option<Model>> {
        let f = self.dates.borrow_mut().format_for(key, self.date_type, self.class);
        match f {
            Ok(f) => Ok(Some(SimpleScalar::model(f.format(self.millis)))),
            Err(FormatError::UnknownDateType) => Err(model_error(unknown_type_desc(Some(&self.target)))),
            Err(FormatError::Invalid(m)) => Err(model_error(bad_format_string_desc(key, &m, Some(&self.formatter)))),
            Err(FormatError::Unsupported(m)) => Err(ModelError::new(m)),
        }
    }
}

impl TemplateModel for DateFormatter {
    fn class_name(&self) -> &str {
        "freemarker.core.BuiltInsForMultipleTypes$stringBI$DateFormatter"
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}

impl ScalarModel for DateFormatter {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        if let Some(s) = self.cached.borrow().as_ref() {
            return Ok(Some(s.clone()));
        }
        let Some(f) = &self.default_format else { return Err(model_error(unknown_type_desc(Some(&self.target)))) };
        let f = f.as_ref().map_err(|m| ModelError::new(m.clone()))?;
        let s = f.format(self.millis);
        *self.cached.borrow_mut() = Some(s.clone());
        Ok(Some(s))
    }
}

impl HashModel for DateFormatter {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        self.format_with(key)
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(false)
    }
}

impl MethodModel for DateFormatter {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        crate::engine::builtins::check_arg_count("?string", &args, 1, 1)?;
        let key = string_of(&args[0])?;
        self.format_with(&key)
    }
    fn wants_strings(&self) -> bool {
        true
    }
}

fn string_of(a: &Option<Model>) -> ModelResult<String> {
    Ok(a.as_ref().and_then(|m| m.as_scalar()).map(|s| s.get_as_string()).transpose()?.flatten().unwrap_or_default())
}

/// The lazy result of `?date`/`?time`/`?datetime` on a string: a date parsed with the setting's format when asked
/// for, a hash and a method of format strings to parse with instead.
pub struct DateParser {
    pub text: String,
    pub date_type: DateType,
    /// `Err`: a format this port can't reproduce, refused only when used.
    pub default_format: Result<Rc<TemplateDateFormat>, String>,
    pub dates: Dates,
    /// `dateBI.this`, blamed for a format string that names no format.
    pub parser: Blame,
    /// The built-in's name as written, for argument count errors.
    pub key: String,
    cached: RefCell<Option<i64>>,
}

impl DateParser {
    pub fn new(
        text: String,
        date_type: DateType,
        default_format: Result<Rc<TemplateDateFormat>, String>,
        dates: Dates,
        parser: Blame,
        key: String,
    ) -> DateParser {
        DateParser { text, date_type, default_format, dates, parser, key, cached: RefCell::new(None) }
    }

    fn parse(&self, f: &TemplateDateFormat) -> ModelResult<i64> {
        f.parse(&self.text, self.date_type).map_err(|m| {
            ModelError::core(format!(
                "The string doesn't match the expected date/time/date-time format. The string to parse was: {}. The \
                 expected format was: {}.\nThe nested reason given follows:\n{m}",
                jquote(&self.text),
                jquote(&f.description())
            ))
        })
    }

    fn parse_with(&self, pattern: &str) -> ModelResult<Option<Model>> {
        let f = self.dates.borrow_mut().format_for(pattern, self.date_type, DateClass::UtilDate);
        let f = match f {
            Ok(f) => f,
            Err(FormatError::UnknownDateType) => return Err(model_error(unknown_type_desc(None))),
            Err(FormatError::Invalid(m)) => {
                return Err(model_error(bad_format_string_desc(pattern, &m, Some(&self.parser))));
            }
            Err(FormatError::Unsupported(m)) => return Err(ModelError::new(m)),
        };
        let millis = self.parse(&f)?;
        Ok(Some(SimpleDate::model(millis, self.date_type)))
    }
}

impl TemplateModel for DateParser {
    fn class_name(&self) -> &str {
        "freemarker.core.BuiltInsForMultipleTypes$dateBI$DateParser"
    }
    fn as_date(&self) -> Option<&dyn DateModel> {
        Some(self)
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}

impl DateModel for DateParser {
    fn get_as_millis(&self) -> ModelResult<i64> {
        if let Some(m) = *self.cached.borrow() {
            return Ok(m);
        }
        let f = self.default_format.as_ref().map_err(|m| ModelError::new(m.clone()))?;
        let m = self.parse(f)?;
        *self.cached.borrow_mut() = Some(m);
        Ok(m)
    }
    fn date_type(&self) -> DateType {
        self.date_type
    }
}

impl HashModel for DateParser {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        self.parse_with(key)
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(false)
    }
}

impl MethodModel for DateParser {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        crate::engine::builtins::check_arg_count(&format!("?{}", self.key), &args, 0, 1)?;
        if args.is_empty() {
            let m = self.get_as_millis()?;
            return Ok(Some(SimpleDate::model(m, self.date_type)));
        }
        let pattern = string_of(&args[0])?;
        self.parse_with(&pattern)
    }
    fn wants_strings(&self) -> bool {
        true
    }
}

// ---- The date built-ins ----

use crate::ast::{BuiltIn, Expr};
use crate::engine::{Environment, R};

fn blame_of(env: &Environment, x: &Expr) -> Blame {
    Blame::of(x, env.expr_location(x))
}

/// `iso_*` built-ins: (show offset, accuracy, UTC).
fn iso_builtin(name: &str) -> Option<(Option<bool>, i32, Option<bool>)> {
    // camelCase names (`isoUtcFZ`, `isoMsNZ`) arrive snake-cased letter by letter.
    let n = name.replace("_f_z", "_fz").replace("_n_z", "_nz");
    let (rest, utc) = if let Some(r) = n.strip_prefix("iso_utc") {
        (r, Some(true))
    } else if let Some(r) = n.strip_prefix("iso_local") {
        (r, Some(false))
    } else if let Some(r) = n.strip_prefix("iso") {
        (r, None)
    } else {
        return None;
    };
    let (rest, show) = if let Some(r) = rest.strip_suffix("_nz") {
        (r, Some(false))
    } else if let (Some(r), Some(true)) = (rest.strip_suffix("_fz"), utc) {
        (r, Some(true))
    } else {
        (rest, None)
    };
    let accuracy = match rest {
        "" => ACCURACY_SECONDS,
        "_ms" => ACCURACY_MILLISECONDS,
        "_m" => ACCURACY_MINUTES,
        "_h" => ACCURACY_HOURS,
        _ => return None,
    };
    // `?iso_utc_fz` is the only `_fz`; `?iso` itself has no `_fz` variant.
    if show == Some(true) && accuracy != ACCURACY_SECONDS {
        return None;
    }
    Some((show, accuracy, utc))
}

/// `AbstractISOBI.shouldShowOffset` at incompatible_improvements 2.3.0 (`java.sql.Time` shows its offset there).
fn should_show_offset(show: Option<bool>, t: DateType) -> bool {
    if t == DateType::Date { false } else { show.unwrap_or(true) }
}

/// A date's millis and type, or the `NonDateException` / `InvalidReferenceException` of `BuiltInForDate`.
fn target_date(env: &mut Environment, bi: &BuiltIn) -> R<(Model, i64, DateType, DateClass)> {
    let v = env.eval(&bi.target)?;
    match &v {
        Some(m) if m.as_date().is_some() => {
            let d = m.as_date().unwrap();
            let millis = d.get_as_millis().map_err(|e| env.model_error(e))?;
            Ok((m.clone(), millis, d.date_type(), d.date_class()))
        }
        // `new NonDateException(target, model, "date", env)`: "date" is the tip there.
        _ => Err(env.unexpected_type(
            "freemarker.core.NonDateException",
            &bi.target,
            v.as_ref(),
            "date/time",
            vec![Tip::Text("date".into())],
        )),
    }
}

fn check_date_type_not_unknown(env: &Environment, bi: &BuiltIn, t: DateType) -> R<()> {
    if t == DateType::Unknown {
        return Err(env.misc_error(
            Desc::parts(vec![
                "The value of the following has unknown date type, but ?".into(),
                bi.key.clone(),
                " needs a value where it's known if it's a date (no time part), time, or date-time value:".into(),
            ])
            .blame(&bi.target, env.expr_location(&bi.target))
            .tip(UNKNOWN_DATE_TYPE_ERROR_TIP),
        ));
    }
    Ok(())
}

/// `?iso(zone)`'s result.
struct IsoMethod {
    millis: i64,
    date_type: DateType,
    show: Option<bool>,
    accuracy: i32,
    key: String,
}

impl TemplateModel for IsoMethod {
    fn class_name(&self) -> &str {
        "freemarker.core.BuiltInsForDates$iso_BI$Result"
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}

impl MethodModel for IsoMethod {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        let name = format!("?{}", self.key);
        crate::engine::builtins::check_arg_count(&name, &args, 1, 1)?;
        let a = args[0].as_ref();
        let tz = if let Some(tz) = a.and_then(|m| m.adapted_time_zone()) {
            tz
        } else if let Some(s) = a.and_then(|m| m.as_scalar()) {
            let tz_name = s.get_as_string()?.unwrap_or_default();
            date_util::get_time_zone(&tz_name).ok_or_else(|| {
                ModelError::core(format!(
                    "The time zone string specified for ?{}(...) is not recognized as a valid time zone name: {}",
                    self.key,
                    jquote(&tz_name)
                ))
            })?
        } else {
            return Err(crate::engine::builtins::method_arg_type_error(&name, 0, "string or java.util.TimeZone", a));
        };
        Ok(Some(SimpleScalar::model(date_util::date_to_iso8601_string(
            self.millis,
            self.date_type != DateType::Time,
            self.date_type != DateType::Date,
            should_show_offset(self.show, self.date_type),
            self.accuracy,
            &tz,
        ))))
    }
}

/// `BuiltInsForNumbers.safeToLong`.
fn safe_to_long(n: &crate::number::Number) -> ModelResult<i64> {
    use crate::number::{BigDecimal, Number, Rounding};
    let too_big = |s: String| ModelError::core(format!("Number doesn't fit into a 64 bit signed integer (long): {s}"));
    // Math.round(double) / Math.round(float): floor(x + 1/2), saturating (to long / to int).
    fn round(x: f64) -> f64 {
        if x.is_nan() {
            return 0.0;
        }
        let f = x.floor();
        if x - f >= 0.5 { f + 1.0 } else { f }
    }
    Ok(match n {
        Number::Double(d) => (round(*d) as i64) as f64 as i64,
        Number::Float(f) => ((round(*f as f64) as i32) as f32) as i64,
        Number::BigDecimal(b) => {
            let bd = b.set_scale(0, Rounding::HalfUp);
            if bd.cmp(&BigDecimal::from_i64(i64::MAX)) == std::cmp::Ordering::Greater
                || bd.cmp(&BigDecimal::from_i64(i64::MIN)) == std::cmp::Ordering::Less
            {
                return Err(too_big(bd.to_java_string()));
            }
            bd.to_i64_wrapping()
        }
        Number::BigInteger(b) => match i64::try_from(b) {
            Ok(v) => v,
            Err(_) => return Err(too_big(b.to_string())),
        },
        other => other.to_i64(),
    })
}

/// The date built-ins; `None` if `name` is not one.
pub(crate) fn eval_date_builtin(env: &mut Environment, e: &Expr, bi: &BuiltIn, name: &str) -> Option<R<Option<Model>>> {
    let parsed = match name {
        "date" => DateType::Date,
        "time" => DateType::Time,
        "datetime" => DateType::DateTime,
        _ => DateType::Unknown,
    };
    if parsed != DateType::Unknown {
        return Some(date_bi(env, e, bi, parsed));
    }
    let of_type = match name {
        "is_date_only" => Some(DateType::Date),
        "is_time" => Some(DateType::Time),
        "is_datetime" => Some(DateType::DateTime),
        "is_unknown_date_like" => Some(DateType::Unknown),
        _ => None,
    };
    if let Some(t) = of_type {
        return Some((|| {
            let v = env.eval(&bi.target)?;
            let Some(m) = v else { return Err(env.invalid_reference(&bi.target)) };
            Ok(Some(BooleanValue::model(m.as_date().is_some_and(|d| d.date_type() == t))))
        })());
    }
    let if_unknown = match name {
        "date_if_unknown" => Some(DateType::Date),
        "time_if_unknown" => Some(DateType::Time),
        "datetime_if_unknown" => Some(DateType::DateTime),
        _ => None,
    };
    if let Some(t) = if_unknown {
        return Some((|| {
            let (m, millis, dt, class) = target_date(env, bi)?;
            if dt != DateType::Unknown {
                return Ok(Some(m));
            }
            Ok(Some(Rc::new(SimpleDate { millis, date_type: t, class }) as Model))
        })());
    }
    let to_date = match name {
        "number_to_date" => Some(DateType::Date),
        "number_to_time" => Some(DateType::Time),
        "number_to_datetime" => Some(DateType::DateTime),
        _ => None,
    };
    if let Some(t) = to_date {
        return Some((|| {
            let n = env.eval_to_number(&bi.target)?;
            let millis = safe_to_long(&n).map_err(|er| env.model_error(er))?;
            Ok(Some(SimpleDate::model(millis, t)))
        })());
    }
    let (show, accuracy, utc) = iso_builtin(name)?;
    Some((|| {
        let (_, millis, dt, class) = target_date(env, bi)?;
        check_date_type_not_unknown(env, bi, dt)?;
        let Some(utc) = utc else {
            return Ok(
                Some(Rc::new(IsoMethod { millis, date_type: dt, show, accuracy, key: bi.key.clone() }) as Model),
            );
        };
        let tz = if utc { date_util::utc() } else { env.dates.borrow().zone_for(class) };
        Ok(Some(SimpleScalar::model(date_util::date_to_iso8601_string(
            millis,
            dt != DateType::Time,
            dt != DateType::Date,
            should_show_offset(show, dt),
            accuracy,
            &tz,
        ))))
    })())
}

/// `?date`/`?time`/`?datetime` (`BuiltInsForMultipleTypes.dateBI`).
fn date_bi(env: &mut Environment, e: &Expr, bi: &BuiltIn, t: DateType) -> R<Option<Model>> {
    let v = env.eval(&bi.target)?;
    if let Some(m) = &v {
        if let Some(d) = m.as_date() {
            let dtype = d.date_type();
            if dtype == t {
                return Ok(v.clone());
            }
            if dtype == DateType::Unknown || dtype == DateType::DateTime {
                let millis = d.get_as_millis().map_err(|er| env.model_error(er))?;
                return Ok(Some(Rc::new(SimpleDate { millis, date_type: t, class: d.date_class() })));
            }
            return Err(env.misc_error(
                Desc::parts(vec![
                    "Cannot convert ".into(),
                    date_type_name(dtype).into(),
                    " to ".into(),
                    date_type_name(t).into(),
                ])
                .blame(e, env.expr_location(e)),
            ));
        }
    }
    let s = env.coerce_to_plain_text(v.as_ref(), &bi.target)?;
    let f = env.dates.borrow_mut().default_format(t, DateClass::UtilDate);
    let f = match f {
        Ok(f) => Ok(f),
        Err(FormatError::UnknownDateType) => unreachable!("a parsed date has a known type"),
        Err(FormatError::Invalid(reason)) => {
            let d = malformed_setting_desc(&env.dates.borrow(), t, &reason);
            return Err(env.misc_error(d));
        }
        Err(FormatError::Unsupported(m)) => Err(m),
    };
    let dates = env.dates.clone();
    Ok(Some(Rc::new(DateParser::new(s, t, f, dates, blame_of(env, e), bi.key.clone()))))
}

/// `?string` of a date (`stringBI.DateFormatter`).
pub(crate) fn string_bi_of_date(env: &mut Environment, e: &Expr, bi: &BuiltIn, m: &Model) -> R<Option<Model>> {
    let d = m.as_date().unwrap();
    let t = d.date_type();
    let class = d.date_class();
    let target = blame_of(env, &bi.target);
    let mut millis = 0;
    let default_format = if t == DateType::Unknown {
        None
    } else {
        millis = d.get_as_millis().map_err(|er| env.model_error(er))?;
        let f = env.dates.borrow_mut().default_format(t, class);
        match f {
            Ok(f) => Some(Ok(f)),
            Err(FormatError::UnknownDateType) => unreachable!("the type is known"),
            Err(FormatError::Invalid(reason)) => {
                let d = malformed_setting_desc(&env.dates.borrow(), t, &reason);
                return Err(env.error("freemarker.core._TemplateModelException", d));
            }
            Err(FormatError::Unsupported(m)) => Some(Err(m)),
        }
    };
    if t == DateType::Unknown {
        millis = d.get_as_millis().map_err(|er| env.model_error(er))?;
    }
    let dates = env.dates.clone();
    Ok(Some(Rc::new(DateFormatter::new(millis, t, class, default_format, dates, target, blame_of(env, e)))))
}
