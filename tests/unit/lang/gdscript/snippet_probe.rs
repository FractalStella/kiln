use super::*;
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn probe_snippet_format() {
    let Ok(p) = std::env::var("KILN_SNIPPET") else { return };
    let src = std::fs::read_to_string(p).unwrap();
    match format(&src) {
        Ok(text) => println!("=== FORMATTED\n{text}"),
        Err(d) => println!("=== ERR {}:{}", d.line + 1, d.msg),
    }
}
