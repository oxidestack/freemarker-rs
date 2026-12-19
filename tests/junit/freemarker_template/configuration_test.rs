//! `freemarker.template.ConfigurationTest` (`test/template/ConfigurationTest.java`, a JUnit 3 `TestCase`: every
//! `public void test*` method runs, 58 of them; the inventory counted 21): the `Configuration` settings whose effect a
//! template shows under the defaults Keycloak runs with.
//!
//! Ported 3 of 58 upstream methods; 3 pass.
//! - `testShowErrorTips`: the default half (the message has a "Tip:"); the `setShowErrorTips(false)` half is out
//!   (java-config: `show_error_tips` is not carried).
//! - `testApiBuiltinEnabled`: `?api` fails naming `api_builtin_enabled` at incompatible_improvements 2.3.0 and 2.3.22;
//!   the `setAPIBuiltinEnabled(true)` half is out (java-config, and `m?api.hashCode()` calls a Java `HashMap`).
//! - `testSetBooleanFormat`: "yes,no" and "c" set on the configuration ([`Configuration::boolean_format`]); the
//!   `setBooleanFormat("yes no")` `IllegalArgumentException` is out (java-api: the setter's validation).
//!
//! Not ported (java-api / java-config: the Java `Configuration` API, settings Keycloak never changes, or JVM
//! classes): testIncompatibleImprovementsChangesDefaults, testUnsetAndIsExplicitlySet, testTemplateLoadingErrors
//! (the default class loader template loader), testVersion, testGetTemplateOverloads, testSetTemplateLoaderAndCache,
//! testChangingLocalizedLookupClearsCache, testChangingTemplateNameFormatClearsCache,
//! testChangingTemplateNameFormatHasEffect, testTemplateNameFormatSetSetting, testObjectWrapperSetSetting,
//! testTemplateLookupStrategyDefaultAndSet, testSetTemplateConfigurations, testSetAutoEscaping, testSetOutputFormat,
//! testGetOutputFormatByName, testSetRegisteredCustomOutputFormats, testSetRecognizeStandardFileExtensions,
//! testSetTimeZone, testSetSQLDateAndTimeTimeZone, testTimeZoneLayers, testSetICIViaSetSettingAPI,
//! testSetLogTemplateExceptionsViaSetSettingAPI, testSetWrapUncheckedExceptionsViaSetSettingAPI,
//! testSetAttemptExceptionReporter, testSharedVariables, testTemplateUpdateDelay, testSetCustomNumberFormat,
//! testSetTabSize, testTabSizeSetting, testSetCustomDateFormat, testHasCustomFormats, testNamingConventionSetSetting,
//! testTagSyntaxSetting, testInterpolationSyntaxSetting, testLazyImportsSetSetting, testLazyAutoImportsSetSetting,
//! testLocaleSetting, testDefaultEncodingSetting, testTimeZoneSetting, testNewBuiltinClassResolverSetting,
//! testTruncateBuiltinAlgorithm, testCFormat, testFallbackOnNullLoopVariable, testMemberAccessPolicySetting,
//! testMemberAccessPolicySetting2, testGetSettingNamesAreSorted, testGetSettingNamesNameConventionsContainTheSame,
//! testStaticFieldKeysCoverAllGetSettingNames, testGetSettingNamesCoversAllStaticKeyFields,
//! testKeyStaticFieldsHasAllVariationsAndCorrectFormat, testGetSettingNamesCoversAllSettingNames,
//! testSetSettingSupportsBothNamingConventions, testGetSupportedBuiltInDirectiveNames, testGetSupportedBuiltInNames.

use std::rc::Rc;

use freemarker::engine::{Configuration, Environment, LoadedTemplate};
use freemarker::model::SimpleHash;
use freemarker::{ParserConfig, TemplateError};

use crate::template_test::{TemplateTest, V_2_3_0, V_2_3_22};

/// `new Configuration(version)`.
fn configuration(incompatible_improvements: u32) -> Configuration {
    TemplateTest::new(incompatible_improvements).configuration()
}

/// `new Template(null, ftl, cfg).process(null, out)`.
fn process(cfg: &Configuration, ftl: &str) -> Result<String, TemplateError> {
    let pc = ParserConfig { incompatible_improvements: cfg.incompatible_improvements, ..ParserConfig::default() };
    let parsed = freemarker::parse(ftl, None, &pc).expect("parses");
    let t = LoadedTemplate::new("", parsed, ftl);
    Environment::new(cfg, t, Rc::new(SimpleHash::new())).process()
}

#[test]
fn test_show_error_tips() {
    let cfg = configuration(V_2_3_0);
    match process(&cfg, "${x}") {
        Ok(_) => panic!("fail()"),
        Err(e) => assert!(e.message.contains("Tip:"), "{}", e.message),
    }
}

#[test]
fn test_api_builtin_enabled() {
    for v in [V_2_3_0, V_2_3_22] {
        let cfg = configuration(v);
        match process(&cfg, "${1?api}") {
            Ok(_) => panic!("fail()"),
            Err(e) => assert!(e.message.contains("api_builtin_enabled"), "{}", e.message),
        }
    }
}

#[test]
fn test_set_boolean_format() {
    let mut cfg = configuration(V_2_3_0);

    cfg.boolean_format = "yes,no".into();
    assert_eq!(process(&cfg, "${true} ${false}").unwrap(), "yes no");

    cfg.boolean_format = "c".into();
    assert_eq!(process(&cfg, "${true} ${false}").unwrap(), "true false");
}
