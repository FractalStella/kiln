//! The wallpapers: Kiln's own, the user's, and which one a place has.
use egui::{Context, RawInput, Rect, pos2, vec2};
use kiln_backdrop::chance::Drawn;
use kiln_backdrop::pictures::{add, all, file_of, is_adult, load};
use kiln_backdrop::{Backdrop, Choices, HOME, Pick, middle_of};
use kiln_settings::folders::Folders;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

fn share(folder: &Path) -> (Context, Arc<Backdrop>) {
    let ctx = Context::default();
    let (backdrop, trouble) = Backdrop::share(&ctx, &Folders::inside(folder), vec!["paint"]);
    assert!(trouble.is_none(), "{trouble:?}");
    (ctx, backdrop)
}

/// Makes a picture file of the user.
fn picture(file: PathBuf, wide: u32, high: u32) -> PathBuf {
    image::RgbImage::from_fn(wide, high, |x, _| image::Rgb([x as u8, 0, 0])).save(&file).unwrap();
    file
}

fn pool(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

#[test]
fn every_picture_of_kiln_opens_in_the_shape_of_a_screen() {
    let folder = Path::new("none");
    let ids = all(folder);
    assert_eq!(ids.iter().map(|one| &one.id).collect::<BTreeSet<_>>().len(), 12);
    assert_eq!(ids.iter().map(|one| &one.name).collect::<BTreeSet<_>>().len(), 12, "no two have the same name");
    // At once, because opening them takes a while in a test build.
    std::thread::scope(|threads| {
        for one in &ids {
            threads.spawn(|| {
                let small = load(folder, &one.id, true).unwrap_or_else(|| panic!("{}", one.id));
                assert!([(352, 198), (8, 256)].contains(&small.dimensions()), "{}: {:?}", one.id, small.dimensions());
            });
        }
    });
    assert_eq!(load(folder, "ember_pauline", false).unwrap().dimensions(), (2560, 1440));
}

#[test]
fn adult_pictures_are_offered_and_shown_only_when_asked_for() {
    let folder = tempfile::tempdir().unwrap();
    let (_, backdrop) = share(folder.path());
    let adult = || backdrop.offered().into_iter().filter(|one| is_adult(&one.id)).count();
    assert_eq!((adult(), backdrop.offered().len()), (0, 10), "off until the user says so");
    backdrop.change(|choices| choices.adult = true).unwrap();
    assert_eq!((adult(), backdrop.offered().len()), (2, 12));
    let id = backdrop.offered().into_iter().find(|one| is_adult(&one.id)).unwrap().id;
    backdrop
        .change(|choices| {
            choices.picture = Some(id.clone());
            choices.pool = vec![id.clone()];
            choices.places.insert("story".into(), Pick::Picture(id.clone()));
        })
        .unwrap();
    assert_eq!((backdrop.at(HOME), backdrop.at("story")), (Some(id.clone()), Some(id)));
    backdrop.change(|choices| choices.adult = false).unwrap();
    assert_eq!((backdrop.at(HOME), backdrop.at("story"), backdrop.pool()), (None, None, vec![]));
}

#[test]
fn a_place_has_its_own_or_the_one_of_everywhere() {
    let folder = tempfile::tempdir().unwrap();
    let (_, backdrop) = share(folder.path());
    assert_eq!(backdrop.at(HOME), None, "Kiln comes without one");
    backdrop.change(|choices| choices.picture = Some("deep_slate".into())).unwrap();
    assert_eq!((backdrop.at(HOME), backdrop.at("story")), (Some("deep_slate".into()), Some("deep_slate".into())));
    assert_eq!(backdrop.at("paint"), None, "colours are judged there");
    let glow = Pick::Picture("ember_glow".into());
    backdrop.change(|choices| choices.places.extend([("paint".into(), glow), ("story".into(), Pick::Nothing)])).unwrap();
    assert_eq!((backdrop.at("paint"), backdrop.at("story")), (Some("ember_glow".into()), None));
    backdrop.change(|choices| _ = choices.places.insert("paint".into(), Pick::Same)).unwrap();
    assert_eq!(backdrop.at("paint"), Some("deep_slate".into()));
    // The next start has the same.
    let (_, again) = share(folder.path());
    assert_eq!(again.choices(), backdrop.choices());
    backdrop.change(|choices| choices.on = false).unwrap();
    assert_eq!(backdrop.at(HOME), None);
}

#[test]
fn chance_picks_only_from_the_chosen_ones_and_not_the_same_twice() {
    let two = pool(&["a", "b"]);
    let mut drawn = Drawn::default();
    let first = drawn.at("story", &two, 6).unwrap();
    assert_eq!(drawn.at("story", &two, 7), Some(first.clone()), "an open module keeps its picture");
    assert_ne!(drawn.at("paint", &two, 6).unwrap(), first);
    for roll in 0..12 {
        let has = drawn.at("story", &two, roll).unwrap();
        drawn.again("story");
        assert_ne!(drawn.at("story", &two, roll).unwrap(), has, "another means a different one");
    }
    let many = pool(&["a", "b", "c", "d"]);
    let seen: BTreeSet<_> = (0..40)
        .map(|roll| {
            drawn.forget("paint");
            drawn.at("paint", &many, roll)
        })
        .collect();
    assert_eq!(seen.len(), 4);
    assert_eq!(drawn.at("paint", &pool(&["e"]), 2), Some("e".into()), "one that was taken out goes");
    assert_eq!(drawn.at("paint", &[], 2), None);
}

#[test]
fn a_picture_of_the_user_is_copied_and_joins_the_others() {
    let folder = tempfile::tempdir().unwrap();
    let (_, backdrop) = share(folder.path());
    let cat = picture(folder.path().join("My cat.png"), 300, 100);
    let text = folder.path().join("letter.png");
    fs::write(&text, "no picture").unwrap();
    let failed = backdrop.add(&[cat.clone(), text]).unwrap_err().to_string();
    assert!(failed.contains("letter.png") && !failed.contains("My cat"), "{failed}");
    fs::remove_file(&cat).unwrap();
    let own = || backdrop.offered().into_iter().filter(|one| one.is_own).map(|one| one.name).collect::<Vec<_>>();
    assert_eq!(own(), ["My cat"]);
    let id = backdrop.at(HOME).unwrap();
    let kept = folder.path().join("library/wallpapers");
    assert_eq!(load(&kept, &id, false).unwrap().dimensions(), (300, 100));
    // In the draw when chance picks.
    backdrop.change(|choices| choices.random = true).unwrap();
    backdrop.add(&[picture(folder.path().join("My cat.png"), 10, 10)]).unwrap();
    assert_eq!((own(), backdrop.pool().len()), (vec!["My cat".to_owned(), "My cat 2".into()], 1));
    backdrop.change(|choices| _ = choices.places.insert("story".into(), Pick::Picture(id.clone()))).unwrap();
    backdrop.remove(&id).unwrap();
    assert_eq!(own(), ["My cat 2"]);
    let choices = backdrop.choices();
    assert!(choices.picture.is_none() && choices.places.is_empty() && choices.pool.len() == 1);
    assert!(backdrop.remove(&id).is_err() && backdrop.remove("deep_slate").is_err());
}

#[test]
fn a_large_picture_gets_smaller_and_no_id_leads_out_of_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    let id = add(folder.path(), &picture(folder.path().join("wide.bmp"), 5120, 50)).unwrap();
    assert_eq!(load(folder.path(), &id, false).unwrap().dimensions(), (2560, 25));
    assert_eq!(load(folder.path(), &id, true).unwrap().width(), 352);
    assert_eq!(file_of(folder.path(), &id), Some(folder.path().join("wide.png")));
    for id in ["own:", "own:../a", "own:a/b", "own:a\\b", "own:c:x", "wide"] {
        assert_eq!(file_of(folder.path(), id), None, "{id}");
    }
}

#[test]
fn a_dragged_slider_shows_and_is_saved_when_it_is_let_go() {
    let folder = tempfile::tempdir().unwrap();
    let (_, backdrop) = share(folder.path());
    backdrop.try_out(|choices| choices.strength = 0.9);
    assert_eq!(backdrop.choices().strength, 0.9);
    assert_eq!(share(folder.path()).1.choices(), Choices::default());
    backdrop.change(|choices| choices.strength = 0.8).unwrap();
    assert_eq!((backdrop.choices().strength, share(folder.path()).1.choices().strength), (0.8, 0.8));
}

#[test]
fn it_is_drawn_once_it_is_open_and_not_at_strength_0() {
    let folder = tempfile::tempdir().unwrap();
    let (ctx, backdrop) = share(folder.path());
    let frame = || {
        let mut is_there = false;
        let screen = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)));
        let mut out = ctx.run_ui(RawInput { screen_rect: screen, ..RawInput::default() }, |ui| is_there = backdrop.behind(ui.ctx(), HOME));
        out.textures_delta.clear();
        is_there
    };
    assert!(!frame(), "none is chosen");
    backdrop.change(|choices| choices.picture = Some("ember_glow".into())).unwrap();
    let opens = |_| {
        std::thread::sleep(Duration::from_millis(5));
        frame()
    };
    assert!((0..1000).any(opens));
    // The one before stays until the next is open, so nothing blinks.
    backdrop.change(|choices| choices.picture = Some("deep_slate".into())).unwrap();
    assert!((0..20).all(|_| frame()));
    backdrop.change(|choices| choices.strength = 0.0).unwrap();
    assert!(!frame());
}

#[test]
fn a_picture_fills_the_window_from_its_middle() {
    let part = middle_of(vec2(200.0, 100.0), vec2(300.0, 300.0));
    assert_eq!(part, Rect::from_min_max(pos2(0.25, 0.0), pos2(0.75, 1.0)));
    let part = middle_of(vec2(100.0, 100.0), vec2(400.0, 100.0));
    assert_eq!(part, Rect::from_min_max(pos2(0.0, 0.375), pos2(1.0, 0.625)));
}

#[test]
fn a_damaged_file_is_kept_and_said() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir_all(folder.path().join("settings")).unwrap();
    fs::write(folder.path().join("settings/backdrop.json"), "{ broken").unwrap();
    let (backdrop, trouble) = Backdrop::share(&Context::default(), &Folders::inside(folder.path()), vec![]);
    assert_eq!(backdrop.choices(), Choices::default());
    assert_eq!(fs::read_to_string(trouble.unwrap().1).unwrap(), "{ broken");
}

/// One frame at a time in seconds, in a window. Gives whether a wallpaper was drawn there, and the id of its texture.
fn at_time(ctx: &Context, backdrop: &Backdrop, time: f64, place: &str) -> bool {
    let raw =
        RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))), ..RawInput::default() };
    let mut is_there = false;
    ctx.run_ui(raw, |ui| is_there = backdrop.behind(ui.ctx(), place)).textures_delta.clear();
    is_there
}

#[test]
fn what_shows_is_kept_while_kiln_draws_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let (ctx, backdrop) = share(folder.path());
    backdrop
        .change(|choices| {
            choices.picture = Some("deep_slate".into());
            choices.places.insert("story".into(), Pick::Picture("ember_glow".into()));
        })
        .unwrap();
    let pictures = || ctx.tex_manager().read().allocated().filter(|(_, texture)| texture.name.starts_with("wallpaper")).count();
    for _ in 0..1000 {
        if at_time(&ctx, &backdrop, 1.0, HOME) && at_time(&ctx, &backdrop, 1.0, "story") && pictures() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(pictures(), 2);
    // An hour without a frame. Two windows show them.
    assert!(at_time(&ctx, &backdrop, 3600.0, HOME) && pictures() == 2);
    assert!(at_time(&ctx, &backdrop, 3600.0, "story"));
    // One of them closes, and Kiln goes on drawing.
    (1..=150).for_each(|i| _ = at_time(&ctx, &backdrop, 3600.0 + f64::from(i) * 0.1, HOME));
    assert_eq!(pictures(), 1, "the one that nobody needs goes");
}

#[test]
fn a_picture_that_something_else_deleted_is_as_if_it_was_not_chosen() {
    let folder = tempfile::tempdir().unwrap();
    let (_, backdrop) = share(folder.path());
    let cat = picture(folder.path().join("cat.png"), 30, 10);
    backdrop.add(std::slice::from_ref(&cat)).unwrap();
    let id = backdrop.at(HOME).unwrap();
    let own = Pick::Picture(id.clone());
    backdrop.change(|choices| choices.places.extend([("story".into(), own.clone()), ("paint".into(), own)])).unwrap();
    fs::remove_file(folder.path().join("library/wallpapers/cat.png")).unwrap();
    backdrop.pictures_changed();
    assert_eq!(
        (backdrop.everywhere(), backdrop.at(HOME), backdrop.pick("story"), backdrop.pick("paint")),
        (None, None, Pick::Same, Pick::Nothing)
    );
    // Another one with the same name is not what was chosen there.
    backdrop.add(&[cat]).unwrap();
    assert_eq!((backdrop.at(HOME), backdrop.pick("paint")), (Some(id), Pick::Nothing));
}

#[test]
fn when_a_choice_cannot_be_saved_no_picture_comes_or_goes() {
    let folder = tempfile::tempdir().unwrap();
    let (_, backdrop) = share(folder.path());
    let cat = picture(folder.path().join("cat.png"), 30, 10);
    backdrop.add(std::slice::from_ref(&cat)).unwrap();
    // A folder in the place of the file.
    fs::remove_file(folder.path().join("settings/backdrop.json")).unwrap();
    fs::create_dir_all(folder.path().join("settings/backdrop.json/full")).unwrap();
    assert!(backdrop.remove("own:cat").is_err() && backdrop.add(&[cat]).is_err());
    let own: Vec<_> = backdrop.offered().into_iter().filter(|one| one.is_own).map(|one| one.name).collect();
    assert_eq!(own, ["cat"]);
}

#[test]
fn a_damaged_picture_is_told_from_one_that_is_being_opened() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir_all(folder.path().join("library/wallpapers")).unwrap();
    fs::write(folder.path().join("library/wallpapers/bad.png"), "no picture").unwrap();
    let (ctx, backdrop) = share(folder.path());
    let is_known = |_| {
        std::thread::sleep(Duration::from_millis(5));
        assert!(backdrop.small(&ctx, "own:bad").is_none());
        backdrop.is_broken("own:bad")
    };
    assert!((0..1000).any(is_known));
    assert!(!backdrop.is_broken("deep_slate"));
}
