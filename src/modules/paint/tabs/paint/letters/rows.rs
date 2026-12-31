//! The Text tool's settings: the everyday ones in the tool bar, the rest in the drop-down "Text settings". Each stands in one
//! place only. They change the marked letters, or the whole block when none are marked; effects are always the block's.
use super::super::tool_bar;
use super::*;
use crate::gfx::lettering::{Depth, Effects, Fill, GAP, Glow, Ink, MAX_RINGS, MAX_SIZE, Ring, Shadow, styles};
use crate::theme::{self, kit, size};
use crate::ui::gradient;
use eframe::egui::{Rect, Sense, Ui, pos2, vec2};
use std::ops::RangeInclusive;

/// The settings' name in the dock tree (`docks::PANELS`).
pub(in super::super) const TEXT: &str = "text";

/// A style's or a shape's preview, in points.
pub(super) const THUMB: egui::Vec2 = vec2(66.0, 46.0);

/// The font's drop-down in the tool bar, in points.
const FONT_W: f32 = 150.0;
const BLACK: Ink = [0, 0, 0, 255];
const WHITE: Ink = [255; 4];

/// A row with a bar for `v`.
pub(super) fn bar(ui: &mut Ui, v: &mut f32, range: RangeInclusive<f32>, unit: &str, name: &str, tip: &str) {
    theme::slider_row(ui, name, tip, false, theme::slider(v, range).suffix(unit));
}

/// A row with a colour.
pub(super) fn colour(ui: &mut Ui, ink: &mut Ink, name: &str, tip: &str) {
    kit::prop_row(ui, name, tip, |ui| crate::ui::colour::button(ui, ink).on_hover_text(tip));
}

/// A tile with a picture of `b`, named `name` in its `group` of tiles: True when it was clicked.
pub(super) fn tile(ui: &mut Ui, previews: &mut previews::Previews, b: &Block, (group, name): (&str, &str), picked: bool) -> egui::Response {
    /// What stands behind a preview: black and white letters both show on it.
    const PLATE: egui::Color32 = egui::Color32::from_rgb(150, 150, 154); // not a role: a neutral ground for any ink
    /// The tile's edge round it.
    const RIM: f32 = 3.0;
    let (r, resp) = kit::hand_drawn_selected(ui, THUMB, Sense::click(), name, picked);
    let scale = ui.ctx().pixels_per_point();
    let plate = r.shrink(RIM);
    let px = (plate.size() * scale).round();
    let t = previews.block(ui.ctx(), &format!("{group}/{name}"), b, (px.x as i32, px.y as i32));
    theme::look::tile(ui.painter(), r, theme::look::State::of(&resp, picked), theme::CONTROL);
    ui.painter().rect_filled(plate, size::GAP_S, PLATE);
    ui.painter().image(t.id(), plate, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
    resp.on_hover_text(name)
}

/// Words for a preview, in the middle of it.
fn sample(ui: &Ui, words: &str, points: f32, look: &Look) -> Block {
    let look = Look { font: look.font.clone(), size: points * ui.ctx().pixels_per_point(), ..Look::default() };
    let mut b = Block::new([0.0; 2], look);
    b.align = Align::Centre;
    b.rewrite(words);
    let l = laid(&b);
    b.at[1] = (-l.size[1] / 2.0).round();
    b
}

/// A switch for an effect that is there or not; `new` is what it starts with.
fn effect<T>(ui: &mut Ui, v: &mut Option<T>, name: &str, tip: &str, new: impl FnOnce() -> T, rows: impl FnOnce(&mut Ui, &mut T)) {
    let mut on = v.is_some();
    if kit::switch(ui, &mut on, name, tip).changed() {
        *v = on.then(new);
    }
    if let Some(v) = v {
        rows(ui, v);
    }
}

fn shadow_rows(ui: &mut Ui, s: &mut Shadow) {
    colour(ui, &mut s.ink, "Colour", "Its colour; less opacity makes it lighter");
    bar(ui, &mut s.at[0], -60.0..=60.0, " %", "Sideways", "How far it is moved to the right, against the letter size");
    bar(ui, &mut s.at[1], -60.0..=60.0, " %", "Down", "How far it is moved down, against the letter size");
    bar(ui, &mut s.blur, 0.0..=60.0, " %", "Blur", "How soft its edge is");
}

impl Paint {
    /// The Text tool's values in the tool bar.
    pub(in super::super) fn text_values(&mut self, ui: &mut Ui) {
        let t = &mut self.text;
        let now = t.look().font.clone();
        if let Some(id) = t.fonts.show(ui, "paint_text_font", &now, Some(FONT_W)) {
            t.restyle(|l| l.font = id.clone());
        }
        let mut size = t.look().size;
        if tool_bar::amount(ui, &mut size, 4.0..=MAX_SIZE / 4.0, "Size", tool_bar::PX, "Size of the letters") {
            t.auto_size = false;
            t.restyle(|l| l.size = size);
        }
        let (mut bold, mut italic) = (t.look().bold, t.look().italic);
        if theme::icon_toggle(ui, &mut bold, "bold", "Bold").changed() {
            t.restyle(|l| l.bold = bold);
        }
        if theme::icon_toggle(ui, &mut italic, "italic", "Italic").changed() {
            t.restyle(|l| l.italic = italic);
        }
        let mut align = t.block.align;
        let ways = [
            (Align::Left, "align_left", "", "Align left"),
            (Align::Centre, "align_center", "", "Centre"),
            (Align::Right, "align_right", "", "Align right"),
            (Align::Justify, "align_justify", "", "Justify: every line as wide as the box"),
        ];
        if theme::segmented_icons(ui, &mut align, &ways) {
            layout_kept(&mut t.block, |b| b.align = align);
        }
    }

    /// The drop-down with everything else.
    pub(in super::super) fn text_drop(&mut self, ui: &mut Ui) {
        if self.tool != Tool::Text {
            theme::empty_note(ui, "text", "Pick the Text tool", "");
            return;
        }
        let t = &mut self.text;
        t.style_rows(ui);
        t.letter_rows(ui);
        t.line_rows(ui);
        t.fill_rows(ui);
        t.outline_rows(ui);
        t.effect_rows(ui);
        t.shape_rows(ui);
        t.bubble_rows(ui);
    }
}

/// Changes how the block is laid out and keeps its middle in place, on whole pixels.
fn layout_kept(b: &mut Block, change: impl FnOnce(&mut Block)) {
    crate::gfx::lettering::layout::in_place(b, change);
    b.at = b.at.map(f32::round);
}

impl Letters {
    fn style_rows(&mut self, ui: &mut Ui) {
        theme::section(ui, "Styles");
        let mine = self.mine.get_or_insert_with(|| super::super::app_file::load(STYLES)).clone();
        let look = self.block.look().clone();
        let (mut pick, mut drop) = (None, None);
        ui.horizontal_wrapped(|ui| {
            let plain = sample(ui, "Aa", 24.0, &look);
            for (n, s) in styles::ready().iter().chain(&mine).enumerate() {
                let mut b = plain.clone();
                s.put(&mut b);
                let own = n.checked_sub(styles::ready().len());
                let resp = tile(ui, &mut self.previews, &b, ("style", &s.name), false);
                if resp.clicked() {
                    pick = Some(s.clone());
                }
                if let Some(own) = own {
                    crate::ui::menu::right_click(&resp, |ui| {
                        if crate::ui::menu::item(ui, "delete", "Delete style").clicked() {
                            self.leaving = Some(own);
                            ui.close();
                        }
                    });
                }
            }
        });
        if let Some(s) = pick {
            s.put(&mut self.block);
        }
        let list = self.mine.get_or_insert_default();
        if let Some(own) = self.leaving {
            let name = list.get(own).map_or(String::new(), |s| s.name.clone());
            let question = format!("Delete the style \"{name}\"? It goes from every canvas's list and does not come back.");
            match crate::ui::dialog::confirm(ui.ctx(), "Delete style", question, "Delete") {
                crate::ui::dialog::Answer::Waiting => {}
                crate::ui::dialog::Answer::Main => {
                    drop = Some(own).filter(|n| *n < list.len());
                    self.leaving = None;
                }
                _ => self.leaving = None,
            }
        }
        let mut changed = drop.is_some();
        if let Some(n) = drop {
            list.remove(n);
        }
        if theme::icon_text_button(ui, "plus", "Keep this style", false, "Adds the look and the effects of this text to the styles")
            .clicked()
        {
            let name = crate::util::text::free_name(1, |n| format!("My style {n}"), |name| list.iter().any(|s| s.name == name));
            list.push(Style::of(&self.block, &name));
            changed = true;
        }
        if changed {
            super::super::app_file::save(STYLES, list, "the text styles");
        }
    }

    fn letter_rows(&mut self, ui: &mut Ui) {
        theme::section(ui, "Letters");
        let was = self.look().clone();
        let mut l = was.clone();
        bar(ui, &mut l.thick, 0.0..=20.0, " %", "Thicken", "Makes the letters heavier than the font draws them");
        bar(ui, &mut l.track, -200.0..=1000.0, " ‰", "Spacing", "Room between letters, in thousandths of their size");
        bar(ui, &mut l.wide, 25.0..=300.0, " %", "Letter width", "Narrower or wider letters");
        bar(ui, &mut l.rise, -100.0..=100.0, " %", "Raise", "Lifts the letters off their line");
        ui.horizontal_wrapped(|ui| {
            kit::switch(ui, &mut l.caps, "Capitals", "Shows the letters as capitals");
            kit::switch(ui, &mut l.underline, "Underline", "A line under the letters");
            kit::switch(ui, &mut l.strike, "Strike", "A line through the letters");
            kit::switch(ui, &mut l.dots, "Dots", "A dot beside each letter, as Japanese stresses words");
        });
        if l != was {
            // Only what was moved here: marked letters may differ in the rest.
            self.restyle(|o| {
                let put = |to: &mut f32, was: f32, now: f32| {
                    if was != now {
                        *to = now;
                    }
                };
                put(&mut o.thick, was.thick, l.thick);
                put(&mut o.track, was.track, l.track);
                put(&mut o.wide, was.wide, l.wide);
                put(&mut o.rise, was.rise, l.rise);
                let flip = |to: &mut bool, was: bool, now: bool| *to = if was == now { *to } else { now };
                flip(&mut o.caps, was.caps, l.caps);
                flip(&mut o.underline, was.underline, l.underline);
                flip(&mut o.strike, was.strike, l.strike);
                flip(&mut o.dots, was.dots, l.dots);
            });
        }
        let marked = self.marked();
        theme::enabled_group(ui, !marked.is_empty(), "Mark letters on the canvas first", |ui| {
            let mut ruby = self
                .block
                .stretches()
                .find(|(r, _)| r.start <= marked.start && marked.start < r.end)
                .map_or(String::new(), |(_, s)| s.ruby.clone());
            let tip = "Small letters over the marked ones that say how they are read (furigana)";
            let changed =
                kit::prop_row(ui, "Reading", tip, |ui| ui.add(kit::TextEdit::singleline(&mut ruby).hint_text("How it is read")).changed());
            if changed {
                self.block.restyle(marked, |s| s.ruby = ruby.clone());
            }
        });
    }

    fn line_rows(&mut self, ui: &mut Ui) {
        theme::section(ui, "Lines");
        let b = &mut self.block;
        bar(ui, &mut b.gap, GAP, " %", "Line spacing", "Space between lines");
        let mut column = b.column;
        let ways = [
            (false, "rows", "Rows", "From left to right, or right to left for Arabic and Hebrew"),
            (true, "columns", "Columns", "From top to bottom, the first column on the right, as Japanese is set"),
        ];
        kit::prop_row(ui, "Direction", "Which way the lines run", |ui| {
            if theme::segmented_icons(ui, &mut column, &ways) {
                layout_kept(b, |b| b.column = column);
            }
        });
        let mut wraps = match b.fit {
            Fit::Free => 0,
            Fit::Width(_) => 1,
            Fit::Bubble => 2,
        };
        let ways = [
            (0, "", "Off", "Lines end where you press Enter"),
            (1, "", "Width", "Lines end at the box's side: drag the round handle on it"),
            (2, "", "Round", "Lines end where they fill a bubble best: short, long, short"),
        ];
        kit::prop_row(ui, "Wrap", "Where lines end by themselves", |ui| {
            if theme::segmented_icons(ui, &mut wraps, &ways) {
                let now = laid(b).size[usize::from(b.column)];
                layout_kept(b, |b| {
                    b.fit = match wraps {
                        1 => Fit::Width(now.max(b.size() * 4.0)),
                        2 => Fit::Bubble,
                        _ => Fit::Free,
                    }
                });
            }
        });
    }

    fn fill_rows(&mut self, ui: &mut Ui) {
        theme::section(ui, "Fill");
        let fill = &mut self.block.effects.fill;
        let mut kind = match fill {
            Fill::Ink => 0,
            Fill::Gradient { .. } => 1,
            Fill::Dots { .. } => 2,
            Fill::Hollow => 3,
        };
        let ways = [
            (0, "", "Colour", "The letters' own colour: pick the main colour to change it"),
            (1, "", "Gradient", "A gradient over the whole text"),
            (2, "", "Dots", "Comic dots over the letters' colour, growing downwards"),
            (3, "", "None", "Empty letters: only the outline and effects show"),
        ];
        if theme::segmented_icons(ui, &mut kind, &ways) {
            let stop = |at, col| gradient::Stop { at, col };
            *fill = match kind {
                1 => Fill::Gradient { stops: vec![stop(0.0, [255, 226, 92, 255]), stop(1.0, [236, 72, 56, 255])], angle: 90.0 },
                2 => Fill::Dots { ink: [255, 214, 10, 255], cell: 8.0 },
                3 => Fill::Hollow,
                _ => Fill::Ink,
            };
            if kind == 3 && self.block.effects.rings.is_empty() {
                self.block.effects.rings.push(Ring { ink: BLACK, width: 3.0 });
            }
        }
        match &mut self.block.effects.fill {
            Fill::Gradient { stops, angle } => {
                let view = gradient::Editor { stops, preview: None, min: 2, ordered: false };
                if let Some(edit) = gradient::editor(ui, egui::Id::unique("paint_text_stops"), &view) {
                    gradient::apply(stops, edit);
                }
                gradient::preset_row(ui, stops, false);
                bar(ui, angle, 0.0..=360.0, "°", "Angle", "Which way the gradient runs");
            }
            Fill::Dots { ink, cell } => {
                colour(ui, ink, "Dots", "The dots' colour");
                bar(ui, cell, 2.0..=40.0, " %", "Dot size", "How big the dots are, against the letter size");
            }
            Fill::Ink | Fill::Hollow => {}
        }
    }

    fn outline_rows(&mut self, ui: &mut Ui) {
        theme::section(ui, "Outlines");
        let rings = &mut self.block.effects.rings;
        let mut drop = None;
        for (n, r) in rings.iter_mut().enumerate() {
            let name = format!("Outline {}", n + 1);
            let tip = if n == 0 { "Around the letters" } else { "Around the outline before it" };
            kit::prop_row(ui, &name, tip, |ui| {
                crate::ui::colour::button(ui, &mut r.ink).on_hover_text("The outline's colour");
                let wide = ui.available_width() - size::ICON_BUTTON - size::GAP_M;
                ui.allocate_ui(vec2(wide.max(size::NUMBER_W), size::CONTROL), |ui| {
                    ui.add(theme::slider(&mut r.width, 0.5..=40.0).suffix(" %").named(&name))
                        .on_hover_text("How thick it is, against the letter size");
                });
                if theme::icon_btn(ui, "delete", "Remove this outline").clicked() {
                    drop = Some(n);
                }
            });
        }
        if let Some(n) = drop {
            rings.remove(n);
        }
        if rings.len() < MAX_RINGS
            && theme::icon_text_button(ui, "plus", "Add outline", false, "One more outline around the letters").clicked()
        {
            // White and black in turn show on any picture.
            let ink = if rings.last().is_some_and(|r| r.ink == BLACK) { WHITE } else { BLACK };
            rings.push(Ring { ink, width: 5.0 });
        }
    }

    fn effect_rows(&mut self, ui: &mut Ui) {
        theme::section(ui, "Effects");
        let Effects { shadow, glow, depth, shade, shake, rough, seed, .. } = &mut self.block.effects;
        effect(
            ui,
            shadow,
            "Shadow",
            "A copy of the letters behind them",
            || Shadow { ink: [0, 0, 0, 160], at: [6.0, 6.0], blur: 6.0 },
            shadow_rows,
        );
        effect(
            ui,
            glow,
            "Glow",
            "Light around the letters",
            || Glow { ink: [255, 190, 60, 230], size: 25.0 },
            |ui, g| {
                colour(ui, &mut g.ink, "Colour", "The light's colour");
                bar(ui, &mut g.size, 1.0..=100.0, " %", "Size", "How far it reaches, against the letter size");
            },
        );
        effect(
            ui,
            depth,
            "3D depth",
            "Makes the letters solid blocks",
            || Depth { ink: BLACK, angle: 45.0, length: 14.0 },
            |ui, d| {
                colour(ui, &mut d.ink, "Colour", "The colour of the sides");
                bar(ui, &mut d.length, 0.0..=100.0, " %", "Length", "How deep the blocks are, against the letter size");
                bar(ui, &mut d.angle, 0.0..=360.0, "°", "Angle", "Which way the sides show");
            },
        );
        effect(
            ui,
            shade,
            "Inner shade",
            "A shade or a shine inside the letters",
            || Shadow { ink: [0, 0, 0, 130], at: [2.0, 3.0], blur: 3.0 },
            shadow_rows,
        );
        bar(ui, shake, 0.0..=100.0, " %", "Shake", "Throws each letter about, for shouts and fear");
        bar(ui, rough, 0.0..=100.0, " %", "Rough edge", "Tears the letters' edges");
        if (*shake > 0.0 || *rough > 0.0)
            && theme::icon_text_button(ui, "dice", "Shuffle", false, "Throws and tears the letters another way").clicked()
        {
            *seed = seed.wrapping_add(1);
        }
    }

    fn shape_rows(&mut self, ui: &mut Ui) {
        const WARPS: [(Warp, &str); 9] = [
            (Warp::None, "Straight"),
            (Warp::Arc, "Arc"),
            (Warp::Arch, "Arch"),
            (Warp::Sag, "Sag"),
            (Warp::Bulge, "Bulge"),
            (Warp::Wave, "Wave"),
            (Warp::Rise, "Rise"),
            (Warp::Taper, "Taper"),
            (Warp::Curve, "Along a curve"),
        ];
        theme::section(ui, "Shape");
        let look = self.block.look().clone();
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            for (warp, name) in WARPS {
                let mut b = sample(ui, "Shape", 14.0, &look);
                (b.warp, b.bend) = (warp, 60.0);
                if warp == Warp::Curve {
                    b.curve = curve_under(&b);
                }
                if tile(ui, &mut self.previews, &b, ("warp", name), self.block.warp == warp).clicked() {
                    pick = Some(warp);
                }
            }
        });
        let b = &mut self.block;
        if let Some(warp) = pick.filter(|w| *w != b.warp) {
            b.warp = warp;
            if warp == Warp::Curve {
                b.curve = curve_under(b);
            } else if b.bend == 0.0 {
                b.bend = 40.0;
            }
        }
        let why = if b.warp == Warp::Curve { "Drag the four round handles on the canvas" } else { "Pick a shape first" };
        theme::enabled_group(ui, !matches!(b.warp, Warp::None | Warp::Curve), why, |ui| {
            bar(ui, &mut b.bend, -100.0..=100.0, " %", "Bend", "How far the text bends, and which way");
        });
    }
}

/// A gentle hill as long as the block's words, on their first line.
fn curve_under(b: &Block) -> [Pt; 4] {
    let l = laid(b);
    let (w, x) = (l.size[0].max(b.size() * 4.0), -crate::gfx::lettering::layout::hold(b)[0]);
    let base = l.lines.first().map_or(b.size(), |l| l.base);
    [(0.0, 0.0), (0.3, -0.25), (0.7, -0.25), (1.0, 0.0)].map(|(u, v)| [(x + u) * w, base + v * w])
}
