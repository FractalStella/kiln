// Markdown drawn in egui (Notes, Mind, Scribe); parsing is formats/md.rs.
use crate::formats::md::{Block, Link, linked_spans, tag_marks};
use crate::theme::{self, kit};
use eframe::egui::{self, Color32};

#[derive(Clone, Copy)]
pub struct Look {
    pub size: f32,
    pub ink: Color32,
    pub soft: Color32,
    pub accent: Color32,
    pub panel: Color32,
}
/// How one run of inline text looks; `f` are its style bits (formats::md::spans).
fn format(f: u8, size: f32, strong: bool, slanted: bool, k: &Look) -> egui::TextFormat {
    let family = if f & 4 != 0 {
        egui::FontFamily::Monospace
    } else if strong || f & 1 != 0 {
        theme::semibold()
    } else {
        egui::FontFamily::Proportional
    };
    egui::TextFormat {
        font_id: egui::FontId::new(size, family),
        color: k.ink,
        italics: slanted || f & 2 != 0,
        background: if f & 4 != 0 { k.panel } else { Color32::TRANSPARENT },
        ..Default::default()
    }
}
/// The words of a run where notes have no links: the brackets stay.
fn as_typed(words: String, link: &Option<Link>) -> String {
    if *link == Some(Link::Note) { format!("[[{words}]]") } else { words }
}
fn job(text: &str, size: f32, strong: bool, slanted: bool, k: &Look, width: f32) -> egui::text::LayoutJob {
    let mut j = egui::text::LayoutJob::default();
    j.wrap.max_width = width;
    for (t, f, link) in linked_spans(text) {
        j.append(&as_typed(t, &link), 0.0, format(f, size, strong, slanted, k));
    }
    j
}
/// How a finished task's words look.
fn strike(f: &mut egui::TextFormat, k: &Look) {
    f.strikethrough = egui::Stroke::new(1.0, k.ink.gamma_multiply(0.6));
    f.color = k.ink.gamma_multiply(0.6);
}
/// The style of a block's inline text.
#[derive(Clone, Copy, Default)]
struct Text {
    size: f32,
    strong: bool,
    slanted: bool,
    done: bool,
}
/// What a run of rich inline text is.
#[derive(Clone, PartialEq, Debug)]
enum Run {
    Words,
    /// The words of a link; for one to a note they are its name.
    Link(Link),
    /// A `#tag`: the run is the word without its `#`.
    Tag,
}
/// The runs of a line with its links and tags apart. Code stays as typed; without `notes` so do tags and links to notes.
fn runs(text: &str, notes: bool) -> Vec<(String, u8, Run)> {
    let mut out = vec![];
    for (words, f, link) in linked_spans(text) {
        if !notes && !matches!(link, Some(Link::Web(_))) {
            out.push((as_typed(words, &link), f, Run::Words));
            continue;
        }
        if link.is_some() || f & 4 != 0 {
            out.push((words, f, link.map_or(Run::Words, Run::Link)));
            continue;
        }
        let mut from = 0;
        for (at, tag) in tag_marks(&words) {
            if at.start > from {
                out.push((words[from..at.start].to_string(), f, Run::Words));
            }
            out.push((tag.to_string(), f, Run::Tag));
            from = at.end;
        }
        if from < words.len() {
            out.push((words[from..].to_string(), f, Run::Words));
        }
    }
    out
}
/// The inline text of a block, `width` wide. A web link in it opens in the browser. With `links` a `[[name]]` can be
/// clicked too, and the name lands in `clicked`; its `#tags` are drawn as chips.
fn line(ui: &mut egui::Ui, text: &str, t: Text, k: &Look, width: f32, links: bool, clicked: &mut Option<String>) {
    let runs = runs(text, links);
    if runs.iter().all(|r| r.2 == Run::Words) {
        let mut j = job(text, t.size, t.strong, t.slanted, k, width);
        if t.done {
            j.sections.iter_mut().for_each(|s| strike(&mut s.format, k));
        }
        ui.label(j);
        return;
    }
    ui.vertical(|ui| {
        ui.set_max_width(width);
        // Before the row is made, which takes its height from this: else it is higher than its text.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal_wrapped(|ui| {
            // The runs stand against each other, as one line of text.
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            for (words, f, run) in runs {
                if run == Run::Tag {
                    kit::chip(ui, &words, theme::TEXT_SECONDARY);
                    continue;
                }
                let mut format = format(f, t.size, t.strong, t.slanted, k);
                if t.done {
                    strike(&mut format, k);
                }
                let Run::Link(to) = run else {
                    ui.label(egui::text::LayoutJob::single_section(words, format));
                    continue;
                };
                // The same format as the words around it, so that both stand on one line.
                format.color = ui.visuals().hyperlink_color;
                let link = kit::link(ui, egui::text::LayoutJob::single_section(words.clone(), format));
                match to {
                    Link::Note if link.clicked() => *clicked = Some(words),
                    Link::Note => {}
                    Link::Web(address) => {
                        if link.on_hover_text(&address).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(address));
                        }
                    }
                }
            }
        });
    });
}
const HEAD: [f32; 6] = [2.0, 1.55, 1.25, 1.1, 1.0, 1.0];
/// What was clicked in a drawn text: the `nth` task's box, or a `[[name]]` link.
#[derive(Default)]
pub struct Clicked {
    pub task: Option<usize>,
    pub link: Option<String>,
    /// Where each heading was drawn, in order (formats::md::headings), to scroll to one.
    pub headings: Vec<egui::Rect>,
}
pub fn show(ui: &mut egui::Ui, blocks: &[Block], k: &Look) {
    draw(ui, blocks, k, &mut |_| None, false);
}
/// `show` with pictures, and with `[[name]]` links that can be clicked (in the theme's link colour).
pub fn show_rich(ui: &mut egui::Ui, blocks: &[Block], k: &Look, picture: &mut dyn FnMut(&str) -> Option<egui::TextureHandle>) -> Clicked {
    draw(ui, blocks, k, picture, true)
}
fn in_list(b: &Block) -> bool {
    matches!(b, Block::Bullet(..) | Block::Numbered(..) | Block::Task(..))
}
fn draw(
    ui: &mut egui::Ui,
    blocks: &[Block],
    k: &Look,
    picture: &mut dyn FnMut(&str) -> Option<egui::TextureHandle>,
    links: bool,
) -> Clicked {
    let (mut clicked, mut tasks, mut tables) = (Clicked::default(), 0usize, 0usize);
    let s = k.size;
    let plain = Text { size: s, ..Text::default() };
    // Its own left-to-right column: inside `ui.columns` egui would justify every line.
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(s * 0.4, 0.0);
        for (at, b) in blocks.iter().enumerate() {
            match b {
                Block::Heading(l, t) => {
                    let hs = s * HEAD[(*l as usize).clamp(1, 6) - 1];
                    ui.add_space(hs * 0.3);
                    let w = ui.available_width();
                    clicked.headings.push(egui::Rect::from_min_size(ui.cursor().min, egui::vec2(w, hs)));
                    line(ui, t, Text { size: hs, strong: true, ..Text::default() }, k, w, links, &mut clicked.link);
                    ui.add_space(hs * 0.25);
                }
                Block::Para(t) => {
                    let w = ui.available_width();
                    line(ui, t, plain, k, w, links, &mut clicked.link);
                    ui.add_space(s * 0.6);
                }
                Block::Bullet(ind, t) => {
                    ui.horizontal_top(|ui| {
                        ui.add_space(s * (0.3 + 1.3 * *ind as f32));
                        ui.label(egui::RichText::new("•").size(s).color(k.accent));
                        let w = ui.available_width();
                        line(ui, t, plain, k, w, links, &mut clicked.link);
                    });
                    ui.add_space(s * 0.3);
                }
                Block::Numbered(ind, n, t) => {
                    ui.horizontal_top(|ui| {
                        ui.add_space(s * (0.3 + 1.3 * *ind as f32));
                        ui.label(egui::RichText::new(format!("{n}.")).size(s).color(k.accent));
                        let w = ui.available_width();
                        line(ui, t, plain, k, w, links, &mut clicked.link);
                    });
                    ui.add_space(s * 0.3);
                }
                Block::Quote(t) => {
                    egui::Frame::new().fill(k.panel).inner_margin(egui::Margin::symmetric((s * 0.8) as i8, (s * 0.4) as i8)).show(
                        ui,
                        |ui| {
                            let w = ui.available_width();
                            ui.set_width(w);
                            line(ui, t, Text { slanted: true, ..plain }, k, w, links, &mut clicked.link);
                        },
                    );
                    // The lines of one quote stand in one box.
                    if !matches!(blocks.get(at + 1), Some(Block::Quote(_))) {
                        ui.add_space(s * 0.6);
                    }
                }
                Block::Code(t) => {
                    egui::Frame::new().fill(k.panel).corner_radius(4.0).inner_margin(egui::Margin::same((s * 0.6) as i8)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(egui::RichText::new(t).monospace().size(s * 0.9).color(k.ink));
                    });
                    ui.add_space(s * 0.6);
                }
                Block::Task(ind, done, t) => {
                    let nth = tasks;
                    tasks += 1;
                    ui.horizontal_top(|ui| {
                        ui.add_space(s * (0.3 + 1.3 * *ind as f32));
                        let mut on = *done;
                        if kit::checkbox(ui, &mut on, "").changed() {
                            clicked.task = Some(nth);
                        }
                        let w = ui.available_width();
                        line(ui, t, Text { done: *done, ..plain }, k, w, links, &mut clicked.link);
                    });
                    ui.add_space(s * 0.3);
                }
                Block::Table(rows) => {
                    tables += 1;
                    let cols = rows.first().map_or(0, Vec::len).max(1);
                    let w = ((ui.available_width() - 16.0) / cols as f32 - 14.0).clamp(40.0, 320.0);
                    egui::Frame::new().stroke(egui::Stroke::new(1.0, k.soft)).corner_radius(4.0).inner_margin(egui::Margin::same(6)).show(
                        ui,
                        |ui| {
                            crate::theme::bars_beside(ui);
                            egui::ScrollArea::horizontal().id_salt(("md_table_scroll", tables)).show(ui, |ui| {
                                egui::Grid::new(("md_table", tables)).striped(true).spacing(egui::vec2(14.0, 6.0)).max_col_width(w).show(
                                    ui,
                                    |ui| {
                                        for (r, row) in rows.iter().enumerate() {
                                            for c in row {
                                                line(ui, c, Text { strong: r == 0, ..plain }, k, w, links, &mut clicked.link);
                                            }
                                            ui.end_row();
                                        }
                                    },
                                );
                            });
                        },
                    );
                    ui.add_space(s * 0.6);
                }
                Block::Image(alt, src) => {
                    match picture(src) {
                        Some(t) => {
                            let sz = t.size_vec2();
                            let w = ui.available_width().min(sz.x);
                            ui.add(egui::Image::new(&t).fit_to_exact_size(egui::vec2(w, w * sz.y / sz.x.max(1.0))).corner_radius(4.0))
                                .on_hover_text(alt.as_str());
                        }
                        None => {
                            ui.label(egui::RichText::new(format!("[picture: {alt}]")).size(s * 0.9).color(k.ink.gamma_multiply(0.6)));
                        }
                    }
                    ui.add_space(s * 0.6);
                }
                Block::Rule => {
                    ui.add_space(s * 0.4);
                    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 0.0, k.soft);
                    ui.add_space(s * 0.8);
                }
            }
            // The rows of a list stand close together; what follows the list is as far away as after a paragraph.
            if in_list(b) && blocks.get(at + 1).is_some_and(|next| !in_list(next)) {
                ui.add_space(s * 0.3);
            }
        }
    });
    clicked
}
