use super::highlight::{CODE_THEME, highlight_as};
use super::text::{char_idx, line_col};
use super::view::{self, Gutter};
use crate::gdscript::Diag;
use crate::lang::dot_ember;
use crate::ui::tip::Tip;
use eframe::egui::{
    self, FontId, Rect,
    text::{CCursor, CCursorRange},
    vec2,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// How a language is written: comments with `#` and blocks by indentation, or comments with `//` and blocks in braces.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Indented,
    Braces,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    Plain,
    Gd,
    Ember,
    Cs,
    CLike,
    Script,
}

pub fn lang_of(path: &Path) -> Lang {
    if super::syntax::syntax_for(path).is_some()
        && !matches!(path.extension().and_then(|e| e.to_str()).unwrap_or(""), "cs" | "csx" | "gd" | dot_ember::EXT)
    {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        return match ext.as_str() {
            "rs" | "c" | "h" | "cpp" | "hpp" | "cc" | "cxx" | "hh" | "java" | "js" | "mjs" | "jsx" | "ts" | "tsx" | "go" | "kt"
            | "json" | "css" | "scss" => Lang::CLike,
            _ => Lang::Script,
        };
    }
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "gd" => Lang::Gd,
        dot_ember::EXT => Lang::Ember,
        "cs" | "csx" => Lang::Cs,
        "rs" | "c" | "h" | "cpp" | "hpp" | "cc" | "cxx" | "hh" | "java" | "js" | "mjs" | "jsx" | "ts" | "tsx" | "go" | "gdshader"
        | "gdshaderinc" | "shader" | "glsl" | "hlsl" | "json" | "kt" | "swift" | "zig" => Lang::CLike,
        "py" | "rb" | "sh" | "bash" | "toml" | "yaml" | "yml" | "cfg" | "ini" => Lang::Script,
        _ => Lang::Plain,
    }
}

impl Lang {
    pub fn style(self) -> Style {
        match self {
            Lang::Gd | Lang::Plain | Lang::Script => Style::Indented,
            Lang::Cs | Lang::CLike | Lang::Ember => Style::Braces,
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
    pub carets: Vec<usize>,
    pub tokens: Vec<(usize, usize, egui::Color32)>,
    pub tokens_hash: u64,
    pub git: std::collections::BTreeMap<u32, u8>,
    pub notes: std::collections::BTreeMap<u32, (String, egui::Color32)>,
    pub goto: Option<(usize, usize)>,
    pub select: Option<(usize, usize)>,
    pub edit_id: Option<egui::Id>,
    pub lang_override: Option<Lang>,
    pub spelling: Vec<(usize, usize)>,
    pub found: Vec<(usize, usize)>,
}

impl CodeDoc {
    pub fn new(path: PathBuf, text: String) -> CodeDoc {
        CodeDoc { path, saved: text.clone(), text, ..Default::default() }
    }
    pub fn dirty(&self) -> bool {
        self.text != self.saved
    }
    pub fn lang(&self) -> Lang {
        self.lang_override.unwrap_or_else(|| lang_of(&self.path))
    }
    pub fn id(&self) -> egui::Id {
        self.edit_id.unwrap_or_else(|| egui::Id::unique(("code_view", &self.path)))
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
    pub minimap: bool,
    pub guides: bool,
    pub whitespace: bool,
    /// Mistakes are also written beside their line, not only in the tooltip.
    pub messages: bool,
}

impl Default for ViewPrefs {
    fn default() -> Self {
        ViewPrefs {
            font_size: 13.5,
            tab_size: 4,
            line_numbers: true,
            auto_indent: true,
            wrap: false,
            theme: 0,
            minimap: true,
            guides: true,
            whitespace: false,
            messages: true,
        }
    }
}

pub const MAP_W: f32 = 72.0;

fn paint_guides(painter: &egui::Painter, galley: &std::sync::Arc<egui::Galley>, top: egui::Pos2, hidden: &BTreeSet<usize>, tab: usize) {
    let clip = painter.clip_rect();
    let mut line = 0usize;
    let mut start = true;
    let mut last_levels = 0usize;
    for row in &galley.rows {
        let y0 = top.y + row.pos.y;
        let y1 = y0 + row.height();
        if start && !hidden.contains(&line) && y1 >= clip.top() && y0 <= clip.bottom() {
            let glyphs = &row.row.glyphs;
            let lead: Vec<&egui::epaint::text::Glyph> = glyphs.iter().take_while(|g| g.chr == ' ' || g.chr == '\t').collect();
            let blank = lead.len() == glyphs.len();
            let cols: usize = lead.iter().map(|g| if g.chr == '\t' { tab } else { 1 }).sum();
            let levels = if blank { last_levels } else { cols / tab.max(1) };
            if !blank {
                last_levels = levels;
            }
            let unit = glyphs
                .iter()
                .find(|g| g.chr == ' ')
                .map(|g| g.advance_width)
                .or_else(|| glyphs.first().map(|g| g.advance_width))
                .unwrap_or(7.0);
            for k in 1..levels {
                let x = top.x + row.pos.x + unit * (k * tab) as f32;
                painter
                    .line_segment([egui::pos2(x, y0), egui::pos2(x, y1)], egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 14)));
            }
        }
        if row.ends_with_newline {
            line += 1;
            start = true;
        } else {
            start = false;
        }
    }
}

fn paint_whitespace(painter: &egui::Painter, galley: &std::sync::Arc<egui::Galley>, top: egui::Pos2) {
    let clip = painter.clip_rect();
    let ink = crate::theme::a(crate::theme::TEXT, 40);
    for row in &galley.rows {
        let y0 = top.y + row.pos.y;
        if y0 + row.height() < clip.top() || y0 > clip.bottom() {
            continue;
        }
        let mid = y0 + row.height() * 0.5;
        for g in &row.row.glyphs {
            let x = top.x + row.pos.x + g.pos.x;
            if g.chr == ' ' {
                painter.circle_filled(egui::pos2(x + g.advance_width * 0.5, mid), 1.0, ink);
            } else if g.chr == '\t' {
                painter.line_segment([egui::pos2(x + 2.0, mid), egui::pos2(x + g.advance_width - 2.0, mid)], egui::Stroke::new(1.0, ink));
            }
        }
    }
}

fn paint_minimap(ui: &mut egui::Ui, doc: &CodeDoc, id: egui::Id, height: f32, offset: f32, content: f32, view: f32) -> Option<f32> {
    let (rect, resp) = ui.allocate_exact_size(vec2(MAP_W, height), egui::Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, crate::theme::a(crate::theme::SHADOW, 40));
    let lines: Vec<&str> = doc.text.split('\n').collect();
    let n = lines.len().max(1);
    let line_h = (rect.height() / n as f32).min(2.0);
    let step = ((n as f32 * line_h / rect.height()).ceil() as usize).max(1);
    for (i, l) in lines.iter().enumerate().step_by(step) {
        let y = rect.top() + i as f32 * line_h;
        let lead = l.chars().take_while(|c| c.is_whitespace()).count() as f32;
        let len = l.trim_end().chars().count() as f32;
        if len > lead {
            let ink = if doc.diags.iter().any(|d| d.line as usize == i && !d.warn && !d.faded) {
                crate::theme::DANGER
            } else if doc.diags.iter().any(|d| d.line as usize == i && !d.faded) {
                crate::theme::WARNING
            } else {
                crate::theme::a(crate::theme::TEXT, 46)
            };
            let x0 = rect.left() + 4.0 + lead * 0.6;
            let x1 = (rect.left() + 4.0 + len * 0.6).min(rect.right() - 2.0);
            painter.rect_filled(Rect::from_min_max(egui::pos2(x0, y), egui::pos2(x1.max(x0 + 1.0), y + line_h.max(1.0))), 0.0, ink);
        }
    }
    let lang = doc.lang();
    if lang.is_code() {
        for mark in super::outline::minimap_marks(ui, &doc.path, &doc.text, lang).iter() {
            let y = rect.top() + mark.line as f32 * line_h;
            if y > rect.bottom() {
                continue;
            }
            let len = (mark.name.chars().count() as f32 * 2.4).clamp(10.0, MAP_W - 6.0);
            painter.rect_filled(
                Rect::from_min_size(egui::pos2(rect.left() + 3.0, y), vec2(len, line_h.max(2.0))),
                0.0,
                mark.color.gamma_multiply(0.85),
            );
        }
    }
    let total = n as f32 * line_h;
    if content > 0.0 {
        let a = rect.top() + offset / content * total;
        let h = (view / content * total).max(6.0);
        painter.rect_filled(Rect::from_min_size(egui::pos2(rect.left(), a), vec2(MAP_W, h)), 2.0, crate::theme::a(crate::theme::TEXT, 18));
    }
    let _ = id;
    if (resp.clicked() || resp.dragged()) && content > 0.0 {
        let p = resp.interact_pointer_pos()?;
        let frac = ((p.y - rect.top()) / total.max(1.0)).clamp(0.0, 1.0);
        return Some((frac * content - view * 0.5).max(0.0));
    }
    None
}

/// What a host module wraps around the one shared editor: its own key shortcuts, side panels and so on. Code and Forge both draw the editor through `code_view`.
pub trait Surround {
    /// Called while the editor has focus, before the shared line keys. True when the host used the key.
    fn keys(&mut self, _ctx: &egui::Context, _doc: &mut CodeDoc) -> bool {
        false
    }
    fn left_width(&self) -> f32 {
        0.0
    }
    fn left(&mut self, _ui: &mut egui::Ui, _doc: &CodeDoc) {}
    fn right_width(&self) -> f32 {
        0.0
    }
    fn right(&mut self, _ui: &mut egui::Ui, _doc: &CodeDoc) {}
}

pub struct Plain;
impl Surround for Plain {}

#[derive(Default)]
pub struct ViewOut {
    pub pointer_index: Option<usize>,
    pub caret_top: Option<egui::Pos2>,
    pub changed: bool,
    pub definition: Option<usize>,
    pub hover: Option<usize>,
    pub breakpoint_toggled: Option<u32>,
    pub rect: Option<Rect>,
    pub caret: Option<egui::Pos2>,
    pub gutter_menu: Option<u32>,
    pub response: Option<egui::Response>,
}

pub fn code_view(
    ui: &mut egui::Ui,
    doc: &mut CodeDoc,
    prefs: &ViewPrefs,
    exec: Option<u32>,
    tips: &[Tip],
    host: &mut dyn Surround,
) -> ViewOut {
    let mut res = ViewOut::default();
    let mut first_line = 0;
    crate::wallpaper::solid(ui, ui.available_rect_before_wrap(), crate::wallpaper::Solid::Code);
    let ctx = ui.ctx().clone();
    let lang = doc.lang();
    let code = lang.is_code();
    let style = lang.style();
    let id = doc.id();
    let focused = ctx.memory(|m| m.has_focus(id));
    CODE_THEME.store(prefs.theme, std::sync::atomic::Ordering::Relaxed);
    let before = doc.text.clone();
    let before_cursor = doc.cursor;
    if focused && code {
        super::carets::caret_keys(&ctx, id, &mut doc.text, &mut doc.cursor, &mut doc.carets);
    }
    if focused {
        let used = host.keys(&ctx, doc);
        let opts = super::keys::LineKeys { style, code, tab_size: prefs.tab_size, auto_indent: prefs.auto_indent };
        if !used {
            super::keys::line_keys(&ctx, id, &mut doc.text, &mut doc.cursor, &opts);
        }
        if !used && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F9)) {
            let (l, _) = line_col(&doc.text, doc.cursor);
            res.breakpoint_toggled = Some(l as u32);
        }
    }
    if !doc.folds.is_empty() {
        let (caret_line, _) = line_col(&doc.text, doc.cursor);
        if super::fold::hidden_lines(&doc.text, &doc.folds).contains(&caret_line) {
            let lines: Vec<&str> = doc.text.split('\n').collect();
            doc.folds.retain(|start| !super::fold::block_end(&lines, *start).is_some_and(|end| caret_line > *start && caret_line <= end));
        }
    }
    let folds = doc.folds.clone();
    let hidden: BTreeSet<usize> = if folds.is_empty() { BTreeSet::new() } else { super::fold::hidden_lines(&doc.text, &folds) };
    let font = FontId::monospace(prefs.font_size);
    let real_cs = lang == Lang::Cs;
    let folded = folds.clone();
    let syntax = if lang == Lang::Cs || lang == Lang::Gd { None } else { super::syntax::syntax_for(&doc.path) };
    let (tokens, tokens_hash) = (doc.tokens.clone(), doc.tokens_hash);
    let faded = view::faded_spans(&doc.text, &doc.diags);
    let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
        let mut job = match syntax {
            Some(syn) => super::syntax::highlight_syntax(buf.as_str(), font.clone(), syn),
            None => highlight_as(buf.as_str(), style, !code, font.clone(), real_cs),
        };
        if !tokens.is_empty() && super::text::hash_of(buf.as_str()) == tokens_hash {
            super::highlight::recolor(&mut job, buf.as_str(), &tokens);
        }
        if code {
            super::highlight::recolor(&mut job, buf.as_str(), &super::brackets::pair_colours(buf.as_str(), style));
        }
        super::highlight::fade(&mut job, buf.as_str(), &faded);
        if !folded.is_empty() {
            super::fold::hide_lines(&mut job, &super::fold::hidden_lines(buf.as_str(), &folded));
        }
        job.wrap.max_width = wrap;
        ui.ctx().fonts_mut(|fo| fo.layout_job(job))
    };
    let avail = ui.available_size_before_wrap();
    let mut fold_click: Option<u32> = None;
    let map = prefs.minimap && code;
    let jump_key = id.with("map_jump");
    let jump: Option<f32> = ctx.data_mut(|d| d.remove_temp::<f32>(jump_key));
    if !prefs.wrap {
        crate::theme::bars_beside(ui);
    }
    let mut area = egui::ScrollArea::new([!prefs.wrap, true])
        .id_salt(("code_view_scroll", &doc.path))
        .auto_shrink([false, false])
        .max_width((avail.x - if map { MAP_W } else { 0.0 } - host.left_width() - host.right_width()).max(100.0));
    if let Some(y) = jump {
        area = area.vertical_scroll_offset(y);
    }
    let row = ui.horizontal_top(|ui| {
        host.left(ui, doc);
        let scrolled = area.show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let gx = ui.cursor().left();
                ui.add_space(view::GUTTER_W);
                let mut te = crate::theme::kit::TextEdit::multiline(&mut doc.text)
                    .id(id)
                    .font(egui::TextStyle::Monospace)
                    .layouter(&mut layouter)
                    .desired_width(if prefs.wrap { ui.available_width() } else { f32::INFINITY })
                    .desired_rows(((avail.y - 20.0) / 17.0).max(8.0) as usize)
                    // Escape closes a list or the extra carets; the typing goes on.
                    .event_filter(egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true })
                    .frame(egui::Frame::NONE);
                if let Some((a, b)) = doc.select.take() {
                    let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
                    st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
                    st.store(&ctx, id);
                    ctx.memory_mut(|m| m.request_focus(id));
                    te = te.id(id);
                }
                let undo_key: bool = ctx.memory(|m| m.has_focus(id))
                    && ctx.input(|i| {
                        i.events.iter().any(|e| {
                            matches!(e, egui::Event::Key { key: egui::Key::Z | egui::Key::Y, pressed: true, modifiers, .. } if modifiers.command)
                        })
                    });
                let mut out = te.show(ui);
                if undo_key && out.response.changed() {
                    if let Some(r) = out.cursor_range.filter(|r| r.primary.index != r.secondary.index) {
                        let at: usize = r.primary.index.0.max(r.secondary.index.0);
                        let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
                        st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(at))));
                        st.store(&ctx, id);
                        out.cursor_range = Some(CCursorRange::one(CCursor::new(at)));
                    }
                }
                view::select_word_on_double_click(&ctx, id, &out.response, &out.galley, out.galley_pos, &doc.text);
                if out.response.secondary_clicked() {
                    if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                        let idx = out.galley.cursor_from_pos(p - out.galley_pos).index.0;
                        let selected = out.cursor_range.is_some_and(|r| {
                            let (a, b) = (r.primary.index.0.min(r.secondary.index.0), r.primary.index.0.max(r.secondary.index.0));
                            a != b && idx >= a && idx <= b
                        });
                        if !selected {
                            let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
                            st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(idx))));
                            st.store(&ctx, id);
                            doc.cursor = idx;
                        }
                    }
                }
                res.pointer_index = ui.input(|i| i.pointer.interact_pos()).map(|p| out.galley.cursor_from_pos(p - out.galley_pos).index.0);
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
                res.caret_top = Some(top + caret_at.left_top().to_vec2());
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
                first_line = view::first_shown_line(&galley, top.y, ui.clip_rect().top(), &hidden);
                view::paint_gutter(ui, &galley, top, gx, gutter, &rail);
                let hit = view::gutter_hit(ui, id.with("gutter"), &galley, top, gx, gutter, &hidden, &source_lines);
                fold_click = hit.fold;
                res.gutter_menu = hit.rclick;
                if hit.click.is_some() {
                    res.breakpoint_toggled = hit.click;
                }
                if out.response.clicked() {
                    if ui.input(|i| i.modifiers.alt) {
                        if before_cursor != doc.cursor && !doc.carets.contains(&before_cursor) {
                            doc.carets.push(before_cursor);
                        }
                    } else {
                        doc.carets.clear();
                    }
                }
                let painter = ui.painter();
                view::paint_carets(painter, &galley, top, &doc.carets);
                view::paint_diags(painter, &galley, top, &doc.text, &doc.diags, &hidden);
                if prefs.messages {
                    let caret_line = focused.then(|| line_col(&doc.text, doc.cursor).0);
                    view::paint_messages(painter, &galley, top, &doc.text, &doc.diags, &hidden, caret_line);
                }
                if !doc.found.is_empty() {
                    view::paint_found(painter, &galley, top, &doc.text, &doc.found, &hidden);
                }
                if !doc.spelling.is_empty() && code {
                    view::paint_spelling(painter, &galley, top, &doc.text, &doc.spelling, &hidden);
                }
                for (line, (note, ink)) in &doc.notes {
                    if hidden.contains(&(*line as usize)) || prefs.messages && doc.diags.iter().any(|d| !d.faded && d.line == *line) {
                        continue;
                    }
                    let end = char_idx(&doc.text, *line as usize, usize::MAX);
                    let at = galley.pos_from_cursor(CCursor::new(end));
                    let x = top.x + at.max.x + 24.0;
                    let y = top.y + (at.min.y + at.max.y) * 0.5;
                    painter.text(egui::pos2(x, y), egui::Align2::LEFT_CENTER, note, FontId::proportional(crate::theme::text::BODY), *ink);
                }
                if focused && code {
                    if let Some(pair) = super::brackets::matching(&doc.text, style, doc.cursor) {
                        view::paint_brackets(painter, &galley, top, pair);
                    }
                }
                if prefs.guides && code {
                    paint_guides(painter, &galley, top, &hidden, prefs.tab_size.max(1) as usize);
                }
                if prefs.whitespace {
                    paint_whitespace(painter, &galley, top);
                }
                if out.response.hovered() {
                    if let Some(pp) = ui.input(|i| i.pointer.hover_pos()) {
                        let idx = galley.cursor_from_pos(pp - top).index.0;
                        res.hover = Some(idx);
                        if code && ui.input(|i| i.modifiers.command && i.pointer.primary_clicked()) {
                            res.definition = Some(idx);
                        }
                        if code {
                            view::paint_ctrl_link(&ctx, painter, &galley, top, &doc.text, idx);
                        }
                        let (hl, hc) = line_col(&doc.text, idx);
                        let mut tip: Vec<Tip> = Vec::new();
                        // The blocks of a language's own help have its mistakes in them.
                        if !tips.iter().any(|t| matches!(t, Tip::Blocks(_))) {
                            let here = doc.diags.iter().filter(|d| d.covers(hl, hc));
                            tip.extend(here.map(|d| Tip::mistake(d.display(), d.warn)));
                        }
                        for one in tips {
                            if !tip.contains(one) {
                                tip.push(one.clone());
                            }
                        }
                        tip.truncate(6);
                        if !tip.is_empty() {
                            egui::Tooltip::always_open(ctx.clone(), ui.layer_id(), id.with("tip"), egui::PopupAnchor::Pointer).show(|ui| {
                                ui.set_max_width(420.0);
                                for t in &tip {
                                    t.show(ui);
                                }
                            });
                        }
                    }
                }
            });
        });
        if code && scrolled.state.clamped_offset().y > 20.0 {
            // Sticky header: the function or class you are inside, pinned at the top while its body scrolls past.
            let marks = super::outline::minimap_marks(ui, &doc.path, &doc.text, lang);
            if let Some(mark) = marks.iter().filter(|m| m.line < first_line).max_by_key(|m| m.line) {
                let band = Rect::from_min_size(scrolled.inner_rect.min, vec2(scrolled.inner_rect.width(), 22.0));
                let p = ui.painter_at(band);
                p.rect_filled(band, 0.0, crate::theme::BAR.gamma_multiply(0.96));
                p.rect_filled(Rect::from_min_size(band.min, vec2(3.0, band.height())), 0.0, mark.color);
                p.text(band.left_center() + vec2(view::GUTTER_W + 4.0, 0.0), egui::Align2::LEFT_CENTER, &mark.name, FontId::monospace(prefs.font_size), mark.color);
                p.hline(band.x_range(), band.bottom() - 0.5, egui::Stroke::new(1.0, crate::theme::SEPARATOR));
            }
        }
        if map {
            let (offset, content, view) = (scrolled.state.clamped_offset().y, scrolled.content_size.y, scrolled.inner_rect.height());
            if let Some(y) = paint_minimap(ui, doc, id, scrolled.inner_rect.height(), offset, content, view) {
                ctx.data_mut(|d| d.insert_temp(jump_key, y));
                ctx.request_repaint();
            }
        }
        host.right(ui, doc);
    });
    let _ = row;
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
        super::fold::shift_marks(&before, &doc.text, &mut doc.folds);
    }
    res
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/code/widget/tests.rs"]
mod tests;
