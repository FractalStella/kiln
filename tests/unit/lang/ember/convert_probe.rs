#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn probe_convert_a_real_script_both_ways() {
    let Ok(path) = std::env::var("KILN_CONVERT_FILE") else { return };
    let out = std::env::var("KILN_CONVERT_OUT").unwrap_or_else(|_| "/tmp".into());
    if let Ok(g) = std::env::var("KILN_GLOBALS") {
        super::names::set_globals(g.split(',').map(String::from).collect());
    }
    let text = std::fs::read_to_string(&path).unwrap();
    let style = super::detect(&text);
    let (gd_a, _) = super::compile(&text, style).expect("original does not compile");
    std::fs::write(format!("{out}/a.gd"), &gd_a).unwrap();
    let cs = super::convert(&text, style, "Alec").expect("convert to C#-like failed");
    std::fs::write(format!("{out}/cs.kn"), &cs).unwrap();
    let st2 = super::detect(&cs);
    match super::compile(&cs, st2) {
        Ok((gd_b, _)) => {
            std::fs::write(format!("{out}/b.gd"), &gd_b).unwrap();
            println!("CONVERT same generated script: {}", gd_a == gd_b);
        }
        Err(d) => println!("CONVERT second compile failed at line {}: {}", d.line + 1, d.msg),
    }
}
