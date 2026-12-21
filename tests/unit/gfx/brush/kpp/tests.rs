use super::*;
use std::io::Write;

const XML: &str = r#"<Preset paintopid="paintbrush" name="b)_Basic-2_Opacity">
 <param name="OpacityValue" type="string">0.5</param>
 <param name="FlowValue" type="string">0.8</param>
 <param name="PressureSize" type="string">true</param>
 <param name="brush_definition" type="string"><![CDATA[<Brush type="auto_brush" spacing="0.2" angle="0"><MaskGenerator diameter="40" ratio="0.5" hfade="0.25" type="circle"/></Brush>]]></param>
</Preset>"#;

/// A .kpp: a PNG with the preset in a "preset" text chunk.
fn kpp(xml: &str) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, 1, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.add_text_chunk("preset".into(), xml.into()).unwrap();
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[0, 0, 0, 255]).unwrap();
    }
    out
}

#[test]
fn a_preset_brings_its_numbers_over() {
    let b = from_kpp(&kpp(XML), &HashMap::new()).unwrap();
    assert_eq!(b.name, "b) Basic-2 Opacity");
    let v = &b.vals;
    assert_eq!((v.num(key::SIZE), v.num(key::SPACING), v.num(key::ROUNDNESS)), (40.0, 20.0, 50.0));
    assert_eq!((v.num(key::OPACITY), v.num(key::FLOW), v.num(key::HARDNESS)), (50.0, 80.0, 75.0));
    assert_eq!(v.dynm(key::SIZE_DYN).src, PRESS);
    assert_eq!(v.dynm(key::OPACITY_DYN).src, 0);
}

#[test]
fn a_file_that_is_not_a_preset_gives_nothing() {
    assert!(from_kpp(b"hello", &HashMap::new()).is_none());
    assert!(from_kpp(&kpp("<NotAPreset/>"), &HashMap::new()).is_none());
    assert!(import(b"hello").is_empty());
}

#[test]
fn a_bundle_gives_every_preset_and_a_picture_tip_from_beside_them() {
    let xml = XML.replace(
        r#"<Brush type="auto_brush" spacing="0.2" angle="0"><MaskGenerator diameter="40" ratio="0.5" hfade="0.25" type="circle"/></Brush>"#,
        r#"<Brush type="gbr_brush" spacing="0.1" filename="dot.gbr"/>"#,
    );
    let tip = crate::gfx::brush::tipfiles::tests::gbr("dot", 2, 2, 1, &[0, 0, 0, 0]);
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for (name, bytes) in [("brushes/a.kpp", kpp(&xml)), ("brushes/b.kpp", kpp(XML)), ("brush_tips/dot.gbr", tip)] {
        z.start_file(name, o).unwrap();
        z.write_all(&bytes).unwrap();
    }
    let got = import(&z.finish().unwrap().into_inner());
    assert_eq!(got.len(), 2);
    assert!(!got[0].pics[0].png.is_empty());
    assert_eq!(got[0].vals.pick(key::TIP_KIND), 0);
    assert_eq!(got[1].vals.pick(key::TIP_KIND), 1);
}
