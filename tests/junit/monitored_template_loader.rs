//! `freemarker.test.MonitoredTemplateLoader` (`test/test/MonitoredTemplateLoader.java`): a `StringTemplateLoader`
//! that records what the template cache asks of it, and helpers the ported cache and lookup tests share.
//!
//! freemarker-rs's [`TemplateLoader`] has `find` (`findTemplateSource`) and `load_in` (`getReader`) but no
//! `getLastModified` or `closeTemplateSource` (there is no template update check and no source object to close), so
//! only `FindTemplateSourceEvent` and `GetReaderEvent` are recorded; [`Event::comparable`] drops the other two from
//! an upstream expected event list before comparing.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use freemarker::engine::{Configuration, Environment, LoadedTemplate, TemplateLoader};
use freemarker::model::SimpleHash;
use freemarker::parser::ParserConfig;
use freemarker::{ElementKind, TemplateError};
use java_compat::text::Locale;

/// `MonitoredTemplateLoader`'s event classes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    FindTemplateSource(String, bool),
    GetLastModified(String),
    GetReader(String),
    CloseTemplateSource(String),
}

impl Event {
    /// Whether freemarker-rs's loader interface can raise the event (see the module documentation).
    pub fn comparable(&self) -> bool {
        matches!(self, Event::FindTemplateSource(..) | Event::GetReader(_))
    }
}

/// `new FindTemplateSourceEvent(name, found)` and the other constructors.
#[allow(non_snake_case)]
pub fn FindTemplateSourceEvent(name: &str, found: bool) -> Event {
    Event::FindTemplateSource(name.into(), found)
}
#[allow(non_snake_case)]
pub fn GetLastModifiedEvent(name: &str) -> Event {
    Event::GetLastModified(name.into())
}
#[allow(non_snake_case)]
pub fn GetReaderEvent(name: &str) -> Event {
    Event::GetReader(name.into())
}
#[allow(non_snake_case)]
pub fn CloseTemplateSourceEvent(name: &str) -> Event {
    Event::CloseTemplateSource(name.into())
}

#[derive(Default)]
struct State {
    templates: HashMap<String, String>,
    events: Vec<Event>,
}

/// The loader; clones share their templates and events, so a test keeps one while the configuration owns another.
#[derive(Clone, Default)]
pub struct MonitoredTemplateLoader(Rc<RefCell<State>>);

impl MonitoredTemplateLoader {
    pub fn new() -> MonitoredTemplateLoader {
        MonitoredTemplateLoader::default()
    }

    /// `putTemplate(name, templateContent)`.
    pub fn put_template(&self, name: &str, content: &str) {
        self.0.borrow_mut().templates.insert(name.into(), content.into());
    }

    /// `clearEvents()`.
    pub fn clear_events(&self) {
        self.0.borrow_mut().events.clear();
    }

    /// `getEvents()`.
    pub fn get_events(&self) -> Vec<Event> {
        self.0.borrow().events.clone()
    }

    /// `getNamesSearched()`: the names of the `FindTemplateSourceEvent`s.
    pub fn get_names_searched(&self) -> Vec<String> {
        self.0
            .borrow()
            .events
            .iter()
            .filter_map(|e| match e {
                Event::FindTemplateSource(n, _) => Some(n.clone()),
                _ => None,
            })
            .collect()
    }

    /// `assertEquals(expected, tl.getEvents())`, the events the Rust loader can't raise dropped from `expected`.
    #[track_caller]
    pub fn assert_events(&self, expected: Vec<Event>) {
        let expected: Vec<Event> = expected.into_iter().filter(Event::comparable).collect();
        assert_eq!(expected, self.get_events());
    }
}

impl TemplateLoader for MonitoredTemplateLoader {
    fn load(&self, name: &str) -> Option<String> {
        self.0.borrow().templates.get(name).cloned()
    }
    fn find(&self, name: &str) -> bool {
        let found = self.0.borrow().templates.contains_key(name);
        self.0.borrow_mut().events.push(Event::FindTemplateSource(name.into(), found));
        found
    }
    /// `StringTemplateLoader.getReader`: the text as it is, whatever the encoding.
    fn load_in(&self, name: &str, _encoding: &str) -> Option<Result<String, String>> {
        self.0.borrow_mut().events.push(Event::GetReader(name.into()));
        self.load(name).map(Ok)
    }
}

/// `new Configuration(incompatibleImprovements)` with `loader` (`setTemplateLoader`): FreeMarker's own defaults,
/// not Keycloak's HTML output format for `*.ftl`; default encoding UTF-8 and locale en_US as Keycloak's JVM has.
pub fn new_configuration(incompatible_improvements: u32, loader: Box<dyn TemplateLoader>) -> Configuration {
    let mut cfg = Configuration::keycloak(loader);
    cfg.incompatible_improvements = incompatible_improvements;
    cfg.parser_config = Box::new(move |_| ParserConfig { incompatible_improvements, ..ParserConfig::default() });
    cfg
}

/// `new Locale(language, country, variant)`.
pub fn locale(language: &str, country: &str, variant: &str) -> Locale {
    Locale::new(language, country, variant)
}

/// `Template.toString()` (`getRootTreeNode().getCanonicalForm()`) of a template made of static text only, the only
/// kind the ported tests print: its text.
pub fn template_to_string(t: &LoadedTemplate) -> String {
    fn text(e: &freemarker::Element, out: &mut String) {
        match &e.kind {
            ElementKind::Text { text, .. } => out.push_str(text),
            ElementKind::MixedContent => {}
            k => panic!("not a static-text template: {k:?}"),
        }
        for c in &e.children {
            text(c, out);
        }
    }
    let mut s = String::new();
    text(&t.parsed.root, &mut s);
    s
}

/// `template.process(dataModel, out)` with an empty data model.
pub fn process(cfg: &Configuration, t: Rc<LoadedTemplate>) -> Result<String, TemplateError> {
    Environment::new(cfg, t, Rc::new(SimpleHash::new())).process()
}
