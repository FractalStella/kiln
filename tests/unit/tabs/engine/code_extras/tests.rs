    use super::*;

    #[test]
    fn a_folded_block_hides_its_body() {
        let text: &str = "func a():\n\tpass\n\n\tpass\nfunc b():\n\tpass";
        let folds: BTreeSet<usize> = [0].into_iter().collect();
        assert_eq!(hidden_lines(text, &folds).into_iter().collect::<Vec<_>>(), vec![1, 2, 3]);
    }

    #[test]
    fn folded_rows_take_almost_no_height() {
        let ctx = egui::Context::default();
        let text: String = "func a():\n\tpass\n\tpass\n\tpass\nvar x = 1".into();
        let mut heights: Vec<f32> = vec![];
        let mut output = ctx.run_ui(Default::default(), |ui| {
            for folds in [BTreeSet::new(), [0].into_iter().collect()] {
                let mut job = super::super::ide_ui::highlight(&text, crate::ember::Style::Gd, false, FontId::monospace(13.0));
                hide_lines(&mut job, &hidden_lines(&text, &folds));
                heights.push(ui.ctx().fonts_mut(|fonts| fonts.layout_job(job)).size().y);
            }
        });
        output.textures_delta.clear();
        assert!(heights[1] < heights[0] * 0.55, "{heights:?}");
    }

    #[test]
    fn every_caret_gets_the_same_edit() {
        let mut text: String = "aa\nbb".into();
        let mut carets: Vec<usize> = vec![2, 5];
        apply_carets(&mut text, &mut carets, &Op::Insert("!".into()));
        assert_eq!(text, "aa!\nbb!");
        assert_eq!(carets, vec![3, 7]);
        apply_carets(&mut text, &mut carets, &Op::Backspace);
        assert_eq!(text, "aa\nbb");
    }

    #[test]
    fn marks_move_with_the_lines() {
        let mut marks: BTreeSet<usize> = [0, 3].into_iter().collect();
        shift_marks("a\nb\nc\nd", "a\nnew\nb\nc\nd", &mut marks);
        assert_eq!(marks.into_iter().collect::<Vec<_>>(), vec![0, 4]);
    }

    #[test]
    fn indents_convert_both_ways() {
        assert_eq!(convert_indent("    a\n        b", true, 4), "\ta\n\t\tb");
        assert_eq!(convert_indent("\ta", false, 2), "  a");
    }
