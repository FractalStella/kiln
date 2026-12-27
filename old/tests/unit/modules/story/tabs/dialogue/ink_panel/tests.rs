use super::*;

#[test]
fn text_typed_just_before_the_panel_goes_still_reaches_the_graph() {
    let mut story = DialogueTab::new();
    make_sample(&mut story.d, &mut |_, _| 1);
    story.fix_refs();
    let words = ink::to_ink(&story.d, "story", &story.gid);
    story.d.graphs.clear();
    story.ink_text = Some((words, vec![]));
    story.finish_ink();
    assert!(story.d.graphs.is_empty(), "nothing was typed");
    story.ink_typed = Some(Instant::now());
    story.finish_ink();
    assert!(!story.d.graphs.is_empty() && story.ink_typed.is_none());
}

#[test]
fn text_with_mistakes_is_kept_while_the_panel_is_away() {
    let mut story = DialogueTab::new();
    story.ink_typed = Some(Instant::now());
    story.ink_text = Some(("= a_stitch_without_a_knot".into(), vec![]));
    story.finish_ink();
    let (words, errors) = story.ink_text.as_ref().unwrap();
    assert_eq!((words.as_str(), errors.is_empty()), ("= a_stitch_without_a_knot", false));
}

#[test]
fn undo_brings_discarded_ink_back() {
    let mut story = DialogueTab::new();
    story.d.graphs.push(Graph::new("a"));
    story.fix_refs();
    story.mark_struct();
    story.discard_ink("half a line".into(), vec!["Line 1".into()]);
    let after = story.d.clone();
    assert!(story.ink_text.is_none());
    story.step_story(false);
    assert_eq!(story.ink_text, Some(("half a line".into(), vec!["Line 1".into()])));
    assert_eq!(story.d, after, "only the text comes back");
    story.step_story(true);
    assert!(story.ink_text.is_none());
}

#[test]
fn undo_leaves_newer_ink_alone() {
    let mut story = DialogueTab::new();
    story.discard_ink("old".into(), vec!["Line 1".into()]);
    let newer = Some(("newer".to_string(), vec!["Line 2".to_string()]));
    story.ink_text = newer.clone();
    story.step_story(false);
    assert_eq!(story.ink_text, newer);
    story.step_story(true);
    assert_eq!(story.ink_text, newer);
    // The step still has the old text for when there is room.
    story.drop_ink();
    story.step_story(false);
    assert_eq!(story.ink_text.as_ref().map(|t| t.0.as_str()), Some("old"));
}
