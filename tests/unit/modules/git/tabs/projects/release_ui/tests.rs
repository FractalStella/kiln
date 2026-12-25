use super::*;

#[test]
fn a_place_shows_once_it_is_added_or_filled_in() {
    let mut pc = accounts::ProjCfg::default();
    let shown = |pc: &accounts::ProjCfg| PLACES.into_iter().filter(|p| p.on(pc)).collect::<Vec<_>>();
    assert!(shown(&pc).is_empty());
    // Filled in before there were cards.
    pc.steam_app = "1".into();
    assert_eq!(shown(&pc), [Place::Steam]);
    pc.places.push(Place::Zip.id().into());
    assert_eq!(shown(&pc), [Place::Steam, Place::Zip]);
}

#[test]
fn every_step_draws_and_talks_about_forge() {
    let dir = std::env::temp_dir().join(format!("kiln-release-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(crate::project::godot::settings_file(&dir), "config_version=5\n").unwrap();
    std::fs::write(dir.join("export_presets.cfg"), "[preset.0]\n\nname=\"Linux\"\nplatform=\"Linux\"\n").unwrap();
    let mut page = with_root(dir.clone());
    let p = folder::in_workspace(&dir);
    let mut pc = accounts::ProjCfg::default();
    pc.places = PLACES.iter().map(|p| p.id().to_string()).collect();
    page.cfg.projects.insert(Projects::key(&dir), pc);
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(620.0, 900.0))), ..Default::default() };
    for (step, shows) in [(Step::Build, "Open in Forge"), (Step::Online, "Upload to Steam"), (Step::Tell, "Copy changelog")] {
        page.step = step;
        let mut text = vec![];
        for _ in 0..2 {
            let out = theme::run_headless(&ctx, input(), |ui| page.release_panel(ui, &p));
            text = theme::long_text(&out, 0);
        }
        assert!(text.iter().any(|t| t == shows), "{shows} is not on screen: {text:?}");
        assert!(!text.iter().any(|t| t.contains("Godot")), "{text:?}");
    }
    assert!(page.acts.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_preset_has_a_steam_depot_of_its_own() {
    let dir = std::env::temp_dir().join(format!("kiln-release-depots-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let preset = |name: &str| format!("[preset.0]\n\nname=\"{name}\"\nplatform=\"{name}\"\n");
    std::fs::write(dir.join("export_presets.cfg"), preset("Linux")).unwrap();
    let p = folder::in_workspace(&dir);
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(620.0, 900.0))), ..Default::default() };
    let drawn = |page: &mut Projects| {
        page.step = Step::Online;
        let mut text = vec![];
        for _ in 0..2 {
            let out = theme::run_headless(&ctx, input(), |ui| page.release_panel(ui, &p));
            text = theme::long_text(&out, 0);
        }
        text.iter().filter(|t| *t == "Depot id").count()
    };
    let old = accounts::ProjCfg { steam_app: "480".into(), steam_depot: "490".into(), ..Default::default() };
    // The one preset takes over the id that was kept for the game.
    let mut page = with_root(dir.clone());
    page.cfg.projects.insert(Projects::key(&dir), old.clone());
    assert_eq!(drawn(&mut page), 1);
    let pc = page.pcfg(&dir);
    assert_eq!((pc.steam_depots.get("linux").map(String::as_str), pc.steam_depot.as_str()), (Some("490"), ""));
    // With two it could be the id of either.
    std::fs::write(dir.join("export_presets.cfg"), preset("Linux") + &preset("Windows").replace("preset.0", "preset.1")).unwrap();
    let mut page = with_root(dir.clone());
    page.cfg.projects.insert(Projects::key(&dir), old);
    assert_eq!(drawn(&mut page), 2);
    assert!(page.pcfg(&dir).steam_depots.values().all(String::is_empty));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_finished_build_is_remembered_for_its_own_project() {
    let dir = std::env::temp_dir().join(format!("kiln-release-built-{}", std::process::id()));
    let build = dir.join("builds/linux");
    std::fs::create_dir_all(&build).unwrap();
    let mut page = with_root(dir.clone());
    let preset = folder::Preset { name: "Linux".into(), platform: "Linux".into() };
    page.after_ok(After::Built(dir.clone(), preset.clone()), &build.to_string_lossy());
    assert_eq!(release::last_build(&page.pcfg(&dir), &preset), Some(build.clone()));
    assert_eq!(release::last_build(&page.pcfg(&dir.join("other")), &preset), None);
    // What a new build starts with: the folder is about to be emptied.
    page.remember_build(&dir, &preset, None);
    assert_eq!(release::last_build(&page.pcfg(&dir), &preset), None);
    let _ = std::fs::remove_dir_all(dir);
}
