//! `freemarker.core.AttemptLoggingTest` (`test/core/AttemptLoggingTest.java`): `#attempt`/`#recover` output while
//! the swallowed error is reported.
//!
//! Ported 1 of 3 upstream methods; 1 passes.
//! Not ported (inventory §4, java-api): `customConfigTest` and `dontReportSuppressedExceptionsTest` install a Java
//! `AttemptExceptionReporter` (and a `TemplateExceptionHandler`) that collects the reports; freemarker-rs has neither
//! setting. `standardConfigTest` asserts only the output; the log entries it mentions are checked by hand upstream,
//! and its `setAttemptExceptionReporter(LOG_WARN_REPORTER)` changes only the log level, so the port keeps the second
//! assertion under the default configuration.

use crate::template_test::TemplateTest;

#[test]
fn standard_config_test() {
    let t = TemplateTest::default();
    t.assert_output("<#attempt>${missingVar1}<#recover>r</#attempt>", "r");
    // Here, we should have an ERROR entry in the log that refers to an exception in an #attempt block. But we can't
    // easily assert that automatically, so it has to be checked manually...

    // getConfiguration().setAttemptExceptionReporter(AttemptExceptionReporter.LOG_WARN_REPORTER): not a setting here.
    t.assert_output("<#attempt>${missingVar2}<#recover>r</#attempt>", "r");
    // Again, it must be checked manually if there's a WARN entry
}
