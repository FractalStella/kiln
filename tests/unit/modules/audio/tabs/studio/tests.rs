use super::*;
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn takes_clips_deletes_and_the_script_can_be_undone() {
    let mut st = Studio::new();
    st.remember();
    let take = bank().add_take("undo_take", &Pcm { data: vec![0.25; 9600], rate: 48000.0 }, "studio", "Studio/Session 1/Takes");
    st.s.free.push(take);
    st.remember();
    let clip = st.make_clip(take, 0.0, 0.1).unwrap();
    st.remember();
    st.delete(&[take, clip]);
    st.remember();
    assert!(bank().get(take).is_none() && bank().get(clip).is_none() && st.s.free.is_empty());
    st.travel(false);
    assert!(bank().get(take).is_some() && bank().get(clip).is_some());
    assert_eq!(st.s.free, vec![take]);
    assert!(bank().rendered(clip).is_some_and(|p| p.secs() > 0.05), "the sound itself has to come back, not only its name");
    st.travel(false);
    assert!(bank().get(clip).is_none() && bank().get(take).is_some());
    st.travel(false);
    assert!(bank().get(take).is_none() && st.s.free.is_empty());
    for _ in 0..3 {
        st.travel(true);
    }
    assert!(bank().get(take).is_none() && bank().get(clip).is_none() && st.s.free.is_empty());
    st.set_script("Ana: Hello\nBen: Bye");
    st.remember();
    assert_eq!(st.s.lines.len(), 2);
    st.travel(false);
    assert!(st.s.lines.is_empty());
    st.travel(true);
    assert_eq!(st.s.lines.len(), 2);
    st.s.cur = 1;
    st.remember();
    let steps = st.hist.undo.len();
    st.s.cur = 0;
    st.remember();
    assert_eq!(st.hist.undo.len(), steps, "moving between lines is not an edit");
    let other = bank().add_take("someone_elses", &Pcm { data: vec![0.1; 4800], rate: 48000.0 }, "foley", "Foley");
    st.hist.rebase = true;
    st.remember();
    st.travel(false);
    assert!(bank().get(other).is_some(), "a sound made elsewhere must survive Studio's undo");
}
#[test]
fn script_parsing_and_names() {
    let v = parse_script("# scene 1\nBOB: Hello there.\n\nJust narration, with a comma: here\nALICE:Hi!\n");
    assert_eq!(
        v,
        vec![
            ("BOB".into(), "Hello there.".into()),
            (String::new(), "Just narration, with a comma: here".into()),
            ("ALICE".into(), "Hi!".into())
        ]
    );
    assert_eq!(fill("{who}_{line}_{n}", "BOB", Some(2), 1, 1, "S", ""), "BOB_003_01");
    assert_eq!(fill("{session}-{text}", "", None, 1, 1, "Ep1", "Hello big world out there"), "Ep1-Hello_big_world_out");
}
