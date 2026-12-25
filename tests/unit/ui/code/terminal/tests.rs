use super::*;

#[test]
fn keys_become_terminal_bytes() {
    assert_eq!(key_bytes(egui::Key::Enter, egui::Modifiers::NONE), Some(b"\r".to_vec()));
    assert_eq!(key_bytes(egui::Key::ArrowUp, egui::Modifiers::NONE), Some(b"\x1b[A".to_vec()));
    assert_eq!(key_bytes(egui::Key::C, egui::Modifiers::CTRL), Some(vec![3]));
    assert_eq!(key_bytes(egui::Key::A, egui::Modifiers::NONE), None);
}

#[test]
fn the_palette_covers_all_256_colours() {
    assert_eq!(palette(15), Color32::from_rgb(246, 236, 224));
    assert_eq!(palette(16), Color32::from_rgb(0, 0, 0));
    assert_eq!(palette(231), Color32::from_rgb(255, 255, 255));
    assert_eq!(palette(255), Color32::from_rgb(238, 238, 238));
}

#[cfg(unix)]
#[test]
fn a_shell_runs_a_command() {
    let dir = std::env::temp_dir();
    let mut t = Terminal::start_with(&dir, CommandBuilder::new("/bin/sh"), || {}).unwrap();
    t.send(b"echo kiln_term_ok\r");
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < end && !t.text().contains("kiln_term_ok\n") {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(t.text().matches("kiln_term_ok").count() >= 2, "{}", t.text());
}

#[test]
fn pasted_text_cannot_close_its_own_brackets() {
    assert_eq!(paste_bytes("a\r\nb\n", false), "a\rb\r");
    assert_eq!(paste_bytes("a\u{1b}[201~\nb", true), "\u{1b}[200~a[201~\rb\u{1b}[201~");
}
