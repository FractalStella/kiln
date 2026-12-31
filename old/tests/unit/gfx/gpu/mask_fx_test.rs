use super::*;
use crate::gfx::rig2d::model::Blend;
use crate::screenfx::{FxPass, FxStack, PassKind};

#[test]
fn masked_effect_layer_only_shows_inside_its_mask() {
    let Some(g) = super::blend_test::test_gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let mut c = Compositor::new(&g);
    c.resize(64, 64);
    let px: Vec<u8> = (0..64 * 64).flat_map(|_| [200u8, 40, 40, 255]).collect();
    let tex = GpuTex::rgba8(&g, 64, 64, &px);
    let geo = LayerGeo::new(&g, 1, 1);
    let quad = || vec![[0.0, 0.0], [64.0, 0.0], [0.0, 64.0], [64.0, 64.0]];
    let base = || DrawLayer {
        smooth: false,
        correct: None,
        shade: [0.0; 4],
        grp: 0,
        color: &tex,
        geo: &geo,
        positions: quad(),
        src: [0.0, 0.0, 64.0, 64.0],
        opacity: 1.0,
        blend: Blend::Normal,
        tint: [1.0; 3],
        tint_as_colour: false,
        masks: vec![],
        clip: None,
        rt_masks: vec![],
        fx: None,
    };
    let mut st = FxStack::new("t");
    st.add("tint_emit");
    st.items[0].colors.insert("tint".into(), [0.0, 0.0, 1.0]);
    let m: Vec<u8> = (0..64 * 64).map(|i| if i % 64 < 32 { 255 } else { 0 }).collect();
    let mask = Arc::new(GpuMask { tex: GpuTex::r8(&g, 64, 64, &m), x: 0, y: 0, init: 0.0 });
    let adj = |rt: Vec<Arc<GpuMask>>| DrawLayer {
        smooth: false,
        correct: None,
        shade: [0.0; 4],
        grp: 0,
        color: &tex,
        geo: &geo,
        positions: vec![],
        src: [0.0; 4],
        opacity: 1.0,
        blend: Blend::Normal,
        tint: [1.0; 3],
        tint_as_colour: false,
        masks: vec![],
        clip: None,
        rt_masks: rt,
        fx: Some(FxPass { stack: st.clone(), time: 0.0, kind: PassKind::Adjust { alpha_mask: false } }),
    };
    let at = |p: &[u8], x: usize, y: usize| {
        let i = (y * 64 + x) * 4;
        [p[i], p[i + 1], p[i + 2], p[i + 3]]
    };
    c.compose(&[base()], [0.0; 3], true);
    let plain = c.read_display();
    c.compose(&[base(), adj(vec![])], [0.0; 3], true);
    let unmasked = c.read_display();
    assert!(at(&unmasked, 50, 30)[2] > at(&plain, 50, 30)[2] + 100, "the effect applies everywhere without a mask");
    c.compose(&[base(), adj(vec![mask])], [0.0; 3], true);
    let out = c.read_display();
    assert!(at(&out, 10, 30)[2] > at(&plain, 10, 30)[2] + 100, "inside the mask the effect shows: {:?}", at(&out, 10, 30));
    assert_eq!(at(&out, 50, 30), at(&plain, 50, 30), "outside the mask the picture is untouched");
}
