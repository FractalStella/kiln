mod abr;
mod bplist;
mod pc_defaults;
mod procreate;
mod sut;
pub use crate::gfx::brush::badge::badge;
pub use crate::gfx::brush::{engine, model, settings, tips};

use crate::gfx::brush::settings::key;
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
const BADGE_GAP: f32 = theme::SPACE_XS;
/// The name and badge cells have fixed widths, so every row's control starts at the same x.
const BADGES_W: f32 = APPS.len() as f32 * (BADGE + BADGE_GAP) - BADGE_GAP;
const CELL_H: f32 = 18.0;
/// The row besides its name, badges and slider: the widest value box with Kiln's theme (a changed Angle, Spacing
/// or Size at the end of its range), Back to default and the gaps; every_settings_section_fits_its_panel checks it.
const ROW_REST: f32 = 140.0;
const SLIDER_MIN: f32 = 60.0;
const SLIDER_MAX: f32 = 220.0;
/// The settings panel's card margins (31 px) and solid scroll bar (14 px).
const PANEL_CHROME: f32 = 45.0;
/// The narrowest settings panel where a changed row still fits whole.
const PROPS_MIN_W: f32 = theme::LABEL_W + BADGES_W + ROW_REST + SLIDER_MIN + PANEL_CHROME;
/// Opens a little wider than the narrowest, so the sliders keep some travel.
const PROPS_W: f32 = 480.0;
const PROPS_MAX_W: f32 = 640.0;

fn badges(ui: &mut egui::Ui, apps: u8) {
    for (app, name) in APPS {
        if apps & app == 0 {
            continue;
        }
        let (r, resp) = ui.allocate_exact_size(vec2(BADGE, BADGE), egui::Sense::hover());
        badge(ui.painter(), app, r, true);
        resp.on_hover_text(name);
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
        }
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
        let scale = (CH as f32 * 0.16 / b.num(PS, key::SIZE).max(1.0)).min(1.0);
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
                ui.add(egui::TextEdit::singleline(&mut b.author).desired_width(110.0).hint_text("Author"))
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
                        ui.set_min_width(270.0);
                        theme::section(ui, "This brush");
                        for (id, l) in [
                            ("sut", "Clip Studio Paint (.sut)…"),
                            ("abr", "Photoshop (.abr)…"),
                            ("brush", "Procreate (.brush)…"),
                            ("export_kbrush", "Kiln brush (.kbrush)…"),
                        ] {
                            if crate::theme::btn_any(ui, l).clicked() {
                                want = Some(id);
                                ui.close();
                            }
                        }
                        theme::section(ui, &format!("The whole set ({n_set})"));
                        for (id, l) in [
                            ("pack_brushset", "Procreate set (.brushset)…"),
                            ("pack_abr", "Photoshop set (.abr)…"),
                            ("pack_sut", "Clip Studio set (.zip of .sut)…"),
                            ("pack_all", "All three apps (.zip)…"),
                        ] {
                            if crate::theme::btn_any(ui, l).clicked() {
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
                    let cur = self.set.get(self.info.cur).cloned();
                    let unsaved = cur.is_some_and(|c| self.saved().iter().find(|(_, x)| x.uuid == c.uuid).is_some_and(|(_, x)| *x != c));
                    let (label, tip) = if unsaved {
                        (
                            "Save to My brushes •",
                            "Unsaved changes: save them to the library, where Paint picks them up (stored in Kiln, listed on the left)",
                        )
                    } else {
                        ("Save to My brushes", "Keep this brush for every set (stored in Kiln, listed on the left)")
                    };
                    if theme::quiet_button(ui, label, tip).clicked() {
                        want = Some("save_lib");
                    }
                    if let Some(w) = want {
                        self.todo.push(w.to_string());
                    }
                });
            })
        });

        crate::ui::dock::movable::movable(
            ui,
            "br_set",
            crate::ui::dock::Edge::Left,
            crate::theme::size::DOCK_NARROW,
            &spec("br_set", SET_TAB),
            Default::default(),
            |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    theme::section(ui, "This set");
                    ui.add(egui::TextEdit::singleline(&mut self.info.name).hint_text("Set name").desired_width(f32::INFINITY))
                        .on_hover_text("Name of the pack when you export the whole set");
                    ui.add_space(crate::theme::size::GAP_S);
                    for i in 0..self.set.len() {
                        let n = self.set[i].name.clone();
                        if ui.add_sized([ui.available_width(), 24.0], egui::Button::selectable(i == self.info.cur, n)).clicked() {
                            self.info.cur = i;
                        }
                    }
                    if self.set.len() > 1 {
                        let name = self.set.get(self.info.cur).map(|b| b.name.clone()).unwrap_or_default();
                        if theme::delete_twice(ui, "brush", &name) {
                            self.todo.push("del".into());
                        }
                    }
                    ui.add_space(crate::theme::size::GAP_S);
                    ui.menu_button("+ New brush", |ui| {
                        if crate::theme::btn(ui, "Empty brush").clicked() {
                            self.todo.push("new".into());
                            ui.close();
                        }
                        ui.separator();
                        ui.label(egui::RichText::new("Start from").small().color(theme::TEXT_MUTED));
                        for p in PRESETS {
                            if crate::theme::btn_any(ui, *p).clicked() {
                                self.todo.push(format!("preset:{p}"));
                                ui.close();
                            }
                        }
                    });
                    theme::section(ui, "My brushes");
                    let mut add = None;
                    let mut del = None;
                    let shelf = self.shelf.get_or_insert_with(crate::gfx::brush::library::Shelf::load).clone();
                    let mut star = None;
                    let list: Vec<(std::path::PathBuf, String, String)> = {
                        let saved = self.saved();
                        shelf
                            .arrange(saved.iter().map(|(_, b)| b).collect())
                            .iter()
                            .filter_map(|b| {
                                saved.iter().find(|(_, x)| x.uuid == b.uuid).map(|(p, x)| (p.clone(), x.name.clone(), x.uuid.clone()))
                            })
                            .collect()
                    };
                    if list.is_empty() {
                        ui.label(egui::RichText::new("None yet").small().color(theme::TEXT_MUTED));
                    }
                    for (p, n, u) in list.iter() {
                        ui.horizontal(|ui| {
                            if crate::theme::icon_btn(ui, "plus", "").on_hover_text("Add to this set").clicked() {
                                add = Some(u.clone());
                            }
                            ui.label(n);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if crate::theme::icon_btn(ui, "close", "").on_hover_text("Remove from My brushes").clicked() {
                                    del = Some(p.clone());
                                }
                                let fav = shelf.is_favourite(u);
                                let tip = if fav {
                                    "Favourite in Paint's brush library: click to unstar"
                                } else {
                                    "Star it in Paint's brush library"
                                };
                                if crate::theme::icon_btn_tinted(
                                    ui,
                                    true,
                                    "star",
                                    if fav { theme::GROUP_3 } else { theme::TEXT_MUTED },
                                    tip,
                                )
                                .clicked()
                                {
                                    star = Some(u.clone());
                                }
                            });
                        });
                    }
                    if let Some(u) = star {
                        let sh = self.shelf.get_or_insert_with(crate::gfx::brush::library::Shelf::load);
                        sh.toggle_favourite(&u);
                        if let Err(e) = sh.save() {
                            notify(Level::Error, format!("{e:#}"));
                        }
                    }
                    if let Some(u) = add {
                        let found = self.saved().iter().find(|(_, b)| b.uuid == u).map(|(_, b)| b.clone());
                        let Some(b) = found else { return };
                        // The working copy keeps the brush's id: saving writes the same library file, which Paint follows live (QA-0241).
                        if let Some(i) = self.set.iter().position(|x| x.uuid == b.uuid) {
                            self.info.cur = i;
                        } else {
                            self.set.push(b);
                            self.info.cur = self.set.len() - 1;
                        }
                    }
                    if let Some(p) = del {
                        if let Err(e) = crate::gfx::brush::library::remove(&p) {
                            notify(Level::Error, format!("{e:#}"));
                        }
                        self.saved = None;
                    }
                });
            },
        );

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

        crate::ui::dock::movable::movable(
            ui,
            "br_cats",
            crate::ui::dock::Edge::Left,
            crate::theme::size::DOCK_NARROW,
            &spec("br_cats", CATS_TAB),
            Default::default(),
            |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Find a setting").desired_width(f32::INFINITY));
                ui.add_space(crate::theme::size::GAP_S);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (i, sec) in SECTIONS.iter().enumerate() {
                        let n = rows_of(self, sec, false).len();
                        let changed = TABLE.iter().filter(|s| s.sec == *sec && self.set[cur].vals.changed(s)).count();
                        let sel = self.search.is_empty() && self.section == i;
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), egui::Sense::click());
                        let p = ui.painter();
                        if sel {
                            p.rect_filled(r, 5.0, theme::SELECTED);
                        } else if resp.hovered() && n > 0 {
                            p.rect_filled(r, 5.0, theme::CONTROL);
                        }
                        p.text(
                            pos2(r.left() + 8.0, r.center().y),
                            egui::Align2::LEFT_CENTER,
                            *sec,
                            egui::FontId::proportional(crate::theme::text::BODY),
                            if n == 0 {
                                theme::TEXT_MUTED.gamma_multiply(0.6)
                            } else if sel {
                                theme::TEXT
                            } else {
                                theme::TEXT_SECONDARY
                            },
                        );
                        if changed > 0 {
                            p.circle_filled(pos2(r.right() - 10.0, r.center().y), 3.0, theme::ACCENT);
                        }
                        let resp = if changed > 0 { resp.on_hover_text(format!("{changed} changed")) } else { resp };
                        if resp.clicked() && n > 0 {
                            self.section = i;
                            self.search.clear();
                        }
                    }
                });
            },
        );

        egui::Panel::left("br_props").default_size(PROPS_W).size_range(PROPS_MIN_W..=PROPS_MAX_W).frame(theme::flush_dock()).show(
            ui,
            |ui| {
                let sec_name = if self.search.is_empty() { SECTIONS[self.section.min(SECTIONS.len() - 1)] } else { "Search results" };
                let tabs = [PanelTab { glyph: "brush", name: sec_name, colour: theme::GROUP_4 }];
                let sp = PanelSpec { id: "br_props", tabs: &tabs, active: 0, menu: false, fold: false, control_rows: 0, footer: false };
                dock::show(ui, &sp, Default::default(), |ui| {
                    let searching = !self.search.is_empty();
                    self.section = self.section.min(SECTIONS.len() - 1);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(if searching { "Search results" } else { SECTIONS[self.section] })
                                .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold()))
                                .color(theme::TEXT),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            crate::forge_ui::toggle(ui, &mut self.only_changed, "Changed", "Only the settings you changed");
                            ui.add_space(crate::theme::size::GAP_S);
                            for (app, name) in APPS.iter().rev() {
                                let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::click());
                                if self.filter == *app {
                                    ui.painter().rect_stroke(
                                        r.expand(2.0),
                                        4.0,
                                        Stroke::new(1.5, theme::ACCENT),
                                        egui::StrokeKind::Outside,
                                    );
                                }
                                badge(ui.painter(), *app, r, self.filter == ALL || self.filter == *app);
                                if resp.on_hover_text(format!("Only the settings {name} has")).clicked() {
                                    self.filter = if self.filter == *app { ALL } else { *app };
                                }
                            }
                            ui.label(egui::RichText::new("Apps").color(theme::TEXT_MUTED));
                        });
                    });
                    ui.separator();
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
                                theme::section(ui, sec);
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
                })
            },
        );

        egui::CentralPanel::default().frame(theme::flush_dock()).show(ui, |ui| {
            dock::show(ui, &spec("br_previews", PREVIEW_TAB), Default::default(), |ui| {
                self.step_previews(&ctx);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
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
                    ui.separator();
                    ui.color_edit_button_srgb(&mut self.info.main).on_hover_text("Main colour");
                    ui.color_edit_button_srgb(&mut self.info.second).on_hover_text("Second colour (sub / background colour)");
                    theme::segmented(
                        ui,
                        &mut self.info.bg,
                        &[
                            (0, "Paper", "Light paper"),
                            (1, "Dark", "Dark background"),
                            (2, "Colours", "Colourful background, to see transparency"),
                        ],
                    );
                });
                ui.add_space(6.0);
                let b = self.set[self.info.cur].clone();
                let n_shown = self.show_apps.iter().filter(|x| **x).count().max(1);
                let scale = (CH as f32 * 0.16 / b.num(PS, key::SIZE).max(1.0)).min(1.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    self.draw_pad(ui, &b, scale);
                    let w = ui.available_width();
                    let h_img = (w * CH as f32 / CW as f32)
                        .min(((ui.available_height() - 36.0 * (APPS.len() - n_shown) as f32) / n_shown as f32 - 40.0).max(PREVIEW_MIN_H));
                    let w_img = h_img * CW as f32 / CH as f32;
                    for (k, (app, name)) in APPS.iter().copied().enumerate() {
                        let ignored = TABLE.iter().filter(|s| s.apps & app == 0 && b.vals.changed(s)).count();
                        ui.horizontal_wrapped(|ui| {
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
                            let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
                            badge(ui.painter(), app, r, self.show_apps[k]);
                            ui.label(
                                egui::RichText::new(name)
                                    .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold()))
                                    .color(if self.show_apps[k] { theme::TEXT } else { theme::TEXT_MUTED }),
                            );
                            if ignored > 0 {
                                ui.label(
                                    egui::RichText::new(format!("· {ignored} of your changes don't exist here"))
                                        .small()
                                        .color(theme::WARNING),
                                )
                                .on_hover_text(
                                    TABLE
                                        .iter()
                                        .filter(|s| s.apps & app == 0 && b.vals.changed(s))
                                        .map(|s| s.label)
                                        .collect::<Vec<_>>()
                                        .join("\n"),
                                );
                            }
                            if scale < 0.999 {
                                ui.label(egui::RichText::new(format!("· shown at {:.0}%", scale * 100.0)).small().color(theme::TEXT_MUTED));
                            }
                        });
                        if !self.show_apps[k] {
                            ui.add_space(crate::theme::size::GAP_M);
                            continue;
                        }
                        let (row, _) = ui.allocate_exact_size(vec2(w, h_img), egui::Sense::hover());
                        let r = Rect::from_center_size(row.center(), vec2(w_img.min(w), h_img));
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
