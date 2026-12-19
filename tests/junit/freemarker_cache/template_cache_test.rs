//! `freemarker.cache.TemplateCacheTest` (`test/cache/TemplateCacheTest.java`): `TemplateCache` as
//! `Configuration.getTemplate` drives it: the localized lookup, the `#ftl encoding` re-read, and the 2.3.0 template
//! name format's malformed names.
//!
//! Ported 4 of 9 upstream methods; 4 pass.
//! - `testManualRemovalI18ed`: its first three assertions (the localized lookup order `1_en_US`, `1_en`, `1`); the
//!   rest exercises `removeTemplateFromCache` and the update delay (Java API; freemarker-rs keeps no template cache
//!   between `get_template` calls).
//! - `testWrongEncodingReload`: whole; the `GetLastModifiedEvent`s and `CloseTemplateSourceEvent`s of the expected
//!   event lists can't be raised by freemarker-rs's loader interface and are dropped before comparing (see
//!   `monitored_template_loader`).
//! - `testEncodingSelection`: without `cfg.setEncoding(Locale.GERMANY, "ISO-8859-1")` and
//!   `cfg.setEncoding(hungary, "ISO-8859-2")` (the per-locale encoding map, Java configuration Keycloak never sets)
//!   and the two `t.ftl` blocks that assert their charsets; the `#ftl` header blocks, whose result the map doesn't
//!   change, are kept.
//! - `testTemplateNameFormatExceptionAndBackwardCompatibility`: its `DEFAULT_2_3_0` half (`"../x"` is a missing
//!   template); the `DEFAULT_2_4_0` half is java-config.
//!
//! Not ported (inventory: Java API or java-config): `testCachedException`, `testCachedNotFound` (cached
//! exceptions and not-found results, update delay), `testManualRemovalPlain` (`removeTemplateFromCache`),
//! `testZeroUpdateDelay` (update delay, `StrongCacheStorage`), `testIncompatibleImprovementsChangesURLConCaching`
//! (`URLConnection` caching of `ClassTemplateLoader`).

use freemarker::engine::{Configuration, MapLoader};

use crate::monitored_template_loader::{
    CloseTemplateSourceEvent, FindTemplateSourceEvent, GetLastModifiedEvent, GetReaderEvent, MonitoredTemplateLoader,
    locale, new_configuration, template_to_string,
};
use crate::template_test::{V_2_3_0, V_2_3_22};

/// `new Configuration()` with a `StringTemplateLoader` holding `templates`.
fn string_loader_configuration(ici: u32, templates: &[(&str, &str)]) -> Configuration {
    let mut l = MapLoader::default();
    for (n, c) in templates {
        l.0.insert(n.to_string(), c.to_string());
    }
    new_configuration(ici, Box::new(l))
}

#[test]
fn test_manual_removal_i18ed() {
    let mut cfg = string_loader_configuration(
        V_2_3_0,
        &[("1_en_US.ftl", "1_en_US v1"), ("1_en.ftl", "1_en v1"), ("1.ftl", "1 v1")],
    );
    cfg.locale = locale("en", "US", "");

    let get = |name: &str, loc: Option<&java_compat::text::Locale>| {
        template_to_string(&cfg.get_template(name, loc, None, true, false).unwrap().unwrap())
    };
    assert_eq!("1_en_US v1", get("1.ftl", None));
    assert_eq!("1_en v1", get("1.ftl", Some(&locale("en", "GB", ""))));
    assert_eq!("1 v1", get("1.ftl", Some(&locale("de", "DE", ""))));
}

#[test]
fn test_wrong_encoding_reload() {
    let tl = MonitoredTemplateLoader::new();
    tl.put_template("utf-8_en.ftl", "<#ftl encoding='utf-8'>Foo");
    tl.put_template("utf-8.ftl", "Bar");
    let mut cfg = new_configuration(V_2_3_22, Box::new(tl.clone()));
    cfg.locale = locale("en", "US", "");

    {
        let t = cfg.get_template("utf-8.ftl", None, Some("Utf-8"), true, false).unwrap().unwrap();
        assert_eq!("utf-8.ftl", t.name);
        assert_eq!(Some("utf-8_en.ftl"), t.source_name());
        assert_eq!(Some("Utf-8"), t.encoding.as_deref());
        assert_eq!("Foo", template_to_string(&t));

        tl.assert_events(vec![
            FindTemplateSourceEvent("utf-8_en_US.ftl", false),
            FindTemplateSourceEvent("utf-8_en.ftl", true),
            GetLastModifiedEvent("utf-8_en.ftl"),
            GetReaderEvent("utf-8_en.ftl"), // Attempt 1
            CloseTemplateSourceEvent("utf-8_en.ftl"),
        ]);
    }

    {
        tl.clear_events();

        let t = cfg.get_template("utf-8.ftl", None, Some("Utf-16"), true, false).unwrap().unwrap();
        assert_eq!("utf-8.ftl", t.name);
        assert_eq!(Some("utf-8_en.ftl"), t.source_name());
        assert_eq!(Some("utf-8"), t.encoding.as_deref());
        assert_eq!("Foo", template_to_string(&t));

        tl.assert_events(vec![
            FindTemplateSourceEvent("utf-8_en_US.ftl", false),
            FindTemplateSourceEvent("utf-8_en.ftl", true),
            GetLastModifiedEvent("utf-8_en.ftl"),
            GetReaderEvent("utf-8_en.ftl"), // Attempt 1
            GetReaderEvent("utf-8_en.ftl"), // Attempt 2
            CloseTemplateSourceEvent("utf-8_en.ftl"),
        ]);
    }
}

#[test]
fn test_encoding_selection() {
    let hungary = locale("hu", "HU", "");

    let mut cfg = string_loader_configuration(
        V_2_3_22,
        &[
            ("t.ftl", "Foo"),
            ("t_de.ftl", "Vuu"),
            ("t2.ftl", "<#ftl encoding='UTF-16LE'>Foo"),
            ("t2_de.ftl", "<#ftl encoding='UTF-16BE'>Vuu"),
        ],
    );
    cfg.encoding = "utf-8".into();
    let germany = locale("de", "DE", "");
    let chinese = locale("zh", "", "");

    // No locale-to-encoding mapping exists yet:
    {
        let t = cfg.get_template("t.ftl", Some(&germany), None, true, false).unwrap().unwrap();
        assert_eq!("t.ftl", t.name);
        assert_eq!(Some("t_de.ftl"), t.source_name());
        assert_eq!(Some("utf-8"), t.encoding.as_deref());
        assert_eq!("Vuu", template_to_string(&t));
    }

    {
        let t = cfg.get_template("t.ftl", Some(&chinese), None, true, false).unwrap().unwrap();
        assert_eq!("t.ftl", t.name);
        assert_eq!(Some("t.ftl"), t.source_name());
        assert_eq!(Some("utf-8"), t.encoding.as_deref());
        assert_eq!("Foo", template_to_string(&t));
    }

    // #ftl header overrides:
    {
        let t = cfg.get_template("t2.ftl", Some(&chinese), None, true, false).unwrap().unwrap();
        assert_eq!("t2.ftl", t.name);
        assert_eq!(Some("t2.ftl"), t.source_name());
        assert_eq!(Some("UTF-16LE"), t.encoding.as_deref());
        assert_eq!("Foo", template_to_string(&t));
    }
    {
        let t = cfg.get_template("t2.ftl", Some(&germany), None, true, false).unwrap().unwrap();
        assert_eq!("t2.ftl", t.name);
        assert_eq!(Some("t2_de.ftl"), t.source_name());
        assert_eq!(Some("UTF-16BE"), t.encoding.as_deref());
        assert_eq!("Vuu", template_to_string(&t));
    }
    {
        let t = cfg.get_template("t2.ftl", Some(&hungary), None, true, false).unwrap().unwrap();
        assert_eq!("t2.ftl", t.name);
        assert_eq!(Some("t2.ftl"), t.source_name());
        assert_eq!(Some("UTF-16LE"), t.encoding.as_deref());
        assert_eq!("Foo", template_to_string(&t));
    }
}

#[test]
fn test_template_name_format_exception_and_backward_compatibility() {
    let cfg = string_loader_configuration(V_2_3_22, &[]);

    // `cfg.getTemplate("../x", null, null, null, true, true)`.
    assert!(cfg.get_template("../x", None, None, true, true).unwrap().is_none());
    match cfg.get_template("../x", None, None, true, false) {
        Ok(_) => panic!("fail"),
        Err(e) => assert_eq!("freemarker.template.TemplateNotFoundException", e.error.class), // expected
    }
}
