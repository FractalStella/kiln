use super::*;
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn probe_snippet_round_trip() {
    let Ok(p) = std::env::var("KILN_SNIPPET") else { return };
    let src = std::fs::read_to_string(p).unwrap();
    let cs = convert(&src, Style::Gd, "X");
    println!(
        "=== CS\n{}",
        match &cs {
            Ok(c) => c.clone(),
            Err(d) => format!("ERR {}:{}", d.line + 1, d.msg),
        }
    );
    if let Ok(c) = cs {
        let back = convert(&c, Style::Cs, "X");
        println!(
            "=== BACK\n{}",
            match back {
                Ok(c) => c,
                Err(d) => format!("ERR {}:{}", d.line + 1, d.msg),
            }
        );
    }
}
