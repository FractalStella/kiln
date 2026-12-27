use super::*;
use image::ImageEncoder;
// Needs Moho-exported glTF rigs, which cannot ship in the repo (someone's game assets).
// Run: KILN_RIG_DIR=<folder of .gltf rigs> cargo test moho_layer_order -- --ignored
#[test]
#[ignore = "needs KILN_RIG_DIR"]
fn moho_layer_order() {
    let dir = std::path::PathBuf::from(std::env::var("KILN_RIG_DIR").expect("set KILN_RIG_DIR to a folder of Moho-exported .gltf rigs"));
    let rigs: Vec<_> =
        std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "gltf")).collect();
    assert!(!rigs.is_empty(), "no .gltf rig in {}", dir.display());
    for p in rigs {
        let f = p.display();
        let rig = read_bytes(&std::fs::read(&p).unwrap(), p.parent(), "r").unwrap();
        let nums: Vec<u32> = rig.layers.iter().filter_map(|l| l.name.rsplit("__").next().and_then(|n| n.parse().ok())).collect();
        assert!(
            nums.len() == rig.layers.len() && nums.windows(2).all(|w| w[0] < w[1]),
            "{f}: {:?}",
            rig.layers.iter().map(|l| l.name.clone()).collect::<Vec<_>>()
        );
    }
}
// Run: KILN_FX_OUT=<output folder> KILN_RIG_GLTF=<rig .gltf> [KILN_DOC=<project file>] cargo test write_godot_fixture -- --ignored
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn write_godot_fixture() {
    let Ok(out) = crate::dev_env("KILN_FX_OUT") else { return };
    let path = std::env::var("KILN_RIG_GLTF").expect("set KILN_RIG_GLTF to a Moho-exported .gltf rig");
    let p = std::path::Path::new(&path);
    let g = crate::gpu::blend_test::test_gpu().expect("gpu");
    let kdoc = crate::dev_env("KILN_DOC").ok().map(|f| {
        let all = crate::project::load_doc(std::path::Path::new(&f)).unwrap();
        let pre = all.keys().find_map(|k| k.strip_suffix("doc.json")).expect("no rig in project").to_string();
        let mine: std::collections::HashMap<String, Vec<u8>> =
            all.iter().filter_map(|(k, v)| k.strip_prefix(&pre).map(|r| (r.to_string(), v.clone()))).collect();
        crate::modules::rig::tabs::rig2d::save::from_entries(&g, &mine).unwrap()
    });
    let from_kiln = kdoc.is_some();
    let mut doc = match kdoc {
        Some(d) => d,
        None => {
            let bytes = std::fs::read(p).unwrap();
            let rig = read_bytes(&bytes, p.parent(), "w").unwrap();
            crate::gfx::rig2d::doc::Doc::from_gltf_rig(&g, rig)
        }
    };
    if crate::dev_env("KILN_SFX").is_ok() {
        let pcm = crate::sfx::Pcm { data: (0..4410).map(|i| (i as f32 * 0.06).sin() * 0.5).collect(), rate: 44100.0 };
        let sid = crate::sfx::bank().add_pcm("beep", &pcm);
        for a in doc.anims.iter_mut() {
            a.sfx.push(crate::sfx::SfxEvent { id: 1, t: 0.1, sound: sid, vol: 1.0, pitch: 0.0, rand: 0.0 });
        }
    }
    if crate::dev_env("KILN_SNAPTIME").is_ok() {
        let t = std::time::Instant::now();
        let s = doc.snapshot();
        let a = t.elapsed();
        let t = std::time::Instant::now();
        doc.restore(&g, &s);
        eprintln!("SNAP {} MB: snapshot {:?}, restore {:?}", s.len() / 1_000_000, a, t.elapsed());
        return;
    }
    if let Some(only) = crate::dev_env("KILN_ONLY").ok().and_then(|v| v.parse::<usize>().ok()) {
        for i in 0..doc.nodes.len() {
            if i != only && doc.layer(i).is_some() {
                doc.nodes[i].hidden = true;
            }
        }
    }
    let tpls: Vec<&str> = crate::dev_env("KILN_FX_TPL").unwrap_or("vignette,aurora".into()).leak().split(',').collect();
    if !from_kiln && !tpls.is_empty() && tpls[0] != "none" {
        use crate::{gfx::rig2d::doc::*, gfx::rig2d::model::Blend, gfx::rig2d::rig::*, gpu::*};
        let id = doc.nodes.len();
        let ld = LayerData {
            w: 1,
            h: 1,
            pivot: [0.5, 0.5],
            src: [0.0, 0.0, 1.0, 1.0],
            blend: Blend::Normal,
            tint: [1.0; 3],
            color: GpuTex::rgba8(&g, 1, 1, &[0, 0, 0, 0]),
            geo: LayerGeo::new(&g, 1, 1),
            masks: vec![],
            clip: None,
            mesh: Mesh { cols: 1, rows: 1, ..Default::default() },
            bind: None,
            fx: vec![],
            pick: PickMask::from_rgba(1, 1, &[0, 0, 0, 0]),
        };
        doc.nodes.push(Node { name: "Effects".into(), parent: None, hidden: false, xf: Xf::default(), kind: Kind::Layer(ld) });
        doc.roots.push(id);
        let mut st = crate::screenfx::FxStack::new("fx");
        for t in &tpls {
            st.add(t);
        }
        doc.fx.effect_layers.insert(id, crate::screenfx::rigdoc::EffectLayer { stack: st, alpha_mask: false });
    }
    let stem = crate::dev_env("KILN_NAME").unwrap_or("rig".into());
    let (name, bytes, note) = crate::export::glb(&g, &doc, &stem, 100.0, false).unwrap();
    eprintln!("exported {name}: {} MB; {note}", bytes.len() / 1_000_000);
    let res = crate::dev_env("KILN_RES").unwrap_or("res://".into());
    std::fs::write(format!("{out}/{stem}.glb"), &bytes).unwrap();
    for (n, b) in crate::export::sfx_files(&doc, &stem) {
        let p = std::path::Path::new(&out).join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b).unwrap();
    }
    std::fs::write(format!("{out}/{stem}.tscn"), crate::export::godot_scene(&format!("{stem}.glb"), &res)).unwrap();
    {
        let (w, h) = (1130u32, 665u32);
        let k = w as f32 / doc.width as f32;
        let (dw, dh) = (doc.width as f32, doc.height as f32);
        let mut c = crate::gpu::Compositor::new(&g);
        c.resize(w, h);
        let (list, _) = doc.draw_list(None, 1e-5, true, &|p: crate::gfx::rig2d::rig::V2| [(p[0] + dw / 2.0) * k, (dh / 2.0 - p[1]) * k]);
        c.compose(&list, [0.078, 0.067, 0.055], false);
        let px = c.read_display();
        let mut o = Vec::new();
        image::codecs::png::PngEncoder::new(&mut o).write_image(&px, w, h, image::ExtendedColorType::Rgba8).unwrap();
        std::fs::write(format!("{out}/kiln.png"), o).unwrap();
    }
    eprintln!("canvas {}x{}", doc.width, doc.height);
}
