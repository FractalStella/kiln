#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn probe_gd_to_kn_keeps_autoload_names() {
    let src = "extends Node\nfunc f():\n\tSounds.play_reverb_at(\"x\", Vector3.ZERO, 1.0)\n\tvar s = Sounds.volume\n";
    let kn = super::convert(src, super::Style::Gd, "Probe").expect("convert");
    println!("CONVERTED:\n{kn}");
}
