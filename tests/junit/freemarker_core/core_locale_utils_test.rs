//! `freemarker.core.CoreLocaleUtilsTest` (`test/core/CoreLocaleUtilsTest.java`): `_CoreLocaleUtils.getLessSpecificLocale`,
//! as a unit test of its Rust port (not a `TemplateTest`).
//!
//! Ported 1 of 1 upstream methods; 1 passes.

use freemarker::engine::core_locale_utils::get_less_specific_locale;
use java_compat::text::Locale;

#[test]
fn test_get_less_specific_locale() {
    let mut locale: Option<Locale>;

    locale = Some(Locale::new("ru", "RU", "Linux"));
    assert_eq!("ru_RU_Linux", locale.as_ref().unwrap().to_string());
    locale = get_less_specific_locale(locale.as_ref().unwrap());
    assert_eq!("ru_RU", locale.as_ref().unwrap().to_string());
    locale = get_less_specific_locale(locale.as_ref().unwrap());
    assert_eq!("ru", locale.as_ref().unwrap().to_string());
    locale = get_less_specific_locale(locale.as_ref().unwrap());
    assert!(locale.is_none());

    locale = Some(Locale::new("ch", "CH", ""));
    assert_eq!("ch_CH", locale.as_ref().unwrap().to_string());
    locale = get_less_specific_locale(locale.as_ref().unwrap());
    assert_eq!("ch", locale.as_ref().unwrap().to_string());
    locale = get_less_specific_locale(locale.as_ref().unwrap());
    assert!(locale.is_none());

    locale = Some(Locale::new("ja", "", ""));
    assert_eq!("ja", locale.as_ref().unwrap().to_string());
    locale = get_less_specific_locale(locale.as_ref().unwrap());
    assert!(locale.is_none());

    locale = Some(Locale::new("ja", "", ""));
    assert_eq!("ja", locale.as_ref().unwrap().to_string());
    locale = get_less_specific_locale(locale.as_ref().unwrap());
    assert!(locale.is_none());

    locale = Some(Locale::new("", "", ""));
    assert_eq!("", locale.as_ref().unwrap().to_string());
    locale = get_less_specific_locale(locale.as_ref().unwrap());
    assert!(locale.is_none());

    locale = Some(Locale::new("hu", "", "Linux"));
    assert_eq!("hu__Linux", locale.as_ref().unwrap().to_string());
    locale = get_less_specific_locale(locale.as_ref().unwrap());
    assert_eq!("hu", locale.as_ref().unwrap().to_string());
    locale = get_less_specific_locale(locale.as_ref().unwrap());
    assert!(locale.is_none());
}
