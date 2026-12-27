use super::*;
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn dump_presets() {
    let d = PathBuf::from(std::env::var("KILN_DUMP").unwrap());
    for (p, _, _) in PLATFORMS {
        let _ = add_preset(&d, p);
    }
}
