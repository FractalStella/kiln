mod abr;
mod bplist;
mod pc_defaults;
mod procreate;
mod sut;
pub use crate::gfx::brush::badge::badge;
pub use crate::gfx::brush::{engine, model, settings, tips};

use crate::modules::{Level, Tab, TabCtx, notify};
use crate::theme;
use crate::ui::files;
use eframe::egui::{self, Rect, Stroke, pos2, vec2};
use engine::{Buf, Dab, Look, Pics};
use model::{Brush, PRESETS};
use settings::{ALL, APPS, Dyn, K, PS, SECTIONS, SOURCES, TABLE};
use std::collections::HashMap;
use std::io::Write;

use crate::ui::dock::{self, PanelSpec, PanelTab};

const SET_TAB: &[PanelTab<'static>] = &[PanelTab { glyph: "brush", name: "Brush set", colour: theme::GROUP_2 }];
const CATS_TAB: &[PanelTab<'static>] = &[PanelTab { glyph: "layers", name: "Categories", colour: theme::GROUP_5 }];
const PREVIEW_TAB: &[PanelTab<'static>] = &[PanelTab { glyph: "eye", name: "Previews", colour: theme::GROUP_3 }];

fn spec(id: &'static str, tabs: &'static [PanelTab<'static>]) -> PanelSpec<'static> {
    PanelSpec { id, tabs, active: 0, menu: false, fold: false, control_rows: 0, footer: false }
}

const CURVE_W: f32 = 240.0;
const CURVE_H: f32 = 90.0;
const CW: usize = 720;
const CH: usize = 250;
const DRAW_TIME: f32 = 1.6;
/// The smallest an app's preview gets; four apps share the column, so it is kept low.
const PREVIEW_MIN_H: f32 = 90.0;
/// The drawing pad's Undo stroke and Clear pad buttons, guessed until they have been measured once.
const PAD_TOOLS_GUESS_W: f32 = 240.0;

/// A setting row: its name (theme::LABEL_W), one badge per app that has it, the control, then Back to default.
const BADGE: f32 = 16.0;
const BADGE_GAP: f32 = 3.0;
/// Each app's pill in a row (Kiln, .sut, .abr, .brush), in the order of APPS: fixed widths keep every row's control at the same x.
const PILLS: [(u8, &str, f32); 4] = [(settings::KILN, "Kiln", 32.0), (settings::CSP, ".sut", 28.0), (settings::PS, ".abr", 28.0), (settings::PC, ".brush", 38.0)];
/// The name and pill cells have fixed widths, so every row's control starts at the same x.
const BADGES_W: f32 = 126.0 + 3.0 * BADGE_GAP;
const CELL_H: f32 = 18.0;
/// The row besides its name, badges and slider: the widest value box with Kiln's theme (a changed Angle, Spacing
/// or Size at the end of its range), Back to default and the gaps; every_settings_section_fits_its_panel checks it.
const ROW_REST: f32 = 152.0;
const SLIDER_MIN: f32 = 60.0;
const SLIDER_MAX: f32 = 220.0;
/// The settings panel's card margins (31 px) and solid scroll bar (14 px).
const PANEL_CHROME: f32 = 45.0;
/// The narrowest settings panel where a changed row still fits whole.
const PROPS_MIN_W: f32 = theme::LABEL_W + BADGES_W + ROW_REST + SLIDER_MIN + PANEL_CHROME;
/// Opens a little wider than the narrowest, so the sliders keep some travel.
const PROPS_W: f32 = 560.0;
const PROPS_MAX_W: f32 = 700.0;

/// One small text pill per app that reads the setting (the mockup's Kiln .sut .abr .brush); apps without it leave their slot empty.
fn badges(ui: &mut egui::Ui, apps: u8) {
    for (app, label, w) in PILLS {
        let (r, resp) = ui.allocate_exact_size(vec2(w, BADGE), egui::Sense::hover());
        if apps & app == 0 {
            continue;
        }
        ui.painter().rect_filled(r, 3.0, theme::CONTROL);
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::new(theme::text::SMALL, theme::medium()), theme::TEXT_SECONDARY);
        let name = APPS.iter().find(|(a, _)| *a == app).map_or("", |(_, n)| *n);
        resp.on_hover_text(name);
    }
}

const ROW_H: f32 = 30.0;
const THUMB_W: usize = 170;
const THUMB_H: usize = 44;

/// A collapsible heading in the Brush set dock: the title on the left, the count on the right.
fn sec_head(ui: &mut egui::Ui, title: &str, count: usize, folded: &mut bool) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), egui::Sense::click());
    let p = ui.painter();
    theme::glyph(p, if *folded { "right" } else { "down" }, pos2(r.left() + 10.0, r.center().y), theme::TEXT_MUTED);
    p.text(
        pos2(r.left() + 24.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::new(theme::text::SMALL, theme::medium()),
        theme::TEXT_MUTED,
    );
    p.text(
        pos2(r.right() - 8.0, r.center().y),
        egui::Align2::RIGHT_CENTER,
        count.to_string(),
        egui::FontId::new(theme::text::SMALL, theme::medium()),
        theme::TEXT_MUTED,
    );
    if resp.clicked() {
        *folded = !*folded;
    }
}

/// One brush in a list: name left, a sample stroke right; `star` (Some) adds Paint's favourite star at the left.
fn brush_row(ui: &mut egui::Ui, name: &str, tex: Option<egui::TextureId>, selected: bool, star: Option<bool>) -> (egui::Response, Option<egui::Response>) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), egui::Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(r, 0.0, theme::SELECTED);
        p.rect_filled(Rect::from_min_size(r.min, vec2(2.0, r.height())), 0.0, theme::ACCENT);
    } else if resp.hovered() {
        p.rect_filled(r, 0.0, theme::CONTROL);
    }
    let mut x = r.left() + 10.0;
    let mut star_resp = None;
    if let Some(fav) = star {
        let sr = Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(20.0, 20.0));
        let sresp = ui.interact(sr, resp.id.with("star"), egui::Sense::click()).on_hover_text(if fav {
            "Favourite in Paint's brush library: click to unstar"
        } else {
            "Star it in Paint's brush library"
        });
        theme::glyph(ui.painter(), "star", sr.center(), if fav { theme::GROUP_3 } else { theme::TEXT_MUTED });
        star_resp = Some(sresp);
        x = r.left() + 32.0;
    }
    let (tw, th) = (90.0, 22.0);
    let thumb = Rect::from_min_size(pos2(r.right() - tw - 8.0, r.center().y - th / 2.0), vec2(tw, th));
    let text_clip = Rect::from_min_max(pos2(x, r.top()), pos2(thumb.left() - 6.0, r.bottom()));
    ui.painter().with_clip_rect(text_clip).text(
        pos2(x, r.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        egui::FontId::new(theme::text::BODY, if selected { theme::semibold() } else { theme::medium() }),
        if selected { theme::TEXT } else { theme::TEXT_SECONDARY },
    );
    if let Some(t) = tex {
        crate::wallpaper::exclude(thumb);
        ui.painter().image(t, thumb, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
    }
    (resp, star_resp)
}

/// A row of the Export popover: the name on the left, the file ending on the right.
fn export_row(ui: &mut egui::Ui, label: &str, ext: &str) -> bool {
    let r = crate::theme::btn_any(ui, label);
    let rect = r.rect;
    ui.painter().text(
        pos2(rect.right() - 8.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        ext,
        egui::FontId::new(theme::text::SMALL, theme::medium()),
        theme::TEXT_MUTED,
    );
    r.clicked()
}

/// The mockup's category names (the settings table keeps the Paint wording).
/// The rows of a section (or, when searching, all of them) that pass the app filter, the Changed switch and the search.
fn rows_of_static(sec: &str, filter: u8, only_changed: bool, b: &Brush, q: &str) -> Vec<&'static settings::S> {
    TABLE
        .iter()
        .filter(|s| {
            let search = !q.is_empty();
            (search || s.sec == sec)
                && s.apps & filter != 0
                && (!search || s.label.to_lowercase().contains(q) || s.help.to_lowercase().contains(q))
                && (!only_changed || b.vals.changed(s))
        })
        .collect()
}

fn sec_label(sec: &str) -> &str {
    match sec {
        "Size & opacity" => "Size and opacity",
        "Angle & roundness" => "Angle and roundness",
        "Scatter & count" => "Scatter and count",
        "Taper / start & end" => "Taper",
        "Grain & texture" => "Grain and texture",
        "Color dynamics" => "Colour dynamics",
        "Wet paint & mixing" => "Wet paint and mixing",
        "Edges & effects" => "Edges and effects",
        "Stabilization" => "Stabilisation",
        "Pen & pose" => "Pen and tilt",
        "Limits & properties" => "Limits",
        other => other,
    }
}

fn sec_glyph(sec: &str) -> &'static str {
    match sec {
        "Brush" => "brush",
        "Tip shape" => "ellipse",
        "Size & opacity" => "scale",
        "Angle & roundness" => "rotate",
        "Scatter & count" => "scatter",
        "Taper / start & end" => "nib",
        "Grain & texture" => "patterns",
        "Dual brush" => "duplicate",
        "Color dynamics" => "blend",
        "Spray" => "wind",
        "Wet paint & mixing" => "liquid",
        "Edges & effects" => "effect",
        "Rendering" => "light",
        "Stabilization" => "curve",
        "Pen & pose" => "tilt",
        "Limits & properties" => "lock",
        _ => "assets",
    }
}

struct Preview {
    plan: [Vec<Dab>; 2],
    bufs: [Buf; 2],
    done: [usize; 2],
    t: f32,
    tex: Option<egui::TextureHandle>,
    dirty: bool,
}
impl Preview {
    fn new() -> Preview {
        Preview { plan: [vec![], vec![]], bufs: [Buf::new(CW, CH), Buf::new(CW, CH)], done: [0, 0], t: 0.0, tex: None, dirty: true }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
#[serde(default)]
struct SetInfo {
    name: String,
    cur: usize,
    main: [u8; 3],
    second: [u8; 3],
    bg: u8,
}
impl Default for SetInfo {
    fn default() -> Self {
        SetInfo { name: "My brushes".into(), cur: 0, main: [36, 40, 70], second: [214, 90, 60], bg: 0 }
    }
}

#[derive(Default)]
struct Pad {
    app: usize,
    strokes: Vec<Vec<engine::Pt>>,
    texture: Option<egui::TextureHandle>,
    stamp: Option<(Brush, Look, u8, usize)>,
    pen: Option<f32>,
    /// Width of Undo stroke and Clear last frame: they wrap together, which their greyed-out groups cannot do alone.
    tools_w: f32,
}
pub struct Brushes {
    set: Vec<Brush>,
    info: SetInfo,
    seen: (Vec<Brush>, SetInfo),
    rev: u64,
    prev: HashMap<u8, Preview>,
    prev_key: Option<(Brush, Look)>,
    filter: u8,
    only_changed: bool,
    search: String,
    playing: bool,
    pic_tex: HashMap<(u8, String, usize), egui::TextureHandle>,
    saved: Option<Vec<(std::path::PathBuf, Brush)>>,
    saved_rev: u64,
    todo: Vec<String>,
    pending_pic: u8,
    show_apps: [bool; APPS.len()],
    pics: Option<Pics>,
    section: usize,
    pad: Pad,
    shelf: Option<crate::gfx::brush::library::Shelf>,
    thumbs: HashMap<String, (Brush, egui::TextureHandle)>,
    fold_set: bool,
    fold_mine: bool,
    show_pad: bool,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Brushes::fresh())
}

impl Brushes {
    fn fresh() -> Brushes {
        Brushes {
            set: vec![model::preset("Inking pen")],
            info: SetInfo::default(),
            seen: (vec![], SetInfo::default()),
            rev: 0,
            prev: HashMap::new(),
            prev_key: None,
            filter: ALL,
            only_changed: false,
            search: String::new(),
            playing: true,
            pic_tex: HashMap::new(),
            saved: None,
            saved_rev: 0,
            todo: vec![],
            pending_pic: 0,
            show_apps: [true; APPS.len()],
            pics: None,
            section: 0,
            pad: Pad::default(),
            shelf: None,
            thumbs: HashMap::new(),
            fold_set: false,
            fold_mine: false,
            show_pad: false,
        }
    }
    /// A small sample stroke of `b`, drawn again only when the brush changed; `budget` caps the strokes drawn per frame.
    fn thumb(&mut self, ctx: &egui::Context, key: &str, b: &Brush, budget: &mut u8) -> Option<egui::TextureId> {
        if let Some((old, t)) = self.thumbs.get(key) {
            if old == b || *budget == 0 {
                return Some(t.id());
            }
        }
        if *budget == 0 {
            return None;
        }
        *budget -= 1;
        ctx.request_repaint();
        let app = settings::KILN;
        let look = Look { main: [0.93, 0.9, 0.86], second: [0.93, 0.9, 0.86], bg: 1 };
        let (w, h) = (THUMB_W, THUMB_H);
        let scale = (h as f32 * 0.3 / b.num(PS, "size").max(1.0)).clamp(0.02, 1.0);
        let pics = Pics { tip: b.tip_picture(), grain: b.mask(1), dual: b.mask(2) };
        let stroke = engine::path(0, w as f32, h as f32 * 2.0);
        let dabs = engine::plan_strokes(app, b, w as f32, h as f32, scale, &look, &[stroke]);
        let mut bufs = [Buf::new(w, h), Buf::new(w, h)];
        engine::paint(app, b, &pics, &mut bufs[0], &dabs[0]);
        let px = engine::compose(app, b, &bufs, &look, &[true, true], scale);
        let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &px);
        let t = ctx.load_texture(format!("brush_thumb_{key}"), img, egui::TextureOptions::LINEAR);
        let id = t.id();
        self.thumbs.insert(key.to_string(), (b.clone(), t));
        Some(id)
    }

    fn draw_pad(&mut self, ui: &mut egui::Ui, b: &Brush, scale: f32) {
        let app = APPS[self.pad.app.min(APPS.len() - 1)].0;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("Try it yourself")
                    .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold()))
                    .color(theme::TEXT),
            );
            for (k, (app, name)) in APPS.iter().enumerate() {
                if crate::gfx::brush::badge::pick(ui, *app, self.pad.app == k, 22.0)
                    .on_hover_text(format!("Paint the way {name} would"))
                    .clicked()
                {
                    self.pad.app = k;
                }
            }
            let any = !self.pad.strokes.is_empty();
            // Until the buttons have been measured once, guess their width: drawn past the edge on the first frame, they
            // widened the scroll area for good.
            let tools_w = if self.pad.tools_w > 0.0 { self.pad.tools_w } else { PAD_TOOLS_GUESS_W };
            if ui.available_size_before_wrap().x < tools_w {
                ui.end_row();
            }
            let undo = theme::enabled_group(ui, any, "Draw on the pad first", |ui| theme::btn(ui, "Undo stroke"));
            let clear = theme::enabled_group(ui, any, "Draw on the pad first", |ui| theme::btn(ui, "Clear pad"));
            self.pad.tools_w = clear.response.rect.max.x - undo.response.rect.min.x;
            if undo.inner.clicked() {
                self.pad.strokes.pop();
                self.pad.stamp = None;
            }
            if clear.inner.clicked() {
                self.pad.strokes.clear();
                self.pad.stamp = None;
            }
        });
        let wide = ui.available_width();
        let size = vec2(wide.min(CW as f32 * 1.5), wide.min(CW as f32 * 1.5) * CH as f32 / CW as f32);
        let (r, resp) = ui.allocate_exact_size(size, egui::Sense::drag());
        let held: Option<f32> = self.pad.pen;
        let vp = ui.ctx().viewport_id();
        let (force, down) = ui.input(|i| {
            (
                crate::platform::tablet::merged(vp, &i.events).iter().fold(held, |held, e| {
                    if let egui::Event::Touch { phase, force, .. } = e { crate::modules::pen_force(held, *phase, *force) } else { held }
                }),
                i.pointer.any_down(),
            )
        });
        self.pad.pen = if down { force } else { None };
        if (resp.drag_started() || resp.dragged())
            && let Some(at) = resp.interact_pointer_pos()
        {
            let point = pos2((at.x - r.left()) / r.width() * CW as f32, (at.y - r.top()) / r.height() * CH as f32);
            if resp.drag_started() {
                self.pad.strokes.push(vec![]);
            }
            if let Some(stroke) = self.pad.strokes.last_mut()
                && stroke.last().is_none_or(|q| pos2(q.x, q.y).distance(point) > 1.0)
            {
                let far = stroke.last().map_or(0.0, |q| pos2(q.x, q.y).distance(point));
                stroke.push(engine::Pt {
                    x: point.x,
                    y: point.y,
                    p: force.unwrap_or(0.75),
                    tilt: 0.0,
                    az: 0.0,
                    speed: (far / 24.0).clamp(0.05, 1.0),
                });
                self.pad.stamp = None;
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        let key = (b.clone(), self.look(), app, self.pad.strokes.len());
        if self.pad.stamp.as_ref() != Some(&key) {
            let look = self.look();
            let pics = Pics { tip: b.tip_picture(), grain: b.mask(1), dual: b.mask(2) };
            let mut buf = Buf::new(CW, CH);
            for dabs in engine::plan_strokes(app, b, CW as f32, CH as f32, scale, &look, &self.pad.strokes) {
                engine::paint(app, b, &pics, &mut buf, &dabs);
            }
            let px = engine::compose(app, b, std::slice::from_ref(&buf), &look, &[resp.dragged() == false], scale);
            let img = egui::ColorImage::from_rgba_unmultiplied([CW, CH], &px);
            match &mut self.pad.texture {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => self.pad.texture = Some(ui.ctx().load_texture("brush_pad", img, egui::TextureOptions::LINEAR)),
            }
            self.pad.stamp = Some(key);
        }
        crate::wallpaper::exclude(r);
        if let Some(t) = &self.pad.texture {
            ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
        }
        if self.pad.strokes.is_empty() {
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "Draw here with the mouse or a pen",
                egui::FontId::proportional(crate::theme::text::BODY),
                theme::TEXT_MUTED,
            );
        }
        ui.painter().rect_stroke(r, 4.0, egui::Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Outside);
        ui.add_space(10.0);
    }
    fn cur(&mut self) -> &mut Brush {
        self.info.cur = self.info.cur.min(self.set.len() - 1);
        &mut self.set[self.info.cur]
    }
    fn look(&self) -> Look {
        let f = |c: [u8; 3]| c.map(|v| v as f32 / 255.0);
        Look { main: f(self.info.main), second: f(self.info.second), bg: self.info.bg }
    }
    fn saved(&mut self) -> &mut Vec<(std::path::PathBuf, Brush)> {
        // Paint saves into the same library: list it again when it changed.
        let rev = crate::gfx::brush::library::revision();
        if self.saved.is_none() || self.saved_rev != rev {
            self.saved = Some(crate::gfx::brush::library::list());
            self.saved_rev = rev;
        }
        self.saved.as_mut().unwrap()
    }

    fn run(&mut self, what: &str) {
        let b = self.cur().clone();
        let stem = b.file_stem();
        let set_name = if self.info.name.trim().is_empty() { "Brushes".to_string() } else { self.info.name.trim().to_string() };
        match what {
            "sut" => match sut::write(&b) {
                Ok(bytes) => {
                    let note = sut::picture_note(&b);
                    let tip = b.tip_picture().png(true);
                    let grain = b.mask(1).png(true);
                    let dual = b.mask(2).png(true);
                    let st = stem.clone();
                    files::save(
                        move || {
                            crate::ui::files::Dialog::new()
                                .set_title("Export for Clip Studio Paint")
                                .add_filter("Clip Studio sub tool", &["sut"])
                                .set_file_name(format!("{st}.sut"))
                        },
                        move |p| {
                            std::fs::write(p, &bytes).map_err(|e| e.to_string()).map_err(anyhow::Error::msg)?;
                            if let Some(n) = note {
                                let base = p.with_extension("");
                                for (extension, bytes) in [
                                    ("tip.png", &tip[..]),
                                    ("grain.png", &grain[..]),
                                    ("dual.png", &dual[..]),
                                    ("README.txt", n.as_bytes()),
                                ] {
                                    let side = base.with_extension(extension);
                                    std::fs::write(&side, bytes)
                                        .map_err(|e| anyhow::anyhow!("The .sut was saved, but {} was not: {e}", side.display()))?;
                                }
                                return Ok("Saved the .sut. Its pictures are beside it as PNGs (see README: Clip Studio can't take them inside a .sut)".into());
                            }
                            Ok("Saved the .sut. In Clip Studio: Sub tool menu > Import sub tool".into())
                        },
                    );
                }
                Err(e) => notify(Level::Error, format!("Could not make the .sut: {e}")),
            },
            "abr" => {
                let bytes = abr::write(std::slice::from_ref(&b));
                files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export for Photoshop")
                            .add_filter("Photoshop brush", &["abr"])
                            .set_file_name(format!("{stem}.abr"))
                    },
                    bytes,
                );
            }
            "brush" => {
                let bytes = procreate::brush(&b);
                files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export for Procreate")
                            .add_filter("Procreate brush", &["brush"])
                            .set_file_name(format!("{stem}.brush"))
                    },
                    bytes,
                );
            }
            "pack_abr" => {
                let bytes = abr::write(&self.set);
                files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export the set for Photoshop")
                            .add_filter("Photoshop brushes", &["abr"])
                            .set_file_name(format!("{set_name}.abr"))
                    },
                    bytes,
                );
            }
            "pack_brushset" => {
                let bytes = procreate::brushset(&set_name, &self.set);
                files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export the set for Procreate")
                            .add_filter("Procreate brush set", &["brushset"])
                            .set_file_name(format!("{set_name}.brushset"))
                    },
                    bytes,
                );
            }
            "pack_sut" | "pack_all" => {
                let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
                let o = zip::write::SimpleFileOptions::default();
                let mut notes = String::new();
                let all = what == "pack_all";
                let dir = if all { "Clip Studio Paint/" } else { "" };
                for b in &self.set {
                    let st = b.file_stem();
                    match sut::write(b) {
                        Ok(bytes) => {
                            let _ = z.start_file(format!("{dir}{st}.sut"), o);
                            let _ = z.write_all(&bytes);
                        }
                        Err(e) => notes += &format!("{st}: {e}\n"),
                    }
                    if let Some(n) = sut::picture_note(b) {
                        for (k, m) in [("tip", b.tip_picture()), ("grain", b.mask(1)), ("dual", b.mask(2))] {
                            let _ = z.start_file(format!("{dir}{st}.{k}.png"), o);
                            let _ = z.write_all(&m.png(true));
                        }
                        if notes.is_empty() {
                            notes += &n;
                        }
                    }
                }
                if !notes.is_empty() {
                    let _ = z.start_file(format!("{dir}README.txt"), o);
                    let _ = z.write_all(notes.as_bytes());
                }
                if all {
                    let _ = z.start_file(format!("Photoshop/{set_name}.abr"), o);
                    let _ = z.write_all(&abr::write(&self.set));
                    let _ = z.start_file(format!("Procreate/{set_name}.brushset"), o);
                    let _ = z.write_all(&procreate::brushset(&set_name, &self.set));
                }
                let bytes = z.finish().map(|c| c.into_inner()).unwrap_or_default();
                let name = if all { format!("{set_name} (all apps).zip") } else { format!("{set_name} (Clip Studio).zip") };
                files::save_bytes(
                    move || crate::ui::files::Dialog::new().set_title("Export the set").add_filter("Zip", &["zip"]).set_file_name(name),
                    bytes,
                );
            }
            "save_lib" => match crate::gfx::brush::library::save(&b) {
                Ok(_) => {
                    self.saved = None;
                    notify(Level::Success, format!("Saved \"{}\" to My brushes", b.name));
                }
                Err(e) => notify(Level::Error, format!("{e:#}")),
            },
            "new" => {
                self.set.push(Brush::default());
                self.info.cur = self.set.len() - 1;
            }
            "dup" => {
                let mut c = b.clone();
                c.uuid = model::new_uuid();
                c.name = format!("{} copy", c.name);
                self.set.insert(self.info.cur + 1, c);
                self.info.cur += 1;
            }
            "del" => {
                if self.set.len() > 1 {
                    self.set.remove(self.info.cur);
                    self.info.cur = self.info.cur.saturating_sub(1);
                }
            }
            "reset_all" | "reset_sec" => {
                let sec = SECTIONS[self.section.min(SECTIONS.len() - 1)];
                let cur = self.info.cur;
                for t in TABLE.iter().filter(|t| what == "reset_all" || t.sec == sec) {
                    self.set[cur].vals.reset(t.id);
                }
            }
            "replay" => {
                for p in self.prev.values_mut() {
                    p.dirty = true;
                }
                self.prev_key = None;
            }
            "import_kbrush" => files::pick_many("brush_kb", || {
                crate::ui::files::Dialog::new().set_title("Add Kiln brushes").add_filter("Kiln brush", &["kbrush"])
            }),
            "export_kbrush" => {
                let bytes = b.to_zip();
                files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Save the brush")
                            .add_filter("Kiln brush", &["kbrush"])
                            .set_file_name(format!("{stem}.kbrush"))
                    },
                    bytes,
                );
            }
            s if s.starts_with("preset:") => {
                let mut p = model::preset(&s[7..]);
                p.author = b.author.clone();
                self.set.push(p);
                self.info.cur = self.set.len() - 1;
            }
            s if s.starts_with("pic:") => {
                self.pending_pic = s[4..].parse().unwrap_or(0);
                files::pick("brush_pic", || {
                    crate::ui::files::Dialog::new()
                        .set_title("A picture for the brush (white or transparent = empty)")
                        .add_filter("Pictures", &crate::imgfmt::EXTS)
                });
            }
            _ => {}
        }
    }

    fn step_previews(&mut self, ctx: &egui::Context) {
        let b = self.set[self.info.cur.min(self.set.len() - 1)].clone();
        let look = self.look();
        let key = Some((b.clone(), look));
        let restart = self.prev_key != key;
        let scale = (CH as f32 * 0.16 / b.num(PS, "size").max(1.0)).min(1.0);
        if restart {
            self.prev_key = key;
            for p in self.prev.values_mut() {
                p.dirty = true;
            }
        }
        let busy = self.prev.len() < APPS.len()
            || self.prev.values().any(|p| p.dirty || p.tex.is_none() || p.done[0] < p.plan[0].len() || p.done[1] < p.plan[1].len());
        if !busy {
            return;
        }
        if restart || self.pics.is_none() {
            self.pics = Some(Pics { tip: b.tip_picture(), grain: b.mask(1), dual: b.mask(2) });
        }
        let pics = self.pics.take().unwrap();
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        for (app, _) in APPS {
            self.prev.entry(app).or_insert_with(Preview::new);
        }
        let playing = self.playing;
        let drawn: Vec<(u8, Option<Vec<u8>>)> = std::thread::scope(|scope| {
            let jobs: Vec<_> = self
                .prev
                .iter_mut()
                .map(|(app, pv)| {
                    let app = *app;
                    let (b, look, pics) = (&b, &look, &pics);
                    scope.spawn(move || {
                        if pv.dirty {
                            pv.plan = engine::plan(app, b, CW as f32, CH as f32, scale, look);
                            pv.bufs = [Buf::new(CW, CH), Buf::new(CW, CH)];
                            pv.done = [0, 0];
                            pv.t = 0.0;
                            pv.dirty = false;
                        }
                        let finished = pv.done[0] >= pv.plan[0].len() && pv.done[1] >= pv.plan[1].len();
                        if finished && pv.tex.is_some() {
                            return (app, None);
                        }
                        pv.t = if playing { pv.t + dt / DRAW_TIME } else { 1.0 };
                        let mut changed = false;
                        for s in 0..2 {
                            let n = pv.plan[s].len();
                            let to = ((pv.t.min(1.0) * n as f32).ceil() as usize).min(n);
                            if to > pv.done[s] {
                                engine::paint(app, b, pics, &mut pv.bufs[s], &pv.plan[s][pv.done[s]..to]);
                                pv.done[s] = to;
                                changed = true;
                            }
                        }
                        if !changed && pv.tex.is_some() {
                            return (app, None);
                        }
                        let done = [pv.done[0] >= pv.plan[0].len(), pv.done[1] >= pv.plan[1].len()];
                        (app, Some(engine::compose(app, b, &pv.bufs, look, &done, scale)))
                    })
                })
                .collect();
            jobs.into_iter().filter_map(|j| j.join().ok()).collect()
        });
        for (app, px) in drawn {
            let (Some(px), Some(pv)) = (px, self.prev.get_mut(&app)) else { continue };
            let img = egui::ColorImage::from_rgba_unmultiplied([CW, CH], &px);
            match &mut pv.tex {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => pv.tex = Some(ctx.load_texture(format!("brush_prev_{app}"), img, egui::TextureOptions::LINEAR)),
            }
            ctx.request_repaint();
        }
        self.pics = Some(pics);
    }

    fn pic_texture(&mut self, ctx: &egui::Context, slot: u8) -> egui::TextureId {
        let b = &self.set[self.info.cur.min(self.set.len() - 1)];
        let p = &b.pics[slot as usize];
        let key = (slot, p.builtin.clone(), p.png.len());
        if let Some(t) = self.pic_tex.get(&key) {
            return t.id();
        }
        let m = if slot == 0 { b.tip_picture() } else { b.mask(slot) };
        let px: Vec<u8> = m.a.iter().flat_map(|v| [235, 228, 218, *v]).collect();
        let t = crate::ui::texture::upload(
            ctx,
            format!("brush_pic_{slot}_{}", self.pic_tex.len()),
            [m.w, m.h],
            &px,
            egui::TextureOptions::LINEAR,
        );
        let id = t.id();
        self.pic_tex.insert(key, t);
        id
    }

    fn setting_row(&mut self, ui: &mut egui::Ui, s: &'static settings::S) {
        let ctx = ui.ctx().clone();
        ui.spacing_mut().slider_width = (ui.available_width() - theme::LABEL_W - BADGES_W - ROW_REST).min(SLIDER_MAX).max(SLIDER_MIN);
        ui.horizontal(|ui| {
            let changed = self.set[self.info.cur].vals.changed(s);
            let cell = egui::Layout::left_to_right(egui::Align::Center);
            let (dot, _) = ui.allocate_exact_size(vec2(8.0, CELL_H), egui::Sense::hover());
            if changed {
                ui.painter().circle_filled(dot.center(), 3.0, theme::ACCENT);
            }
            ui.allocate_ui_with_layout(vec2(theme::LABEL_W, CELL_H), cell, |ui| {
                // A cell keeps only the width its content uses unless told otherwise.
                ui.set_min_width(theme::LABEL_W);
                ui.add(
                    egui::Label::new(egui::RichText::new(s.label).color(if changed { theme::TEXT } else { theme::TEXT_SECONDARY }))
                        .truncate(),
                )
                .on_hover_text(s.help);
            });
            ui.allocate_ui_with_layout(vec2(BADGES_W, CELL_H), cell, |ui| {
                ui.set_min_width(BADGES_W);
                ui.spacing_mut().item_spacing.x = BADGE_GAP;
                badges(ui, s.apps);
            });
            let img_id = if let K::Img(slot) = s.k { Some(self.pic_texture(&ctx, slot)) } else { None };
            let mut import = false;
            let b = &mut self.set[self.info.cur];
            let v = &mut b.vals;
            match s.k {
                K::N(lo, hi, _, unit) => {
                    let mut x = v.num(s.id);
                    let mut sl = theme::slider(&mut x, lo..=hi).suffix(if unit.is_empty() { String::new() } else { format!(" {unit}") });
                    if hi - lo > 300.0 {
                        sl = sl.logarithmic(lo >= 0.0);
                    }
                    if ui.add(sl).changed() {
                        v.set(s.id, x);
                    }
                }
                K::B(_) => {
                    let mut x = v.on(s.id);
                    if crate::forge_ui::toggle(ui, &mut x, "", s.label) {
                        v.set(s.id, x as u8 as f32);
                    }
                }
                K::C(opts, _) => {
                    let mut x = v.pick(s.id).min(opts.len() - 1);
                    egui::ComboBox::from_id_salt(s.id).width(150.0).selected_text(opts[x]).show_ui(ui, |ui| {
                        for (i, o) in opts.iter().enumerate() {
                            ui.selectable_value(&mut x, i, *o);
                        }
                    });
                    if x != v.pick(s.id) {
                        v.set(s.id, x as f32);
                    }
                }
                K::D(..) => {}
                K::Img(slot) => {
                    let names: &[&str] = if slot == 1 { tips::GRAINS } else { tips::TIPS };
                    let pic = &mut b.pics[slot as usize];
                    let label = if !pic.png.is_empty() { "Your picture".to_string() } else { pic.builtin.clone() };
                    egui::ComboBox::from_id_salt(s.id).width(120.0).selected_text(label).show_ui(ui, |ui| {
                        for n in names {
                            if ui.selectable_label(pic.png.is_empty() && pic.builtin == *n, *n).clicked() {
                                pic.builtin = n.to_string();
                                pic.png.clear();
                            }
                        }
                        ui.separator();
                        if crate::theme::btn(ui, "Import picture…").clicked() {
                            import = true;
                        }
                    });
                    let id = img_id.unwrap_or_default();
                    let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 3.0, theme::BACKGROUND);
                    ui.painter().image(id, r.shrink(2.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
                }
            }
            if let (true, K::Img(slot)) = (import, s.k) {
                self.todo.push(format!("pic:{slot}"));
            }
            if changed && !matches!(s.k, K::Img(_)) && crate::theme::small(ui, "↺").on_hover_text("Back to default").clicked() {
                self.set[self.info.cur].vals.reset(s.id);
            }
        });
        if let K::D(..) = s.k {
            self.dyn_row(ui, s);
        }
    }

    fn dyn_row(&mut self, ui: &mut egui::Ui, s: &'static settings::S) {
        let v = &mut self.set[self.info.cur].vals;
        let mut d: Dyn = v.dynm(s.id);
        let before = d;
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.spacing_mut().item_spacing.x = 3.0;
            for (bit, label, tip, apps) in SOURCES {
                if apps & s.apps == 0 {
                    continue;
                }
                let on = d.src & bit != 0;
                let names: Vec<&str> = APPS.iter().filter(|(a, _)| apps & s.apps & a != 0).map(|(_, n)| *n).collect();
                if ui.selectable_label(on, label).on_hover_text(format!("{tip}. In: {}", names.join(", "))).clicked() {
                    d.src ^= bit;
                }
            }
        });
        if d.src != 0 {
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.label(egui::RichText::new("Min").color(theme::TEXT_MUTED));
                let mut m = d.min * 100.0;
                if ui.add(theme::slider(&mut m, 0.0..=100.0).suffix("%")).changed() {
                    d.min = m / 100.0;
                }
                if d.src & settings::RAND != 0 {
                    ui.label(egui::RichText::new("Jitter").color(theme::TEXT_MUTED));
                    let mut j = d.jitter * 100.0;
                    if ui.add(theme::drag_value(&mut j).range(0.0..=100.0).suffix("%")).changed() {
                        d.jitter = j / 100.0;
                    }
                }
                ui.label(egui::RichText::new("Curve").color(theme::TEXT_MUTED))
                    .on_hover_text("1 is even. Below 1 reacts to light pressure, above 1 only to strong pressure");
                ui.add(theme::drag_value(&mut d.curve).range(0.2..=5.0).speed(0.02));
            });
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(CURVE_W), CURVE_H), egui::Sense::hover());
            let p = ui.painter();
            p.rect_filled(r, 4.0, theme::BACKGROUND);
            let pts: Vec<egui::Pos2> = (0..=32)
                .map(|i| {
                    let x = i as f32 / 32.0;
                    let y = d.min + (1.0 - d.min) * x.powf(d.curve);
                    pos2(r.left() + x * r.width(), r.bottom() - y * r.height())
                })
                .collect();
            p.add(egui::Shape::line(pts, Stroke::new(1.5, theme::ACCENT)));
            p.text(
                r.left_bottom() + vec2(4.0, -2.0),
                egui::Align2::LEFT_BOTTOM,
                "light",
                egui::FontId::new(theme::text::SMALL, theme::medium()),
                theme::TEXT_MUTED,
            );
            p.text(
                r.right_bottom() + vec2(-4.0, -2.0),
                egui::Align2::RIGHT_BOTTOM,
                "hard press",
                egui::FontId::new(theme::text::SMALL, theme::medium()),
                theme::TEXT_MUTED,
            );
        }
        if d != before {
            v.d.insert(s.id.to_string(), d);
        }
    }
}

impl Tab for Brushes {
    fn undo_restore(&mut self, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        let (filter, search, section, changed) = (self.filter, self.search.clone(), self.section, self.only_changed);
        self.load_entries(e, cx);
        self.filter = filter;
        self.search = search;
        self.section = section;
        self.only_changed = changed;
    }
    fn shell_undo(&self) -> bool {
        true
    }
    fn id(&self) -> &'static str {
        "brushes"
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        self.set = vec![model::preset("Watercolor"), model::preset("Chalk")];
        self.playing = false;
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        // A brush Paint sent here: selected if the set holds it unchanged, else added beside it, so edits made
        // here are never replaced.
        if let Some(b) = crate::gfx::brush::library::take_for_editor() {
            self.info.cur = match self.set.iter().position(|x| x.same_as(&b)) {
                Some(k) => k,
                None => {
                    self.set.push(b);
                    self.set.len() - 1
                }
            };
        }
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "brushes_name");
        }
        let ctx = ui.ctx().clone();
        if self.set.is_empty() {
            self.set.push(Brush::default());
        }
        self.info.cur = self.info.cur.min(self.set.len() - 1);
        if let Some(p) = files::take("brush_pic") {
            match std::fs::read(&p) {
                Ok(bytes) if tips::Mask::from_png(&bytes).is_some() => {
                    let slot = self.pending_pic as usize;
                    self.cur().pics[slot].png = bytes;
                }
                _ => notify(Level::Warn, "That picture could not be read. Use a PNG, JPG, WebP, GIF or BMP file"),
            }
        }
        if let Some(ps) = files::take_many("brush_kb") {
            for p in ps {
                match std::fs::read(&p).ok().and_then(|b| Brush::from_zip(&b)) {
                    Some(b) => self.set.push(b),
                    None => notify(Level::Warn, format!("{} is not a Kiln brush", p.display())),
                }
            }
            self.info.cur = self.set.len() - 1;
        }

        let is_saved = {
            let cur = self.set[self.info.cur].clone();
            self.saved().iter().any(|(_, x)| x.same_as(&cur))
        };
        egui::Panel::top("br_top").frame(theme::bar_card()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = crate::theme::size::GAP_M;
                let n_set = self.set.len();
                let b = &mut self.set[self.info.cur];
                ui.add(
                    egui::TextEdit::singleline(&mut b.name)
                        .id(egui::Id::unique("brushes_name"))
                        .desired_width(170.0)
                        .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold())),
                )
                .on_hover_text("Brush name");
                ui.label(egui::RichText::new("by").color(theme::TEXT_MUTED));
                ui.add(egui::TextEdit::singleline(&mut b.author).desired_width(130.0).hint_text("Author"))
                    .on_hover_text("Written into the exported brush");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let r = theme::primary_button(
                        ui,
                        "export",
                        "Export",
                        "Save this brush or the whole set for Clip Studio Paint, Photoshop or Procreate",
                    );
                    let mut want: Option<&str> = None;
                    crate::theme::export_window(&r, |ui| {
                        ui.set_min_width(300.0);
                        theme::section(ui, "This brush");
                        for (id, l, ext) in [
                            ("export_kbrush", "Kiln brush…", ".kbrush"),
                            ("sut", "Clip Studio Paint brush…", ".sut"),
                            ("abr", "Photoshop brush…", ".abr"),
                            ("brush", "Procreate brush…", ".brush"),
                        ] {
                            if export_row(ui, l, ext) {
                                want = Some(id);
                                ui.close();
                            }
                        }
                        theme::section(ui, &format!("Whole set · {n_set} brushes"));
                        for (id, l, ext) in [
                            ("pack_brushset", "Procreate set…", ".brushset"),
                            ("pack_abr", "Photoshop set…", ".abr"),
                            ("pack_sut", "Zip of .sut files…", ".zip"),
                            ("pack_all", "All three apps…", ".zip"),
                        ] {
                            if export_row(ui, l, ext) {
                                want = Some(id);
                                ui.close();
                            }
                        }
                    });
                    theme::more_menu(ui, "More", |ui| {
                        if crate::theme::btn(ui, "Duplicate brush").clicked() {
                            want = Some("dup");
                            ui.close();
                        }
                        if crate::theme::btn_if(ui, n_set > 1, crate::theme::danger("Delete brush"))
                            .on_disabled_hover_text("The last one has to stay")
                            .clicked()
                        {
                            want = Some("del");
                            ui.close();
                        }
                        ui.separator();
                        if crate::theme::btn(ui, "Add .kbrush files…").clicked() {
                            want = Some("import_kbrush");
                            ui.close();
                        }
                    });
                    let (dot, word, col) = if is_saved { ("●", "Saved", theme::SUCCESS) } else { ("●", "Not saved", theme::WARNING) };
                    ui.label(egui::RichText::new(format!("{dot} {word}")).small().color(col))
                        .on_hover_text(if is_saved { "This brush is in My brushes as it is now" } else { "Changed since it was last saved to My brushes" });
                    if theme::quiet_button(ui, "+ Save to My brushes", "Keep this brush for every set (stored in Kiln, listed on the left)")
                        .clicked()
                    {
                        want = Some("save_lib");
                    }
                    if let Some(w) = want {
                        self.todo.push(w.to_string());
                    }
                });
            })
        });

        let mut want_set: Option<String> = None;
        let mut budget = 3u8;
        let n_now = self.set.len();
        let shelf = self.shelf.get_or_insert_with(crate::gfx::brush::library::Shelf::load).clone();
        let mine: Vec<(std::path::PathBuf, Brush)> = {
            let saved = self.saved();
            shelf
                .arrange(saved.iter().map(|(_, b)| b).collect())
                .iter()
                .filter_map(|b| saved.iter().find(|(_, x)| x.uuid == b.uuid).map(|(p, x)| (p.clone(), x.clone())))
                .collect()
        };
        let set_name = self.info.name.clone();
        {
            let mut footer = |ui: &mut egui::Ui| {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = crate::theme::size::GAP_S;
                    let r = crate::theme::icon_btn_tinted(ui, true, "plus", theme::SUCCESS, "New brush: empty or from a ready-made one");
                    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClick).show(|ui| {
                        if crate::theme::btn(ui, "Empty brush").clicked() {
                            want_set = Some("new".into());
                        }
                        ui.separator();
                        ui.label(egui::RichText::new("Start from").small().color(theme::TEXT_MUTED));
                        for p in PRESETS {
                            if crate::theme::btn_any(ui, *p).clicked() {
                                want_set = Some(format!("preset:{p}"));
                            }
                        }
                    });
                    if crate::theme::icon_btn_tinted(ui, true, "folder", theme::GROUP_3, "Add .kbrush files to this set").clicked() {
                        want_set = Some("import_kbrush".into());
                    }
                    if crate::theme::icon_btn_tinted(ui, true, "duplicate", theme::GROUP_2, "Duplicate this brush").clicked() {
                        want_set = Some("dup".into());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::theme::icon_btn_tinted(ui, n_now > 1, "delete", theme::DANGER, "Delete this brush (the last one has to stay)")
                            .clicked()
                        {
                            want_set = Some("del".into());
                        }
                    });
                });
            };
            let sp = PanelSpec { footer: true, ..spec("br_set", SET_TAB) };
            let parts = dock::Parts { footer: Some(&mut footer), ..Default::default() };
            crate::ui::dock::movable::movable(
                ui,
                "br_set",
                crate::ui::dock::Edge::Left,
                crate::theme::size::DOCK_NARROW,
                &sp,
                parts,
                |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let head = if set_name.trim().is_empty() { "This set".to_string() } else { format!("This set · {set_name}") };
                        sec_head(ui, &head, n_now, &mut self.fold_set);
                        if !self.fold_set {
                            for i in 0..n_now {
                                let b = self.set[i].clone();
                                let tex = self.thumb(&ctx, &format!("s{i}"), &b, &mut budget);
                                if brush_row(ui, &b.name, tex, i == self.info.cur, None).0.clicked() {
                                    self.info.cur = i;
                                }
                            }
                        }
                        sec_head(ui, "My brushes · all projects", mine.len(), &mut self.fold_mine);
                        if !self.fold_mine {
                            if mine.is_empty() {
                                ui.add_space(crate::theme::size::GAP_S);
                                ui.label(egui::RichText::new("None yet. Save a brush to keep it for every set.").small().color(theme::TEXT_MUTED));
                            }
                            for (p, b) in &mine {
                                let tex = self.thumb(&ctx, &format!("m{}", b.uuid), b, &mut budget);
                                let fav = shelf.is_favourite(&b.uuid);
                                let (resp, star) = brush_row(ui, &b.name, tex, false, Some(fav));
                                let resp = resp.on_hover_text("Click to add a copy to this set. Right-click to remove it from My brushes");
                                if star.is_some_and(|s| s.clicked()) {
                                    let sh = self.shelf.get_or_insert_with(crate::gfx::brush::library::Shelf::load);
                                    sh.toggle_favourite(&b.uuid);
                                    if let Err(e) = sh.save() {
                                        notify(Level::Error, format!("{e:#}"));
                                    }
                                } else if resp.clicked() {
                                    let mut nb = b.clone();
                                    nb.uuid = model::new_uuid();
                                    self.set.push(nb);
                                    self.info.cur = self.set.len() - 1;
                                }
                                resp.context_menu(|ui| {
                                    if crate::theme::btn(ui, "Remove from My brushes").clicked() {
                                        if let Err(e) = crate::gfx::brush::library::remove(p) {
                                            notify(Level::Error, format!("{e:#}"));
                                        }
                                        self.saved = None;
                                        ui.close();
                                    }
                                });
                            }
                        }
                    });
                },
            );
        }
        if let Some(w) = want_set {
            self.todo.push(w);
        }

        let q = self.search.to_lowercase();
        let cur = self.info.cur;
        let rows_of = |this: &Self, sec: &str, search: bool| -> Vec<&'static settings::S> {
            TABLE
                .iter()
                .filter(|s| {
                    (search || s.sec == sec)
                        && s.apps & this.filter != 0
                        && (!search || s.label.to_lowercase().contains(&q) || s.help.to_lowercase().contains(&q))
                        && (!this.only_changed || this.set[cur].vals.changed(s))
                })
                .collect()
        };

        let n_changed_secs = SECTIONS.iter().filter(|sec| TABLE.iter().any(|s| s.sec == **sec && self.set[cur].vals.changed(s))).count();
        let mut want_cat: Option<&'static str> = None;
        let search = std::cell::RefCell::new(std::mem::take(&mut self.search));
        {
            let mut search_box = |ui: &mut egui::Ui| {
                ui.add_sized(
                    vec2(ui.available_width(), crate::theme::size::CONTROL),
                    egui::TextEdit::singleline(&mut *search.borrow_mut()).hint_text("Search settings"),
                );
            };
            let mut footer = |ui: &mut egui::Ui| {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let note = match n_changed_secs {
                        0 => "Nothing changed".to_string(),
                        1 => "1 section changed".to_string(),
                        n => format!("{n} sections changed"),
                    };
                    ui.label(egui::RichText::new(note).small().color(theme::TEXT_MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::theme::btn_if(ui, n_changed_secs > 0, "Reset all").on_disabled_hover_text("No setting differs from the default").clicked() {
                            want_cat = Some("reset_all");
                        }
                    });
                });
            };
            let sp = PanelSpec { control_rows: 1, footer: true, ..spec("br_cats", CATS_TAB) };
            let parts = dock::Parts { controls: Some(&mut search_box), footer: Some(&mut footer), ..Default::default() };
            crate::ui::dock::movable::movable(
                ui,
                "br_cats",
                crate::ui::dock::Edge::Left,
                crate::theme::size::DOCK_NARROW,
                &sp,
                parts,
                |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (i, sec) in SECTIONS.iter().enumerate() {
                            let n = rows_of_static(sec, self.filter, self.only_changed, &self.set[cur], "").len();
                            let changed = TABLE.iter().filter(|s| s.sec == *sec && self.set[cur].vals.changed(s)).count();
                            let sel = search.borrow().is_empty() && self.section == i;
                            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), egui::Sense::click());
                            let p = ui.painter();
                            if sel {
                                p.rect_filled(r, 0.0, theme::SELECTED);
                            } else if resp.hovered() && n > 0 {
                                p.rect_filled(r, 0.0, theme::CONTROL);
                            }
                            let dim = n == 0;
                            theme::glyph(
                                p,
                                sec_glyph(sec),
                                pos2(r.left() + 20.0, r.center().y),
                                if dim { theme::TEXT_MUTED.gamma_multiply(0.5) } else { theme::GROUP_5 },
                            );
                            p.text(
                                pos2(r.left() + 38.0, r.center().y),
                                egui::Align2::LEFT_CENTER,
                                sec_label(sec),
                                egui::FontId::new(crate::theme::text::BODY, if sel { theme::semibold() } else { theme::medium() }),
                                if dim {
                                    theme::TEXT_MUTED.gamma_multiply(0.6)
                                } else if sel {
                                    theme::TEXT
                                } else {
                                    theme::TEXT_SECONDARY
                                },
                            );
                            if changed > 0 {
                                p.circle_filled(pos2(r.right() - 12.0, r.center().y), 3.0, theme::ACCENT);
                            }
                            let resp = if changed > 0 { resp.on_hover_text(format!("{changed} changed")) } else { resp };
                            if resp.clicked() && n > 0 {
                                self.section = i;
                                search.borrow_mut().clear();
                            }
                        }
                    });
                },
            );
        }
        self.search = search.into_inner();
        if let Some(w) = want_cat {
            self.todo.push(w.into());
        }

        egui::Panel::left("br_props").default_size(PROPS_W).size_range(PROPS_MIN_W..=PROPS_MAX_W).frame(theme::flush_dock()).show(
            ui,
            |ui| {
                let sec_name = if self.search.is_empty() { sec_label(SECTIONS[self.section.min(SECTIONS.len() - 1)]) } else { "Search results" };
                let tabs = [PanelTab { glyph: "brush", name: sec_name, colour: theme::GROUP_4 }];
                let sp = PanelSpec { id: "br_props", tabs: &tabs, active: 0, menu: false, fold: false, control_rows: 1, footer: true };
                let mut filter = self.filter;
                let mut only_changed = self.only_changed;
                let sec_changed = TABLE.iter().any(|s| s.sec == SECTIONS[self.section.min(SECTIONS.len() - 1)] && self.set[cur].vals.changed(s));
                let mut want_reset = false;
                let mut chips = |ui: &mut egui::Ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = crate::theme::size::GAP_S;
                        let mut chip = |ui: &mut egui::Ui, on: bool, label: &str, tip: &str| {
                            ui.add(egui::Button::selectable(on, egui::RichText::new(label).size(theme::text::SMALL)).min_size(vec2(0.0, 20.0)))
                                .on_hover_text(tip)
                                .clicked()
                        };
                        if chip(ui, filter == ALL, "All apps", "Every setting") {
                            filter = ALL;
                        }
                        for (app, label, _) in PILLS {
                            let name = APPS.iter().find(|(a, _)| *a == app).map_or("", |(_, n)| *n);
                            if chip(ui, filter == app, label, &format!("Only the settings {name} has")) {
                                filter = if filter == app { ALL } else { app };
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.checkbox(&mut only_changed, "Changed only").on_hover_text("Only the settings you changed");
                        });
                    });
                };
                let mut footer = |ui: &mut egui::Ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("Badges show which apps read the setting").small().color(theme::TEXT_MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::theme::btn_if(ui, sec_changed, "Reset section").on_disabled_hover_text("Nothing in this section is changed").clicked() {
                                want_reset = true;
                            }
                        });
                    });
                };
                let parts = dock::Parts { controls: Some(&mut chips), footer: Some(&mut footer), ..Default::default() };
                let out = dock::show(ui, &sp, parts, |ui| {
                    let searching = !self.search.is_empty();
                    self.section = self.section.min(SECTIONS.len() - 1);
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        if searching {
                            let mut any = false;
                            for sec in SECTIONS {
                                let rows: Vec<&'static settings::S> =
                                    rows_of(self, sec, true).into_iter().filter(|s| s.sec == *sec).collect();
                                if rows.is_empty() {
                                    continue;
                                }
                                any = true;
                                theme::section(ui, sec_label(sec));
                                for s in rows {
                                    self.setting_row(ui, s);
                                }
                            }
                            if !any {
                                ui.add_space(crate::theme::size::GAP_L);
                                ui.label(egui::RichText::new("No setting matches").color(theme::TEXT_MUTED));
                            }
                        } else {
                            let rows = rows_of(self, SECTIONS[self.section], false);
                            let apps = rows.iter().fold(0, |m, s| m | s.apps);
                            if apps != ALL && apps != 0 {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Only in").small().color(theme::TEXT_MUTED));
                                    badges(ui, apps);
                                });
                            }
                            if rows.is_empty() {
                                ui.add_space(crate::theme::size::GAP_L);
                                ui.label(
                                    egui::RichText::new(if self.only_changed {
                                        "Nothing changed here"
                                    } else {
                                        "None of these exist in the chosen app"
                                    })
                                    .color(theme::TEXT_MUTED),
                                );
                            }
                            for s in rows {
                                self.setting_row(ui, s);
                            }
                        }
                    });
                });
                drop(out);
                self.filter = filter;
                self.only_changed = only_changed;
                if want_reset {
                    self.todo.push("reset_sec".into());
                }
            },
        );

        egui::CentralPanel::default().frame(theme::flush_dock()).show(ui, |ui| {
            dock::show(ui, &spec("br_previews", PREVIEW_TAB), Default::default(), |ui| {
                self.step_previews(&ctx);
                let b = self.set[self.info.cur].clone();
                let scale = (CH as f32 * 0.16 / b.num(PS, "size").max(1.0)).min(1.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .add(egui::Button::selectable(self.show_pad, "Drawing pad").min_size(vec2(0.0, 26.0)))
                        .on_hover_text("Draw your own strokes with the mouse or a pen and see them in every app's way")
                        .clicked()
                    {
                        self.show_pad = !self.show_pad;
                    }
                    if theme::tool_button(
                        ui,
                        if self.playing { "stop" } else { "play" },
                        false,
                        if self.playing { "Show finished strokes" } else { "Draw slowly" },
                        "",
                        "Draw the strokes slowly after every change, or show them finished at once",
                    )
                    .clicked()
                    {
                        self.playing = !self.playing;
                    }
                    if theme::tool_button(ui, "loop", false, "Redraw", "", "Draw the strokes again").clicked() {
                        self.todo.push("replay".into());
                    }
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Ink").color(theme::TEXT_SECONDARY));
                    ui.color_edit_button_srgb(&mut self.info.main).on_hover_text("Main colour");
                    ui.label(egui::RichText::new("Paper").color(theme::TEXT_SECONDARY));
                    ui.color_edit_button_srgb(&mut self.info.second).on_hover_text("Second colour (sub / background colour)");
                    ui.add_space(8.0);
                    theme::segmented(
                        ui,
                        &mut self.info.bg,
                        &[
                            (1, "Dark", "Dark background"),
                            (0, "Paper", "Light paper"),
                            (2, "Canvas", "Colourful background, to see transparency"),
                        ],
                    );
                    if scale < 0.999 {
                        ui.label(egui::RichText::new(format!("shown at {:.0}%", scale * 100.0)).small().color(theme::TEXT_MUTED));
                    }
                });
                ui.add_space(6.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if self.show_pad {
                        self.draw_pad(ui, &b, scale);
                        ui.add_space(crate::theme::size::GAP_M);
                    }
                    let gap = 10.0;
                    let cell_w = ((ui.available_width() - gap) / 2.0).floor().max(120.0);
                    let img_h = cell_w * CH as f32 / CW as f32;
                    let order = [settings::KILN, settings::CSP, settings::PS, settings::PC];
                    for pair in order.chunks(2) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for &app in pair {
                                let k = APPS.iter().position(|(a, _)| *a == app).unwrap_or(0);
                                let name = APPS[k].1;
                                let label = PILLS.iter().find(|(a, _, _)| *a == app).map_or("", |(_, l, _)| *l);
                                let label = if app == settings::KILN { "Kiln Paint" } else { label };
                                let ignored = TABLE.iter().filter(|s| s.apps & app == 0 && b.vals.changed(s)).count();
                                let h = 26.0 + if self.show_apps[k] { img_h } else { 0.0 };
                                ui.allocate_ui_with_layout(vec2(cell_w, h), egui::Layout::top_down(egui::Align::Min), |ui| {
                                    ui.set_width(cell_w);
                                    ui.horizontal(|ui| {
                                        let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
                                        badge(ui.painter(), app, r, self.show_apps[k]);
                                        ui.label(
                                            egui::RichText::new(label)
                                                .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold()))
                                                .color(if self.show_apps[k] { theme::TEXT } else { theme::TEXT_MUTED }),
                                        )
                                        .on_hover_text(name);
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if theme::eye_toggle(ui, self.show_apps[k])
                                                .on_hover_text(if self.show_apps[k] {
                                                    format!("Hide the {name} preview")
                                                } else {
                                                    format!("Show the {name} preview")
                                                })
                                                .clicked()
                                            {
                                                self.show_apps[k] = !self.show_apps[k];
                                            }
                                            if ignored > 0 {
                                                ui.label(egui::RichText::new(format!("{ignored} not here")).small().color(theme::WARNING))
                                                    .on_hover_text(format!(
                                                        "Your changes that {name} does not have:\n{}",
                                                        TABLE
                                                            .iter()
                                                            .filter(|s| s.apps & app == 0 && b.vals.changed(s))
                                                            .map(|s| s.label)
                                                            .collect::<Vec<_>>()
                                                            .join("\n")
                                                    ));
                                            } else {
                                                ui.label(
                                                    egui::RichText::new(if app == settings::KILN { "this app" } else { "export preview" })
                                                        .small()
                                                        .color(theme::TEXT_MUTED),
                                                );
                                            }
                                        });
                                    });
                                    if self.show_apps[k] {
                                        let (r, _) = ui.allocate_exact_size(vec2(cell_w, img_h), egui::Sense::hover());
                                        crate::wallpaper::exclude(r);
                                        if let Some(t) = self.prev.get(&app).and_then(|p| p.tex.as_ref()) {
                                            ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
                                        }
                                        let lab = |y: f32, t: &str| {
                                            ui.painter().text(
                                                pos2(r.left() + 6.0, r.top() + r.height() * y),
                                                egui::Align2::LEFT_TOP,
                                                t,
                                                egui::FontId::new(crate::theme::text::SMALL, theme::medium()),
                                                theme::a(theme::TEXT_MUTED, 200),
                                            );
                                        };
                                        lab(0.02, "Pressure");
                                        lab(0.52, "Tilt");
                                    }
                                });
                            }
                        });
                        ui.add_space(crate::theme::size::GAP_M);
                    }
                });
            });
        });
        for t in std::mem::take(&mut self.todo) {
            self.run(&t);
        }
        if self.seen.0 != self.set || self.seen.1 != self.info {
            self.rev += 1;
            self.seen = (self.set.clone(), self.info.clone());
            let list = self.assets();
            crate::project::assets::provide("brushes", list);
        }
    }
    fn help(&self) -> &'static str {
        "Pick a category in the second column, change its settings in the middle: each one shows the badge of every app that has it (Clip Studio, Photoshop, Procreate)\nThe drawing pad on the right shows the brush as each app would draw it: a pressure stroke and a tilt stroke, redrawn after every change\nThe set on the left is one pack: Export (top right) > The whole set writes .brushset, .abr or a zip of .sut\nSave to My brushes keeps a brush for every set; brushes also appear in Assets"
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let mut v = vec![("set.json".to_string(), serde_json::to_vec(&self.info).unwrap_or_default())];
        for (i, b) in self.set.iter().enumerate() {
            v.push((format!("brush_{i:03}.kbrush"), b.to_zip()));
        }
        v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Brushes { rev, ..Brushes::fresh() };
        let mut names: Vec<&String> = e.keys().filter(|k| k.starts_with("brush_") && k.ends_with(".kbrush")).collect();
        names.sort();
        let set: Vec<Brush> = names.iter().filter_map(|k| Brush::from_zip(&e[*k])).collect();
        if !set.is_empty() {
            self.set = set;
        }
        if let Some(i) = e.get("set.json").and_then(|b| crate::project::parse(b)) {
            self.info = i;
        }
        self.seen = (self.set.clone(), self.info.clone());
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Brushes { rev, ..Brushes::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("kbrush")) {
            if let Some(b) = std::fs::read(p).ok().and_then(|b| Brush::from_zip(&b)) {
                self.set.push(b);
                self.info.cur = self.set.len() - 1;
                return true;
            }
        }
        false
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Export for Clip Studio (.sut)", "sut"),
            ("Export for Photoshop (.abr)", "abr"),
            ("Export for Procreate (.brush)", "brush"),
            ("Export the set for Procreate (.brushset)", "pack_brushset"),
            ("Export the set for all apps", "pack_all"),
            ("Save to My brushes", "save_lib"),
            ("New brush", "new"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        self.todo.push(id.to_string());
    }
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        for b in &self.set {
            let fresh = model::preset("Inking pen");
            crate::project::assets::mark_starter(
                "brushes",
                &b.name,
                b.name == fresh.name && b.author == fresh.author && b.vals == fresh.vals && b.pics == fresh.pics,
            );
        }
        self.set
            .iter()
            .map(|b| {
                let b = b.clone();
                crate::project::assets::Provided {
                    source: "brushes".into(),
                    kind: crate::project::assets::Kind::Other,
                    name: b.name.clone(),
                    detail: "Brush for Clip Studio, Photoshop and Procreate".into(),
                    files: std::sync::Arc::new(move || {
                        let st = b.file_stem();
                        let mut v = vec![
                            (format!("{st}.brush"), procreate::brush(&b)),
                            (format!("{st}.abr"), abr::write(std::slice::from_ref(&b))),
                            (format!("{st}.kbrush"), b.to_zip()),
                        ];
                        if let Ok(s) = sut::write(&b) {
                            v.push((format!("{st}.sut"), s));
                        }
                        v
                    }),
                }
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/brushes/tabs/brushes/tests.rs"]
mod tests;
