use super::*;

#[test]
fn print_sizes_turn_into_pixels_at_their_resolution() {
    let a4 = PRINT.iter().find(|p| p.name == "A4").unwrap().size(300);
    assert_eq!(a4.px(), (2480, 3508));
    let in_inches = Size { w: 2.0, h: 1.0, unit: Unit::In, dpi: 150 };
    assert_eq!(in_inches.px(), (300, 150));
    let in_cm = Size { w: 2.54, h: 2.54, unit: Unit::Cm, dpi: 300 };
    assert_eq!(in_cm.px(), (300, 300));
}

#[test]
fn a_print_size_at_screen_resolution_moves_to_print_resolution() {
    let a5 = PRINT.iter().find(|p| p.name == "A5").unwrap();
    assert_eq!(a5.size(PictureTags::SCREEN_DPI).dpi, 300);
    assert_eq!(a5.size(600).dpi, 600);
    assert_eq!(GAME[0].size(PictureTags::SCREEN_DPI).dpi, PictureTags::SCREEN_DPI);
}

#[test]
fn changing_unit_keeps_the_pixel_size() {
    let s = Size { w: 210.0, h: 297.0, unit: Unit::Mm, dpi: 300 };
    for unit in Unit::ALL {
        assert_eq!(s.in_unit(unit).px(), s.px(), "{unit:?}");
    }
}

#[test]
fn sizes_past_the_limit_do_not_fit() {
    assert!(Size { w: 8192.0, h: 8192.0, unit: Unit::Px, dpi: 72 }.fits_within(MAX_SIDE));
    assert!(!Size { w: 8193.0, h: 64.0, unit: Unit::Px, dpi: 72 }.fits_within(MAX_SIDE));
    assert!(!Size { w: 4.0, h: 64.0, unit: Unit::Px, dpi: 72 }.fits_within(MAX_SIDE));
    let a3 = PRINT.iter().find(|p| p.name == "A3").unwrap();
    assert!(a3.size(300).fits_within(MAX_SIDE));
    assert!(!a3.size(600).fits_within(MAX_SIDE));
}

#[test]
fn the_first_size_is_1024_pixels_and_later_the_last_one_used() {
    assert_eq!(Form::new("t".into(), Memory::default()).size.px(), (1024, 1024));
    let last = Size { w: 100.0, h: 148.0, unit: Unit::Mm, dpi: 300 };
    let remembered = Memory { last: Some(last), ..Default::default() };
    assert_eq!(Form::new("t".into(), remembered).size, last);
}

#[test]
fn memory_reads_back_what_it_wrote() {
    let m = Memory {
        saved: vec![SavedSize { name: "card".into(), size: Size { w: 63.0, h: 88.0, unit: Unit::Mm, dpi: 300 } }],
        last: Some(Size::default()),
        linear: true,
        fill: Some(Fill::Colour([1, 2, 3])),
    };
    let back: Memory = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
    assert_eq!(back.saved, m.saved);
    assert_eq!(back.last, m.last);
    assert!(back.linear);
    assert_eq!(back.fill, m.fill);
}

#[test]
fn a_new_canvas_starts_white_until_you_pick_another_fill() {
    assert_eq!(Form::new("c".into(), Memory::default()).fill, Fill::Colour([255, 255, 255]));
    let kept = Memory { fill: Some(Fill::Clear), ..Memory::default() };
    assert_eq!(Form::new("c".into(), kept).fill, Fill::Clear);
}

#[test]
fn the_kiln_background_preset_matches_kiln_backgrounds() {
    let kiln = SCREEN.iter().find(|p| p.name == "Kiln background").unwrap().size(PictureTags::SCREEN_DPI);
    assert_eq!(kiln.px(), (crate::wallpaper::SIZE[0] as i32, crate::wallpaper::SIZE[1] as i32));
    assert!(kiln.fits_within(MAX_SIDE));
}

#[test]
fn orientation_toggles_name_which_way_the_canvas_stands() {
    let a4 = Size { w: 210.0, h: 297.0, unit: Unit::Mm, dpi: 300 };
    assert_eq!(a4.orientation(), Orientation::Portrait);
    assert_eq!(a4.turned().orientation(), Orientation::Landscape);
    assert_eq!(a4.turned().turned(), a4);
    assert_eq!(Size::default().orientation(), Orientation::Square);
    let glyphs = [Orientation::Portrait, Orientation::Landscape, Orientation::Square].map(Orientation::glyph);
    assert_eq!(glyphs, ["portrait", "landscape", "box"]);
}

#[test]
fn paper_keeps_a_landscape_form_landscape_and_screens_keep_their_shape() {
    let a4 = PRINT.iter().find(|p| p.name == "A4").unwrap();
    assert_eq!(a4.picked(300, Orientation::Landscape).px(), (3508, 2480));
    assert_eq!(a4.picked(300, Orientation::Portrait).px(), (2480, 3508));
    let phone = SCREEN.iter().find(|p| p.name == "Phone, upright").unwrap();
    assert_eq!(phone.picked(72, Orientation::Landscape).orientation(), Orientation::Portrait);
}

#[test]
fn size_rows_keep_their_size_text_short_so_names_read_across() {
    let letter = PRINT.iter().find(|p| p.name == "US Letter").unwrap().size(300);
    let (detail, tip) = row_detail("US Letter", letter);
    assert_eq!(detail, "215.9 × 279.4 mm");
    assert!(tip.ends_with("2550 × 3300 px"), "{tip}");
    assert_eq!(row_detail("64 × 64 px", GAME[0].size(72)), (String::new(), String::new()));
}

/// Esc on the New canvas window (opened with Ctrl+N inside Paint) cancels it: back to the canvas that was open.
#[test]
fn esc_closes_the_new_canvas_window_like_cancel() {
    let ctx = egui::Context::default();
    let mut form = Form::new("canvas_2".into(), Memory::default());
    let mut open = None;
    let _ = ctx.run_ui(Default::default(), |ui| open = Some(form.window(ui.ctx(), [0; 3], [255; 3], 4096)));
    assert!(matches!(open, Some(Outcome::Open)));
    let esc =
        egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    let input = egui::RawInput { events: vec![esc], ..Default::default() };
    // egui may lay a frame out twice while the window finds its size; only the first pass gets the key.
    let mut cancelled = false;
    let _ = ctx.run_ui(input, |ui| cancelled |= matches!(form.window(ui.ctx(), [0; 3], [255; 3], 4096), Outcome::Cancel));
    assert!(cancelled);
}

#[test]
fn old_hardware_offers_every_machine_at_its_screen_size() {
    let snes = HARDWARE.iter().find(|p| p.name == "SNES").unwrap().size(PictureTags::SCREEN_DPI);
    assert_eq!((snes.w, snes.h, snes.unit), (256.0, 224.0, Unit::Px));
    assert!(HARDWARE.iter().all(|p| !p.name.is_empty()));
}

#[test]
fn the_size_list_opens_on_the_kind_of_the_last_size() {
    assert_eq!(Form::new("c".into(), Memory::default()).group, Group::Game);
    let a4 = PRINT.iter().find(|p| p.name == "A4").unwrap().size(300).turned();
    assert_eq!(Form::new("c".into(), Memory { last: Some(a4), ..Memory::default() }).group, Group::Print);
    let odd = Size { w: 77.0, h: 33.0, unit: Unit::Px, dpi: 72 };
    assert_eq!(Group::holding(odd), Group::Game);
}

#[test]
fn the_preview_keeps_the_canvas_shape_inside_its_box() {
    let room = Rect::from_min_size(egui::Pos2::ZERO, vec2(64.0, 64.0));
    assert_eq!(preview_rect(room, 1920, 1080).size(), vec2(64.0, 36.0));
    assert_eq!(preview_rect(room, 8, 8192).size(), vec2(2.0, 64.0));
}
