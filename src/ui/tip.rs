//! The one tooltip: when it opens and what it looks like. Text-only tips stay egui's `on_hover_text`.
use crate::theme::{self, TEXT, TEXT_SECONDARY, size};
use eframe::egui::{
    self, Color32, FontId, RichText, Sense,
    text::{LayoutJob, TextFormat},
    vec2,
};

/// A tooltip that opens after the usual delay over one control, even while the pointer keeps moving a little.
/// egui's own tooltips now do the same for a pen (`ui::pointer::steady_hover` hides its shiver from egui), so this only
/// adds what egui's do not: no tip over a control whose menu is open or while a button is down (QA-0155), and none
/// after the control was pressed until the pointer has left it, so no tip covers what the press just opened.
pub fn steady(resp: egui::Response, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    steady_at(resp, egui::RectAlign::BOTTOM_START, add)
}

/// `steady` on a chosen side of its control, where below would cover the thing it belongs to (a tab's panel,
/// the next row of a menu).
pub fn steady_at(resp: egui::Response, side: egui::RectAlign, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let key = resp.id.with("steady_tip");
    let used = key.with("used");
    let ctx = resp.ctx.clone();
    if !resp.contains_pointer() {
        ctx.data_mut(|d| d.remove::<bool>(used));
    } else if ctx.input(|i| i.pointer.any_down()) || resp.clicked() || resp.secondary_clicked() {
        ctx.data_mut(|d| d.insert_temp(used, true));
    }
    // A control whose own menu is open shows no tip: it would sit over the menu or push it off screen (QA-0155).
    let menu_open = crate::ui::menu::open_on(&resp);
    let pressed = ctx.input(|i| i.pointer.any_down()) || ctx.data(|d| d.get_temp::<bool>(used)).unwrap_or(false);
    if !resp.hovered() || menu_open || pressed {
        ctx.data_mut(|d| d.remove::<f64>(key));
        return resp;
    }
    let now = ctx.input(|i| i.time);
    let start = ctx.data_mut(|d| *d.get_temp_mut_or(key, now));
    let wait = f64::from(ctx.global_style().interaction.tooltip_delay) - (now - start);
    if wait > 0.0 {
        ctx.request_repaint_after_secs(wait as f32);
    } else {
        let mut tip = egui::Tooltip::for_widget(&resp);
        tip.popup = tip.popup.align(side);
        tip.show(add);
    }
    resp
}

/// A tool button's tip: the name with its keys as caps, then what it does. Every button that picks a tool, a brush or
/// an action (tool column, pinned brushes, Quick access) shows this one tip.
pub fn card(ui: &mut egui::Ui, name: &str, keys: &str, hint: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(name).strong().color(theme::TEXT));
        let w = theme::keycaps_width(ui.painter(), keys);
        let (r, _) = ui.allocate_exact_size(vec2(w, size::CONTROL), Sense::hover());
        theme::keycaps(ui.painter(), r.right_center(), keys, theme::TEXT_MUTED);
    });
    if !hint.is_empty() {
        ui.label(egui::RichText::new(hint).small().color(theme::TEXT_SECONDARY));
    }
}

/// Words that go with the pointer for as long as something is dragged: why it cannot go there.
pub fn with_pointer(ui: &egui::Ui, id: egui::Id, text: &str) {
    egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id, egui::PopupAnchor::Pointer).show(|ui| ui.label(text));
}

/// Words left where something was just refused: `at` the drop, for as long as a status message stays. `why` is None once
/// there is nothing to say. False once they are gone, so the caller can let go of them.
pub fn left_at(ui: &egui::Ui, id: &str, at: egui::Pos2, why: Option<&str>) -> bool {
    // Asked with "" too, which starts the time again for the next refusal, also one in the same words.
    let shown = theme::message_fresh(ui, id, why.unwrap_or_default());
    if let Some(why) = why.filter(|_| shown) {
        let id = egui::Id::unique(("kiln_left_tip", id));
        egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id, egui::PopupAnchor::Position(at)).show(|ui| ui.label(why));
    }
    shown
}

/// A title and a plain sentence, on egui's own timing. Use it on everything that is not obvious.
pub fn titled(resp: egui::Response, title: &str, body: &str) -> egui::Response {
    resp.on_hover_ui(|ui| {
        ui.set_max_width(320.0);
        ui.label(RichText::new(title).font(FontId::new(theme::text::BODY, theme::semibold())).color(TEXT));
        if !body.is_empty() {
            ui.label(RichText::new(body).size(theme::text::BODY).color(TEXT_SECONDARY));
        }
    })
}

/// What the code editor shows over a word.
#[derive(Clone, Debug, PartialEq)]
pub enum Tip {
    /// The marks that `code` reads.
    Plain(String),
    /// Written by the language's own help, each piece in the colour the code has.
    Blocks(Vec<Block>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub kind: BlockKind,
    /// Pieces of the text; one without a colour gets that of the kind.
    pub parts: Vec<(String, Option<Color32>)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BlockKind {
    Code,
    Text,
    Error,
    Warning,
    Hint,
}

impl Tip {
    pub fn mistake(message: String, warn: bool) -> Tip {
        let kind = if warn { BlockKind::Warning } else { BlockKind::Error };
        Tip::Blocks(vec![Block { kind, parts: vec![(message, None)] }])
    }

    pub fn show(&self, ui: &mut egui::Ui) {
        match self {
            Tip::Plain(text) => code(ui, text),
            Tip::Blocks(blocks) => {
                for block in blocks {
                    block.show(ui);
                }
            }
        }
    }
}

impl Block {
    fn show(&self, ui: &mut egui::Ui) {
        let (mark, ink) = match self.kind {
            BlockKind::Error => (Some(("error", theme::DANGER)), TEXT),
            BlockKind::Warning => (Some(("warning", theme::WARNING)), TEXT),
            BlockKind::Hint => (None, theme::TEXT_MUTED),
            BlockKind::Code | BlockKind::Text => (None, TEXT),
        };
        let font = match self.kind {
            BlockKind::Code => FontId::monospace(theme::text::BODY),
            BlockKind::Hint => FontId::proportional(theme::text::SMALL),
            _ => FontId::proportional(theme::text::BODY),
        };
        let mut job = LayoutJob::default();
        for (text, colour) in &self.parts {
            job.append(text, 0.0, TextFormat { font_id: font.clone(), color: colour.unwrap_or(ink), ..Default::default() });
        }
        ui.horizontal_top(|ui| {
            if let Some((icon, colour)) = mark {
                theme::icon_mark(ui, icon, colour);
            }
            job.wrap.max_width = ui.available_width();
            ui.label(job);
        });
    }
}

/// A plain tip. A first part, then lines after "\n\u{1}\n" (summary, hint); a leading "\u{2}" means the first part is prose, not code.
pub fn code(ui: &mut egui::Ui, text: &str) {
    let mut parts = text.split("\n\u{1}\n");
    let first = parts.next().unwrap_or("");
    if let Some(prose) = first.strip_prefix('\u{2}') {
        ui.label(egui::RichText::new(prose).size(crate::theme::text::BODY));
    } else {
        ui.label(egui::RichText::new(first).monospace().size(crate::theme::text::BODY));
    }
    for (i, extra) in parts.enumerate() {
        ui.label(egui::RichText::new(extra).size(if i == 0 { 12.0 } else { 11.0 }).color(if i == 0 {
            crate::theme::TEXT
        } else {
            crate::theme::TEXT_MUTED
        }));
    }
}
