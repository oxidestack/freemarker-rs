//! `freemarker.core._CoreLocaleUtils`.

use java_compat::text::Locale;

/// `getLessSpecificLocale(locale)`: the variant dropped, else the country, else `None`. FreeMarker uses it for the
/// locale fallback of custom number and date format aliases (`AliasTemplateNumberFormatFactory`,
/// `AliasTemplateDateFormatFactory`); localized template lookup truncates `Locale.toString()` instead.
pub fn get_less_specific_locale(locale: &Locale) -> Option<Locale> {
    let country = locale.country();
    if !locale.variant().is_empty() {
        let language = locale.language();
        return Some(Locale::new(language, country, ""));
    }
    if !country.is_empty() {
        return Some(Locale::new(locale.language(), "", ""));
    }
    None
}
