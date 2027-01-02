//! Renaming several layers at once: with a pattern, by finding and replacing, or each by hand.
use crate::layer_acts::Act;
use crate::module::Paint;
use egui::{Context, ViewportId};
use kiln_base::text::count;
use kiln_controls::dialog::{Answer, Dialog};
use kiln_controls::{Field, Property, scroll};
use kiln_layers::Layer;
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_window::{Level, Requests};

/// The most of the height of the window that the list takes.
const PART: f32 = 0.4;

struct Named {
    id: Id,
    old: String,
    /// What was typed for this one alone.
    typed: Option<String>,
}

/// The window, while it is open.
pub(crate) struct RenameMany {
    canvas: Place,
    window: ViewportId,
    /// The topmost first, as in the list.
    rows: Vec<Named>,
    pattern: String,
    find: String,
    replace: String,
}

/// The name for a layer. Finding and replacing come first; then `*` in the pattern is that name, and each run of `#` the number,
/// with as many digits as there are. One that would be empty stays as it was.
pub(crate) fn new_name(old: &str, number: usize, pattern: &str, find: &str, replace: &str) -> String {
    let base = if find.is_empty() { old.to_string() } else { old.replace(find, replace) };
    let mut name = String::new();
    let mut letters = pattern.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '*' => name.push_str(&base),
            '#' => {
                let mut digits = 1;
                while letters.next_if_eq(&'#').is_some() {
                    digits += 1;
                }
                name.push_str(&format!("{number:0digits$}"));
            }
            letter => name.push(letter),
        }
    }
    let name = if pattern.is_empty() { base } else { name };
    if name.trim().is_empty() { old.into() } else { name.trim().into() }
}

impl RenameMany {
    pub fn new<'a>(canvas: Place, window: ViewportId, layers: impl Iterator<Item = &'a Layer>) -> RenameMany {
        let rows = layers.map(|layer| Named { id: layer.id, old: layer.name.clone(), typed: None }).collect();
        RenameMany { canvas, window, rows, pattern: String::new(), find: String::new(), replace: String::new() }
    }

    /// The name that the layer in a row gets. They are numbered from the lowest, as new layers are.
    fn name(&self, row: usize) -> String {
        let Named { old, typed, .. } = &self.rows[row];
        let typed = typed.as_ref().map(|typed| typed.trim()).filter(|typed| !typed.is_empty());
        typed.map_or_else(|| new_name(old, self.rows.len() - row, &self.pattern, &self.find, &self.replace), Into::into)
    }

    fn show(&mut self, ctx: &Context) -> Answer {
        let title = format!("Rename {}", count(self.rows.len(), "layer"));
        Dialog::new(title).id("paint_rename_layers").main("Rename").show(ctx, |ui, _| {
            let about = "For every layer: # is its number and * its old name. Empty keeps the names";
            Property::new("Name").tip(about).show(ui, |ui| Field::line(&mut self.pattern, "Name").hint("Arm ##").show(ui));
            Property::new("Find").show(ui, |ui| Field::line(&mut self.find, "Find").hint("Layer").show(ui));
            Property::new("Replace with").show(ui, |ui| Field::line(&mut self.replace, "Replace with").hint("Arm").show(ui));
            ui.separator();
            scroll::list_with_buttons(ui, "paint_rename_layers", ctx.content_rect().height() * PART, |ui| {
                for row in 0..self.rows.len() {
                    let mut name = self.rows[row].typed.clone().unwrap_or_else(|| self.name(row));
                    let old = self.rows[row].old.clone();
                    let field = Property::new(&old).show(ui, |ui| Field::line(&mut name, format!("New name of {old}")).show(ui));
                    if field.changed() {
                        self.rows[row].typed = Some(name);
                    } else if field.lost_focus() {
                        // One that was left empty follows the pattern again.
                        self.rows[row].typed.take_if(|typed| typed.trim().is_empty());
                    }
                }
            });
        })
    }
}

impl Paint {
    /// Shows the window while it is open.
    pub(crate) fn rename_many(&mut self, ctx: &Context, kiln: &mut Requests) {
        let Some(mut window) = self.layer_list.many.take_if(|many| many.window == ctx.viewport_id()) else { return };
        let Some(sheets) = self.canvases.get_mut(&window.canvas) else { return };
        let answer = window.show(ctx);
        if answer.waiting() {
            self.layer_list.many = Some(window);
        } else if answer == Answer::Main {
            let names = (0..window.rows.len()).map(|row| (window.rows[row].id, window.name(row))).collect();
            if let Err(why) = sheets.act(Act::Rename(names), true) {
                kiln.say(Level::Info, why);
            }
            self.give_steps(window.canvas, kiln);
        }
    }
}
