use super::*;
#[test]
fn round_trips_through_the_importer() {
    let red: Vec<u8> = (0..20 * 10).flat_map(|_| [255, 0, 0, 255]).collect();
    let items = vec![
        Node::group("Mascot", vec![Node::layer("head ✿", 5, 6, 20, 10, red.clone()), Node::empty("arm L")]),
        Node::Layer {
            name: "shade".into(),
            x: 0,
            y: 0,
            w: 20,
            h: 10,
            rgba: red,
            opacity: 0.5,
            hidden: true,
            blend: Blend::Multiply,
            clipped: true,
            mask: None,
        },
    ];
    let b = write(64, 32, &items, None);
    let dir = std::env::temp_dir().join(format!("kiln_psd_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("t.psd");
    std::fs::write(&p, &b).unwrap();
    let doc = crate::import::psd::read(&p, &crate::gfx::rig2d::model::ImportOpts { hidden: true, paper: false, masks: true, clip: true })
        .expect("Kiln reads its own PSD");
    fn walk(n: &[crate::gfx::rig2d::model::ImpNode], out: &mut Vec<String>) {
        for x in n {
            match x {
                crate::gfx::rig2d::model::ImpNode::Layer { name, opacity, .. } => out.push(format!("{name}@{opacity:.1}")),
                crate::gfx::rig2d::model::ImpNode::Group { name, children, .. } => {
                    out.push(format!("[{name}]"));
                    walk(children, out);
                }
            }
        }
    }
    let mut v = vec![];
    walk(&doc.nodes, &mut v);
    let names = format!("{v:?}");
    assert!(names.contains("[Mascot]") && names.contains("head ✿") && names.contains("shade@0.5"), "{names}");
    std::fs::remove_dir_all(dir).ok();
}

/// A file must come back as it was written: clipping, every blend mode, groups, opacity and hidden layers.
#[test]
fn keeps_clipping_blend_modes_opacity_and_hidden() {
    use crate::gfx::rig2d::model::{Blend, ImpNode, ImportOpts};
    let px: Vec<u8> = (0..4 * 4).flat_map(|_| [10, 20, 30, 255]).collect();
    let layer = |name: &str, blend: Blend, clipped: bool, hidden: bool, opacity: f32| Node::Layer {
        name: name.into(),
        x: 0,
        y: 0,
        w: 4,
        h: 4,
        rgba: px.clone(),
        opacity,
        hidden,
        blend,
        clipped,
        mask: None,
    };
    let mut items =
        vec![Node::group("top", vec![layer("tint", Blend::Color, true, false, 0.4), layer("under", Blend::Normal, false, false, 1.0)])];
    for b in Blend::ALL.iter().rev() {
        items.push(layer(b.label(), *b, false, false, 1.0));
    }
    items.push(layer("clipped", Blend::Normal, true, true, 0.7));
    items.push(layer("base", Blend::Normal, false, false, 1.0));
    let bytes = write(4, 4, &items, None);
    let dir = std::env::temp_dir().join(format!("kiln_psd_keep_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("k.psd");
    std::fs::write(&p, &bytes).unwrap();
    let doc = crate::import::psd::read(&p, &ImportOpts::default()).unwrap();
    std::fs::remove_dir_all(dir).ok();
    assert!(doc.notes.is_empty(), "nothing may be dropped: {:?}", doc.notes);
    fn flat<'a>(n: &'a [ImpNode], out: &mut Vec<&'a ImpNode>) {
        for x in n {
            out.push(x);
            if let ImpNode::Group { children, .. } = x {
                flat(children, out);
            }
        }
    }
    let mut all = vec![];
    flat(&doc.nodes, &mut all);
    for b in Blend::ALL {
        assert!(all.iter().any(|n| matches!(n, ImpNode::Layer { name, blend, .. } if name == b.label() && *blend == b)), "{b:?} lost");
    }
    assert!(all.iter().any(|n| matches!(n, ImpNode::Layer { name, clip_base: Some(_), hidden: true, opacity, .. } if name == "clipped" && (*opacity - 0.7).abs() < 0.01)));
    assert!(all.iter().any(|n| matches!(n, ImpNode::Layer { name, clip_base: Some(_), blend: Blend::Color, .. } if name == "tint")));
    assert!(all.iter().any(|n| matches!(n, ImpNode::Layer { name, clip_base: None, .. } if name == "base")));
}

/// Writes target/character.psd, a layered sample character for the Rig screenshots
/// (run with --ignored, then KILN_SHOT_FILE=target/character.psd for the rig2d shot).
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn make_sample_layered_character() {
    fn blob(w: u32, h: u32, colour: [u8; 3], round: bool) -> Vec<u8> {
        let mut out = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let (dx, dy) = ((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, (y as f32 + 0.5) / h as f32 * 2.0 - 1.0);
                let inside = if round { dx * dx + dy * dy <= 1.0 } else { dx.abs() <= 0.92 && dy.abs() <= 0.97 };
                if inside {
                    let shade = 1.0 - 0.25 * (dx + dy).max(0.0);
                    let i = ((y * w + x) * 4) as usize;
                    out[i..i + 4].copy_from_slice(&[
                        (colour[0] as f32 * shade) as u8,
                        (colour[1] as f32 * shade) as u8,
                        (colour[2] as f32 * shade) as u8,
                        255,
                    ]);
                }
            }
        }
        out
    }
    let skin = [236, 196, 170];
    let shirt = [214, 96, 60];
    let trousers = [60, 72, 110];
    let parts: Vec<(&str, i32, i32, u32, u32, [u8; 3], bool)> = vec![
        ("leg_left", 200, 520, 60, 260, trousers, false),
        ("leg_right", 290, 520, 60, 260, trousers, false),
        ("arm_left", 120, 300, 56, 230, shirt, false),
        ("arm_right", 374, 300, 56, 230, shirt, false),
        ("body", 180, 280, 190, 270, shirt, false),
        ("head", 195, 90, 160, 180, skin, true),
        ("hair", 185, 70, 180, 110, [70, 44, 30], true),
        ("eyes", 240, 160, 70, 24, [40, 40, 50], false),
    ];
    let nodes: Vec<Node> =
        parts.iter().map(|(name, x, y, w, h, c, round)| Node::layer(name, *x, *y, *w, *h, blob(*w, *h, *c, *round))).collect();
    let bytes = write(560, 820, &[Node::group("character", nodes)], None);
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/target/character.psd"), bytes).unwrap();
}

/// A real layered file: every layer comes in, and nothing is reported as dropped.
/// Run with KILN_TEST_PSD=<file.psd> cargo test --lib reads_a_real_psd -- --ignored
#[test]
#[ignore = "reads a real PSD named by KILN_TEST_PSD"]
fn reads_a_real_psd() {
    let Some(p) = std::env::var_os("KILN_TEST_PSD") else { return };
    let doc = crate::import::psd::read(std::path::Path::new(&p), &crate::gfx::rig2d::model::ImportOpts::default()).unwrap();
    assert!(!doc.nodes.is_empty());
    assert!(!doc.notes.iter().any(|n| n.contains("unsupported")), "dropped: {:?}", doc.notes);
}

/// A file whose clipped layers carry no clipping flag but are named "Inherit Alpha ..." (the supplied file).
#[test]
fn inherit_alpha_layers_without_the_flag_are_clipped() {
    use crate::gfx::rig2d::model::{ImpNode, ImportOpts};
    let px: Vec<u8> = (0..4 * 4).flat_map(|_| [10, 20, 30, 255]).collect();
    let layer = |name: &str| Node::layer(name, 0, 0, 4, 4, px.clone());
    let bytes = write(4, 4, &[layer("Inherit Alpha - hair"), layer("Base")], None);
    let dir = std::env::temp_dir().join(format!("kiln_psd_ia_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("ia.psd");
    std::fs::write(&p, &bytes).unwrap();
    let on = crate::import::psd::read(&p, &ImportOpts::default()).unwrap();
    let off = crate::import::psd::read(&p, &ImportOpts { clip: false, ..ImportOpts::default() }).unwrap();
    std::fs::remove_dir_all(dir).ok();
    let clip_of = |d: &crate::gfx::rig2d::model::ImpDoc, n: &str| {
        d.nodes.iter().find_map(|x| match x {
            ImpNode::Layer { name, clip_base, .. } if name == n => Some(clip_base.is_some()),
            _ => None,
        })
    };
    assert_eq!(clip_of(&on, "Inherit Alpha - hair"), Some(true), "names must not carry a trailing NUL either");
    assert_eq!(clip_of(&on, "Base"), Some(false));
    assert_eq!(clip_of(&off, "Inherit Alpha - hair"), Some(false));
}

#[test]
fn layer_and_group_masks_round_trip() {
    use crate::gfx::rig2d::model::{ImpNode, ImportOpts};
    let px: Vec<u8> = (0..4 * 4).flat_map(|_| [10, 20, 30, 255]).collect();
    let mask = |v: u8| MaskPlane { x: 0, y: 0, w: 4, h: 4, a: vec![v; 16], init: 0, disabled: false };
    let items = vec![
        Node::Group {
            name: "g".into(),
            children: vec![Node::layer("inside", 0, 0, 4, 4, px.clone())],
            open: true,
            hidden: false,
            opacity: 1.0,
            blend: Some(Blend::Multiply),
            mask: Some(mask(90)),
        },
        Node::Layer {
            name: "masked".into(),
            x: 0,
            y: 0,
            w: 4,
            h: 4,
            rgba: px,
            opacity: 1.0,
            hidden: false,
            blend: Blend::Normal,
            clipped: false,
            mask: Some(mask(200)),
        },
    ];
    let bytes = write(4, 4, &items, None);
    let dir = std::env::temp_dir().join(format!("kiln_psd_mask_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("m.psd");
    std::fs::write(&p, &bytes).unwrap();
    let doc = crate::import::psd::read(&p, &ImportOpts::default()).unwrap();
    std::fs::remove_dir_all(dir).ok();
    let mut found = vec![];
    fn walk(n: &[ImpNode], out: &mut Vec<(String, Vec<u8>)>) {
        for x in n {
            match x {
                ImpNode::Layer { name, masks, .. } => out.push((name.clone(), masks.iter().map(|m| m.a[0]).collect())),
                ImpNode::Group { children, blend, .. } => {
                    assert_eq!(*blend, Blend::Multiply, "group blend");
                    walk(children, out)
                }
            }
        }
    }
    walk(&doc.nodes, &mut found);
    assert!(found.contains(&("masked".to_string(), vec![200])), "{found:?}");
    assert!(found.contains(&("inside".to_string(), vec![90])), "{found:?}");
}

#[test]
fn image_resources_are_written_and_the_file_still_reads() {
    let red: Vec<u8> = (0..4 * 4).flat_map(|_| [255, 0, 0, 255]).collect();
    let items = vec![Node::layer("a", 0, 0, 4, 4, red)];
    let b = write_with(8, 8, &items, None, &[resolution_resource(300), icc_resource(vec![1, 2, 3])]);
    let res_len = u32::from_be_bytes(b[30..34].try_into().unwrap()) as usize;
    let res = &b[34..34 + res_len];
    assert_eq!(&res[..6], b"8BIM\x03\xED");
    assert_eq!(u32::from_be_bytes(res[12..16].try_into().unwrap()), 300 << 16, "300 pixels per inch, fixed point");
    assert_eq!(res_len % 2, 0);
    let dir = std::env::temp_dir().join(format!("kiln_psd_res_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("r.psd");
    std::fs::write(&p, &b).unwrap();
    let doc = crate::import::psd::read(&p, &crate::gfx::rig2d::model::ImportOpts { hidden: true, paper: false, masks: true, clip: true });
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(doc.expect("still reads").width, 8);
}
