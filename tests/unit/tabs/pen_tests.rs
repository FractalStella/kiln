    use super::*;
    #[test] fn lifting_the_pen_keeps_its_last_pressure_until_the_stroke_is_finished() {
        let down = pen_force(None, egui::TouchPhase::Start, Some(0.4));
        let moved = pen_force(down, egui::TouchPhase::Move, Some(0.2));
        assert_eq!(pen_force(moved, egui::TouchPhase::End, Some(0.0)), Some(0.2));
        assert_eq!(pen_force(moved, egui::TouchPhase::End, None), Some(0.2));
        assert_eq!(pen_force(moved, egui::TouchPhase::Move, None), Some(0.2));
        assert_eq!(pen_force(moved, egui::TouchPhase::Start, None), None);
    }
