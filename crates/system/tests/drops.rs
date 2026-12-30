//! What a drop says, read from its bytes.
use kiln_system::drops::{Drops, files_in, first_name, name_in, utf16};
use kiln_system::pen::Pens;
use kiln_system::window::{Host, Screen};
use std::path::PathBuf;
use std::sync::Arc;

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

#[test]
fn a_list_of_files_gives_them_but_a_list_with_a_web_page_gives_none() {
    let (one, file) = if cfg!(windows) {
        ("file:///C:/my%20art/caf%C3%A9.png", r"C:\my art\café.png")
    } else {
        ("file:///my%20art/caf%C3%A9.png", "/my art/café.png")
    };
    assert_eq!(files_in(&format!("# from a file manager\r\n{one}\r\n\r\n{one}\r\n")), [PathBuf::from(file), PathBuf::from(file)]);
    assert!(files_in(&format!("{one}\nhttps://a.test/x.png")).is_empty());
    assert!(files_in("").is_empty() && files_in("just words").is_empty());
}

#[test]
fn a_link_gives_the_name_of_its_file() {
    assert_eq!(name_in("https://a.test/img/my%20cat.jpg?w=200#top"), "my cat.jpg");
    assert_eq!(name_in("https://a.test/img/cat/\r\nhttps://a.test/other.png"), "cat");
    assert_eq!(name_in("https://a.test"), "");
    assert_eq!(name_in("just words"), "");
}

#[test]
fn text_from_windows_ends_at_its_first_zero() {
    assert_eq!(utf16(&wide("hé\0junk")), "hé");
    assert_eq!(utf16(&[]), "");
    let mut group = vec![0; 76];
    group.extend(wide("cat.png"));
    group.resize(76 + 520, 0);
    assert_eq!(first_name(&group), "cat.png");
    assert_eq!(first_name(&[1, 0, 0, 0]), "", "cut off");
}

#[test]
fn nothing_is_read_without_a_window() {
    struct Nobody;
    impl Host for Nobody {
        fn has(&self, _: usize) -> bool {
            false
        }
        fn draw(&self, _: usize) {}
    }
    assert!(Drops::start(Screen::Other, Arc::new(Nobody)).is_none());
    assert!(Pens::start(Screen::Other, Arc::new(Nobody)).is_none());
}
