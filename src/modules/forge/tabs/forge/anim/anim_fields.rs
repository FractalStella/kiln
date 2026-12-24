//! The fields of the selected keys, beside Forge's timeline or in its bar's menu, and the question for a new key that
//! calls or plays something.
use super::dope_sheet::{Clip, EASES, KeyId, ease_curve, kind, ms, part_name, parts_of, text_of};
use super::*;
use crate::theme::size;
use crate::ui::dialog::{Answer, Dialog};
use eframe::egui::{RichText, Sense, Shape, Stroke, pos2, vec2};

const SOUNDS: [&str; 3] = ["ogg", "wav", "mp3"];
/// How many points the picture of an easing is drawn with.
const PIECES: usize = 30;

impl Engine {
    pub(super) fn set_value(&mut self, clip: &Clip, id: KeyId, text: String, acts: &mut Vec<Act>) {
        let Some(key) = clip.tracks.get(id.track).and_then(|track| track.find(id.ms)) else { return };
        acts.push(Act::Call("anim_key_value", json!([self.anim_for, clip.name, id.track, key, text]), Rk::Toast));
        self.anim_reload(acts);
    }

    /// Time and value of the selected key, and the easing of all selected.
    pub(super) fn key_fields(&mut self, ui: &mut egui::Ui, clip: &Clip, acts: &mut Vec<Act>) {
        let picked: Vec<KeyId> = self.xf.x.dope.picked.iter().copied().filter(|id| clip.key(*id).is_some()).collect();
        let Some(first) = picked.first().and_then(|id| clip.key(*id)) else {
            ui.label(RichText::new("Select a key to change it").color(theme::TEXT_MUTED));
            return;
        };
        match picked.as_slice() {
            [id] => self.one_key(ui, clip, *id, acts),
            _ => theme::section(ui, &format!("{} keys", picked.len())),
        }
        let same = picked.iter().filter_map(|id| clip.key(*id)).all(|key| (key.ease - first.ease).abs() < 0.01);
        let named = EASES.iter().find(|ease| same && (ease.1 - first.ease).abs() < 0.01).map(|ease| ease.0);
        // Only values that move to the next key's have an easing.
        if picked.iter().any(|id| !clip.tracks[id.track].asks() && clip.tracks[id.track].kind != kind::BEZIER) {
            theme::kit::prop_row(ui, "Easing", "How the value goes from this key to the next", |ui| {
                let now = named.unwrap_or(if same { "Custom" } else { "Mixed" });
                let list = theme::kit::ComboBox::from_id_salt("anim_key_ease").width(ui.available_width()).truncate().selected_text(now);
                list.show_ui(ui, |ui| {
                    for (label, ease) in EASES {
                        if theme::kit::selectable_label(ui, named == Some(label), label).clicked() {
                            self.ease_keys(clip, ease, acts);
                        }
                    }
                });
            });
            if same {
                ease_picture(ui, first.ease);
            }
        }
        ui.horizontal(|ui| {
            if theme::quiet_button(ui, "Duplicate", "A copy one frame later").clicked() {
                self.copy_keys(clip, acts);
            }
            if theme::btn_any(ui, theme::danger("Delete")).on_hover_text("Delete the selected keys  Del").clicked() {
                self.delete_keys(clip, acts);
            }
        });
    }

    fn one_key(&mut self, ui: &mut egui::Ui, clip: &Clip, id: KeyId, acts: &mut Vec<Act>) {
        let Some(key) = clip.key(id) else { return };
        let parsed = parts_of(&key.text);
        let identity = format!("{}|{}|{}|{}", clip.name, id.track, id.ms, key.text);
        if self.xf.x.dope.edit.as_ref().is_none_or(|edit| edit.0 != identity) {
            let numbers = parsed.as_ref().map(|parsed| parsed.1.clone()).unwrap_or_default();
            self.xf.x.dope.edit = Some((identity, key.time, numbers));
            self.xf.x.anim.key_text = key.text.clone();
        }
        let Some((identity, mut time, mut numbers)) = self.xf.x.dope.edit.take() else { return };
        theme::section(ui, &dope_sheet::track_name(&clip.tracks[id.track]));
        let done = |field: &egui::Response| field.drag_stopped() || field.lost_focus();
        theme::kit::prop_row(ui, "Time", "", |ui| {
            let field = ui.add(theme::kit::DragValue::new(&mut time).range(0.0..=clip.length).speed(0.01).max_decimals(3).suffix(" s"));
            if done(&field) && ms(time) != id.ms {
                self.move_keys(clip, time - key.time, false, acts);
            }
        });
        let mut value: Option<String> = None;
        match &parsed {
            Some((head, was)) => {
                for part in 0..was.len() {
                    theme::kit::prop_row(ui, part_name(head, part), "", |ui| {
                        let field = ui.add(theme::kit::DragValue::new(&mut numbers[part]).speed(0.1).max_decimals(4));
                        if done(&field) && (numbers[part] - was[part]).abs() > 1e-5 {
                            value = Some(text_of(head, &numbers));
                        }
                    });
                }
            }
            None => theme::kit::prop_row(ui, "Value", "", |ui| {
                let text = &mut self.xf.x.anim.key_text;
                let field = ui.add(theme::kit::TextEdit::singleline(text).desired_width(f32::INFINITY));
                if field.lost_focus() && *text != key.text {
                    value = Some(text.clone());
                }
            }),
        }
        self.xf.x.dope.edit = Some((identity, time, numbers));
        if let Some(value) = value {
            self.set_value(clip, id, value, acts);
        }
    }

    /// The menu of a right click on a key.
    pub(super) fn keys_menu(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, clip: &Clip) {
        crate::ui::menu::sub(ui, "curve", "Easing", |ui| {
            for (label, ease) in EASES {
                if crate::ui::menu::item(ui, "", label).clicked() {
                    self.ease_keys(clip, ease, acts);
                    ui.close();
                }
            }
        });
        if crate::ui::menu::item(ui, "duplicate", "Duplicate").clicked() {
            self.copy_keys(clip, acts);
        }
        if crate::ui::menu::item(ui, "delete", "Delete  Del").clicked() {
            self.delete_keys(clip, acts);
        }
    }

    /// Asks what a new key of a method, sound or animation track calls or plays.
    pub(super) fn ask_key_value(&mut self, ctx: &egui::Context, clip: &Clip, acts: &mut Vec<Act>) {
        let Some((index, mut text)) = self.xf.x.dope.asking.take() else { return };
        let Some(track) = clip.tracks.get(index) else { return };
        let choices: Vec<String> = match track.kind {
            kind::SOUND => super::scene_ops::project_files(&self.project().unwrap_or_default(), &SOUNDS),
            _ => self.anims.as_array().into_iter().flatten().filter_map(|a| a["n"].as_str().map(String::from)).collect(),
        };
        let (title, hint) = match track.kind {
            kind::METHOD => ("Call a method", "Its name, then any values: hit [10]"),
            kind::SOUND => ("Play a sound", "Choose a sound"),
            _ => ("Play an animation", "Choose an animation"),
        };
        let answer = Dialog::new(title).main("Set key").show(ctx, |ui, buttons| {
            if track.kind == kind::METHOD {
                ui.add(theme::kit::TextEdit::singleline(&mut text).hint_text(hint).desired_width(f32::INFINITY));
            } else {
                let shown = if text.is_empty() { hint } else { text.as_str() }.to_string();
                let list = theme::kit::ComboBox::from_id_salt("anim_key_choice").width(ui.available_width()).truncate();
                list.selected_text(shown).show_ui(ui, |ui| {
                    for choice in &choices {
                        theme::kit::selectable_value(ui, &mut text, choice.clone(), choice);
                    }
                });
            }
            buttons.off_when(text.trim().is_empty(), hint);
        });
        match answer {
            Answer::Main => self.insert_keys(clip, &[index], text.trim(), acts),
            answer if answer.waiting() => self.xf.x.dope.asking = Some((index, text)),
            _ => {}
        }
    }
}

/// The easing as a line from one key to the next.
fn ease_picture(ui: &mut egui::Ui, ease: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size::CONTROL * 2.0), Sense::hover());
    ui.painter().rect_filled(rect, theme::look::ROUND, theme::BAR);
    let inner = rect.shrink(size::GAP_M);
    let step = |i: usize| i as f32 / PIECES as f32;
    let at = |t: f32| pos2(inner.left() + t * inner.width(), inner.bottom() - ease_curve(t, ease) * inner.height());
    let mut points: Vec<egui::Pos2> = (0..=PIECES).map(|i| at(step(i))).collect();
    // A step holds the value and jumps at the next key.
    points.push(inner.right_top());
    ui.painter().add(Shape::line(points, Stroke::new(theme::BORDER_WIDTH, theme::TEXT)));
}
