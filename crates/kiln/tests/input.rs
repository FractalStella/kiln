//! Pens, drops and the buttons of controllers reach the window they are for.
use egui::{Context, Event, Modifiers, PointerButton, RawInput, ViewportId};
use kiln_commands::buttons::Press;
use kiln_commands::{Fixed, Keys};
use kiln_program::input::{Input, Shared};
use kiln_settings::folders::Folders;
use kiln_system::drops::{Drag, Dropped};
use kiln_system::pen::PenFrame;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAIN: usize = 10;
const PANEL: usize = 20;

fn panel() -> ViewportId {
    ViewportId::from_hash_of("panel")
}

fn windows() -> [(ViewportId, usize); 2] {
    [(ViewportId::ROOT, MAIN), (panel(), PANEL)]
}

/// What the system gives this window, while `open` ones are there.
fn raw(window: ViewportId, open: &[ViewportId]) -> RawInput {
    let mut raw = RawInput { viewport_id: window, ..RawInput::default() };
    raw.viewports = open.iter().map(|window| (*window, Default::default())).collect();
    raw
}

fn give(input: &mut Input, ctx: &Context, window: ViewportId) -> RawInput {
    let mut raw = raw(window, &[ViewportId::ROOT, panel()]);
    input.give(ctx, &mut raw);
    raw
}

fn new(folder: &Path) -> (Input, Context) {
    (Input::new(&Folders::inside(folder)), Context::default())
}

fn lands(window: usize) -> PenFrame {
    PenFrame { window, at: Some((1.0, 1.0)), pressure: Some(0.5), touches: Some(true), ..PenFrame::default() }
}

fn files(raw: &RawInput) -> Vec<PathBuf> {
    raw.dropped_files.iter().map(|file| file.path().to_owned()).collect()
}

#[test]
fn a_pen_draws_in_the_window_it_is_over_with_the_keys_held_there() {
    let folder = tempfile::tempdir().unwrap();
    let (mut input, ctx) = new(folder.path());
    let mut held = raw(panel(), &[ViewportId::ROOT, panel()]);
    held.events.push(Event::ModifiersChanged(Modifiers::ALT));
    ctx.run_ui(held, |_| {}).textures_delta.clear();
    input.hear(&ctx, &windows(), vec![lands(PANEL), lands(99)], vec![]);
    assert!(give(&mut input, &ctx, ViewportId::ROOT).events.is_empty());
    let click = |event: &Event| matches!(event, Event::PointerButton { button: PointerButton::Primary, pressed: true, modifiers, .. } if modifiers.alt);
    assert!(give(&mut input, &ctx, panel()).events.iter().any(click));
    assert!(give(&mut input, &ctx, panel()).events.is_empty(), "only once");
}

#[test]
fn a_hidden_window_does_not_gather_strokes_and_a_closed_one_forgets_them() {
    let folder = tempfile::tempdir().unwrap();
    let (mut input, ctx) = new(folder.path());
    input.hear(&ctx, &windows(), vec![lands(PANEL); 5000], vec![]);
    let many = give(&mut input, &ctx, panel()).events.len();
    assert!((512..2000).contains(&many), "{many}");
    input.hear(&ctx, &windows(), vec![lands(PANEL)], vec![(PANEL, Drag::Dropped(Dropped::Files(vec!["cat.png".into()])))]);
    input.give(&ctx, &mut raw(ViewportId::ROOT, &[ViewportId::ROOT]));
    let again = give(&mut input, &ctx, panel());
    assert!(again.events.is_empty() && again.dropped_files.is_empty());
}

#[test]
fn a_drop_reaches_the_window_it_was_made_on() {
    let folder = tempfile::tempdir().unwrap();
    let (mut input, ctx) = new(folder.path());
    input.hear(&ctx, &windows(), vec![], vec![(PANEL, Drag::Over)]);
    assert!(give(&mut input, &ctx, ViewportId::ROOT).hovered_files.is_empty());
    assert_eq!(give(&mut input, &ctx, panel()).hovered_files.len(), 1);
    input.give(&ctx, &mut raw(ViewportId::ROOT, &[ViewportId::ROOT]));
    assert!(give(&mut input, &ctx, panel()).hovered_files.is_empty(), "it was closed meanwhile");
    input.hear(
        &ctx,
        &windows(),
        vec![],
        vec![(PANEL, Drag::Over), (PANEL, Drag::Gone), (PANEL, Drag::Dropped(Dropped::Files(vec!["cat.png".into()])))],
    );
    assert!(files(&give(&mut input, &ctx, ViewportId::ROOT)).is_empty());
    let dropped = give(&mut input, &ctx, panel());
    assert_eq!((files(&dropped), dropped.hovered_files.len()), (vec![PathBuf::from("cat.png")], 0));
    assert!(input.failures().is_empty());
}

#[test]
fn a_dropped_picture_is_a_file_soon_and_what_fails_is_said_once() {
    let folder = tempfile::tempdir().unwrap();
    let (mut input, ctx) = new(folder.path());
    let link = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    let drags = [Drag::Dropped(Dropped::Text(link.into())), Drag::Dropped(Dropped::Text("words".into())), Drag::Unreadable];
    input.hear(&ctx, &windows(), vec![], drags.map(|drag| (MAIN, drag)).into());
    let (mut found, mut failures, since) = (vec![], vec![], Instant::now());
    while (found.is_empty() || failures.len() < 2) && since.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(5));
        input.hear(&ctx, &windows(), vec![], vec![]);
        found.extend(files(&give(&mut input, &ctx, ViewportId::ROOT)));
        failures.extend(input.failures());
    }
    assert!(found[0].starts_with(Folders::inside(folder.path()).cache) && found[0].exists());
    assert_eq!(failures.len(), 2, "{failures:?}");
}

#[test]
fn a_panel_hears_its_pen_in_its_own_window_until_kiln_closes() {
    let folder = tempfile::tempdir().unwrap();
    let (input, ctx) = new(folder.path());
    let shared = Shared::new(input, &ctx);
    let clicks = |window: ViewportId| {
        let mut clicked = false;
        ctx.run_ui(raw(window, &[ViewportId::ROOT, panel()]), |ui| clicked = ui.input(|input| input.pointer.any_pressed()))
            .textures_delta
            .clear();
        clicked
    };
    shared.get().hear(&ctx, &windows(), vec![lands(PANEL)], vec![]);
    assert!(!clicks(ViewportId::ROOT) && clicks(panel()) && !clicks(panel()));
    let lifts = PenFrame { touches: Some(false), ..lands(PANEL) };
    shared.get().hear(&ctx, &windows(), vec![lifts, lands(PANEL)], vec![]);
    drop(shared);
    assert!(!clicks(panel()), "the readers must be gone by now");
}

#[test]
fn a_button_reaches_the_window_the_user_is_in_and_not_when_it_is_old() {
    let folder = tempfile::tempdir().unwrap();
    let (mut input, ctx) = new(folder.path());
    Keys::default().share(&ctx);
    Keys::of(&ctx).give_button(kiln_commands::fixed::LIST, Fixed::Undo.action(), Some("A".into())).unwrap();
    let buttons = input.buttons();
    let press = || Press { button: "A".into(), down: true };
    let mut in_window = |window: ViewportId, focused: bool| {
        let mut raw = RawInput { focused, ..raw(window, &[ViewportId::ROOT, panel()]) };
        input.give(&ctx, &mut raw);
        raw.events.iter().any(|event| matches!(event, Event::Key { key: egui::Key::Z, pressed: true, .. }))
    };
    buttons.send((press(), Instant::now())).unwrap();
    assert!(!in_window(ViewportId::ROOT, false));
    assert!(in_window(panel(), true));
    assert!(!in_window(panel(), true), "only once");
    buttons.send((press(), Instant::now() - Duration::from_secs(5))).unwrap();
    assert!(!in_window(panel(), true));
}
