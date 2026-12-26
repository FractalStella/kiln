use super::*;
fn temp_project() -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("events")).unwrap();
    std::fs::create_dir_all(d.join("kiln")).unwrap();
    std::fs::write(d.join("game.kgame"), "config_version=5\n").unwrap();
    std::fs::write(d.join("events/a.json"), r#"[{"c":"text","text":"Hello"},{"c":"choice","options":[{"text":"Yes"}]}]"#).unwrap();
    super::goals_data::write(
        &d,
        &[json!({"id": "rich", "name": "Rich", "target": 100}), json!({"id": "all", "name": "All", "needs": ["rich"]})],
    )
    .unwrap();
    super::gacha_data::save(&d, &serde_json::from_str(r#"{"banners":[{"id":"b","name":"B","cost":{"currency":"gems","amount":1},"top":"5","mid":"4","rates":{"5":0.01,"4":0.1,"3":0.89},"pool":{"5":["a"]},"featured":{},"pity":{"hard":90}}]}"#).unwrap());
    d
}
#[test]
fn hub_pages_draw_and_show_what_they_are_for() {
    let proj = temp_project();
    let mut e = make();
    e.proj = Some(proj.clone());
    super::hub::install_kits(&proj, &["gacha", "achievements"].into_iter().collect()).unwrap();
    e.open_hub();
    let ctx = egui::Context::default();
    let mut wrong = vec![];
    // Each page draws, and shows the thing it is for.
    for (i, (t, shows)) in [
        (hub::HTab::Kits, "Install / update selected"),
        (hub::HTab::Cast, "Pick a character on the left."),
        (hub::HTab::Moments, "No moments yet. Add one with + Moment. Events and scripts unlock it by its id."),
        (hub::HTab::Ledger, "The list and its problems"),
        (hub::HTab::Fire, "Advanced"),
        (hub::HTab::Events, "Pick an event on the left, or make one."),
        (hub::HTab::Gacha, "A banner is one pool you can pull from. The id is used by scripts, the name is what players see."),
        (hub::HTab::Text, "Language"),
        (hub::HTab::Project, "Always loaded"),
        (hub::HTab::Goals, "Count to"),
    ]
    .into_iter()
    .enumerate()
    {
        e.show_hub_tab(t);
        let mut text = String::new();
        for _ in 0..3 {
            let out = crate::theme::run_headless(&ctx, egui::RawInput::default(), |ui| {
                let c = ui.ctx().clone();
                e.hub_ui(&c, ui);
            });
            text = crate::theme::long_text(&out, 0).join("\n");
        }
        if !text.lines().any(|l| l == shows) {
            wrong.push(format!("page {i} should show {shows:?}, drew:\n{text}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    for st in [
        forge::Station::Forge,
        forge::Station::Cast,
        forge::Station::Moments,
        forge::Station::Flow,
        forge::Station::Ledger,
        forge::Station::Fire,
        forge::Station::Systems,
    ] {
        e.xf.station = st;
        e.xf.heat = forge::compute_heat(&proj);
        for _ in 0..3 {
            let _ = crate::theme::run_headless(&ctx, egui::RawInput::default(), |ui| {
                let c = ui.ctx().clone();
                e.station_page(ui, &c);
            });
        }
    }
    assert!(e.hub.is_some());
    let _ = std::fs::remove_dir_all(&proj);
}
#[test]
fn backoff_grows_and_caps() {
    assert_eq!(backoff(1), Duration::from_secs(2));
    assert_eq!(backoff(3), Duration::from_secs(8));
    assert_eq!(backoff(9), Duration::from_secs(16));
}
#[test]
fn a_silent_start_is_given_up_on_and_a_talking_one_is_not() {
    let (mut crash, start, limit) = (Crash::default(), Instant::now(), Duration::from_secs(60));
    assert!(!crash.boot_stalled(start, 1, limit));
    assert!(!crash.boot_stalled(start + Duration::from_secs(59), 1, limit));
    assert!(!crash.boot_stalled(start + Duration::from_secs(70), 2, limit));
    assert!(!crash.boot_stalled(start + Duration::from_secs(129), 2, limit));
    assert!(crash.boot_stalled(start + Duration::from_secs(130), 2, limit));
}
#[test]
fn node_paths_are_relative() {
    assert_eq!(panels::relative_path("A/B", "A/C"), "../C");
    assert_eq!(panels::relative_path(".", "A/B"), "A/B");
    assert_eq!(panels::relative_path("A", "."), "..");
    assert_eq!(panels::relative_path("A", "A"), ".");
}
