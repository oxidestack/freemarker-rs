//! `freemarker.template.TemplateLookupStrategyTest` (`test/template/TemplateLookupStrategyTest.java`):
//! `TemplateLookupStrategy.DEFAULT_2_3_0`, the localized lookup (`_xx_YY` suffixes before the extension) and the
//! acquisition (`*` steps) every theme template goes through, with `Configuration.getTemplate`.
//!
//! Ported 4 of 7 upstream methods; 4 pass.
//! `testDefaultStrategy` keeps its `setLocalizedLookup(false)` rows: freemarker-rs has the `localized_lookup` setting
//! (`Configuration::localized_lookup`, for the template suite), though the inventory left those rows out.
//! `t.getCustomLookupCondition()` is always `null` here (no custom lookup strategy), so its `assertNull`s are
//! dropped; the configuration's template cache is not kept between `get_template` calls, so `clearTemplateCache()` is
//! a no-op.
//! Not ported (inventory: java-config, a custom `TemplateLookupStrategy` or the `template_lookup_strategy` setting,
//! which Keycloak never sets and a template cannot set): `testSetSetting`, `testCustomStrategy`,
//! `testCustomLookupCondition`.

use freemarker::engine::Configuration;

use crate::monitored_template_loader::{MonitoredTemplateLoader, locale, new_configuration};
use crate::template_test::V_2_3_22;

/// `new Configuration(VERSION_2_3_22)` with `tl` set as its template loader.
fn configuration(tl: &MonitoredTemplateLoader) -> Configuration {
    new_configuration(V_2_3_22, Box::new(tl.clone()))
}

/// `cfg.getTemplate(name, locale)` that must fail with `TemplateNotFoundException`: its `getTemplateName()`.
#[track_caller]
fn get_template_not_found(cfg: &Configuration, name: &str, loc: Option<&java_compat::text::Locale>) -> String {
    match cfg.get_template(name, loc, None, true, false) {
        Ok(t) => panic!("fail: found {:?}", t.map(|t| t.name.clone())),
        Err(e) => {
            assert_eq!("freemarker.template.TemplateNotFoundException", e.error.class, "{}", e.error.message);
            e.template_name.expect("getTemplateName()")
        }
    }
}

#[test]
fn test_default_strategy() {
    let mut cfg;

    let tl = MonitoredTemplateLoader::new();
    tl.put_template("test.ftl", "");
    tl.put_template("test_aa.ftl", "");
    tl.put_template("test_aa_BB.ftl", "");
    tl.put_template("test_aa_BB_CC.ftl", "");
    tl.put_template("test_aa_BB_CC_DD.ftl", "");
    cfg = configuration(&tl);

    {
        let name = get_template_not_found(&cfg, "missing.ftl", Some(&locale("aa", "BB", "CC_DD")));
        assert_eq!("missing.ftl", name);
        assert_eq!(
            vec![
                "missing_aa_BB_CC_DD.ftl",
                "missing_aa_BB_CC.ftl",
                "missing_aa_BB.ftl",
                "missing_aa.ftl",
                "missing.ftl"
            ],
            tl.get_names_searched()
        );
        tl.clear_events();
    }

    cfg.locale = locale("xx", "", "");
    {
        let name = get_template_not_found(&cfg, "missing.ftl", None);
        assert_eq!("missing.ftl", name);
        assert_eq!(vec!["missing_xx.ftl", "missing.ftl"], tl.get_names_searched());
        tl.clear_events();
    }

    cfg.localized_lookup = false;
    {
        let name = get_template_not_found(&cfg, "missing.ftl", None);
        assert_eq!("missing.ftl", name);
        assert_eq!(vec!["missing.ftl"], tl.get_names_searched());
        tl.clear_events();
    }
    cfg.localized_lookup = true;

    {
        let name = get_template_not_found(&cfg, "_a_b_.ftl", Some(&locale("xx", "yy", "")));
        assert_eq!("_a_b_.ftl", name);
        assert_eq!(vec!["_a_b__xx_YY.ftl", "_a_b__xx.ftl", "_a_b_.ftl"], tl.get_names_searched());
        tl.clear_events();
    }

    for template_name in ["test.ftl", "./test.ftl", "/test.ftl", "x/foo/../../test.ftl"] {
        {
            let locale = locale("aa", "BB", "CC_DD");
            let t = cfg.get_template("test.ftl", Some(&locale), None, true, false).unwrap().unwrap();
            assert_eq!("test.ftl", t.name);
            assert_eq!(Some("test_aa_BB_CC_DD.ftl"), t.source_name());
            assert_eq!(Some(&locale), t.locale.as_ref());
            assert_eq!(vec!["test_aa_BB_CC_DD.ftl"], tl.get_names_searched());
            tl.clear_events();
        }

        {
            let locale = locale("aa", "BB", "CC_XX");
            let t = cfg.get_template(template_name, Some(&locale), None, true, false).unwrap().unwrap();
            assert_eq!("test.ftl", t.name);
            assert_eq!(Some("test_aa_BB_CC.ftl"), t.source_name());
            assert_eq!(Some(&locale), t.locale.as_ref());
            assert_eq!(vec!["test_aa_BB_CC_XX.ftl", "test_aa_BB_CC.ftl"], tl.get_names_searched());
            tl.clear_events();
        }

        {
            let locale = locale("aa", "BB", "XX_XX");
            let t = cfg.get_template(template_name, Some(&locale), None, true, false).unwrap().unwrap();
            assert_eq!("test.ftl", t.name);
            assert_eq!(Some("test_aa_BB.ftl"), t.source_name());
            assert_eq!(Some(&locale), t.locale.as_ref());
            assert_eq!(vec!["test_aa_BB_XX_XX.ftl", "test_aa_BB_XX.ftl", "test_aa_BB.ftl"], tl.get_names_searched());
            tl.clear_events();
        }

        {
            cfg.localized_lookup = false;
            let locale = locale("aa", "BB", "XX_XX");
            let t = cfg.get_template(template_name, Some(&locale), None, true, false).unwrap().unwrap();
            assert_eq!("test.ftl", t.name);
            assert_eq!(Some("test.ftl"), t.source_name());
            assert_eq!(Some(&locale), t.locale.as_ref());
            assert_eq!(vec!["test.ftl"], tl.get_names_searched());
            tl.clear_events();
            cfg.localized_lookup = true;
        }

        {
            let locale = locale("aa", "XX", "XX_XX");
            let t = cfg.get_template(template_name, Some(&locale), None, true, false).unwrap().unwrap();
            assert_eq!("test.ftl", t.name);
            assert_eq!(Some("test_aa.ftl"), t.source_name());
            assert_eq!(Some(&locale), t.locale.as_ref());
            assert_eq!(
                vec!["test_aa_XX_XX_XX.ftl", "test_aa_XX_XX.ftl", "test_aa_XX.ftl", "test_aa.ftl"],
                tl.get_names_searched()
            );
            tl.clear_events();
        }

        {
            let locale = locale("xx", "XX", "XX_XX");
            let t = cfg.get_template(template_name, Some(&locale), None, true, false).unwrap().unwrap();
            assert_eq!("test.ftl", t.name);
            assert_eq!(Some("test.ftl"), t.source_name());
            assert_eq!(Some(&locale), t.locale.as_ref());
            assert_eq!(
                vec!["test_xx_XX_XX_XX.ftl", "test_xx_XX_XX.ftl", "test_xx_XX.ftl", "test_xx.ftl", "test.ftl"],
                tl.get_names_searched()
            );
            tl.clear_events();
        }

        {
            let locale = locale("xx", "BB", "CC_DD");
            let t = cfg.get_template(template_name, Some(&locale), None, true, false).unwrap().unwrap();
            assert_eq!("test.ftl", t.name);
            assert_eq!(Some("test.ftl"), t.source_name());
            assert_eq!(Some(&locale), t.locale.as_ref());
            assert_eq!(
                vec!["test_xx_BB_CC_DD.ftl", "test_xx_BB_CC.ftl", "test_xx_BB.ftl", "test_xx.ftl", "test.ftl"],
                tl.get_names_searched()
            );
            tl.clear_events();
        }
    }
}

#[test]
fn test_acquisition() {
    let tl = MonitoredTemplateLoader::new();
    tl.put_template("t.ftl", "");
    tl.put_template("sub/i.ftl", "");
    tl.put_template("x/sub/i.ftl", "");
    let cfg = configuration(&tl);

    let locale = locale("xx", "", "");

    {
        let t = cfg.get_template("/./moo/../x/y/*/sub/i.ftl", Some(&locale), None, true, false).unwrap().unwrap();
        assert_eq!("x/y/*/sub/i.ftl", t.name);
        assert_eq!(Some("x/sub/i.ftl"), t.source_name());
        assert_eq!(Some(&locale), t.locale.as_ref());
        assert_eq!(
            vec!["x/y/sub/i_xx.ftl", "x/sub/i_xx.ftl", "sub/i_xx.ftl", "x/y/sub/i.ftl", "x/sub/i.ftl"],
            tl.get_names_searched()
        );
        tl.clear_events();
    }

    {
        let t = cfg.get_template("a/b/*/./sub/i.ftl", Some(&locale), None, true, false).unwrap().unwrap();
        assert_eq!("a/b/*/sub/i.ftl", t.name);
        assert_eq!(Some("sub/i.ftl"), t.source_name());
        assert_eq!(Some(&locale), t.locale.as_ref());
        assert_eq!(
            vec!["a/b/sub/i_xx.ftl", "a/sub/i_xx.ftl", "sub/i_xx.ftl", "a/b/sub/i.ftl", "a/sub/i.ftl", "sub/i.ftl"],
            tl.get_names_searched()
        );
        tl.clear_events();
    }
}

#[test]
fn test_nonparsed() {
    let tl = MonitoredTemplateLoader::new();
    tl.put_template("test.txt", "");
    tl.put_template("test_aa.txt", "");
    let cfg = configuration(&tl);

    {
        // `cfg.getTemplate("missing.txt", new Locale("aa", "BB"), null, false)`.
        let name = match cfg.get_template("missing.txt", Some(&locale("aa", "BB", "")), None, false, false) {
            Ok(_) => panic!("fail"),
            Err(e) => {
                assert_eq!("freemarker.template.TemplateNotFoundException", e.error.class);
                e.template_name.unwrap()
            }
        };
        assert_eq!("missing.txt", name);
        assert_eq!(vec!["missing_aa_BB.txt", "missing_aa.txt", "missing.txt"], tl.get_names_searched());
        tl.clear_events();
    }

    {
        let t = cfg.get_template("test.txt", Some(&locale("aa", "BB", "")), None, false, false).unwrap().unwrap();
        assert_eq!("test.txt", t.name);
        assert_eq!(Some("test_aa.txt"), t.source_name());
        assert_eq!(vec!["test_aa_BB.txt", "test_aa.txt"], tl.get_names_searched());
    }
}

#[test]
fn test_parse_error() {
    let tl = MonitoredTemplateLoader::new();
    tl.put_template("test.ftl", "");
    tl.put_template("test_aa.ftl", "<#wrong>");
    let cfg = configuration(&tl);

    match cfg.get_template("test.ftl", Some(&locale("aa", "BB", "")), None, true, false) {
        Ok(_) => panic!("fail"),
        Err(e) => {
            assert_eq!("freemarker.core.ParseException", e.error.class, "{}", e.error.message);
            assert_eq!(Some("test_aa.ftl"), e.template_name.as_deref());
        }
    }
}
