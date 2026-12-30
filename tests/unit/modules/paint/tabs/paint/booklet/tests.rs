use super::*;

fn book(roles: &[Role], right_to_left: bool) -> Book {
    let sheet = |(n, role): (usize, &Role)| {
        let w = if *role == Role::Double { 20 } else { 10 };
        let tags = PictureTags { dpi: 72, linear: false };
        Sheet { role: *role, w, h: 15, tags, rgba: Arc::new([n as u8 * 20, 0, 0, 255].repeat(w as usize * 15)) }
    };
    Book { name: "Rain & <sun>".into(), sheets: roles.iter().enumerate().map(sheet).collect(), right_to_left }
}

const FULL: [Role; 6] = [Role::Cover, Role::Page, Role::Double, Role::Page, Role::Page, Role::BackCover];

/// The back cover is printed left of the front cover, so the sheet folds with the front cover outside.
#[test]
fn the_first_side_to_print_is_the_covers() {
    for (rtl, order) in [(false, [5, 0]), (true, [0, 5])] {
        let pages = book(&FULL, rtl).printed();
        assert_eq!(pages.len(), 6, "with the insides of the covers, twelve faces are three sheets with two sides");
        assert_eq!(pages[0].size, [20.0, 15.0]);
        assert_eq!(pages[0].placed.iter().map(|p| p.picture).collect::<Vec<_>>(), order);
        assert_eq!(pages[0].placed[1].at, [10.0, 0.0]);
    }
}

/// Across the fold a double page is one picture: its halves lie at the same place on the sheets they are on.
#[test]
fn a_double_page_shows_its_own_half_on_each_side() {
    for rtl in [false, true] {
        let b = book(&FULL, rtl);
        for part in [Part::First, Part::Second] {
            let p = b.placed(Some((2, part)), [10.0, 0.0, 10.0, 15.0]).unwrap();
            let left = part.span(rtl)[0] == 0.0;
            assert_eq!((p.at[0], p.size, p.window), (if left { 10.0 } else { 0.0 }, [20.0, 15.0], Some([10.0, 0.0, 10.0, 15.0])));
        }
    }
}

#[test]
fn a_page_of_another_shape_is_put_in_the_middle_whole() {
    let mut b = book(&[Role::Page, Role::Page], false);
    b.sheets[1].h = 5;
    let p = b.placed(Some((1, Part::Whole)), [10.0, 0.0, 10.0, 15.0]).unwrap();
    assert_eq!((p.at, p.size, p.window), ([10.0, 5.0], [10.0, 5.0], None));
}

#[test]
fn a_comic_archive_holds_the_pages_in_order_and_says_how_it_is_read() {
    use std::io::Read as _;
    let bytes = book(&FULL, true).write(BookFmt::Cbz, None).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().unwrap().to_string()).collect();
    assert_eq!(names, ["ComicInfo.xml", "001.png", "002.png", "003.png", "004.png", "005.png", "006.png"]);
    let mut info = String::new();
    z.by_name("ComicInfo.xml").unwrap().read_to_string(&mut info).unwrap();
    assert!(info.contains("<Manga>YesAndRightToLeft</Manga>") && info.contains("Rain &amp; &lt;sun&gt;"), "{info}");
    let mut third = vec![];
    z.by_name("003.png").unwrap().read_to_end(&mut third).unwrap();
    let picture = image::load_from_memory(&third).unwrap().to_rgba8();
    assert_eq!((picture.dimensions(), picture.get_pixel(0, 0).0), ((20, 15), [40, 0, 0, 255]));
}

#[test]
fn every_kind_of_file_is_written() {
    let b = book(&FULL, false);
    for fmt in BookFmt::ALL {
        for quality in [None, Some(80)] {
            assert!(b.write(fmt, quality).unwrap().len() > 500, "{fmt:?} {quality:?}");
        }
    }
}

#[test]
fn loose_pages_are_numbered_and_many_names_are_shortened() {
    let names = super::page_names("book", 8);
    assert_eq!(names.first().map(String::as_str), Some("book 001.png"));
    assert_eq!(super::names_line(&names), "book 001.png … book 008.png (8 files)");
    assert_eq!(super::names_line(&names[..2]), "book 001.png, book 002.png");
}
