use super::*;

#[test]
fn replies_are_matched_by_id_and_an_old_engine_still_works_in_order() {
    assert_eq!(reply_head("12 7"), Some((12, 7)));
    assert_eq!(reply_head("12"), Some((12, 0)));
    let mut queue: std::collections::VecDeque<(u64, char)> = [(1, 'a'), (2, 'b'), (3, 'c')].into();
    assert_eq!(take_waiting(&mut queue, 2), Some('b'));
    assert_eq!(queue.len(), 1);
    assert_eq!(take_waiting(&mut queue, 9), None);
    assert_eq!(take_waiting(&mut queue, 0), Some('c'));
}

fn frame_file(name: &str, seq: u32) -> File {
    let path = std::env::temp_dir().join(format!("kiln-frame-{name}-{}", std::process::id()));
    let mut bytes: Vec<u8> = vec![];
    for word in [0x4B46524Du32, 2, 1, seq] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
    std::fs::write(&path, bytes).unwrap();
    File::open(&path).unwrap()
}

#[test]
fn a_frame_is_read_once_its_count_is_even_and_new() {
    let (frame, seq) = Host::read_frame(&frame_file("even", 2), 0, &mut vec![]).unwrap();
    assert_eq!((frame.w, frame.h, seq), (2, 1, 2));
    assert_eq!(frame.rgba, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    assert!(Host::read_frame(&frame_file("seen", 2), 2, &mut vec![]).is_none(), "an already shown frame comes back");
}

#[test]
fn a_frame_being_written_is_dropped() {
    assert!(Host::read_frame(&frame_file("odd", 3), 0, &mut vec![]).is_none(), "an odd count means the engine is mid-write");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_running_game_gets_its_own_windows_and_dialogs_inside_the_view() {
    let Some(engine) = crate::platform::engine::binary() else { return };
    let root = std::env::temp_dir().join(format!("kiln-windows-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("game.kgame"), "config_version=5\n").unwrap();
    std::fs::write(
        root.join("main.gd"),
        "extends Node\nfunc _ready():\n\tvar w = Window.new()\n\tw.title = \"Second\"\n\tadd_child(w)\n\tw.popup_centered(Vector2i(200, 120))\n\tvar menu = PopupMenu.new()\n\tadd_child(menu)\n\tmenu.add_item(\"One\")\n\tmenu.popup(Rect2i(10, 10, 80, 40))\n\tvar said = DisplayServer.dialog_show(\"Quit?\", \"Really\", [\"Yes\", \"No\"], func(i): print(\"PICKED \", i))\n\tawait get_tree().process_frame\n\tawait get_tree().process_frame\n\tvar dialogs = get_tree().root.find_children(\"*\", \"AcceptDialog\", false, false)\n\tprint(\"WINDOWS \", w.visible, \" \", w.is_embedded(), \" \", menu.visible, \" \", said, \" \", dialogs.size())\n\tif dialogs.size() > 0:\n\t\tdialogs[0].custom_action.emit(\"1\")\n",
    )
    .unwrap();
    std::fs::write(
        root.join("main.tscn"),
        "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node\"]\nscript = ExtResource(\"1\")\n",
    )
    .unwrap();
    import_project(&engine, &root, true, &crate::modules::working("Import")).unwrap();
    let log: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
    let host = Host::start_game(&engine, &root, "res://main.tscn", (640, 360), None, None, log.clone()).unwrap();
    let started = std::time::Instant::now();
    let seen = |log: &std::sync::Mutex<Vec<String>>| log.lock().map(|l| l.join("\n")).unwrap_or_default();
    while !seen(&log).contains("PICKED") && started.elapsed().as_secs() < 40 {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    drop(host);
    let text = seen(&log);
    assert!(text.contains("WINDOWS true true true 0 1"), "{text}");
    assert!(text.contains("PICKED 1"), "{text}");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_compatibility_game_is_drawn_with_opengl() {
    let Some(engine) = crate::platform::engine::binary() else { return };
    let root = std::env::temp_dir().join(format!("kiln-gl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("game.kgame"), "config_version=5\n\n[rendering]\n\nrenderer/rendering_method=\"gl_compatibility\"\n").unwrap();
    std::fs::write(
        root.join("main.tscn"),
        "[gd_scene format=3]\n\n[node name=\"Main\" type=\"ColorRect\"]\noffset_right = 640.0\noffset_bottom = 360.0\ncolor = Color(1, 0, 0, 1)\n",
    )
    .unwrap();
    import_project(&engine, &root, true, &crate::modules::working("Import")).unwrap();
    let log: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
    let mut host = Host::start_game(&engine, &root, "res://main.tscn", (640, 360), None, None, log.clone()).unwrap();
    let started = std::time::Instant::now();
    let mut picture = None;
    while picture.is_none() && started.elapsed().as_secs() < 40 {
        std::thread::sleep(std::time::Duration::from_millis(200));
        picture = host.frame().filter(|f| {
            let at = (f.h / 2 * f.w + f.w / 2) * 4;
            f.rgba[at] > 200 && f.rgba[at + 1] < 40
        });
    }
    let text = log.lock().map(|l| l.join("\n")).unwrap_or_default();
    drop(host);
    assert!(picture.is_some(), "{text}");
    assert!(text.contains("OpenGL"), "{text}");
    let _ = std::fs::remove_dir_all(root);
}
