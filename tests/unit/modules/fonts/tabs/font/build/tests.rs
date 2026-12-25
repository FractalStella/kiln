use super::*;

fn drawn(letters: &str) -> Doc {
    let mut ink = vec![0; CELL * CELL];
    stamp(&mut ink, 256.0, 200.0, 60.0, 60.0, 0.0, false);
    let mut doc = Doc::default();
    letters.chars().for_each(|c| doc.draw(c, ink.clone()));
    doc
}

#[test]
fn what_is_left_out_or_borrowed_is_said() {
    let mut doc = drawn("fo");
    for seq in ["fi", "fo", "->"] {
        doc.add_lig(seq).unwrap();
    }
    let (fi, ink) = (doc.ligs[0].cp, doc.drawings[&'f'].to_vec());
    doc.draw(fi, ink.clone());
    doc.draw(doc.ligs[1].cp, ink);
    let mut making = Making { doc, list: vec!['f', 'o', '!'] };
    let made = making.build().unwrap();
    let left: Vec<&str> = made.left_out.iter().map(|l| l.0.as_str()).collect();
    assert_eq!(left, ["fi", "->"]);
    let said = made.told(Path::new("a.ttf"));
    assert!(said.contains("fi (i is not in the font)") && said.contains("-> (it is not drawn)"), "{said}");
    making.doc.fallback = true;
    making.doc.fallback_font = "/nowhere/Mine.ttf".into();
    let made = making.build().unwrap();
    let said = made.told(Path::new("a.ttf"));
    assert!(
        !said.contains("fi (") && said.contains("Mine.ttf could not be read") && said.contains("came from the fallback font"),
        "{said}"
    );
    let inter: Vec<u8> = "The Inter Project Authors".encode_utf16().flat_map(u16::to_be_bytes).collect();
    assert!(made.bytes.windows(inter.len()).any(|w| w == inter), "the notice of the borrowed font is in the file");
    assert!(Making { doc: Doc::default(), list: vec![] }.build().is_err());
}
