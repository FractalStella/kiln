use super::highlight::{CODE_THEME, highlight_as};
use super::text::{char_idx, line_col};
use super::view::{self, Gutter};
use crate::ember::{Diag, Style};
use eframe::egui::{
    self, FontId, Rect,
    text::{CCursor, CCursorRange},
    vec2,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    Plain,
    Gd,
    Kn,
    Cs,
    CLike,
    Script,
}

pub fn lang_of(path: &Path) -> Lang {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "gd" => Lang::Gd,
        "kn" => Lang::Kn,
        "cs" | "csx" => Lang::Cs,
        "rs" | "c" | "h" | "cpp" | "hpp" | "cc" | "cxx" | "hh" | "java" | "js" | "mjs" | "jsx" | "ts" | "tsx" | "go" | "gdshader" | "gdshaderinc" | "shader" | "glsl" | "hlsl"
        | "json" | "kt" | "swift" | "zig" => Lang::CLike,
        "py" | "rb" | "sh" | "bash" | "toml" | "yaml" | "yml" | "cfg" | "ini" => Lang::Script,
        _ => Lang::Plain,
    }
}

impl Lang {
    pub fn style(self, text: &str) -> Style {
        match self {
            Lang::Gd | Lang::Plain | Lang::Script => Style::Gd,
            Lang::Kn => crate::ember::detect(text),
            Lang::Cs | Lang::CLike => Style::Cs,
        }
    }
    pub fn is_code(self) -> bool {
        self != Lang::Plain
    }
}

#[derive(Clone, Default)]
pub struct CodeDoc {
    pub path: PathBuf,
    pub text: String,
    pub saved: String,
    pub cursor: usize,
    pub diags: Vec<Diag>,
    pub folds: BTreeSet<usize>,
    pub marks: BTreeSet<usize>,
    pub breakpoints: BTreeSet<u32>,
    pub special: BTreeSet<u32>,
    pub git: std::collections::BTreeMap<u32, u8>,
    pub notes: std::collections::BTreeMap<u32, (String, egui::Color32)>,
    pub goto: Option<(usize, usize)>,
    pub select: Option<(usize, usize)>,
}

impl CodeDoc {
    pub fn new(path: PathBuf, text: String) -> CodeDoc {
        CodeDoc { path, saved: text.clone(), text, ..Default::default() }
    }
    pub fn dirty(&self) -> bool {
        self.text != self.saved
    }
    pub fn lang(&self) -> Lang {
        lang_of(&self.path)
    }
    pub fn id(&self) -> egui::Id {
        egui::Id::new(("code_view", &self.path))
    }
}

#[derive(Clone)]
pub struct ViewPrefs {
    pub font_size: f32,
    pub tab_size: u8,
    pub line_numbers: bool,
    pub auto_indent: bool,
    pub wrap: bool,
    pub theme: u8,
}

impl Default for ViewPrefs {
    fn default() -> Self {
        ViewPrefs { font_size: 13.5, tab_size: 4, line_numbers: true, auto_indent: true, wrap: false, theme: 0 }
    }
}

#[derive(Default)]
pub struct ViewOut {
    pub changed: bool,
    pub definition: Option<usize>,
    pub hover: Option<usize>,
    pub breakpoint_toggled: Option<u32>,
    pub rect: Option<Rect>,
    pub caret: Option<egui::Pos2>,
    pub gutter_menu: Option<u32>,
    pub response: Option<egui::Response>,
}

pub fn code_view(ui: &mut egui::Ui, doc: &mut CodeDoc, prefs: &ViewPrefs, exec: Option<u32>, tips: &[String]) -> ViewOut {
    let mut res = ViewOut::default();
    let ctx = ui.ctx().clone();
    let lang = doc.lang();
    let code = lang.is_code();
    let style = lang.style(&doc.text);
    let id = doc.id();
    let focused = ctx.memory(|m| m.has_focus(id));
    CODE_THEME.store(prefs.theme, std::sync::atomic::Ordering::Relaxed);
    let before = doc.text.clone();
    if focused {
        let opts = super::keys::LineKeys { style, code, tab_size: prefs.tab_size, auto_indent: prefs.auto_indent };
        super::keys::line_keys(&ctx, id, &mut doc.text, &mut doc.cursor, &opts);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F9)) {
            let (l, _) = line_col(&doc.text, doc.cursor);
            res.breakpoint_toggled = Some(l as u32);
        }
    }
    let folds = doc.folds.clone();
    let hidden: BTreeSet<usize> = if folds.is_empty() { BTreeSet::new() } else { super::fold::hidden_lines(&doc.text, &folds) };
    let font = FontId::monospace(prefs.font_size);
    let real_cs = lang == Lang::Cs;
    let folded = folds.clone();
    let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
        let mut job = highlight_as(buf.as_str(), style, !code, font.clone(), real_cs);
        if !folded.is_empty() {
            super::fold::hide_lines(&mut job, &super::fold::hidden_lines(buf.as_str(), &folded));
        }
        job.wrap.max_width = wrap;
        ui.ctx().fonts_mut(|fo| fo.layout_job(job))
    };
    let avail = ui.available_size_before_wrap();
    let mut fold_click: Option<u32> = None;
    egui::ScrollArea::new([!prefs.wrap, true]).id_salt(("code_view_scroll", &doc.path)).auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            let gx = ui.cursor().left();
            ui.add_space(view::GUTTER_W);
            let mut te = egui::TextEdit::multiline(&mut doc.text)
                .id(id)
                .font(egui::TextStyle::Monospace)
                .layouter(&mut layouter)
                .desired_width(if prefs.wrap { ui.available_width() } else { f32::INFINITY })
                .desired_rows(((avail.y - 20.0) / 17.0).max(8.0) as usize)
                .lock_focus(true)
                .frame(egui::Frame::NONE);
            if let Some((a, b)) = doc.select.take() {
                let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
                st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
                st.store(&ctx, id);
                ctx.memory_mut(|m| m.request_focus(id));
                te = te.id(id);
            }
            let out = te.show(ui);
            res.rect = Some(out.response.rect);
            res.response = Some(out.response.response.clone());
            let top = out.galley_pos;
            let galley = out.galley.clone();
            if let Some(moved) = super::drag::drag_text(&ctx, id, &out.response, &galley, top, &mut doc.text, out.cursor_range) {
                doc.cursor = moved;
            } else if let Some(r) = out.cursor_range {
                doc.cursor = r.primary.index.0;
            }
            if let Some((l, c)) = doc.goto.take() {
                let idx = char_idx(&doc.text, l, c);
                let rc = galley.pos_from_cursor(CCursor::new(idx));
                let target = Rect::from_min_size(top + rc.min.to_vec2(), vec2(10.0, 24.0));
                ui.scroll_to_rect(target.expand2(vec2(0.0, 60.0)), Some(egui::Align::Center));
                let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
                st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(idx))));
                st.store(&ctx, id);
                ctx.memory_mut(|m| m.request_focus(id));
                doc.cursor = idx;
            }
            let caret_at = galley.pos_from_cursor(CCursor::new(doc.cursor));
            res.caret = Some(top + caret_at.left_bottom().to_vec2());
            let gutter = view::gutter_rect(gx, out.response.rect);
            let (cur_line, _) = line_col(&doc.text, doc.cursor);
            let source_lines: Vec<&str> = doc.text.split('\n').collect();
            let bp_of = |line: u32| doc.breakpoints.contains(&line).then(|| doc.special.contains(&line));
            let rail = Gutter {
                hidden: &hidden,
                marks: &doc.marks,
                folds: &folds,
                foldable: code,
                source_lines: &source_lines,
                cur_line,
                focused,
                line_numbers: prefs.line_numbers,
                exec,
                diags: &doc.diags,
                breakpoint: &bp_of,
                git: &doc.git,
            };
            view::paint_gutter(ui, &galley, top, gx, gutter, &rail);
            let hit = view::gutter_hit(ui, id.with("gutter"), &galley, top, gx, gutter, &hidden, &source_lines);
            fold_click = hit.fold;
            res.gutter_menu = hit.rclick;
            if hit.click.is_some() {
                res.breakpoint_toggled = hit.click;
            }
            let painter = ui.painter();
            view::paint_diags(painter, &galley, top, &doc.text, &doc.diags, &hidden);
            for (line, (note, ink)) in &doc.notes {
                if hidden.contains(&(*line as usize)) || doc.diags.iter().any(|d| d.line == *line) {
                    continue;
                }
                let end = char_idx(&doc.text, *line as usize, usize::MAX);
                let at = galley.pos_from_cursor(CCursor::new(end));
                let x = top.x + at.max.x + 24.0;
                let y = top.y + (at.min.y + at.max.y) * 0.5;
                painter.text(egui::pos2(x, y), egui::Align2::LEFT_CENTER, note, FontId::proportional(12.0), *ink);
            }
            if focused && code {
                if let Some(pair) = super::brackets::matching(&doc.text, style, doc.cursor) {
                    view::paint_brackets(painter, &galley, top, pair);
                }
            }
            if out.response.hovered() {
                if let Some(pp) = ui.input(|i| i.pointer.hover_pos()) {
                    let idx = galley.cursor_from_pos(pp - top).index.0;
                    res.hover = Some(idx);
                    if code && ui.input(|i| i.modifiers.command && i.pointer.primary_clicked()) {
                        res.definition = Some(idx);
                    }
                    let (hl, hc) = line_col(&doc.text, idx);
                    let mut tip: Vec<String> = doc
                        .diags
                        .iter()
                        .filter(|d| d.line as usize == hl && (d.col as usize) <= hc && hc <= d.end.max(d.col + 1) as usize)
                        .map(|d| d.display())
                        .collect();
                    tip.extend(tips.iter().cloned());
                    if !tip.is_empty() {
                        egui::Tooltip::always_open(ctx.clone(), ui.layer_id(), id.with("tip"), egui::PopupAnchor::Pointer).show(|ui| {
                            ui.set_max_width(420.0);
                            for t in &tip {
                                ui.label(egui::RichText::new(t).monospace().size(12.0));
                            }
                        });
                    }
                }
            }
        });
    });
    if let Some(l) = fold_click {
        let l = l as usize;
        if !doc.folds.remove(&l) {
            doc.folds.insert(l);
        }
    }
    if let Some(l) = res.breakpoint_toggled {
        if !doc.breakpoints.remove(&l) {
            doc.breakpoints.insert(l);
        }
    }
    if doc.text != before {
        res.changed = true;
        super::fold::shift_marks(&before, &doc.text, &mut doc.marks);
    }
    res
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/code/widget_tests.rs"]
mod tests;
