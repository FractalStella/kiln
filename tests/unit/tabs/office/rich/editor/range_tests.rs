    use super::*;
    #[test] fn a_proofreading_fix_replaces_only_its_words_and_can_be_undone() {
        let mut d = Doc::default(); d.blocks = super::super::convert::from_text("We saw the the ferry."); let mut ed = Editor::new(d);
        ed.replace_range(Pid::top(0), 7, 14, "the"); assert_eq!(ed.doc.all_text(), "We saw the ferry.");
        ed.undo(); assert_eq!(ed.doc.all_text(), "We saw the the ferry.");
        ed.replace_range(Pid::top(0), 0, 3, ""); assert_eq!(ed.doc.all_text(), "saw the the ferry.");
    }
