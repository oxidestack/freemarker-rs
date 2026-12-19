//! Parses a template file as Keycloak would and prints FreeMarker's parse error, if any:
//! `cargo run --example parse -- <file.ftl>`.
fn main() {
    let path = std::env::args().nth(1).expect("usage: parse <template>");
    let source = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let name = std::path::Path::new(&path).file_name().unwrap().to_str().unwrap().to_string();
    match freemarker::parse(&source, Some(&name), &freemarker::ParserConfig::keycloak(&name)) {
        Ok(t) => println!("parsed: {} top-level children", t.root.children.len()),
        Err(e) => println!("{}", e.message()),
    }
}
