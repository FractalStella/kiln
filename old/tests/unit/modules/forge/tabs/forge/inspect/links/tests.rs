use super::*;

#[test]
fn a_link_reads_as_a_sentence() {
    assert_eq!(sentence("pressed", "Door", "open"), "When pressed, Door opens");
    assert_eq!(sentence("body_entered", "Alarm", "play"), "When a body enters, Alarm plays");
    assert_eq!(sentence("timeout", "Bomb", "queue_free"), "When the time is up, Bomb is removed");
    assert_eq!(sentence("health_changed", "Bar", "_on_player_health_changed"), "When health changed, Bar runs _on_player_health_changed");
    assert_eq!([does("fly"), does("push"), does("go"), does("")].map(|s| s.trim().to_string()), ["flies", "pushes", "goes", "runs"]);
}

#[test]
fn what_is_special_about_a_link_is_said_in_words() {
    assert_eq!(remarks(2, ""), "", "every saved connection has that flag");
    assert_eq!(remarks(AFTER_FRAME | ONCE | 2, "1"), "only once, at the end of the frame, with 1");
}
