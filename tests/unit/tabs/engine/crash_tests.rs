use super::*;
fn temp_project() -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("events")).unwrap();
    std::fs::create_dir_all(d.join("kiln")).unwrap();
    std::fs::write(d.join("project.godot"), "config_version=5\n").unwrap();
    std::fs::write(d.join("events/a.json"), r#"[{"c":"text","text":"Hello"},{"c":"choice","options":[{"text":"Yes"}]}]"#).unwrap();
    std::fs::write(d.join("kiln/achievements.json"), r#"[{"id":"rich","name":"Rich","desc":"","cond":{"var":["gold",">=",100]}},{"id":"door","name":"Door","desc":"","cond":{"switch":"door"}},{"id":"g","name":"G","desc":"","cond":{"completion":[">=",0.5]}}]"#).unwrap();
    std::fs::write(d.join("kiln/gacha.json"), r#"{"banners":[{"id":"b","name":"B","cost":{"currency":"gems","amount":1},"top":"5","mid":"4","rates":{"5":0.01,"4":0.1,"3":0.89},"pool":{"5":["a"]},"featured":{},"pity":{"hard":90}}]}"#).unwrap();
    d
}
#[test]
fn hub_tabs_draw_without_panicking() {
    let proj = temp_project();
    let mut e = make();
    e.proj = Some(proj.clone());
    e.open_hub();
    let ctx = egui::Context::default();
    for t in [
        hub::HTab::Kits,
        hub::HTab::Cast,
        hub::HTab::Moments,
        hub::HTab::Ledger,
        hub::HTab::Fire,
        hub::HTab::Events,
        hub::HTab::Gacha,
        hub::HTab::Online,
        hub::HTab::Text,
        hub::HTab::Project,
        hub::HTab::Goals,
    ] {
        if let Some(h) = &mut e.hub {
            h.tab = t;
        }
        for _ in 0..3 {
            let _ = crate::theme::run_headless(&ctx, egui::RawInput::default(), |ui| {
                e.hub_ui(ui.ctx(), None);
            });
        }
    }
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
