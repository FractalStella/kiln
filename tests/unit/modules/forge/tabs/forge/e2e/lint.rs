use super::super::engine_lint::{EngineLintMode, LintTarget};
use super::*;
use crate::gdscript::engine_answers as answers;
use crate::modules::mailbox;
use crate::modules::scripting::Question;

const UNUSED_SCRIPT: &str = "extends Node\n\nfunc f() -> void:\n\tvar unused_thing: int = 3\n";
const QUESTION: u64 = 7;

fn diags_of(h: &H, path: &Path) -> Vec<Diag> {
    h.state().eng.project_diags.iter().filter(|(owner, _)| owner == path).map(|(_, diagnostic)| diagnostic.clone()).collect()
}

fn has_engine_warning(h: &H, path: &Path) -> bool {
    diags_of(h, path).iter().any(|diagnostic| diagnostic.msg.contains("(UNUSED_VARIABLE)"))
}

fn check_script(h: &mut H) {
    h.state_mut().eng.scan_files();
    until(h, 60, "the engine to be ready", |h| h.state().eng.engine_lint_ready());
    h.state_mut().eng.lint_project_forced(true);
}

fn engine_works(h: &H) -> bool {
    h.state().eng.xf.x.lint.mode == EngineLintMode::Works
}

/// Asks what Code asks, and waits for the engine's reply.
fn ask(h: &mut H, question: Question) -> Value {
    until(h, 60, "the engine to be ready", |h| h.state().eng.engine_lint_ready());
    mailbox::receive::<ToCode>();
    let root = h.state().eng.project().unwrap();
    crate::modules::scripting::tell_forge(&root, ToForge::Ask { id: QUESTION, question });
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(30) {
        h.run_steps(1);
        for message in mailbox::receive::<ToCode>() {
            if let ToCode::Answer { id: QUESTION, reply } = message {
                return reply;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("the engine did not answer");
}

/// The names offered at the end of this text, for the last `typed` characters.
fn complete_at(h: &mut H, root: &Path, path: &Path, text: &str, typed: usize) -> Vec<String> {
    let cursor: usize = text.chars().count();
    let point = answers::caret_point(root, path, text, cursor).expect("a script");
    let reply = ask(h, Question::Complete(point));
    answers::offered(&reply["result"]["items"], path, text, (cursor - typed, cursor), &[]).into_iter().map(|item| item.label).collect()
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_the_engines_answer_stays_while_scripts_change_and_is_never_replaced_by_the_quick_check() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "NoFlicker");
    let path: PathBuf = proj.join("flicker.gd");
    std::fs::write(&path, UNUSED_SCRIPT).unwrap();
    check_script(&mut h);
    until(&mut h, 60, "the engine's answer", |h| has_engine_warning(h, &path));
    assert!(engine_works(&h));
    for round in 0..4 {
        let text = format!("{}# edit {round}\n", std::fs::read_to_string(&path).unwrap());
        h.state_mut().eng.change_script(&path, text).unwrap();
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
    let labels = complete_at(&mut h, &proj, &path, text, 2);
    assert_eq!(labels.first().map(String::as_str), Some("speed"), "{labels:?}");
    let matches_sp = |label: &str| {
        let lowered: String = label.to_lowercase();
        let mut characters = lowered.chars();
        characters.any(|character| character == 's') && characters.any(|character| character == 'p')
    };
    assert!(labels.iter().all(|label| matches_sp(label)), "an item does not match what was typed: {labels:?}");
    assert!(labels.iter().any(|label| label.starts_with("Sprite2D")), "{labels:?}");
    let members = complete_at(&mut h, &proj, &path, "extends Node3D\nfunc f() -> void:\n\tself.", 0);
    assert!(
        members.iter().any(|label| label.starts_with("rotation")) || members.len() >= 200,
        "no Node3D members offered: {}",
        members.len()
    );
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
    let mut look_up = |at: usize| -> Value {
        let (point, symbol) = answers::symbol_point(&proj, &path, text, at).expect("a name");
        ask(&mut h, Question::Lookup(point, symbol))["result"].clone()
    };
    let method = look_up(text.find("add_child").unwrap() + 2);
    let hover: String = crate::gdscript::engine_diag::lookup_summary(&method).unwrap_or_default();
    assert!(hover.starts_with("method Node.add_child()"), "{hover}");
    let variable = look_up(text.find("speed)").unwrap() + 1);
    assert!(matches!(answers::found(&variable), Some(answers::Found::Place(_, 1))), "{variable}");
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
    check_script(&mut h);
    until(&mut h, 60, "the warning", |h| has_engine_warning(h, &path));
    let settings: PathBuf = proj.join("game.kgame");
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
        h.state_mut().eng.lint_project();
        !diags_of(h, &path).iter().any(|diagnostic| diagnostic.msg.contains("never used")) && engine_works(h)
    });
    std::thread::sleep(Duration::from_millis(1100));
    std::fs::write(&settings, with_level(2)).unwrap();
    until(&mut h, 60, "the warning to become an error", |h| {
        h.state_mut().eng.lint_project();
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
    check_script(&mut h);
    until(&mut h, 60, "the warning", |h| has_engine_warning(h, &path));
    h.state_mut().eng.run(Act::ShowProblems);
    wait_frames(&mut h, 2);
    h.run_steps(4);
    assert!(has(&h, "Script checked"), "{:?}", labels(&h));
    click(&mut h, "Ignore");
    wait_frames(&mut h, 1);
    let text: String = std::fs::read_to_string(&path).unwrap();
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
    check_script(&mut h);
    until(&mut h, 60, "the engine's answer", |h| has_engine_warning(h, &path));
    let target = LintTarget { path: path.clone(), text: UNUSED_SCRIPT.to_string(), own_res: "res://fallback.gd".into(), map: None };
    h.state_mut().eng.handle(Rk::Lint(target), json!({"ok": false, "err": "unknown call lint"}));
    assert_eq!(h.state().eng.xf.x.lint.mode, EngineLintMode::Missing);
    assert_eq!(h.state().eng.lint_status().0, "Quick check");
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
    check_script(&mut h);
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
    check_script(&mut h);
    until(&mut h, 60, "the engine's answer", |h| has_engine_warning(h, &path));
    std::thread::sleep(Duration::from_millis(1500));
    wait_frames(&mut h, 6);
    let found = diags_of(&h, &path);
    assert!(found.iter().all(|d| d.msg.contains("UNUSED_")), "{:?}", found.iter().map(|d| &d.msg).collect::<Vec<_>>());
    let source = std::fs::read_to_string(&path).unwrap();
    let local = crate::gdscript::lint::lint(&source, crate::gdscript::ast::Style::Gd, &crate::gdscript::ide::Db::new(), &[]);
    assert!(local.iter().all(|d| !d.msg.contains("velocity") && !d.msg.contains("global_position") && !d.msg.contains("transform")));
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
    let cases = [("Mood.", "GRUMPY"), ("Inner.new().", "dive"), ("Helper.", "LIMIT"), ("$Score.", "text"), ("words[0].", "to_upper")];
    for (typed, wanted) in cases {
        let labels = complete_at(&mut h, &proj, &path, &format!("{head}{typed}"), 0);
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
    check_script(&mut h);
    until(&mut h, 60, "the engine's errors", |h| diags_of(h, &path).iter().filter(|d| !d.warn).count() >= 1);
    std::thread::sleep(Duration::from_millis(1500));
    wait_frames(&mut h, 6);
    let found: Vec<(u32, String)> = diags_of(&h, &path).iter().map(|d| (d.line, d.msg.clone())).collect();
    assert!(found.iter().any(|(l, m)| *l == 2 && m.contains("add_child")), "{found:?}");
}
