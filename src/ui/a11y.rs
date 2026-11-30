//! Accessible names for controls that sit next to a text label (sliders, number fields, combo boxes, text fields).
//! egui reports every widget to the accessibility tree, but most of Kiln's rows are `label + control` without a link between them,
//! so screen readers and UI tests saw nameless controls. This plugin post-processes the tree each frame and names such a control
//! from the closest label on its left (same row) or above it.
#![cfg(any(feature = "accesskit", test))]
use eframe::egui::{
    self,
    accesskit::{Node, NodeId, Role},
};

pub struct NameControls;

impl egui::Plugin for NameControls {
    fn debug_name(&self) -> &'static str {
        "kiln_accessible_names"
    }
    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        if let Some(update) = output.platform_output.accesskit_update.as_mut() {
            name_unlabelled(&mut update.nodes);
        }
    }
}

pub fn install(ctx: &egui::Context) {
    ctx.add_plugin(NameControls);
}

fn needs_name(role: Role) -> bool {
    matches!(
        role,
        Role::SpinButton | Role::Slider | Role::ComboBox | Role::TextInput | Role::MultilineTextInput | Role::CheckBox | Role::ColorWell
    )
}
fn is_label(role: Role) -> bool {
    matches!(role, Role::Label | Role::Heading)
}

pub fn name_unlabelled(nodes: &mut [(NodeId, Node)]) {
    let labels: Vec<(egui::accesskit::Rect, String)> = nodes
        .iter()
        .filter(|(_, n)| is_label(n.role()))
        .filter_map(|(_, n)| Some((n.bounds()?, n.value().or_else(|| n.label())?.trim().to_string())))
        .filter(|(_, t)| !t.is_empty() && t.len() < 60)
        .collect();
    for (_, n) in nodes.iter_mut() {
        if !needs_name(n.role()) || n.label().is_some_and(|l| !l.trim().is_empty()) || !n.labelled_by().is_empty() {
            continue;
        }
        let Some(b) = n.bounds() else { continue };
        let h = (b.y1 - b.y0).max(1.0);
        let left = labels
            .iter()
            .filter(|(l, _)| {
                l.x1 <= b.x0 + 2.0 && b.x0 - l.x1 < 320.0 && {
                    let overlap = l.y1.min(b.y1) - l.y0.max(b.y0);
                    overlap > 0.4 * h.min(l.y1 - l.y0).max(1.0)
                }
            })
            .max_by(|a, c| a.0.x1.total_cmp(&c.0.x1));
        let name = left.map(|l| l.1.clone()).or_else(|| {
            labels
                .iter()
                .filter(|(l, _)| l.y1 <= b.y0 + 2.0 && b.y0 - l.y1 < 36.0 && l.x0 < b.x1 && l.x1 > b.x0)
                .max_by(|a, c| a.0.y1.total_cmp(&c.0.y1))
                .map(|l| l.1.clone())
        });
        let name = name
            .or_else(|| {
                labels
                    .iter()
                    .filter(|(l, _)| {
                        l.x0 >= b.x1 - 2.0 && l.x0 - b.x1 < 24.0 && (l.y1.min(b.y1) - l.y0.max(b.y0)) > 0.4 * h.min(l.y1 - l.y0).max(1.0)
                    })
                    .min_by(|a, c| a.0.x0.total_cmp(&c.0.x0))
                    .map(|l| l.1.clone())
            })
            .or_else(|| n.placeholder().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()))
            .or_else(|| (n.role() == Role::ComboBox).then(|| n.value().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())).flatten())
            .or_else(|| {
                Some(
                    match n.role() {
                        Role::SpinButton => "Number",
                        Role::Slider => "Slider",
                        Role::ComboBox => "Choice",
                        Role::CheckBox => "Option",
                        Role::ColorWell => "Colour",
                        _ => "Text",
                    }
                    .to_string(),
                )
            });
        if let Some(name) = name {
            n.set_label(name);
        }
    }
}
