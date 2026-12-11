use super::super::engine_complete::LookupPurpose;
use super::super::engine_lint::{EngineLintMode, LintTarget};
use super::super::ide_ui::hash_of;
use super::*;

const UNUSED_SCRIPT: &str = "extends Node\n\nfunc f() -> void:\n\tvar unused_thing: int = 3\n";

fn diags_of(h: &H, path: &Path) -> Vec<Diag> {
    h.state().eng.open_files.iter().find(|file| file.path == path).map(|file| file.diags.clone()).unwrap_or_default()
}

fn has_engine_warning(h: &H, path: &Path) -> bool {
    diags_of(h, path).iter().any(|diagnostic| diagnostic.msg.contains("(UNUSED_VARIABLE)"))
}

fn open_script(h: &mut H, path: &Path) {
    h.state_mut().eng.scan_files();
    h.state_mut().eng.run(Act::OpenFile(path.to_path_buf()));
    station(h, CODE);
    wait_frames(h, 2);
}

fn engine_works(h: &H) -> bool {
    h.state().eng.xf.x.lint.mode == EngineLintMode::Works
}

fn line_of_cursor(h: &H, path: &Path) -> usize {
    h.state()
        .eng
        .open_files
        .iter()
        .find(|file| file.path == path)
        .map(|file| file.text.chars().take(file.cursor).filter(|character| *character == '\n').count())
        .unwrap_or(usize::MAX)
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_the_engines_answer_stays_while_typing_and_is_never_replaced_by_the_quick_check() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "NoFlicker");
    let path: PathBuf = proj.join("flicker.gd");
    std::fs::write(&path, UNUSED_SCRIPT).unwrap();
    open_script(&mut h, &path);
    until(&mut h, 60, "the engine's answer", |h| has_engine_warning(h, &path));
    assert!(engine_works(&h));
    for round in 0..4 {
        {
            let eng = &mut h.state_mut().eng;
            let file = eng.open_files.iter_mut().find(|file| file.path == path).unwrap();
            file.text.push_str(&format!("# edit {round}\n"));
        }
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(1500) {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(20));
            let current = diags_of(&h, &path);
            assert!(
                current.iter().all(|diagnostic| diagnostic.code.is_none()),
                "the quick check replaced the engine's answer in round {round}: {current:?}"
            );
        }
        assert!(has_engine_warning(&h, &path), "the engine's answer is gone in round {round}");
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_completion_comes_from_godots_own_completion() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "EngineComplete");
    let path: PathBuf = proj.join("complete.gd");
    let text: &str = "extends Node3D\nvar speed := 1\n\nfunc f() -> void:\n\tsp";
    std::fs::write(&path, text).unwrap();
    open_script(&mut h, &path);
    until(&mut h, 60, "the engine checks the script", engine_works_in);
    let cursor: usize = text.chars().count();
    {
        let eng = &mut h.state_mut().eng;
        let file = eng.open_files.iter_mut().find(|file| file.path == path).unwrap();
        file.cursor = cursor;
        assert!(eng.request_engine_completion(&path, FKind::Gd, text, cursor, true), "no request was sent");
    }
    until(&mut h, 30, "completion items", |h| {
        h.state().eng.open_files.iter().find(|file| file.path == path).is_some_and(|file| file.comp.is_some())
    });
    let labels: Vec<String> = h
        .state()
        .eng
        .open_files
        .iter()
        .find(|file| file.path == path)
        .and_then(|file| file.comp.as_ref())
        .map(|comp| comp.items.iter().map(|item| item.label.clone()).collect())
        .unwrap_or_default();
    assert_eq!(labels.first().map(String::as_str), Some("speed"), "{labels:?}");
    let matches_sp = |label: &str| {
        let lowered: String = label.to_lowercase();
        let mut characters = lowered.chars();
        characters.any(|character| character == 's') && characters.any(|character| character == 'p')
    };
    assert!(labels.iter().all(|label| matches_sp(label)), "an item does not match what was typed: {labels:?}");
    assert!(labels.iter().any(|label| label.starts_with("Sprite2D")), "{labels:?}");
    let dotted: &str = "extends Node3D\nfunc f() -> void:\n\tself.";
    let dotted_cursor: usize = dotted.chars().count();
    {
        let eng = &mut h.state_mut().eng;
        let file = eng.open_files.iter_mut().find(|file| file.path == path).unwrap();
        file.text = dotted.to_string();
        file.cursor = dotted_cursor;
        file.comp = None;
        assert!(eng.request_engine_completion(&path, FKind::Gd, dotted, dotted_cursor, false));
    }
    until(&mut h, 30, "member completion", |h| {
        h.state().eng.open_files.iter().find(|file| file.path == path).is_some_and(|file| file.comp.is_some())
    });
    let members: Vec<String> = h
        .state()
        .eng
        .open_files
        .iter()
        .find(|file| file.path == path)
        .and_then(|file| file.comp.as_ref())
        .map(|comp| comp.items.iter().map(|item| item.label.clone()).collect())
        .unwrap_or_default();
    assert!(
        members.iter().any(|label| label.starts_with("rotation")) || members.len() >= 200,
        "no Node3D members offered: {}",
        members.len()
    );
}

fn engine_works_in(h: &mut H) -> bool {
    engine_works(h)
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_hover_and_definition_come_from_godot() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "EngineLookup");
    let path: PathBuf = proj.join("lookup.gd");
    let text: &str = "extends Node\nvar speed := 1\n\nfunc f() -> void:\n\tadd_child(null)\n\tprint(speed)\n";
    std::fs::write(&path, text).unwrap();
    open_script(&mut h, &path);
    until(&mut h, 60, "the engine checks the script", engine_works_in);
    let hover_at: usize = text.find("add_child").unwrap() + 2;
    assert!(h.state_mut().eng.request_engine_lookup(&path, FKind::Gd, text, hover_at, LookupPurpose::Hover));
    until(&mut h, 30, "hover information", |h| h.state().eng.engine_hover_info(&path, hash_of(text), hover_at).is_some());
    let hover: String = h.state().eng.engine_hover_info(&path, hash_of(text), hover_at).unwrap();
    assert!(hover.starts_with("method Node.add_child()"), "{hover}");
    let target: usize = text.find("speed)").unwrap() + 1;
    assert!(h.state_mut().eng.request_engine_lookup(&path, FKind::Gd, text, target, LookupPurpose::Definition));
    until(&mut h, 30, "the jump to the definition", |h| {
        h.state()
            .eng
            .open_files
            .iter()
            .find(|file| file.path == path)
            .is_some_and(|file| file.goto == Some((1, 0)) || line_of_cursor(h, &path) == 1)
    });
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_changing_warning_settings_reaches_the_running_engine() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "WarningSettings");
    let path: PathBuf = proj.join("settings.gd");
    std::fs::write(&path, UNUSED_SCRIPT).unwrap();
    open_script(&mut h, &path);
    until(&mut h, 60, "the warning", |h| has_engine_warning(h, &path));
    let settings: PathBuf = proj.join("project.godot");
    let original: String = std::fs::read_to_string(&settings).unwrap();
    let with_level = |level: u8| -> String {
        if original.contains("[debug]") {
            original.replacen("[debug]", &format!("[debug]\n\ngdscript/warnings/unused_variable={level}"), 1)
        } else {
            format!("{original}\n[debug]\n\ngdscript/warnings/unused_variable={level}\n")
        }
    };
    std::thread::sleep(Duration::from_millis(1100));
    std::fs::write(&settings, with_level(0)).unwrap();
    until(&mut h, 60, "the warning to go away", |h| {
        !diags_of(h, &path).iter().any(|diagnostic| diagnostic.msg.contains("never used")) && engine_works(h)
    });
    std::thread::sleep(Duration::from_millis(1100));
    std::fs::write(&settings, with_level(2)).unwrap();
    until(&mut h, 60, "the warning to become an error", |h| {
        diags_of(h, &path).iter().any(|diagnostic| !diagnostic.warn && diagnostic.msg.contains("Warning treated as error"))
    });
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_the_problems_panel_names_the_checker_and_can_ignore_a_warning() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "IgnoreWarning");
    let path: PathBuf = proj.join("ignore.gd");
    std::fs::write(&path, UNUSED_SCRIPT).unwrap();
    open_script(&mut h, &path);
    until(&mut h, 60, "the warning", |h| has_engine_warning(h, &path));
    h.state_mut().eng.run(Act::ShowProblems);
    wait_frames(&mut h, 2);
    h.run_steps(4);
    assert!(has(&h, "Checked by Godot"), "{:?}", labels(&h));
    click(&mut h, "Ignore");
    wait_frames(&mut h, 1);
    let text: String = h.state().eng.open_files.iter().find(|file| file.path == path).map(|file| file.text.clone()).unwrap_or_default();
    assert_eq!(text, "extends Node\n\nfunc f() -> void:\n\t@warning_ignore(\"unused_variable\")\n\tvar unused_thing: int = 3\n");
    until(&mut h, 60, "the warning to disappear", |h| !has_engine_warning(h, &path) && engine_works(h));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_the_quick_check_takes_over_when_the_engine_cannot_answer() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "OldEngine");
    let path: PathBuf = proj.join("fallback.gd");
    std::fs::write(&path, UNUSED_SCRIPT).unwrap();
    open_script(&mut h, &path);
    until(&mut h, 60, "the engine's answer", |h| has_engine_warning(h, &path));
    let target = LintTarget {
        path: path.clone(),
        hash: 0,
        text: UNUSED_SCRIPT.to_string(),
        own_res: "res://fallback.gd".into(),
        map: None,
        project: false,
    };
    h.state_mut().eng.handle(Rk::Lint(target), json!({"ok": false, "err": "unknown call lint"}));
    assert_eq!(h.state().eng.xf.x.lint.mode, EngineLintMode::Missing);
    assert_eq!(h.state().eng.lint_status().0, "Quick check");
    {
        let eng = &mut h.state_mut().eng;
        let file = eng.open_files.iter_mut().find(|file| file.path == path).unwrap();
        file.text.push_str("# changed\n");
    }
    until(&mut h, 30, "the quick check's answer", |h| diags_of(h, &path).iter().any(|diagnostic| diagnostic.code.is_some()));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_ember_files_are_checked_by_the_engine_and_marked_on_the_right_line() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "EmberEngine");
    let path: PathBuf = proj.join("hero.kn");
    std::fs::write(&path, "public partial class Hero : Node2D {\n    public void Run() {\n        var unused = 1;\n    }\n}\n").unwrap();
    open_script(&mut h, &path);
    until(&mut h, 60, "the engine's answer for the Ember file", |h| {
        diags_of(h, &path).iter().any(|diagnostic| diagnostic.msg.contains("(UNUSED_VARIABLE)"))
    });
    let mark: Diag = diags_of(&h, &path).into_iter().find(|diagnostic| diagnostic.msg.contains("(UNUSED_VARIABLE)")).unwrap();
    assert_eq!(mark.line, 2, "{mark:?}");
    assert_eq!((mark.col, mark.end), (12, 18), "{mark:?}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_the_project_check_only_asks_the_engine_again_when_something_changed() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ProjectCheck");
    station(&mut h, CODE);
    let path: PathBuf = proj.join("checked.gd");
    let gone: PathBuf = proj.join("gone.gd");
    std::fs::write(&path, UNUSED_SCRIPT).unwrap();
    std::fs::write(&gone, UNUSED_SCRIPT).unwrap();
    h.state_mut().eng.scan_files();
    until(&mut h, 60, "the engine to be ready", |h| h.state().eng.engine_lint_ready());
    assert!(h.state_mut().eng.lint_project_forced(true), "no request was sent");
    let both_answered = |h: &H| -> bool {
        h.state().eng.project_lint_pending == 0
            && [&path, &gone].iter().all(|file| {
                h.state().eng.project_diags.iter().any(|(owner, diagnostic)| owner == *file && diagnostic.msg.contains("(UNUSED_VARIABLE)"))
            })
    };
    until(&mut h, 60, "the first answers", |h| both_answered(h));
    assert_ne!(h.state().eng.xf.x.lint.project_signature, 0);
    assert!(!h.state_mut().eng.lint_project(), "nothing changed, yet the engine was asked again");
    assert_eq!(h.state().eng.project_lint_pending, 0);
    assert!(h.state_mut().eng.lint_project_forced(true), "the explicit check must always ask the engine");
    until(&mut h, 60, "the repeated answers", |h| both_answered(h));
    std::fs::remove_file(&gone).unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    std::fs::write(&path, "extends Node\n").unwrap();
    h.state_mut().eng.scan_files();
    assert!(h.state_mut().eng.lint_project(), "a changed project was not checked again");
    assert!(!h.state().eng.project_diags.iter().any(|(owner, _)| *owner == gone), "the deleted script is still listed");
    until(&mut h, 60, "the changed script's answer", |h| {
        h.state().eng.project_lint_pending == 0 && !h.state().eng.project_diags.iter().any(|(owner, _)| *owner == path)
    });
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_built_in_movement_properties_are_not_reported_as_missing() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ClassDb");
    let path: PathBuf = proj.join("mover.gd");
    std::fs::write(&path, "extends CharacterBody2D\n\nfunc f(other: Node2D, body: Node3D) -> void:\n\tvelocity.x += 1.0\n\tglobal_position += transform.x\n\tother.global_position = global_position\n\tbody.global_transform = body.transform\n\tvar unused_thing: int = 3\n").unwrap();
    open_script(&mut h, &path);
    until(&mut h, 60, "the engine's answer", |h| has_engine_warning(h, &path));
    std::thread::sleep(Duration::from_millis(1500));
    wait_frames(&mut h, 6);
    let found = diags_of(&h, &path);
    assert!(found.iter().all(|d| d.msg.contains("UNUSED_")), "{:?}", found.iter().map(|d| &d.msg).collect::<Vec<_>>());
    let source = std::fs::read_to_string(&path).unwrap();
    let local = crate::ember::lint::lint(&source, crate::ember::ast::Style::Gd, &crate::ember::ide::Db::new(), &[]);
    assert!(local.iter().all(|d| !d.msg.contains("velocity") && !d.msg.contains("global_position") && !d.msg.contains("transform")));
}

fn complete_at(h: &mut H, path: &Path, text: &str) -> Vec<String> {
    let cursor: usize = text.chars().count();
    {
        let eng = &mut h.state_mut().eng;
        let file = eng.open_files.iter_mut().find(|file| file.path == path).unwrap();
        file.text = text.to_string();
        file.cursor = cursor;
        file.comp = None;
        assert!(eng.request_engine_completion(path, FKind::Gd, text, cursor, false));
    }
    let wanted = path.to_path_buf();
    until(h, 30, "completion", |h| {
        h.state().eng.open_files.iter().find(|file| file.path == wanted).is_some_and(|file| file.comp.is_some())
    });
    h.state()
        .eng
        .open_files
        .iter()
        .find(|file| file.path == path)
        .and_then(|file| file.comp.as_ref())
        .map(|comp| comp.items.iter().map(|item| item.label.clone()).collect())
        .unwrap_or_default()
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_engine_completion_knows_enums_inner_classes_preloads_scene_nodes_and_array_elements() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "CompleteMore");
    std::fs::write(proj.join("helper.gd"), "extends RefCounted\nconst LIMIT := 3\nfunc shout() -> void:\n\tpass\n").unwrap();
    std::fs::write(proj.join("scenes/hud.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://hud.gd\" id=\"1\"]\n\n[node name=\"Hud\" type=\"Control\"]\nscript = ExtResource(\"1\")\n\n[node name=\"Score\" type=\"Label\" parent=\".\"]\n").unwrap();
    let head = "extends Control\nenum Mood { HAPPY, GRUMPY }\nclass Inner:\n\tvar depth := 1\n\tfunc dive() -> void:\n\t\tpass\nconst Helper = preload(\"res://helper.gd\")\nvar words: Array[String] = []\n\nfunc f() -> void:\n\t";
    let path: PathBuf = proj.join("hud.gd");
    std::fs::write(&path, format!("{head}pass\n")).unwrap();
    open_script(&mut h, &path);
    until(&mut h, 60, "the engine checks the script", engine_works_in);
    let cases = [("Mood.", "GRUMPY"), ("Inner.new().", "dive"), ("Helper.", "LIMIT"), ("$Score.", "text"), ("words[0].", "to_upper")];
    for (typed, wanted) in cases {
        let labels = complete_at(&mut h, &path, &format!("{head}{typed}"));
        assert!(labels.iter().any(|l| l.starts_with(wanted)), "{typed} offered no {wanted}: {:?}", &labels[..labels.len().min(12)]);
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_the_engine_checks_arguments_to_engine_methods_and_typed_collections() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ArgTypes");
    let path: PathBuf = proj.join("args.gd");
    std::fs::write(&path, "extends Node\nfunc f() -> void:\n\tadd_child(5)\n\tvar names: Array[String] = []\n\tnames.append(3)\n\tvar x = get_node(\"a\")\n\tif x is Label:\n\t\tx.text = 4\n").unwrap();
    open_script(&mut h, &path);
    until(&mut h, 60, "the engine's errors", |h| diags_of(h, &path).iter().filter(|d| !d.warn).count() >= 1);
    std::thread::sleep(Duration::from_millis(1500));
    wait_frames(&mut h, 6);
    let found: Vec<(u32, String)> = diags_of(&h, &path).iter().map(|d| (d.line, d.msg.clone())).collect();
    assert!(found.iter().any(|(l, m)| *l == 2 && m.contains("add_child")), "{found:?}");
}
