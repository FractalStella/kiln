use super::*;

fn at(id: u32, t: f32) -> crate::sfx::SfxEvent {
    crate::sfx::SfxEvent { id, t, sound: 1, vol: 1.0, pitch: 0.0, rand: 0.0 }
}

#[test]
fn events_are_listed_in_the_order_they_play() {
    assert_eq!(in_order(&[at(1, 0.5), at(2, 0.0), at(3, 0.25)]), [1, 2, 0]);
}

#[test]
fn an_event_says_its_frame_and_time() {
    assert_eq!(when(0.5, 24.0), "frame 12 \u{b7} 0.50 s");
}
