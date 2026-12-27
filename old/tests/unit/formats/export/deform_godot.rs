pub fn rig_fixture(g: &crate::gpu::Gpu) -> crate::gfx::rig2d::doc::Doc {
    use crate::{gfx::rig2d::doc::*, gfx::rig2d::model::Blend, gfx::rig2d::rig::scene::Cam, gfx::rig2d::rig::*, gpu::*};
    let mut doc = Doc {
        pictures: Default::default(),
        width: 400,
        height: 400,
        nodes: vec![],
        roots: vec![],
        notes: vec![],
        bones: vec![],
        anims: vec![],
        next_id: 100,
        ext: Default::default(),
        fx: Default::default(),
    };
    let (w, h) = (64u32, 64u32);
    let add = |doc: &mut Doc, name: &str, px: Vec<u8>, f: &dyn Fn(&mut LayerData)| {
        let id = doc.nodes.len();
        let mut ld = LayerData {
            w,
            h,
            pivot: [0.5, 0.5],
            src: [0.0, 0.0, w as f32, h as f32],
            blend: Blend::Normal,
            tint: [1.0; 3],
            color: GpuTex::rgba8(g, w, h, &px),
            geo: LayerGeo::new(g, 2, 2),
            masks: vec![],
            clip: None,
            mesh: Mesh { cols: 2, rows: 2, ..Default::default() },
            bind: None,
            fx: vec![],
            pick: PickMask::from_rgba(w, h, &px),
        };
        f(&mut ld);
        ld.rebuild_geo(g);
        doc.nodes.push(Node {
            name: name.into(),
            parent: None,
            hidden: false,
            xf: Xf { x: (id as f32 - 4.0) * 40.0, ..Default::default() },
            kind: Kind::Layer(ld),
        });
        doc.roots.push(id);
        id
    };
    let full = [180u8, 120, 60, 255].repeat((w * h) as usize);
    let half: Vec<u8> = (0..w * h).flat_map(|i| if i % w < w / 2 { [180u8, 120, 60, 255] } else { [0, 0, 0, 0] }).collect();
    add(&mut doc, "mul", full.clone(), &|l| l.blend = Blend::Multiply);
    let tinted = add(&mut doc, "tinted", [255u8; 4].repeat((w * h) as usize), &|l| l.tint = [1.0, 0.5, 0.25]);
    add(&mut doc, "flick", full.clone(), &|l| {
        let mut f = Fx::new(1, "flicker");
        f.fade = 0.0;
        f.p.insert("amp".into(), 0.9);
        l.fx.push(f);
    });
    let base = add(&mut doc, "base", half, &|_| {});
    add(&mut doc, "clipped", full.clone(), &|l| l.clip = Some(base));
    add(&mut doc, "masked", full.clone(), &|l| {
        l.masks.push(std::sync::Arc::new(GpuMask { tex: GpuTex::r8(g, w / 2, h, &vec![0u8; (w / 2 * h) as usize]), x: 0, y: 0, init: 1.0 }))
    });
    let fade = add(&mut doc, "fade", full.clone(), &|_| {});
    doc.nodes[fade].xf.alpha = 0.5;
    add(&mut doc, "solid", full.clone(), &|_| {});
    let swap = add(&mut doc, "swap", full, &|_| {});
    let cam = doc.nodes.len();
    doc.nodes.push(Node { name: "Cam".into(), parent: None, hidden: false, xf: Xf::default(), kind: Kind::Group { children: vec![] } });
    doc.roots.push(cam);
    doc.ext.scene.cameras.insert(cam, Cam { w: 400, h: 400, ..Default::default() });
    doc.ext.scene.active_cam = Some(cam);
    for (i, (name, looping)) in [("Walk Cycle", false), ("a b", true), ("a_b", true), ("jump", false)].into_iter().enumerate() {
        let mut a = Anim::new(i as u32 + 1, name);
        a.length = 1.0;
        a.fps = 10.0;
        a.looping = looping;
        let ct = a.nodes.entry(cam).or_default();
        ct.sx = vec![Key::new(0.0, 1.0, Ease::Linear), Key::new(1.0, 2.0, Ease::Linear)];
        ct.sy = ct.sx.clone();
        a.nodes.entry(tinted).or_default().alpha = vec![Key::new(0.0, 1.0, Ease::Linear), Key::new(1.0, 0.5, Ease::Linear)];
        a.nodes.entry(swap).or_default().vis = vec![Key::new(0.0, 1.0, Ease::Step), Key::new(0.3, 0.0, Ease::Step)];
        doc.anims.push(a);
    }
    doc
}
#[test]
#[ignore = "needs KILN_RIG_IN and KILN_RIG_OUT"]
fn export_rig_file() {
    let (Ok(inp), Ok(out)) = (std::env::var("KILN_RIG_IN"), std::env::var("KILN_RIG_OUT")) else { return };
    let g = crate::gpu::blend_test::test_gpu().expect("gpu");
    let e: std::collections::HashMap<String, Vec<u8>> = crate::project::load_doc(std::path::Path::new(&inp))
        .unwrap()
        .into_iter()
        .map(|(k, v)| (k.trim_start_matches("rig2d/").to_string(), v))
        .collect();
    let doc = crate::modules::rig::tabs::rig2d::save::from_entries(&g, &e).unwrap();
    let (name, bytes, note) = crate::export::glb(&g, &doc, "rig", 100.0, false).unwrap();
    let dir = std::path::Path::new(&out);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(&name), &bytes).unwrap();
    std::fs::write(
        dir.join(format!("{}.tscn", name.trim_end_matches(".glb"))),
        crate::export::godot_scene(&name, &crate::export::res_path(dir)),
    )
    .unwrap();
    println!("wrote {name} - {note}");
}
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn dump_deform_glb() {
    use crate::{gfx::rig2d::doc::*, gfx::rig2d::model::Blend, gfx::rig2d::rig::*, gpu::*};
    let Ok(out) = std::env::var("KILN_OUT") else { return };
    let g = crate::gpu::blend_test::test_gpu().expect("gpu");
    let mut doc = Doc {
        pictures: Default::default(),
        width: 400,
        height: 400,
        nodes: vec![],
        roots: vec![],
        notes: vec![],
        bones: vec![],
        anims: vec![],
        next_id: 100,
        ext: Default::default(),
        fx: Default::default(),
    };
    doc.bones.push(Bone {
        id: 1,
        name: "b".into(),
        parent: None,
        x: -50.0,
        y: 0.0,
        rot: 0.0,
        sx: 1.0,
        sy: 1.0,
        len: 100.0,
        phys: Default::default(),
    });
    for (i, name) in ["free", "skinned"].iter().enumerate() {
        let (w, h) = (64u32, 64u32);
        let px = vec![200u8; (w * h * 4) as usize];
        let mut ld = LayerData {
            w,
            h,
            pivot: [0.5, 0.5],
            src: [0.0, 0.0, w as f32, h as f32],
            blend: Blend::Normal,
            tint: [1.0; 3],
            color: GpuTex::rgba8(&g, w, h, &px),
            geo: LayerGeo::new(&g, 2, 2),
            masks: vec![],
            clip: None,
            mesh: Mesh { cols: 2, rows: 2, ..Default::default() },
            bind: None,
            fx: vec![],
            pick: PickMask::from_rgba(w, h, &px),
        };
        ld.rebuild_geo(&g);
        doc.nodes.push(Node {
            name: name.to_string(),
            parent: None,
            hidden: false,
            xf: Xf { x: i as f32 * 100.0 - 50.0, ..Default::default() },
            kind: Kind::Layer(ld),
        });
        doc.roots.push(i);
    }
    doc.auto_bind(1, &[1], 2.0);
    let mut a = Anim::new(5, "wobble");
    a.length = 1.0;
    for id in 0..2 {
        let n = 9 * 2;
        let tr = a.nodes.entry(id).or_default();
        tr.ffd = vec![
            VKey { t: 0.0, v: vec![0.0; n], e: Ease::Linear },
            VKey { t: 0.5, v: (0..n).map(|k| if k == 8 { 40.0 } else { 0.0 }).collect(), e: Ease::Linear },
            VKey { t: 1.0, v: vec![0.0; n], e: Ease::Linear },
        ];
    }
    doc.anims.push(a);
    let (_, bytes, note) = super::glb(&g, &doc, "rig", 100.0, false).unwrap();
    eprintln!("{note}");
    std::fs::write(format!("{out}/deform.glb"), &bytes).unwrap();
}
