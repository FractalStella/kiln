use super::super::nodes::{Passed, Pic};
use super::*;
use crate::gfx::booklet::pages::Role;

fn picture(grey: u8) -> Source {
    let rgba = Arc::new([grey, grey, grey, 255].repeat(6));
    let pic = Pic { id: 4, name: "p".into(), w: 3, h: 2, dpi: 72, role: Role::Page, places: None, rgba };
    Source::Ready(Passed { rev: new_version(), value: Value::Picture(pic) })
}
fn pictures(kind: Kind, versions: &[&str], times: &[u32]) -> Pictures {
    let inputs = [10, 20].map(|g| (Dot::Main, picture(g))).to_vec();
    let switch = (!versions.is_empty()).then_some((0, versions.len()));
    let batch = Batch { steps: vec![Step { node: Node::new(1, kind, [0; 2], 100), inputs }], last: Source::Step(0, Dot::Main), switch };
    Pictures {
        stem: "hero".into(),
        batch,
        versions: versions.iter().map(|v| v.to_string()).collect(),
        times: times.to_vec(),
        tags: HashMap::new(),
    }
}
fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln_board_files_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn each_picture_of_a_switch_is_a_file_in_each_size() {
    let p = pictures(Kind::Switch, &["day", "night"], &[1, 2]);
    let names = p.names();
    assert_eq!(names, ["hero day.png", "hero day@2x.png", "hero night.png", "hero night@2x.png"]);
    let d = folder("versions");
    let said = write_all(&[Saves::Pictures(Box::new(p))], &d).unwrap();
    assert!(said.starts_with("Saved 4 files"), "{said}");
    let night = image::open(d.join("hero night@2x.png")).unwrap().to_rgba8();
    assert_eq!((night.dimensions(), night.get_pixel(5, 3).0), ((6, 4), [20, 20, 20, 255]));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_sheet_has_its_list_beside_it_and_no_other_file_is_written_over() {
    let d = folder("sheet");
    let list = d.join("hero.frames.json");
    let p = [Saves::Pictures(Box::new(pictures(Kind::Sheet, &[], &[1])))];
    write_all(&p, &d).unwrap();
    assert!(std::fs::read_to_string(&list).unwrap().contains("pivot_x"));
    write_all(&p, &d).unwrap();
    std::fs::write(&list, "mine").unwrap();
    assert!(write_all(&p, &d).is_err());
    assert_eq!(std::fs::read_to_string(&list).unwrap(), "mine");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn two_nodes_never_write_the_same_file() {
    let mut second = Saves::Pictures(Box::new(pictures(Kind::Switch, &[], &[1, 2])));
    second.keep_clear_of(&["Hero@2x.png".into()]);
    assert_eq!(second.names(), ["hero 2.png", "hero 2@2x.png"]);
}

#[test]
fn loose_png_pages_are_shown_without_a_made_up_ending() {
    let mut node = Node::new(1, Kind::Booklet, [0; 2], 100);
    node.set(0, BookFmt::ALL.iter().position(|f| *f == BookFmt::Pictures).unwrap() as f32);
    assert_eq!(node_file(&node, "v1.2"), "v1.2 pages");
    node.set(ONE_ZIP, 1.0);
    assert_eq!(node_file(&node, "v1.2"), "v1.2.zip");
}
