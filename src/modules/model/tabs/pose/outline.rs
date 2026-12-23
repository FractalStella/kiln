//! The Scene panel: everything in the shot as a tree. Figures open to their joints, grouped by limb.
use super::*;
use crate::ui::tree_list::{Part, Row};

/// The limbs a figure opens to, and the joints of each.
const LIMBS: [(&str, &[usize]); 6] = [
    ("Head and neck", &[4, 3]),
    ("Body", &[2, 1, 0]),
    ("Left arm", &[5, 6, 7]),
    ("Right arm", &[8, 9, 10]),
    ("Left leg", &[11, 12, 13]),
    ("Right leg", &[14, 15, 16]),
];
/// The column that says what a row is.
const KIND_W: f32 = 64.0;

fn row(ui: &mut egui::Ui, row: Row<'_>, glyph: &str) -> crate::ui::tree_list::Shown {
    row.show(ui, |ui, part| {
        if matches!(part, Part::Picture) {
            let (r, _) = ui.allocate_exact_size(vec2(theme::size::ICON, theme::size::ICON), egui::Sense::hover());
            theme::glyph(ui.painter(), glyph, r.center(), theme::TEXT_SECONDARY);
        }
    })
}

/// Opens or shuts `key` in `open`.
fn flip(open: &mut std::collections::HashSet<(usize, usize)>, key: (usize, usize)) {
    if !open.remove(&key) {
        open.insert(key);
    }
}

impl Pose {
    pub(super) fn outline_panel(&mut self, ui: &mut egui::Ui) {
        let id = |k: (&str, usize, usize)| egui::Id::unique(("pose_outline", k));
        let mut pick: Option<(Option<usize>, Option<usize>)> = None;
        let set = SETS[self.sc().set as usize % SETS.len()];
        ui.spacing_mut().item_spacing.y = 0.0;
        if row(ui, Row::new(id(("set", 0, 0)), set).column("Set", KIND_W, ""), "box").row.clicked() {
            pick = Some((None, None));
        }
        // usize::MAX in the second half of an open key stands for the figure itself.
        for i in 0..self.sc().props.len() {
            let mann = is_mann(&self.sc().props[i]);
            let name = self.label(i);
            let open = mann && self.open.contains(&(i, usize::MAX));
            let top = Row::new(id(("thing", i, 0)), &name)
                .fold(mann.then_some(open), "Show the joints")
                .selected(self.sel == Some(i) && (!open || self.joint.is_none_or(|j| j == 0)))
                .column(if mann { "Figure" } else { "Prop" }, KIND_W, "");
            let shown = row(ui, top, if mann { "pose" } else { "cube" });
            if shown.fold_clicked {
                flip(&mut self.open, (i, usize::MAX));
            } else if shown.row.clicked() {
                pick = Some((Some(i), mann.then_some(0)));
            }
            if !open {
                continue;
            }
            for (l, (limb, joints)) in LIMBS.iter().enumerate() {
                let unfolded = self.open.contains(&(i, l));
                let count = format!("{} joints", joints.len());
                let head = Row::new(id(("limb", i, l)), limb).depth(1).fold(Some(unfolded), "Show the joints").column(&count, KIND_W, "");
                let shown = row(ui, head, "pose");
                if shown.fold_clicked || shown.row.clicked() {
                    flip(&mut self.open, (i, l));
                }
                if !unfolded {
                    continue;
                }
                for &j in *joints {
                    let joint = Row::new(id(("joint", i, j)), JN[j])
                        .depth(2)
                        .fold(None, "")
                        .selected(self.sel == Some(i) && self.joint == Some(j))
                        .column("Joint", KIND_W, "");
                    if row(ui, joint, "pose").row.clicked() {
                        pick = Some((Some(i), Some(j)));
                    }
                }
            }
        }
        for (n, (name, kind, glyph)) in [("Sun", "Light", "light"), ("Camera", "Camera", "camera")].into_iter().enumerate() {
            if row(ui, Row::new(id(("shot", n, 0)), name).column(kind, KIND_W, ""), glyph).row.clicked() {
                pick = Some((None, None));
            }
        }
        if let Some((sel, joint)) = pick {
            self.sel = sel;
            self.joint = joint;
            // The set, the sun and the camera are set up on the Shot tab.
            self.front = Some(if sel.is_none() { docks::SHOT } else { docks::PROPERTIES });
        }
    }
}
