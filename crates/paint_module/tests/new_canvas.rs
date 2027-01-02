//! The window that asks for a new canvas, and the layers that it makes.
mod common;

use common::controls::harness;
use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::{Harness, kittest::Queryable};
use kiln_paint_module::new_canvas::{Asked, Fill, NewCanvas, Remembered, Wanted};
use kiln_settings::folders::Folders;
use kiln_settings::kept;
use std::path::Path;

const COLOURS: [[u8; 3]; 2] = [[200, 30, 20], [20, 60, 210]];

type Shown = (NewCanvas, Asked);

fn window(folder: &Path) -> Harness<'static, Shown> {
    let window = NewCanvas::new(true, "", Some(&Folders::inside(folder)));
    harness(vec2(1000.0, 800.0), (window, Asked::Nothing), |ui, (window, asked): &mut Shown| {
        let now = window.show(ui.ctx(), COLOURS);
        if now != Asked::Nothing {
            *asked = now;
        }
    })
}

fn click(window: &mut Harness<Shown>, role: Role, name: &str) {
    window.get_by_role_and_label(role, name).click();
    window.run_steps(4);
}

fn press(window: &mut Harness<Shown>, name: &str) {
    click(window, Role::Button, name);
}

/// Picks something of which the name is on the screen once.
fn pick(window: &mut Harness<Shown>, name: &str) {
    window.get_all_by_label(name).next().unwrap_or_else(|| panic!("there is no {name}")).click();
    window.run_steps(4);
}

fn write(window: &mut Harness<Shown>, field: &str, words: &str) {
    let field = window.get_by_role_and_label(Role::TextInput, field);
    field.focus();
    field.type_text(words);
    window.run_steps(4);
}

fn made(window: &Harness<Shown>) -> (String, Wanted) {
    match &window.state().1 {
        Asked::Make(name, wanted) => (name.clone(), wanted.clone()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn it_makes_what_was_chosen_and_offers_it_the_next_time() {
    let at = tempfile::tempdir().unwrap();
    let mut first = window(at.path());
    write(&mut first, "Name", "Hero");
    pick(&mut first, "Print");
    pick(&mut first, "A4");
    pick(&mut first, "Linear data");
    pick(&mut first, "Black");
    press(&mut first, "Create drawing");
    let (name, wanted) = made(&first);
    assert_eq!(name, "Hero");
    assert_eq!(wanted, Wanted { size: [2480, 3508], dpi: 300, linear: true, fill: Fill::Colour([0; 3]) });
    let mut second = window(at.path());
    press(&mut second, "Create drawing");
    assert_eq!(made(&second), (String::new(), wanted), "all but the name");
}

#[test]
fn cancelling_makes_and_remembers_nothing() {
    let at = tempfile::tempdir().unwrap();
    let mut window = window(at.path());
    pick(&mut window, "64 × 64 px");
    press(&mut window, "Cancel");
    assert_eq!(window.state().1, Asked::Cancel);
    let file = Folders::inside(at.path()).settings.join("paint_sizes.json");
    assert!(!file.exists());
}

#[test]
fn a_size_of_ones_own_is_kept_and_forgotten_and_comes_back() {
    let at = tempfile::tempdir().unwrap();
    let file = Folders::inside(at.path()).settings.join("paint_sizes.json");
    let kept = || kept::load::<Remembered>(&file).unwrap().value.kept;
    let mut window = window(at.path());
    pick(&mut window, "128 × 128 px");
    write(&mut window, "Name of the size", "Icon");
    press(&mut window, "Keep size");
    assert_eq!(kept().iter().map(|one| (one.name.as_str(), one.size.pixels())).collect::<Vec<_>>(), [("Icon", [128, 128])]);
    press(&mut window, "Forget the size Icon");
    assert!(kept().is_empty());
    press(&mut window, "Undo");
    assert_eq!(kept().len(), 1);
}

#[test]
fn a_damaged_file_with_sizes_is_said_and_the_window_works() {
    let at = tempfile::tempdir().unwrap();
    let file = Folders::inside(at.path()).settings.join("paint_sizes.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "{ broken").unwrap();
    let mut window = window(at.path());
    assert!(window.query_all_by_label_contains("cannot be read").next().is_some());
    press(&mut window, "Create drawing");
    assert_eq!(made(&window).1, Wanted::default());
}

#[test]
fn a_canvas_has_its_fill_below_an_empty_layer() {
    let layers = |fill| Wanted { size: [40, 30], fill, ..Wanted::default() }.layers();
    let at = |fill, n: usize| {
        let layers = layers(fill);
        common::pixels(&layers)[n].clone()
    };
    let clear = vec![[0; 4]; 40 * 30];
    let red = layers(Fill::Colour([200, 30, 20]));
    assert_eq!((red.size(), red.list().len()), ([40, 30], 2));
    assert_eq!(
        (at(Fill::Colour([200, 30, 20]), 0), at(Fill::Colour([200, 30, 20]), 1)),
        (vec![[200, 30, 20, 255]; 40 * 30], clear.clone())
    );
    assert_eq!((layers(Fill::Nothing).list().len(), at(Fill::Nothing, 0)), (1, clear));
    let noise = at(Fill::Noise, 0);
    assert!(noise.iter().all(|[r, g, b, a]| r == g && g == b && *a == 255 && (100..=156).contains(r)));
    assert!(noise.iter().any(|one| *one != noise[0]) && noise == at(Fill::Noise, 0), "fine noise, the same every time");
}
