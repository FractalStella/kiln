//! Attach layers / groups to a bone (rigid, no skinning) and bind several layers to a bone chain at once.
//! Attach: the layer rides the bone like a sprite pinned to it (it keeps its on-screen position when attached). Bind: auto-weight skinning, the mesh bends.
use super::{selection::top_level, *};
use crate::{rig::scene::Attach, theme};

pub const ATTACH_TIP: &str = "ATTACH pins the whole layer (or group) rigidly to one bone: it moves, rotates and scales with the bone like a sprite parented to a bone in Spine / Moho. No mesh deformation, no weights; the layer keeps its current position on screen and you can still move / key it relative to the bone.\nBIND (Mesh & skin) is different: automatic-weight skinning, the mesh bends between several bones.";
pub const BIND_TIP: &str = "BIND = auto-weight skinning: every vertex follows its nearest bones, so the layer bends (arms, tails, hair). Use ATTACH instead to pin a whole layer rigidly to one bone.";

impl Rig2d {
    pub(super) fn bone_name(&self, id: u32) -> String { self.doc.as_ref().and_then(|d| d.bones.iter().find(|b| b.id == id)).map_or("?".into(), |b| b.name.clone()) }
    /// Attach (`Some`) or detach (`None`) layers / groups. Descendants of other selected items follow their ancestor automatically.
    pub(super) fn attach_nodes(&mut self, nodes: &[Id], to: Option<Attach>) {
        let Some(doc) = self.doc.as_mut() else { return };
        let ids = { let d = &*doc; top_level(nodes, |i| d.nodes.get(i).and_then(|n| n.parent)) };
        let (n, skipped) = doc.set_attach(&ids, to.clone());
        let what = match &to { Some(a) => format!("attached to bone '{}'", self.bone_name(a.bone)), None => "detached from its bone".into() };
        self.status = if n == 0 && skipped.is_empty() { "Nothing to change".into() } else { format!("{n} item(s) {what}{}", if skipped.is_empty() { String::new() } else { format!(" · skipped: {}", skipped.join("; ")) }) };
        self.dirty = true; self.refresh_pose(); self.commit();
    }
    /// Skin every selected layer (groups contribute their layers) to `bone` and all its descendants with automatic weights.
    pub(super) fn bind_nodes_to_chain(&mut self, nodes: &[Id], bone: u32) {
        let sharp = self.sharp; let Some(doc) = self.doc.as_mut() else { return };
        let mut set = vec![bone]; set.extend(doc.bone_descendants(bone).into_iter().map(|(b, _)| b)); set.sort(); set.dedup();
        let mut layers: Vec<Id> = vec![]; let mut stack: Vec<Id> = nodes.to_vec();
        while let Some(i) = stack.pop() { if i >= doc.nodes.len() { continue; } match &doc.nodes[i].kind { Kind::Layer(_) => if !layers.contains(&i) && !doc.fx.is_effect(i) { layers.push(i) }, Kind::Group { children } => stack.extend(children.iter().copied()) } }
        let mut n = 0; let mut skipped = 0;
        for l in layers { if doc.ext.scene.attach.contains_key(&l) { skipped += 1; continue; } doc.auto_bind(l, &set, sharp); n += 1; }
        let name = doc.bones.iter().find(|b| b.id == bone).map_or("?".to_string(), |b| b.name.clone());
        self.status = format!("{n} layer(s) skinned to '{name}' + {} child bone(s) with automatic weights{} - refine with the Weights tool (W)", set.len() - 1, if skipped > 0 { format!(" ({skipped} attached layer(s) skipped: detach them first)") } else { String::new() });
        bump_rev(); self.dirty = true; self.refresh_pose(); self.commit();
    }

    /// "Attach to bone" controls for one or several nodes (inspector, multi-selection summary).
    pub(super) fn attach_ui(&mut self, ui: &mut egui::Ui, nodes: &[Id]) {
        let Some(doc) = &self.doc else { return };
        let cur: Vec<Option<Attach>> = nodes.iter().map(|i| doc.attach_of(*i).cloned()).collect(); let first = cur.first().cloned().flatten();
        let same = cur.iter().all(|c| c.as_ref().map(|a| a.bone) == first.as_ref().map(|a| a.bone));
        let bones: Vec<(u32, String)> = doc.bones.iter().map(|b| (b.id, b.name.clone())).collect();
        let text = if !same { "(mixed)".to_string() } else { first.as_ref().map_or("(none)".to_string(), |a| self.bone_name(a.bone)) };
        let (rot, scale) = first.as_ref().map_or((true, true), |a| (a.rot, a.scale)); let mut pick: Option<Option<u32>> = None;
        ui.horizontal(|ui| {
            ui.label("Attach to bone").on_hover_text(ATTACH_TIP);
            egui::ComboBox::from_id_salt(("attach_bone", nodes.first().copied())).selected_text(text).show_ui(ui, |ui| {
                if ui.selectable_label(same && first.is_none(), "(none)  follows its parent").on_hover_text("Detach: the layer keeps its on-screen position").clicked() { pick = Some(None); }
                for (id, n) in &bones { if ui.selectable_label(same && first.as_ref().is_some_and(|a| a.bone == *id), n).on_hover_text(ATTACH_TIP).clicked() { pick = Some(Some(*id)); } }
            }).response.on_hover_text(ATTACH_TIP);
        });
        if bones.is_empty() { ui.weak("Draw bones (B) first, then attach layers to them."); }
        let mut flags = (rot, scale); let attached = same && first.is_some();
        if attached { ui.horizontal(|ui| { ui.checkbox(&mut flags.0, "Follow rotation").on_hover_text("Off: the layer follows the bone's position only and stays upright"); ui.checkbox(&mut flags.1, "Follow scale").on_hover_text("Off: the layer keeps its size when the bone is scaled"); }); }
        if let Some(p) = pick { self.attach_nodes(nodes, p.map(|bone| Attach { bone, rot, scale })); }
        else if attached && flags != (rot, scale) { let bone = first.unwrap().bone; self.attach_nodes(nodes, Some(Attach { bone, rot: flags.0, scale: flags.1 })); }
        if attached { ui.label(egui::RichText::new("Rigid: moves with the bone, no deformation. Transform fields are now relative to the bone.").small().color(theme::BONE3)); }
    }

    /// Bone inspector section: attach / bind the selected layers to this bone, list what is attached.
    pub(super) fn bone_attach_ui(&mut self, ui: &mut egui::Ui, b: u32) {
        let (nodes, _) = self.sel_items(); let Some(doc) = &self.doc else { return };
        let mine: Vec<(Id, String)> = doc.ext.scene.attach.iter().filter(|(i, a)| a.bone == b && **i < doc.nodes.len() && doc.is_live(**i)).map(|(i, _)| (*i, doc.nodes[*i].name.clone())).collect();
        if !chrome::sec(ui, "battach", "Attach / bind layers", true) { return; }
        let can = !nodes.is_empty();
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(can, egui::Button::new("Attach selected layers")).on_hover_text(format!("{ATTACH_TIP}\n\nSelect layers (Ctrl+click for several, e.g. in the layer list), keep Ctrl held and click this bone to add it, then press this.")).clicked() { self.attach_nodes(&nodes, Some(Attach { bone: b, ..Default::default() })); }
            if ui.add_enabled(can, egui::Button::new("Bind selected to this chain")).on_hover_text(format!("{BIND_TIP}\n\nSkins every selected layer to this bone and all its child bones in one go.")).clicked() { self.bind_nodes_to_chain(&nodes, b); }
        });
        if !can { ui.label(egui::RichText::new("Tip: select layers in the list (Ctrl+click for several), then Ctrl+click this bone, or use 'Rig the selection' that appears in the inspector.").small().color(theme::BONE3)); }
        if mine.is_empty() { ui.label(egui::RichText::new("No layer is attached to this bone.").small().color(theme::BONE3)); }
        else { ui.label(egui::RichText::new(format!("Attached to this bone ({}):", mine.len())).small().color(theme::BONE2));
            for (id, name) in mine { ui.horizontal(|ui| { if ui.small_button(&name).on_hover_text("Select this layer").clicked() { self.sel_only(Sel::Node(id)); } if ui.small_button("x").on_hover_text("Detach (keeps its position on screen)").clicked() { self.attach_nodes(&[id], None); } }); } }
    }

    /// Multi-selection helper block: pick a bone once, attach or bind every selected layer to it.
    pub(super) fn rig_selection_ui(&mut self, ui: &mut egui::Ui, nodes: &[Id], bones: &[u32]) {
        let Some(doc) = &self.doc else { return }; if nodes.is_empty() || doc.bones.is_empty() { return; }
        let list: Vec<(u32, String)> = doc.bones.iter().map(|b| (b.id, b.name.clone())).collect();
        ui.label(egui::RichText::new("Rig the selection").strong().small());
        let t: Option<u32> = if let Some(b) = bones.first() { ui.label(format!("Bone: {}  (the selected bone)", self.bone_name(*b))); Some(*b) } else {
            let mut pick = self.sc.rig_bone.filter(|b| list.iter().any(|x| x.0 == *b));
            ui.horizontal(|ui| { ui.label("Bone").on_hover_text("Pick the bone, or Ctrl+click one in the bone list");
                let text = pick.map_or("(pick a bone)".to_string(), |b| self.bone_name(b));
                egui::ComboBox::from_id_salt("rig_sel_bone").selected_text(text).show_ui(ui, |ui| { for (id, n) in &list { ui.selectable_value(&mut pick, Some(*id), n); } }); });
            self.sc.rig_bone = pick; pick };
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(t.is_some(), egui::Button::new("Attach all to bone")).on_hover_text(ATTACH_TIP).clicked() { if let Some(b) = t { self.attach_nodes(nodes, Some(Attach { bone: b, ..Default::default() })); } }
            if ui.add_enabled(t.is_some(), egui::Button::new("Bind all to bone chain")).on_hover_text(BIND_TIP).clicked() { if let Some(b) = t { self.bind_nodes_to_chain(nodes, b); } }
            if ui.button("Detach all").on_hover_text("Detach the selected layers from their bones (they keep their on-screen position)").clicked() { self.attach_nodes(nodes, None); }
        });
    }
}
