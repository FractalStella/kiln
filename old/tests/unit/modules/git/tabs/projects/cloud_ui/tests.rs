use super::*;

fn sample_repo(full: &str, private: bool) -> Repo {
    Repo {
        full: full.into(),
        desc: "A sample repository".into(),
        private,
        url: format!("https://github.com/{full}.git"),
        html: format!("https://github.com/{full}"),
        updated: "2026-11-20".into(),
        ..Default::default()
    }
}

fn signed_in_projects(folder: &std::path::Path) -> Projects {
    let mut projects: Projects = super::super::with_root(folder.to_path_buf());
    projects.cfg.token = "token".into();
    projects.repos = Some(Ok(vec![
        sample_repo("Me/alpha", false),
        sample_repo("Me/beta", true),
        sample_repo("Org/a-very-long-repository-name-that-must-be-clipped-in-the-row", false),
    ]));
    projects.update_cloud();
    projects
}

fn temp_folder(label: &str) -> PathBuf {
    let folder: PathBuf = std::env::temp_dir().join(format!("kiln-cloudui-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn list_section_and_detail_draw_in_every_state() {
    let folder: PathBuf = temp_folder("draw");
    let mut projects: Projects = signed_in_projects(&folder);
    assert_eq!(projects.cloud.len(), 3);
    let context: egui::Context = egui::Context::default();
    let first: Repo = projects.cloud[0].clone();
    for with_header in [true, false] {
        projects.sel_cloud = Some(first.full.clone());
        for _ in 0..2 {
            let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| {
                assert!(projects.cloud_section(ui, with_header).is_none());
                projects.cloud_detail(ui, &first);
            });
        }
    }
    projects.cfg.token.clear();
    for with_header in [true, false] {
        let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| {
            assert!(projects.cloud_section(ui, with_header).is_none());
        });
    }
    projects.cfg.token = "token".into();
    projects.repos = None;
    for with_header in [true, false] {
        let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| {
            assert!(projects.cloud_section(ui, with_header).is_none());
        });
    }
    projects.repos = Some(Err(anyhow::anyhow!("GitHub rejected the token")));
    for with_header in [true, false] {
        let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| {
            assert!(projects.cloud_section(ui, with_header).is_none());
        });
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn search_narrows_the_list_and_empty_states_draw() {
    let folder: PathBuf = temp_folder("search");
    let mut projects: Projects = signed_in_projects(&folder);
    projects.search = "BETA".into();
    assert_eq!(projects.cloud_matches().len(), 1);
    projects.search = "nothing-like-this".into();
    assert!(projects.cloud_matches().is_empty());
    let context: egui::Context = egui::Context::default();
    let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| {
        assert!(projects.cloud_section(ui, false).is_none());
    });
    projects.search.clear();
    projects.repos = Some(Ok(vec![]));
    projects.update_cloud();
    let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| {
        assert!(projects.cloud_section(ui, false).is_none());
    });
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_cloned_repository_leaves_the_list_after_the_rescan() {
    let folder: PathBuf = temp_folder("cloned");
    let mut projects: Projects = signed_in_projects(&folder);
    std::fs::create_dir_all(folder.join("alpha")).unwrap();
    projects.update_cloud();
    let remaining: Vec<String> = projects.cloud.iter().map(|repo| repo.full.clone()).collect();
    assert!(!remaining.contains(&"Me/alpha".to_string()));
    assert_eq!(remaining.len(), 2);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn list_is_not_rebuilt_while_a_scan_is_running() {
    let folder: PathBuf = temp_folder("scan");
    let mut projects: Projects = signed_in_projects(&folder);
    let (_sender, receiver) = std::sync::mpsc::channel::<Vec<folder::Project>>();
    projects.rx = Some(receiver);
    projects.repos = Some(Ok(vec![sample_repo("Me/only", false)]));
    projects.update_cloud();
    assert_eq!(projects.cloud.len(), 3);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_unusable_folder_name_is_reported_and_clone_does_not_start() {
    let folder: PathBuf = temp_folder("name");
    let mut projects: Projects = signed_in_projects(&folder);
    let hidden: Repo = sample_repo("Me/.github", false);
    let context: egui::Context = egui::Context::default();
    let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| {
        projects.cloud_detail(ui, &hidden);
    });
    assert!(projects.job.is_none());
    let _ = std::fs::remove_dir_all(&folder);
}
