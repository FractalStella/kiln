use super::*;

#[test]
fn only_kilns_own_names_say_the_page() {
    assert_eq!(page_in_name("My-Font-template-02"), Some(1));
    assert_eq!(page_in_name("My-Font-template-12 (1)"), Some(11));
    for other in ["IMG_2041", "My-Font-template", "x-template-00", "x-template-one"] {
        assert_eq!(page_in_name(other), None, "{other}");
    }
}

/// Saved pages come back as they were written, a second save does not touch the first, and what was read is one step.
#[test]
fn pages_are_written_beside_older_ones_and_read_back() {
    let root = tempfile::tempdir().unwrap();
    let mut f = FontTab::default();
    let layout = sheet::paginate(&['A', 'B'], 0, sheet::BOXES[2].1, 0);
    for _ in 0..2 {
        write_pages(root.path(), &layout, &f.doc, false).unwrap();
    }
    let page = |folder: &str| root.path().join(folder).join("My-Font-template-01.png");
    assert!(page("My-Font-template").exists() && page("My-Font-template 2").exists());
    let mut filled = crate::imgfmt::open(page("My-Font-template")).unwrap().to_rgba8();
    let g = sheet::grid(layout.paper, layout.cell);
    let (x, y) = g.at(1);
    for (dx, dy) in (0..g.cell / 3).flat_map(|dy| (0..12).map(move |dx| (dx, dy))) {
        filled.put_pixel(x + g.cell / 2 + dx, y + g.cell / 3 + dy, image::Rgba([10, 10, 10, 255]));
    }
    let scan = root.path().join("scan.png");
    filled.save(&scan).unwrap();
    let found = read_pages(&[scan, root.path().join("gone.png")], std::slice::from_ref(&layout), 0.55);
    assert_eq!(found.iter().map(|f| f.0).collect::<Vec<_>>(), ['B']);
    f.done.0.send(Done::Printed(layout)).unwrap();
    f.done.0.send(Done::Read(found)).unwrap();
    let before = f.rev;
    f.while_hidden(&eframe::egui::Context::default());
    assert_eq!(f.rev, before + 1);
    assert!(f.doc.is_drawn('B') && f.sel == 'B' && f.pages.layouts.len() == 1);
    f.undo_step(false);
    assert!(!f.doc.is_drawn('B') && f.pages.layouts.len() == 1);
}
