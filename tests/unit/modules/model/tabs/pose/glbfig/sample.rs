use super::*;
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn write_sample() {
    let Ok(dir) = std::env::var("KILN_EXPORT_OUT") else { return };
    for (fig, name, hair, top, bottom, shoes) in [(1u8, "woman", 4u8, 3u8, 3u8, 2u8), (2, "man", 2, 1, 2, 1)] {
        let mut p = figure_prop(fig, 0.0, 0.0);
        p.look.hair_style = hair;
        p.look.hair = [120, 70, 40];
        p.look.eyes_on = true;
        p.look.top = top;
        p.look.bottom = bottom;
        p.look.shoes = shoes;
        std::fs::write(format!("{dir}/{name}.glb"), build(&p, true, name).unwrap()).unwrap();
    }
}
