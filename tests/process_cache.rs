//! `Configuration::process_with_cache`: parsed templates kept across calls.
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use freemarker::engine::{Configuration, TemplateLoader};
use freemarker::model::SimpleHash;

struct Counting(Rc<Cell<usize>>);

impl TemplateLoader for Counting {
    fn find(&self, name: &str) -> bool {
        matches!(name, "main.ftl" | "lib.ftl")
    }
    fn load(&self, name: &str) -> Option<String> {
        self.0.set(self.0.get() + 1);
        match name {
            "main.ftl" => Some("<#import \"lib.ftl\" as l>${l.x}".into()),
            "lib.ftl" => Some("<#assign x=\"v\">".into()),
            _ => None,
        }
    }
}

#[test]
fn a_kept_cache_reads_and_parses_each_template_once() {
    let reads = Rc::new(Cell::new(0));
    let mut cache = HashMap::new();
    for _ in 0..3 {
        let cfg = Configuration::keycloak(Box::new(Counting(reads.clone())));
        let out = cfg
            .process_with_cache(&mut cache, "main.ftl", Rc::new(SimpleHash::new()))
            .unwrap();
        assert_eq!(out, "v");
    }
    assert_eq!(reads.get(), 2, "main and lib read once");
    let cfg = Configuration::keycloak(Box::new(Counting(reads.clone())));
    cfg.process("main.ftl", Rc::new(SimpleHash::new())).unwrap();
    assert_eq!(reads.get(), 4, "process() keeps nothing");
}
