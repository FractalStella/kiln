use super::*;
#[test]
fn a_sound_started_right_after_stop_is_still_heard() {
    let (mut tx, mut rx) = RingBuffer::<Voice>::new(8);
    let mut voices = Vec::new();
    let voice = |order| Voice {
        pcm: Arc::new(Pcm { data: vec![0.0; 4], rate: 44100.0 }),
        pos: 0.0,
        step: 1.0,
        gain: 1.0,
        tag: 0,
        order,
        sides: [1.0, 1.0],
    };
    voices.push(voice(0));
    ORDER.store(1, Ordering::SeqCst);
    let _ = tx.push(voice(1));
    stop();
    let _ = tx.push(voice(ORDER.fetch_add(1, Ordering::SeqCst) + 1));
    take_new(&mut voices, &mut rx);
    assert_eq!(voices.iter().map(|v| v.order).collect::<Vec<_>>(), vec![2]);
}
