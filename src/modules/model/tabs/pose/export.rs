//! Pose's one Export: the picture, the picked figure's pose, its animation or the whole character.
use super::*;
use crate::ui::export_card::{self, ExportCard, Format};

/// How many rows the picture has of its own, and the other formats have not.
const PICTURE_ROWS: usize = 2;

/// What Export writes.
#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Kind {
    #[default]
    Picture,
    PoseGlb,
    PoseVrm,
    PoseFbx,
    ClipGlb,
    ClipVrm,
    ClipFbx,
    CharGlb,
    CharVrm,
}

impl Kind {
    /// The command `run` knows it by, and the main button's words.
    fn command(self) -> (&'static str, &'static str) {
        match self {
            Kind::Picture => ("render", "Export PNG…"),
            Kind::PoseGlb => ("pose_glb", "Export GLB…"),
            Kind::PoseVrm => ("pose_vrm", "Export VRM…"),
            Kind::PoseFbx => ("pose_fbx", "Export FBX…"),
            Kind::ClipGlb => ("clip_glb", "Export GLB…"),
            Kind::ClipVrm => ("clip_vrm", "Export VRM…"),
            Kind::ClipFbx => ("clip_fbx", "Export FBX…"),
            Kind::CharGlb => ("char_glb", "Export GLB…"),
            Kind::CharVrm => ("char_vrm", "Export VRM…"),
        }
    }
}

impl Pose {
    pub(super) fn export_button(&mut self, ui: &mut egui::Ui) {
        let scene = self.sc();
        let (mut size, guides, mut guides_file, empty) = (self.doc.size, scene.guides, scene.guides_file, scene.props.is_empty());
        // A pose or a character is written for the built-in people only.
        let person = self.figure_picked().map(|k| &self.sc().props[k]).is_some_and(|p| p.figure != 9 && body_of(p).is_some());
        let keys = animation::with_clips(|st| !st.keys.is_empty());
        let no_person = "Pick Woman, Man or a stylised figure first";
        let no_clip = if person { "Add keyframes first" } else { no_person };
        let of = |kind, group, name, about, off: bool, why| Format::new(kind, name, about).group(group).off_when(off, why);
        let list = [
            of(Kind::Picture, "Picture", "PNG picture", "The scene as the frame in the view shows it", false, ""),
            of(Kind::PoseGlb, "Pose", "Pose, glTF (.glb)", "The figure holding this pose", !person, no_person),
            of(Kind::PoseVrm, "Pose", "Pose, VRM", "The figure holding this pose", !person, no_person),
            of(Kind::PoseFbx, "Pose", "Pose, FBX", "The figure holding this pose", !person, no_person),
            of(Kind::ClipGlb, "Animation", "Animation, glTF (.glb)", "The keyed clip on this figure", !(person && keys), no_clip),
            of(Kind::ClipVrm, "Animation", "Animation, VRM", "The keyed clip on this figure", !(person && keys), no_clip),
            of(Kind::ClipFbx, "Animation", "Animation, FBX", "The keyed clip on this figure", !(person && keys), no_clip),
            of(Kind::CharGlb, "Character", "Character, glTF (.glb)", "Skeleton, body, clothes and hair in a T-pose", !person, no_person),
            of(Kind::CharVrm, "Character", "Character, VRM", "VRM 1.0 humanoid in a T-pose", !person, no_person),
        ];
        let mut picked = self.export;
        let mut kind = picked;
        let card = ExportCard::new("pose", "The picture, a pose, an animation or a character")
            .nothing_when(empty, "Add a figure or a prop first")
            .keep_rows(if picked == Kind::Picture { 0 } else { PICTURE_ROWS });
        let pressed = card.show(ui, |ui, end| {
            kind = export_card::formats(ui, &mut picked, &list);
            if kind == Kind::Picture {
                theme::kit::prop_row(ui, "Size", "The frame in the view follows it", |ui| {
                    let label = |i: usize| format!("{} × {}, {}", SIZES[i].0, SIZES[i].1, SHAPES[i]);
                    let now = label(size as usize % SIZES.len());
                    theme::kit::ComboBox::from_id_salt("pose_size").width(ui.available_width()).selected_text(now).show_ui(ui, |ui| {
                        for i in 0..SIZES.len() {
                            theme::kit::selectable_value(ui, &mut size, i as u8, label(i));
                        }
                    });
                });
                theme::enabled_group(ui, guides, "Turn Guides on first", |ui| {
                    let tip = "Writes NAME_guides.png beside it, a see-through layer for your drawing program";
                    theme::kit::switch(ui, &mut guides_file, "Perspective guides too", tip)
                });
            }
            end.main(kind.command().1);
        });
        self.export = picked;
        self.doc.size = size;
        self.sc_mut().guides_file = guides_file;
        if pressed {
            self.todo.push(kind.command().0);
        }
    }
}
