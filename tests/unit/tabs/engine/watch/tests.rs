use super::*;
fn tmp(n: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-watch-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
#[test]
fn snapshots_skip_hidden_folders_and_diff_finds_changes() {
    let d = tmp("snap");
    std::fs::create_dir_all(d.join(".godot")).unwrap();
    std::fs::create_dir_all(d.join("art")).unwrap();
    std::fs::write(d.join(".godot/x"), "x").unwrap();
    std::fs::write(d.join("art/a.png"), "1").unwrap();
    std::fs::write(d.join("b.gd"), "1").unwrap();
    let s1 = snapshot(&d);
    assert!(
        s1.contains_key(&d.join("art/a.png"))
            && s1.contains_key(&d.join("art"))
            && !s1.keys().any(|k| k.to_string_lossy().contains(".godot"))
    );
    std::fs::write(d.join("art/a.png"), "22").unwrap();
    std::fs::write(d.join("new.gd"), "1").unwrap();
    std::fs::remove_file(d.join("b.gd")).unwrap();
    std::fs::create_dir_all(d.join("sub")).unwrap();
    let b = diff(&s1, &snapshot(&d));
    assert_eq!(b.modified, vec![d.join("art/a.png")]);
    assert_eq!(b.removed, vec![d.join("b.gd")]);
    assert!(b.added.contains(&d.join("new.gd")) && b.added.contains(&d.join("sub")));
    assert!(b.structural());
    assert_eq!(diff(&s1, &s1), Batch::default());
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn the_watcher_reports_a_change_within_a_couple_of_seconds() {
    let d = tmp("live");
    std::fs::write(d.join("a.png"), "1").unwrap();
    let w = Watch::start(d.clone(), egui::Context::default());
    std::thread::sleep(Duration::from_millis(300));
    std::fs::write(d.join("a.png"), "123").unwrap();
    std::fs::write(d.join("b.gd"), "x").unwrap();
    let t = Instant::now();
    let mut got = Batch::default();
    while t.elapsed() < Duration::from_secs(4) {
        for b in w.poll() {
            got.modified.extend(b.modified);
            got.added.extend(b.added);
        }
        if !got.modified.is_empty() && !got.added.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(got.modified, vec![d.join("a.png")]);
    assert_eq!(got.added, vec![d.join("b.gd")]);
    drop(w);
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn the_file_list_is_no_longer_cut_at_four_thousand_rows() {
    let d = tmp("rows");
    for f in 0..30 {
        let sub = d.join(format!("f{f:02}"));
        std::fs::create_dir_all(&sub).unwrap();
        for i in 0..200 {
            std::fs::write(sub.join(format!("{i}.png")), "x").unwrap();
        }
    }
    let rows = scan_rows(&d, &HashSet::new());
    assert_eq!(rows.len(), 30 + 6000);
    let c: HashSet<PathBuf> = [d.join("f00")].into_iter().collect();
    assert_eq!(scan_rows(&d, &c).len(), 30 + 5800);
    let _ = std::fs::remove_dir_all(&d);
}
