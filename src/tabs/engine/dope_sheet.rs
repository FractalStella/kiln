use super::*;

pub const EASES: [(&str, f32); 6] = [("Step (hold the value)", 0.0), ("Linear", 1.0), ("Ease in", 2.0), ("Ease out", 0.5), ("Ease in and out", -2.0), ("Ease out and in", -0.5)];

pub fn ease_curve(t: f32, curve: f32) -> f32 {
    let x: f32 = t.clamp(0.0, 1.0);
    if curve == 0.0 {
        return 0.0;
    }
    if curve > 0.0 {
        if curve < 1.0 {
            1.0 - (1.0 - x).powf(1.0 / curve)
        } else {
            x.powf(curve)
        }
    } else if x < 0.5 {
        (x * 2.0).powf(-curve) * 0.5
    } else {
        (1.0 - (1.0 - (x - 0.5) * 2.0).powf(-curve)) * 0.5 + 0.5
    }
}

pub fn nice_step(pixels_per_second: f32) -> f32 {
    for step in [0.05_f32, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0] {
        if step * pixels_per_second >= 54.0 {
            return step;
        }
    }
    60.0
}

pub struct Dope {
    pub sel: Option<(usize, usize)>,
    pub drag: Option<(usize, usize, f32)>,
    pub curves: bool,
    pub record: bool,
    pub zoom: f32,
    pub scroll: f32,
    pub track: usize,
    pub value_drag: Option<(usize, usize, usize, f32)>,
    pub find: String,
    pub adding: bool,
    pub owns_delete: bool,
    pub new_name: String,
    pub edit: Option<(String, f32, Vec<f32>)>,
}

impl Default for Dope {
    fn default() -> Self {
        Dope { sel: None, drag: None, curves: false, record: false, zoom: 1.0, scroll: 0.0, track: 0, value_drag: None, find: String::new(), adding: false, owns_delete: false, new_name: String::new(), edit: None }
    }
}

impl Engine {
    pub(super) fn record_keys(&mut self) {
        if !self.xf.x.dope.record || self.anim_for.is_empty() || self.anim_cur.is_empty() {
            return;
        }
        let property: &str = match self.xf.tool {
            2 => "rotation",
            3 => "scale",
            _ => "position",
        };
        let player: String = self.anim_for.clone();
        let animation: String = self.anim_cur.clone();
        let time: f32 = self.anim_time;
        for target in self.selected_paths() {
            if target == self.anim_for {
                continue;
            }
            self.call("anim_key", json!([player.clone(), animation.clone(), target, property, time]), Rk::Quiet);
        }
        self.call("anims", json!([player]), Rk::Anims);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_matches_the_standard_shapes() {
        assert_eq!(ease_curve(0.5, 1.0), 0.5);
        assert!(ease_curve(0.5, 2.0) < 0.5);
        assert!(ease_curve(0.5, 0.5) > 0.5);
        assert_eq!(ease_curve(0.3, 0.0), 0.0);
        assert!((ease_curve(0.5, -2.0) - 0.5).abs() < 1e-5);
        assert!(ease_curve(0.25, -2.0) < 0.25);
        assert_eq!(ease_curve(1.0, 2.0), 1.0);
        assert_eq!(ease_curve(0.0, 3.0), 0.0);
    }

    #[test]
    fn ruler_steps_keep_labels_apart() {
        assert_eq!(nice_step(1000.0), 0.1);
        assert_eq!(nice_step(100.0), 1.0);
        assert_eq!(nice_step(20.0), 5.0);
        assert!(nice_step(0.1) >= 30.0);
    }
}
