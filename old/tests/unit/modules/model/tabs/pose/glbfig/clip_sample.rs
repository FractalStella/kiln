use super::*;
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn write_clip_sample() {
    let Ok(d) = std::env::var("KILN_DUMP") else { return };
    let p = figure_prop(1, 0.0, 0.0);
    let mut a = vec![[0.0f32; 3]; 17];
    for (j, e) in preset(2) {
        a[j] = e;
    }
    let mut b = vec![[0.0f32; 3]; 17];
    b[5] = [0.0, 0.0, 5.0];
    b[8] = [0.0, 0.0, -5.0];
    let g = build_clip(&p, false, "T", "lower", &vec![(0.0, a), (1.0, b)]).unwrap();
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(format!("{d}/clip.glb"), g).unwrap();
}
