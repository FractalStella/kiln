//! What the conversations share: the variables and the functions of the game, each a small table.
use super::*;
use crate::theme::{self, kit, size, text};

/// The type's drop-down: "string" and its arrow.
const TYPE_W: f32 = 84.0;
/// A cell never gets narrower than a short word.
const LEAST_CELL: f32 = 36.0;
/// What `identifier` does, said where the name is typed.
const NAME_RULE: &str = "Only plain letters, digits and _ are kept: a space or another sign turns into _";
const VARIABLE_USE: &str = "In a text: {gold}. In a condition: gold >= 5";
const FUNCTION_USE: &str =
    "Call nodes run these in your game. In Godot: dlg.register_function(\"name\", callable). The signal function_called fires too";

/// The widths of a row's cells in `room`, with the bin's place left free: what `fixed` says, or an even share of the
/// rest where it says 0.
fn cells<const N: usize>(room: f32, fixed: [f32; N]) -> [f32; N] {
    let shares = fixed.iter().filter(|w| **w <= 0.0).count().max(1) as f32;
    let taken = fixed.iter().sum::<f32>() + N as f32 * size::GAP_S + size::ICON_BUTTON;
    fixed.map(|w| if w <= 0.0 { ((room - taken) / shares).max(LEAST_CELL) } else { w })
}

/// What a name may hold in a text ("{gold}"), a condition, ink and a game's code: plain letters, digits after the first
/// place, and "_".
fn identifier(typed: &str) -> String {
    let name: String = typed.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if name.starts_with(|c: char| c.is_ascii_digit()) { format!("_{name}") } else { name }
}

/// What is wrong with the name at `at` in its table, if anything.
fn name_trouble(names: &[String], at: usize) -> Option<&'static str> {
    if names[at].is_empty() {
        return Some("It needs a name");
    }
    names[..at].contains(&names[at]).then_some("Another one above has this name, and only that one is used")
}

/// The field of a name. True when it changed.
fn name_field(ui: &mut egui::Ui, width: f32, name: &mut String, hint: &'static str, trouble: Option<&str>) -> bool {
    let ink = if trouble.is_some() { RED } else { TEXT };
    let field = kit::TextEdit::singleline(&mut *name).hint_text(hint).text_color(ink);
    let field = ui.add_sized(vec2(width, size::CONTROL), field);
    let field = field.on_hover_text(trouble.map_or_else(|| NAME_RULE.to_string(), |why| format!("{why}. {NAME_RULE}")));
    let changed = field.changed();
    if changed {
        *name = identifier(name);
    }
    changed
}

fn arguments(typed: &str) -> Vec<String> {
    typed.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// The names over a table's cells; `help` is the tooltip of each.
fn table_head<const N: usize>(ui: &mut egui::Ui, widths: [f32; N], names: [&str; N], help: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        for (w, name) in widths.into_iter().zip(names) {
            let words = RichText::new(name).size(text::SMALL).color(theme::TEXT_MUTED);
            cell(ui, w, |ui| ui.label(words)).on_hover_text(help);
        }
    });
}

fn cell<R>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let shown = ui.allocate_ui_with_layout(vec2(width, size::CONTROL), layout, |ui| {
        ui.set_min_width(width);
        add(ui)
    });
    shown.inner
}

/// One row of a table: `add` draws its cells, and the bin comes with the pointer. True when the bin was pressed.
fn table_row(ui: &mut egui::Ui, id: impl egui::AsIdSalt, bin: &str, add: impl FnOnce(&mut egui::Ui)) -> bool {
    let room = vec2(ui.available_width(), size::ROW);
    let pointed = ui.rect_contains_pointer(egui::Rect::from_min_size(ui.cursor().min, room));
    let row = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        add(ui);
        if pointed {
            return theme::icon_btn(ui, "delete", bin).clicked();
        }
        // Its place is kept, so nothing moves when the pointer comes.
        ui.allocate_exact_size(vec2(size::ICON_BUTTON, size::CONTROL), egui::Sense::hover());
        false
    };
    ui.push_id(id, |ui| ui.allocate_ui_with_layout(room, egui::Layout::left_to_right(egui::Align::Center), row).inner).inner
}

impl DialogueTab {
    pub(super) fn variables_panel(&mut self, ui: &mut egui::Ui) {
        let (mut gone, mut changed) = (None, false);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let widths = cells(ui.available_width(), [0.0, TYPE_W, 0.0]);
            if !self.d.variables.is_empty() {
                table_head(ui, widths, ["Name", "Type", "Starts as"], VARIABLE_USE);
            }
            let names: Vec<String> = self.d.variables.iter().map(|v| v.name.clone()).collect();
            for (i, v) in self.d.variables.iter_mut().enumerate() {
                let bin = table_row(ui, ("variable", i), "Remove this variable", |ui| {
                    changed |= name_field(ui, widths[0], &mut v.name, "player_gold", name_trouble(&names, i));
                    cell(ui, widths[1], |ui| {
                        kit::ComboBox::from_id_salt("type").width(widths[1]).selected_text(&v.ty).show_ui(ui, |ui| {
                            for t in ["int", "float", "bool", "string"] {
                                changed |= kit::selectable_value(ui, &mut v.ty, t.to_string(), t).changed();
                            }
                        });
                    });
                    let start = kit::TextEdit::singleline(&mut v.default).hint_text("Start value");
                    changed |= ui.add_sized(vec2(widths[2], size::CONTROL), start).changed();
                });
                if bin {
                    gone = Some(i);
                }
            }
            ui.add_space(size::GAP_S);
            if theme::quiet_button(ui, "Add a variable", VARIABLE_USE).clicked() {
                let taken = |name: &String| self.d.variables.iter().any(|v| v.name == *name);
                let name = (1..).map(|n| format!("var{n}")).find(|n| !taken(n)).unwrap_or_default();
                self.d.variables.push(Var { name, ..Default::default() });
                changed = true;
            }
        });
        if let Some(i) = gone {
            self.d.variables.remove(i);
            changed = true;
        }
        if changed {
            self.mark_struct();
        }
    }

    pub(super) fn functions_panel(&mut self, ui: &mut egui::Ui) {
        let (mut gone, mut changed) = (None, false);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let widths = cells(ui.available_width(), [0.0, 0.0]);
            if !self.d.functions.is_empty() {
                table_head(ui, widths, ["Name", "Arguments"], FUNCTION_USE);
            }
            let names: Vec<String> = self.d.functions.iter().map(|f| f.name.clone()).collect();
            let mut trimmed = None;
            for (i, f) in self.d.functions.iter_mut().enumerate() {
                let bin = table_row(ui, ("function", i), "Remove this function", |ui| {
                    changed |= name_field(ui, widths[0], &mut f.name, "play_sound", name_trouble(&names, i));
                    let field = arguments_field(ui, widths[1], &mut f.args);
                    changed |= field.changed();
                    // Not while they type: a comma typed anew would empty the ones after it.
                    if field.lost_focus() {
                        trimmed = Some((f.name.clone(), f.args.len()));
                    }
                });
                if bin {
                    gone = Some(i);
                }
            }
            ui.add_space(size::GAP_S);
            if let Some((name, count)) = trimmed {
                changed |= drop_arguments(&mut self.d, &name, count);
            }
            if theme::quiet_button(ui, "Add a function", FUNCTION_USE).clicked() {
                let taken = |name: &String| self.d.functions.iter().any(|f| f.name == *name);
                let numbered = (2..).map(|n| format!("my_function{n}"));
                let name = std::iter::once("my_function".to_string()).chain(numbered).find(|n| !taken(n)).unwrap_or_default();
                self.d.functions.push(Func { name, args: vec!["arg".into()], description: String::new() });
                changed = true;
            }
        });
        if let Some(i) = gone {
            self.d.functions.remove(i);
            changed = true;
        }
        if changed {
            self.mark_struct();
        }
    }
}

/// The arguments as typed, commas and all. The text stays the user's own while they type: written out again from
/// `args` it would lose the comma they just typed.
fn arguments_field(ui: &mut egui::Ui, width: f32, args: &mut Vec<String>) -> egui::Response {
    let id = ui.scope_id().with("arguments");
    let typing = ui.memory(|m| m.has_focus(id));
    let kept = if typing { ui.data(|d| d.get_temp::<String>(id)) } else { None };
    let mut typed = kept.unwrap_or_else(|| args.join(", "));
    let field = kit::TextEdit::singleline(&mut typed).id(id).hint_text("Sound, volume");
    let field = ui.add_sized(vec2(width, size::CONTROL), field);
    if field.changed() {
        *args = arguments(&typed);
        ui.data_mut(|d| d.insert_temp(id, typed));
    } else if !typing {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    field
}

/// A function takes `count` arguments now: its Call nodes let go of the ones after that, which no field shows any more.
/// True when one had some.
fn drop_arguments(d: &mut Dialogue, function: &str, count: usize) -> bool {
    let mut dropped = false;
    for n in d.graphs.iter_mut().flat_map(|g| &mut g.nodes).filter(|n| n.func == function && n.args.len() > count) {
        n.args.truncate(count);
        dropped = true;
    }
    dropped
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/tables/tests.rs"]
mod tests;
