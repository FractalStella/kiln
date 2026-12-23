use super::*;

#[test]
fn every_frame_action_runs_and_others_do_not() {
    // `play_frames` is the module's own: it changes no canvas.
    let own = [actions::NEW_FRAME, actions::COPY_FRAME, actions::DELETE_FRAME, actions::FRAME_EARLIER];
    let own = own.iter().chain(&[actions::FRAME_LATER, actions::NEXT_FRAME, actions::PREV_FRAME]);
    let mut stack = layers::Stack::default();
    let mut buf = PixBuf::new(8, 8, vec![0; 8 * 8 * 4]);
    for a in own {
        assert!(run(a.id, &mut stack, &mut buf), "{}", a.id);
    }
    assert!(!run("duplicate_layer", &mut stack, &mut buf));
}
