use super::*;
#[test]
fn progress_and_results_are_kept_for_the_screen() {
    let mut st = DeskUi::default();
    st.take(Msg::Stage("Downloading".into()));
    st.take(Msg::Progress(1.7));
    assert_eq!(st.progress, Some(1.0));
    st.take(Msg::Stage("Building".into()));
    assert_eq!((st.progress, st.stage.as_str()), (None, "Building"));
    st.take(Msg::Done(PathBuf::from("/x")));
    st.take(Msg::Failed("no".into()));
    assert_eq!((st.made.len(), st.error.as_deref()), (1, Some("no")));
}
