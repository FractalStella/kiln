use super::*;
#[test]
fn presets_simulate_render_and_export() {
    {
        let fx = Effect { emitters: vec![blank_emitter()], ..Effect::default() };
        let mut s = Sim::new();
        for _ in 0..6 {
            s.step(&fx, 1.0 / 30.0);
        }
        assert!(!s.ps.is_empty(), "the from-scratch effect shows particles at once");
    }
    for n in PRESETS {
        let fx = Effect { emitters: preset(n), ..Effect::default() };
        let mut s = Sim::new();
        for _ in 0..6 {
            s.step(&fx, 1.0 / 30.0);
        }
        assert!(!s.ps.is_empty(), "{n} made no particles");
    }
    let fx = Effect { emitters: preset("Sparks"), ..Effect::default() };
    let mut s = Sim::new();
    s.step(&fx, 0.01);
    assert_eq!(s.ps.len(), 40);
    for _ in 0..30 {
        s.step(&fx, 0.05);
    }
    assert!(s.ps.len() < 40);
    let looks: Vec<Vec<u8>> = (0..5).map(look_texture).collect();
    let fx = Effect::default();
    let mut s = Sim::new();
    for _ in 0..30 {
        s.step(&fx, 1.0 / 30.0);
    }
    let f = raster(&fx, &s, &looks, None, 128, 128, vec2(64.0, 80.0), 0.3);
    assert_eq!(f.len(), 128 * 128 * 4);
    assert!(f.chunks_exact(4).any(|c| c[3] > 0));
    let g = godot_scene(&Effect { emitters: preset("Magic"), ..Effect::default() }, "magic");
    assert!(
        g.contains("type=\"CPUParticles2D\"")
            && g.contains("res://magic_0.png")
            && g.contains("color_ramp = SubResource(\"g1\")")
            && g.contains("blend_mode = 1")
    );
    assert_eq!(color(&fx.emitters[0], 0.0)[3], 1.0);
}
