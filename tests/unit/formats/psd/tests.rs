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
    let doc = crate::import::psd::read(&p, &crate::model::ImportOpts { hidden: true, paper: false, masks: true, clip: true })
        .expect("Kiln reads its own PSD");
    fn walk(n: &[crate::model::ImpNode], out: &mut Vec<String>) {
        for x in n {
            match x {
                crate::model::ImpNode::Layer { name, opacity, .. } => out.push(format!("{name}@{opacity:.1}")),
                crate::model::ImpNode::Group { name, children, .. } => {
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
