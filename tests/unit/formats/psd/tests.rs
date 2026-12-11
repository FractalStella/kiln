use super::*;
#[test]
fn round_trips_through_the_importer() {
    let red: Vec<u8> = (0..20 * 10).flat_map(|_| [255, 0, 0, 255]).collect();
    let items = vec![
        Node::group("Mascot", vec![Node::layer("head ✿", 5, 6, 20, 10, red.clone()), Node::empty("arm L")]),
        Node::Layer { name: "shade".into(), x: 0, y: 0, w: 20, h: 10, rgba: red, opacity: 0.5, hidden: true, blend: Blend::Multiply },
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
