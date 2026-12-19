//! Dumps the tokens of a template (the token manager alone, no parser): `cargo run --example tokens -- '<text>'`.
fn main() {
    let src = std::env::args().nth(1).expect("usage: tokens <template text>");
    let mut lexer = freemarker::lexer::Lexer::new(&src, 8);
    lexer.autodetect_tag_syntax = true;
    loop {
        match lexer.next_token() {
            Ok(t) => {
                println!(
                    "{:>3} {:?} {}:{}-{}:{}",
                    t.kind, t.image, t.begin_line, t.begin_column, t.end_line, t.end_column
                );
                if t.kind == 0 {
                    break;
                }
            }
            Err(e) => {
                println!("error {:?}", e);
                break;
            }
        }
    }
}
