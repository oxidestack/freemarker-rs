//! `java.util.regex.Pattern` and `Matcher` as the JDK 21 Keycloak 26.5.3 runs implements them: java-compat-rs's port
//! (`java_compat::regex`), which velocity-rs shares. Its exceptions (`java.lang.IllegalArgumentException`, ...) reach
//! templates as unchecked [`ModelError`](crate::model::ModelError)s.

pub use java_compat::regex::*;
