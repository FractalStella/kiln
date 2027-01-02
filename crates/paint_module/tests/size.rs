//! Sizes of a canvas, in pixels and on paper.
use kiln_paint_module::size::{Group, LEAST_SIDE, MOST_SIDE, Size, Stands, Unit};

fn size(width: f32, height: f32, unit: Unit, dpi: u32) -> Size {
    Size { width, height, unit, dpi }
}

fn ready(group: Group, name: &str, now: &Size) -> Size {
    group.sizes().iter().find(|ready| ready.name == name).unwrap().size(now)
}

#[test]
fn paper_has_as_many_pixels_as_its_resolution_says() {
    assert_eq!(size(210.0, 297.0, Unit::Mm, 300).pixels(), [2480, 3508]);
    assert_eq!(size(21.0, 29.7, Unit::Cm, 300).pixels(), [2480, 3508]);
    assert_eq!(size(8.5, 11.0, Unit::In, 72).pixels(), [612, 792]);
    assert_eq!(size(64.0, 32.0, Unit::Px, 600).pixels(), [64, 32], "pixels are pixels at every resolution");
}

#[test]
fn another_unit_says_the_same_size() {
    let paper = size(210.0, 297.0, Unit::Mm, 300);
    for (unit, ..) in Unit::ALL {
        let other = paper.in_unit(unit);
        assert_eq!((other.unit, other.pixels()), (unit, paper.pixels()));
        let back = other.in_unit(Unit::Mm);
        assert!((back.width - 210.0).abs() < 0.01 && (back.height - 297.0).abs() < 0.01, "{back:?}");
    }
}

#[test]
fn only_sizes_that_a_canvas_can_have_are_possible() {
    let square = |side: u32| size(side as f32, side as f32, Unit::Px, 72).is_possible();
    assert!(square(LEAST_SIDE) && square(MOST_SIDE));
    assert!(!square(LEAST_SIDE - 1) && !square(MOST_SIDE + 1));
    assert!(!size(64.0, 9000.0, Unit::Px, 72).is_possible(), "each side counts");
    assert!(!size(210.0, 297.0, Unit::Mm, 1200).is_possible());
}

#[test]
fn a_size_stands_or_lies() {
    let tall = size(100.0, 200.0, Unit::Px, 72);
    assert_eq!((tall.stands(), tall.turned().stands()), (Some(Stands::Portrait), Some(Stands::Landscape)));
    assert_eq!((tall.turned().turned(), size(5.0, 5.0, Unit::In, 72).stands()), (tall, None));
}

#[test]
fn a_size_is_said_without_useless_decimals() {
    assert_eq!(size(210.0, 297.0, Unit::Mm, 300).text(), "210 × 297 mm");
    assert_eq!(size(215.9, 279.4, Unit::Mm, 300).text(), "215.9 × 279.4 mm");
    assert_eq!(size(8.5, 11.0, Unit::In, 300).text(), "8.5 × 11 in");
    assert_eq!(size(100.0, 200.0, Unit::Px, 72).text(), "100 × 200 px");
}

#[test]
fn paper_gets_a_resolution_for_print_and_lies_as_what_was_there() {
    let screen = size(1920.0, 1080.0, Unit::Px, 72);
    let paper = ready(Group::Print, "A4", &screen);
    assert_eq!((paper.width, paper.height, paper.dpi), (297.0, 210.0, 300));
    let fine = Size { dpi: 600, ..screen };
    assert_eq!(ready(Group::Print, "A4", &fine).dpi, 600, "a resolution for print stays");
    let phone = ready(Group::Screen, "Phone, upright", &screen);
    assert_eq!((phone.pixels(), phone.dpi), ([1080, 1920], 72), "screens stand as their names say");
}

#[test]
fn every_ready_made_size_is_possible_and_found_in_its_list() {
    let now = Size::default();
    for (group, name, _) in Group::ALL {
        assert!(!group.sizes().is_empty(), "{name}");
        for ready in group.sizes() {
            let size = ready.size(&now);
            assert!(size.is_possible(), "{}", ready.name);
            let found = Group::with(&size);
            assert!(found.sizes().iter().any(|other| other.size(&size) == size), "{}", ready.name);
        }
    }
    assert_eq!(Group::with(&size(123.0, 45.0, Unit::Px, 72)), Group::Game, "a size of one's own is in no list");
}
