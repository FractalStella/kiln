//! The Properties panel (the picked character) and the Font panel (the whole font).
use super::*;
use theme::size;

/// How far two characters can be moved together or apart.
const KERN: std::ops::RangeInclusive<i16> = -400..=400;
/// The room the arrows to the neighbours keep beside a long name.
const NEIGHBOURS_W: f32 = 2.0 * size::ICON_BUTTON + size::GAP_L;

/// A number of font units.
fn metric(ui: &mut egui::Ui, label: &str, v: &mut i16, range: std::ops::RangeInclusive<i16>, tip: &str) {
    theme::kit::prop_row(ui, label, tip, |ui| ui.add(theme::drag_value(v).range(range).speed(2.0).suffix(" units")));
}

impl FontTab {
    pub(super) fn props_panel(&mut self, ui: &mut egui::Ui) {
        if self.list.is_empty() {
            theme::empty_note(ui, "font", "No character", "Tick a character set in the Sets panel.");
            return;
        }
        let c = self.sel;
        let has = self.doc.is_drawn(c);
        self.header(ui, c);
        ui.label(egui::RichText::new(if has { "Drawn" } else { "Not drawn yet" }).small().color(if has {
            theme::SUCCESS
        } else {
            theme::TEXT_MUTED
        }));
        ui.horizontal_wrapped(|ui| {
            let off = "This character is not drawn yet";
            if theme::btn_if(ui, has, "Copy").on_disabled_hover_text(off).on_hover_text("Ctrl+C").clicked() {
                self.todo.push("copy");
            }
            if theme::btn_if(ui, self.clip.is_some(), "Paste")
                .on_disabled_hover_text("Copy a drawing first")
                .on_hover_text("Ctrl+V: put the copied drawing into this character, a quick start for similar letters")
                .clicked()
            {
                self.todo.push("paste");
            }
            if theme::btn_if(ui, has, "Clear").on_disabled_hover_text(off).on_hover_text(FONTS.tip("Clear the drawing", "clear")).clicked()
            {
                self.todo.push("clear");
            }
        });
        if let Some(t) = self.thumbs.get(&c) {
            let adv = self.doc.spacing(c, t.ink).1;
            theme::section(ui, "Spacing");
            theme::kit::prop_row(ui, "Width", "The room it takes in text, spacing included", |ui| {
                theme::kit::shown_value(ui, &format!("{} units", adv.round()), false)
            });
            let mut a = self.doc.adj.get(&c).copied().unwrap_or([0, 0]);
            let before = a;
            let left = "Left side bearing: extra space before this character only (negative tucks it under its neighbour)";
            metric(ui, "Left side", &mut a[0], -400..=600, left);
            metric(ui, "Right side", &mut a[1], -400..=600, "Right side bearing: extra space after this character only");
            if a != before {
                if a == [0, 0] {
                    self.doc.adj.remove(&c);
                } else {
                    self.doc.adj.insert(c, a);
                }
            }
        }
        if has {
            self.kern_rows(ui, c);
            self.mark_row(ui, c);
        }
    }

    /// The characters that stand closer to `c`, or further from it, when they come right after it.
    fn kern_rows(&mut self, ui: &mut egui::Ui, c: char) {
        theme::section(ui, "Kerning pairs");
        let own = self.doc.label(c);
        let pairs: Vec<(char, i16)> = self.doc.kern.get(&c).into_iter().flatten().map(|(next, by)| (*next, *by)).collect();
        let mut gone = None;
        for (next, by) in pairs {
            let name = format!("{own} and {}", self.doc.label(next));
            let mut now = by;
            theme::kit::prop_row(ui, &name, "Room between the two when they stand side by side. Negative is closer", |ui| {
                ui.add(theme::drag_value(&mut now).range(KERN).speed(1.0).suffix(" units"));
                if theme::icon_btn(ui, "delete", "Remove this pair").clicked() {
                    gone = Some(next);
                }
            });
            if now != by {
                self.doc.kern.entry(c).or_default().insert(next, now);
            }
        }
        if let Some(next) = gone {
            kern::remove(&mut self.doc.kern, c, next);
        }
        ui.horizontal(|ui| {
            let field = theme::kit::TextEdit::singleline(&mut self.pair_new).hint_text("AVT").desired_width(56.0);
            let field = ui.add(field);
            let enter = theme::submitted(ui, &field);
            let tip = format!(
                "Type what comes after {own}, such as AVT: each character makes one pair. The letters of a ligature make a pair with it"
            );
            if theme::btn(ui, "Add pair").on_hover_text(tip).clicked() || enter {
                let typed = std::mem::take(&mut self.pair_new);
                let whole = self.doc.ligs.iter().find(|l| l.seq == typed.trim()).map(|l| l.cp.to_string());
                kern::add(&mut self.doc.kern, c, whole.unwrap_or(typed).chars());
            }
        });
    }

    /// The note on the character: to redraw, checked, or none.
    fn mark_row(&mut self, ui: &mut egui::Ui, c: char) {
        theme::section(ui, "Mark");
        let before = self.doc.mark(c);
        let mut now = before;
        let name = |mark: Option<marks::Mark>| mark.map_or("None", marks::Mark::name);
        theme::kit::prop_row(ui, "Mark", "A note for yourself, counted in the Sets panel. It is not part of the exported font", |ui| {
            theme::kit::ComboBox::from_id_salt("font_mark").selected_text(name(now)).show_ui(ui, |ui| {
                for mark in std::iter::once(None).chain(marks::Mark::ALL.map(Some)) {
                    theme::kit::selectable_value(ui, &mut now, mark, name(mark));
                }
            });
        });
        if now != before {
            match now {
                Some(mark) => self.doc.marks.insert(c, mark),
                None => self.doc.marks.remove(&c),
            };
        }
    }

    /// The character large, its name (or the set of one without), its code, and the way to its neighbours.
    fn header(&mut self, ui: &mut egui::Ui, c: char) {
        let set = self.sections.iter().find(|s| s.1.contains(&c)).map_or("", |s| s.0.as_str());
        let name = names::of(c);
        let at = self.list.iter().position(|x| *x == c);
        let mut to = None;
        ui.horizontal(|ui| {
            // A preview of the font being made, not interface text: its size is written.
            ui.label(egui::RichText::new(self.doc.label(c)).size(34.0).color(theme::TEXT));
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - NEIGHBOURS_W).max(0.0));
                ui.add_space(size::GAP_S);
                let shown = egui::RichText::new(name.as_deref().unwrap_or(set)).color(theme::TEXT_SECONDARY);
                ui.add(egui::Label::new(shown).truncate()).on_hover_text(set);
                ui.label(egui::RichText::new(chars::code(c)).monospace().color(theme::TEXT_MUTED));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let next = at.and_then(|i| self.list.get(i + 1).copied());
                let tip = FONTS.tip("Next character", "next");
                if theme::icon_btn_if(ui, next.is_some(), "right", &tip).on_disabled_hover_text("This is the last one").clicked() {
                    to = next;
                }
                let previous = at.filter(|i| *i > 0).and_then(|i| self.list.get(i - 1).copied());
                let tip = FONTS.tip("Previous character", "previous");
                if theme::icon_btn_if(ui, previous.is_some(), "left", &tip).on_disabled_hover_text("This is the first one").clicked() {
                    to = previous;
                }
            });
        });
        if let Some(c) = to {
            self.sel = c;
        }
    }

    pub(super) fn info_panel(&mut self, ui: &mut egui::Ui) {
        theme::kit::prop_row(ui, "Designer", "", |ui| {
            let field = theme::kit::TextEdit::singleline(&mut self.doc.author);
            ui.add(field.hint_text("Your name (optional)").desired_width(f32::INFINITY))
        });
        let mut s = self.doc.smooth as i32;
        let tip = "How much the traced outlines are smoothed. 0 keeps every wobble, 4 irons scans out";
        if theme::slider_row(ui, "Smoothing", tip, false, theme::slider(&mut s, 0..=4)).changed() {
            self.doc.smooth = s as u8;
        }
        theme::section(ui, "Spacing");
        let tip = "Side bearing: space on each side of every character (1000 units = the font size)";
        metric(ui, "Side bearing", &mut self.doc.bearing, 0..=300, tip);
        metric(ui, "Space width", &mut self.doc.space, 50..=1000, "Width of the space character");
        metric(ui, "Letter spacing", &mut self.doc.tracking, -100..=400, "Extra room after every character");
        metric(ui, "Line spacing", &mut self.doc.line_gap, 0..=1000, "Extra room between lines");
        theme::section(ui, "Guide lines");
        metric(ui, "Ascender", &mut self.doc.asc, 300..=880, "Top of tall letters such as b, d, h");
        metric(ui, "Capital height", &mut self.doc.cap, 200..=880, "Top of capital letters");
        metric(ui, "x-height", &mut self.doc.xh, 100..=800, "Top of small letters such as a, e, x");
        metric(ui, "Descender", &mut self.doc.desc, 50..=370, "How far g, p, y hang below the line");
        self.fallback_rows(ui);
    }

    fn fallback_rows(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Characters you did not draw");
        theme::kit::switch(
            ui,
            &mut self.doc.fallback,
            "Use a fallback font",
            "The exported font borrows undrawn characters from another font",
        );
        if !self.doc.fallback {
            return;
        }
        theme::kit::radio_value(ui, &mut self.doc.fallback_all, false, "Only my character sets")
            .on_hover_text("The ticked sets, extra characters and ligature letters");
        theme::kit::radio_value(ui, &mut self.doc.fallback_all, true, "Everything the fallback has")
            .on_hover_text("Every character the fallback font knows: a few thousand, so the file gets bigger");
        let builtin: Vec<&str> = fallback::builtin().iter().map(|f| f.name).collect();
        let builtin = builtin.join(", ");
        let own = !self.doc.fallback_font.is_empty();
        let shown = if own { fallback::file_name(&self.doc.fallback_font) } else { "Built-in fonts".to_string() };
        let full = if own { &self.doc.fallback_font } else { &builtin };
        ui.label(egui::RichText::new(shown).color(theme::TEXT_SECONDARY)).on_hover_text(full);
        if own && self.own_font().is_none() {
            let why = "This font file is missing or cannot be read. The built-in fonts are used until you choose it again.";
            ui.label(egui::RichText::new(why).small().color(theme::WARNING));
        }
        ui.horizontal_wrapped(|ui| {
            let tip = "Use a .ttf or .otf of your own first; anything it lacks still comes from the built-in ones. Colour emoji fonts made of pictures cannot be used";
            if theme::small(ui, "Choose a font…").on_hover_text(tip).clicked() {
                self.todo.push("fallback");
            }
            if own && theme::small(ui, "Use the built-in fonts").on_hover_text(builtin.as_str()).clicked() {
                self.doc.fallback_font.clear();
            }
        });
        let licence = "Borrowed characters keep their font's licence";
        ui.label(egui::RichText::new(licence).small().color(theme::TEXT_MUTED))
            .on_hover_text("Kiln writes the licences into the font file. The SIL Open Font License of Inter, JetBrains Mono and Noto Emoji then also covers your font; emoji-icon-font is under the MIT License, Hack under the MIT and Bitstream Vera licences");
    }
}
