use super::*;
#[test]
#[ignore]
fn dump_presets() {
    let d = PathBuf::from(std::env::var("KILN_DUMP").unwrap());
    for (p, _, _) in PLATFORMS {
        let _ = add_preset(&d, p);
    }
}
