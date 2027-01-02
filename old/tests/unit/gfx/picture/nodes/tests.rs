use super::telling::print_check;
use super::*;

fn plain(id: u32, c: [u8; 4], w: u32, h: u32) -> Pic {
    let rgba = Arc::new(c.repeat((w * h) as usize));
    Pic { id, name: format!("Page {id}"), w, h, dpi: 300, role: Role::Page, places: None, rgba }
}

#[test]
fn a_print_check_names_what_is_wrong() {
    let mut book: Vec<Pic> = (1..=6).map(|n| plain(n, [255; 4], 40, 60)).collect();
    for p in &mut book {
        let mut px = p.rgba.to_vec();
        px[0] = 0;
        p.rgba = Arc::new(px);
    }
    (book[0].role, book[5].role) = (Role::Cover, Role::BackCover);
    let bad = |book: &[Pic]| {
        print_check(&book.iter().collect::<Vec<_>>()).unwrap().into_iter().filter(|f| !f.good).map(|f| f.text).collect::<Vec<_>>()
    };
    assert_eq!(bad(&book), [] as [&str; 0], "nothing to put right");
    book[1].dpi = 72;
    book[2] = plain(3, [255; 4], 41, 60);
    let bad = bad(&book).join("; ");
    assert!(bad.contains("72 dpi") && bad.contains("differ in size") && bad.contains("Page 3 is blank"), "{bad}");
}
