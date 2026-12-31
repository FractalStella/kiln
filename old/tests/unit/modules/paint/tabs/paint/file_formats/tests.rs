use super::*;
use crate::gfx::rig2d::model::Blend;
use std::sync::Arc;

fn layer(name: &str, x: i32, y: i32, w: u32, h: u32, c: [u8; 4]) -> ImpNode {
    ImpNode::Layer {
        name: name.into(),
        opacity: 0.5,
        hidden: false,
        blend: Blend::Multiply,
        x,
        y,
        w,
        h,
        rgba: c.repeat((w * h) as usize),
        masks: vec![],
        clip_base: None,
    }
}
fn doc(nodes: Vec<ImpNode>) -> ImpDoc {
    ImpDoc { width: 4, height: 4, nodes, notes: vec![], rig: None }
}

#[test]
fn modes_round_trip_except_the_ones_paint_has_no_name_for() {
    for m in 0..25u8 {
        assert_eq!(mode_of(blend_of(m)), m);
    }
    assert_eq!(blend_of(25), Blend::Normal);
    assert_eq!(mode_of(Blend::PinLight), 0);
}

#[test]
fn a_file_layer_is_placed_on_the_canvas_and_clipped_to_it() {
    let (s, live) = stack_from(&doc(vec![layer("a", 3, 3, 3, 3, [9, 8, 7, 255])])).unwrap();
    assert_eq!(s.list.len(), 1);
    assert_eq!((s.list[0].opacity, s.list[0].mode), (0.5, 1));
    assert_eq!(live.get(3, 3), [9, 8, 7, 255]);
    assert_eq!(live.get(2, 3)[3], 0);
}

#[test]
fn groups_become_folders_after_their_contents_and_the_top_layer_is_current() {
    let nodes = vec![
        layer("bottom", 0, 0, 4, 4, [1, 1, 1, 255]),
        ImpNode::Group {
            name: "g".into(),
            opacity: 1.0,
            hidden: true,
            blend: Blend::Normal,
            isolated: true,
            children: vec![layer("in", 0, 0, 1, 1, [2, 2, 2, 255])],
        },
    ];
    let (s, _) = stack_from(&doc(nodes)).unwrap();
    let names: Vec<_> = s.list.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["bottom", "in", "g"]);
    assert!(s.list[2].folder && !s.list[2].shown);
    assert_eq!(s.list[1].parent, s.list[2].uid);
    assert_eq!(s.list[0].parent, 0);
    assert_eq!(s.list[s.active].name, "in");
}

#[test]
fn masks_are_baked_into_the_alpha_and_empty_files_are_refused() {
    let mut l = layer("m", 0, 0, 2, 1, [10, 10, 10, 200]);
    if let ImpNode::Layer { masks, .. } = &mut l {
        masks.push(Arc::new(Mask { x: 0, y: 0, w: 1, h: 1, a: vec![255], init: 0 }));
    }
    let (_, live) = stack_from(&doc(vec![l])).unwrap();
    assert_eq!(live.get(0, 0)[3], 200);
    assert_eq!(live.get(1, 0)[3], 0);
    assert!(stack_from(&doc(vec![])).is_none());
}

#[test]
fn psd_nodes_run_top_first_and_cut_layers_to_their_paint() {
    let (mut s, mut live) = stack_from(&doc(vec![layer("a", 0, 0, 4, 4, [1, 1, 1, 255])])).unwrap();
    s.add(&mut live, None, Some("b".into()));
    live.put(2, 1, [5, 6, 7, 255]);
    let nodes = psd_nodes(&s, &live);
    assert_eq!(nodes.len(), 2);
    match &nodes[0] {
        Node::Layer { name, x, y, w, h, rgba, .. } => {
            assert_eq!((name.as_str(), *x, *y, *w, *h), ("b", 2, 1, 1, 1));
            assert_eq!(rgba, &[5, 6, 7, 255]);
        }
        _ => panic!("a layer"),
    }
    assert!(matches!(&nodes[1], Node::Layer { name, w: 4, h: 4, .. } if name == "a"));
}

#[test]
fn a_psd_written_from_a_stack_reads_back_with_the_same_layers() {
    let (s, live) = stack_from(&doc(vec![layer("a", 1, 1, 2, 2, [40, 50, 60, 255])])).unwrap();
    let bytes = ExportFmt::Psd.prepare(&s, &live, s.flat(&live), Default::default(), 90, ExportColour::default()).encode().unwrap();
    assert_eq!(&bytes[..4], b"8BPS");
    let dir = std::env::temp_dir().join(format!("kiln_psd_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("t.psd");
    std::fs::write(&p, &bytes).unwrap();
    let (back, blive) = open_layered(&p).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(back.list.len(), 1);
    assert_eq!(back.list[0].mode, 1);
    assert_eq!(blive.get(1, 1), [40, 50, 60, 255]);
}

#[test]
fn every_export_type_writes_its_own_signature() {
    let (s, live) = stack_from(&doc(vec![layer("a", 0, 0, 4, 4, [200, 100, 50, 128])])).unwrap();
    let sig = |f: ExportFmt| f.prepare(&s, &live, s.flat(&live), Default::default(), 80, ExportColour::default()).encode().unwrap();
    assert_eq!(&sig(ExportFmt::Png)[1..4], b"PNG");
    assert_eq!(&sig(ExportFmt::Jpeg)[..2], &[0xFF, 0xD8]);
    assert_eq!(&sig(ExportFmt::Webp)[..4], b"RIFF");
    let t = sig(ExportFmt::Tiff);
    assert!(t.starts_with(b"II*\0") || t.starts_with(b"MM\0*"));
    assert!(ExportFmt::Jpeg.has_quality() && !ExportFmt::Png.has_quality());
}

#[test]
fn jpeg_flattens_transparency_over_white() {
    assert_eq!(crate::imgfmt::over_white(&[0, 0, 0, 0, 0, 0, 0, 255, 100, 100, 100, 128]), vec![255, 255, 255, 0, 0, 0, 177, 177, 177]);
}

#[test]
fn layered_files_are_told_by_extension() {
    assert!(is_layered(std::path::Path::new("a.PSD")) && is_layered(std::path::Path::new("a.psb")));
    assert!(!is_layered(std::path::Path::new("a.png")));
}

#[test]
fn pass_through_and_isolated_groups_survive_a_psd() {
    let group = |isolated: bool| ImpNode::Group {
        name: "g".into(),
        opacity: 1.0,
        hidden: false,
        blend: Blend::Normal,
        isolated,
        children: vec![layer("in", 0, 0, 2, 2, [2, 2, 2, 255])],
    };
    for isolated in [false, true] {
        let (s, live) = stack_from(&doc(vec![layer("bottom", 0, 0, 4, 4, [1, 1, 1, 255]), group(isolated)])).unwrap();
        let f = s.list.iter().position(|l| l.folder).unwrap();
        assert_eq!(s.list[f].isolated, isolated);
        let bytes = ExportFmt::Psd.prepare(&s, &live, s.flat(&live), Default::default(), 90, ExportColour::default()).encode().unwrap();
        let dir = std::env::temp_dir().join(format!("kiln_psd_group_{}_{isolated}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("t.psd");
        std::fs::write(&p, &bytes).unwrap();
        let (back, _) = open_layered(&p).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        let f = back.list.iter().position(|l| l.folder).unwrap();
        assert_eq!(back.list[f].isolated, isolated, "a pass-through group is written as \"pass\" and read back");
    }
}

#[test]
fn a_layered_file_past_the_largest_side_is_refused_before_any_layer_is_laid_out() {
    let side = super::super::new_texture::MAX_SIDE as u32 + 1;
    let big = ImpDoc { width: side, height: 4, nodes: vec![layer("a", 0, 0, 1, 1, [1, 2, 3, 255])], notes: vec![], rig: None };
    assert!(stack_from(&big).is_none());
}

#[test]
fn linear_data_is_never_converted_and_every_format_keeps_the_print_size() {
    let (s, live) = stack_from(&doc(vec![layer("a", 0, 0, 4, 4, [200, 100, 50, 255])])).unwrap();
    let wide = ExportColour { space: Space::AdobeRgb, ..Default::default() };
    let data = PictureTags { dpi: 300, linear: true };
    for fmt in [ExportFmt::Jpeg, ExportFmt::Webp, ExportFmt::Tiff, ExportFmt::Png] {
        let b = fmt.prepare(&s, &live, s.flat(&live), data, 90, wide).encode().unwrap();
        assert!(crate::imgfmt::embedded_icc(&b).is_none(), "{fmt:?} carries no profile for linear data");
    }
    let colour = PictureTags { dpi: 300, linear: false };
    for fmt in [ExportFmt::Jpeg, ExportFmt::Tiff, ExportFmt::Png] {
        let b = fmt.prepare(&s, &live, s.flat(&live), colour, 90, wide).encode().unwrap();
        assert_eq!(crate::imgfmt::picture_tags(&b).map(|t| t.dpi), Some(300), "{fmt:?}");
    }
    let psd = ExportFmt::Psd.prepare(&s, &live, s.flat(&live), colour, 90, wide).encode().unwrap();
    assert!(psd.windows(6).any(|w| w == b"8BIM\x03\xED"), "PSD resolution");
    assert!(psd.windows(6).any(|w| w == b"8BIM\x04\x0F"), "PSD colour profile");
}

#[test]
fn an_empty_layer_and_a_switched_off_mask_survive_a_psd() {
    let (mut s, mut live) = stack_from(&doc(vec![layer("a", 1, 1, 2, 2, [40, 50, 60, 255])])).unwrap();
    s.add(&mut live, None, Some("empty".into()));
    let nodes = psd_nodes(&s, &live);
    assert!(matches!(&nodes[0], Node::Layer { name, w: 1, h: 1, .. } if name == "empty"), "written as one clear pixel");
    let bytes = ExportFmt::Psd.prepare(&s, &live, s.flat(&live), Default::default(), 90, ExportColour::default()).encode().unwrap();
    let dir = std::env::temp_dir().join(format!("kiln_psd_empty_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("e.psd");
    std::fs::write(&p, &bytes).unwrap();
    let back = open_layered(&p);
    std::fs::remove_dir_all(&dir).ok();
    let (back, _) = back.unwrap();
    assert_eq!(back.list.len(), 2, "the empty layer comes back");
}

#[test]
fn an_enlarged_export_is_bigger_with_hard_pixels() {
    let (s, live) = stack_from(&doc(vec![layer("a", 0, 0, 4, 4, [200, 100, 50, 255])])).unwrap();
    let job = |f: ExportFmt, n: u32| f.prepare(&s, &live, s.flat(&live), Default::default(), 80, ExportColour::default()).enlarged(n);
    let side = |b: &[u8]| u32::from_be_bytes([b[16], b[17], b[18], b[19]]);
    let (one, four) = (job(ExportFmt::Png, 1).encode().unwrap(), job(ExportFmt::Png, 4).encode().unwrap());
    assert_eq!(side(&four), side(&one) * 4, "the width in the PNG header");
    assert_eq!(job(ExportFmt::Psd, 4).times, 1, "a PSD keeps the canvas's size");
}

#[test]
fn an_animated_canvas_exports_its_frames() {
    let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
    let (mut s, mut b) = (Stack::default(), PixBuf::new(4, 2, red.repeat(8)));
    s.add_frame(&mut b);
    b.replace_all(4, 2, blue.repeat(8));
    let job = |f: ExportFmt| f.prepare(&s, &b, s.flat(&b), PictureTags::default(), 90, ExportColour::default()).enlarged(2);
    let sheet = job(ExportFmt::Sheet);
    let json = sheet.beside().unwrap();
    assert!(json.contains("\"x\": 8"), "{json}");
    let (w, h, px) = crate::imgfmt::decode_rgba(&sheet.encode().unwrap()).unwrap();
    assert_eq!((w, h), (16, 4));
    assert_eq!((&px[..4], &px[8 * 4..9 * 4]), (&red[..], &blue[..]));
    assert!(job(ExportFmt::Png).beside().is_none());
    assert_eq!(&job(ExportFmt::Gif).encode().unwrap()[..4], b"GIF8");
}

#[test]
fn only_the_frame_that_shows_is_on_in_a_psd() {
    let (mut s, mut b) = (Stack::default(), PixBuf::new(4, 2, [255, 0, 0, 255].repeat(8)));
    s.add_folder(&mut b);
    s.add_frame(&mut b);
    let nodes = psd_nodes(&s, &b);
    let Node::Group { hidden: true, children, .. } = &nodes[1] else { panic!("frame 1 is off") };
    assert!(children.iter().any(|n| matches!(n, Node::Group { hidden: false, .. })), "a folder in it keeps its switch");
    assert!(matches!(&nodes[0], Node::Group { hidden: false, .. }));
}

#[test]
fn the_export_card_has_room_for_every_type() {
    let longest = ExportFmt::ALL.map(|f| f.rows() + f.rows_to_keep());
    assert!(longest.iter().all(|rows| *rows == longest[0]), "{longest:?}");
    assert_eq!(ExportFmt::Psd.rows_to_keep(), 4, "a PSD has no size, profile, indexed colours or depth");
    assert_eq!(ExportFmt::Png.rows_to_keep(), 0);
}

#[test]
fn a_clip_to_a_folder_is_kept_without_the_stand_in_layer_and_clip_files_count_as_layered() {
    let inside = layer("in", 0, 0, 2, 2, [1, 1, 1, 255]);
    let folder =
        ImpNode::Group { name: "g".into(), opacity: 1.0, hidden: false, blend: Blend::Normal, isolated: true, children: vec![inside] };
    let base = crate::formats::import::groupclip::union_alpha(&[layer("in", 0, 0, 2, 2, [1, 1, 1, 255])], "g").unwrap();
    let mut shade = layer("shade", 0, 0, 4, 4, [2, 2, 2, 255]);
    if let ImpNode::Layer { clip_base, .. } = &mut shade {
        *clip_base = Some(1);
    }
    let (s, _) = stack_from(&doc(vec![folder, base, shade])).unwrap();
    let names: Vec<_> = s.list.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["in", "g", "shade"]);
    assert!(s.list[2].clipped);
    assert_eq!(s.clip_base_of(2), Some(1));
    assert!(is_layered(std::path::Path::new("a.CLIP")));
}

#[test]
fn the_import_file_window_shows_layered_files_beside_pictures() {
    let types = super::super::import_menu::openable();
    for ext in ["png", "psd", "psb", "clip"] {
        assert!(types.contains(&ext), "{ext}");
    }
}
