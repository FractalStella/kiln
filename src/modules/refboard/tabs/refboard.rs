use crate::util::picture_link::{Link, picture_link};
use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

mod docks;
mod pur;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Item {
    id: u32,
    x: f32,
    y: f32,
    scale: f32,
    turn: u8,
    flip: bool,
    grey: bool,
    opacity: f32,
    locked: bool,
    text: String,
    w: u32,
    h: u32,
    angle: f32,
    crop: [f32; 4],
    stretch: f32,
    comment: String,
}
impl Default for Item {
    fn default() -> Self {
        Item {
            id: 0,
            x: 0.0,
            y: 0.0,
            scale: 1.0,
            turn: 0,
            flip: false,
            grey: false,
            opacity: 1.0,
            locked: false,
            text: String::new(),
            w: 0,
            h: 0,
            angle: 0.0,
            crop: [0.0, 0.0, 1.0, 1.0],
            stretch: 1.0,
            comment: String::new(),
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
struct Doc {
    items: Vec<Item>,
    next: u32,
    picks: Vec<[u8; 3]>,
}
struct Pic {
    rgba: Arc<Vec<u8>>,
    png: Arc<Vec<u8>>,
    tex: Option<egui::TextureHandle>,
    grey: Option<egui::TextureHandle>,
}

pub struct RefBoard {
    doc: Doc,
    seen: Doc,
    rev: u64,
    pics: HashMap<u32, Pic>,
    pan: Vec2,
    zoom: f32,
    sel: Option<u32>,
    drag: Option<(u32, bool, Pos2)>,
    on_top: bool,
    filter: String,
    editing: Option<u32>,
    todo: Vec<&'static str>,
    loading: Vec<std::sync::mpsc::Receiver<anyhow::Result<Fetched>>>,
}
type Fetched = (u32, u32, Vec<u8>, Vec<u8>);
fn decoded(bytes: Vec<u8>) -> anyhow::Result<Fetched> {
    let Some((w, h, px)) = crate::imgfmt::decode_rgba(&bytes) else {
        return Err(anyhow::anyhow!("That link is not a picture Kiln can read. On a web page, use Copy Image rather than Copy Link"));
    };
    let png = crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8)?;
    Ok((w, h, px, png))
}
pub fn new() -> Box<dyn Tab> {
    Box::new(RefBoard::fresh())
}

impl Item {
    fn size(&self) -> Vec2 {
        let (w, h) = if self.text.is_empty() || self.w > 0 { (self.w as f32, self.h as f32) } else { (220.0, 90.0) };
        let (cw, ch) = ((self.crop[2] - self.crop[0]).max(0.01), (self.crop[3] - self.crop[1]).max(0.01));
        let mut s = vec2(w * cw, h * ch) * self.scale;
        s.y *= self.stretch;
        if self.turn % 2 == 1 { vec2(s.y, s.x) } else { s }
    }
    fn rect(&self) -> Rect {
        Rect::from_min_size(pos2(self.x, self.y), self.size())
    }
}
impl RefBoard {
    fn fresh() -> RefBoard {
        RefBoard {
            doc: Doc::default(),
            seen: Doc::default(),
            rev: 0,
            pics: HashMap::new(),
            pan: vec2(40.0, 40.0),
            zoom: 1.0,
            sel: None,
            drag: None,
            on_top: false,
            filter: String::new(),
            editing: None,
            todo: vec![],
            loading: vec![],
        }
    }
    fn to_screen(&self, org: Pos2, p: Pos2) -> Pos2 {
        org + self.pan + p.to_vec2() * self.zoom
    }
    fn to_board(&self, org: Pos2, p: Pos2) -> Pos2 {
        ((p - org - self.pan) / self.zoom).to_pos2()
    }
    fn add_picture(&mut self, w: u32, h: u32, rgba: Vec<u8>, png: Vec<u8>) {
        let png = if png.is_empty() { crate::imgfmt::png(w, h, &rgba, image::ExtendedColorType::Rgba8).unwrap_or_default() } else { png };
        self.doc.next += 1;
        let id = self.doc.next;
        let right = self.doc.items.iter().map(|i| i.rect().right()).fold(0.0f32, f32::max);
        let scale = (420.0 / w.max(h) as f32).min(1.0);
        self.doc.items.push(Item { id, x: right + 24.0, y: 0.0, scale, w, h, ..Item::default() });
        self.pics.insert(id, Pic { rgba: Arc::new(rgba), png: Arc::new(png), tex: None, grey: None });
        self.sel = Some(id);
    }
    fn add_pur(&mut self, p: &std::path::Path) -> bool {
        use rayon::prelude::*;
        let board = match std::fs::read(p).map_err(anyhow::Error::from).and_then(|b| pur::read(&b, p.parent())) {
            Ok(b) => b,
            Err(e) => {
                notify(Level::Warn, format!("{}: {e}", p.display()));
                return false;
            }
        };
        let decoded: Vec<Option<(u32, u32, Arc<Vec<u8>>, Arc<Vec<u8>>)>> = board
            .pictures
            .par_iter()
            .map(|pic| crate::imgfmt::decode_rgba(&pic.bytes).map(|(w, h, px)| (w, h, Arc::new(px), Arc::new(pic.bytes.clone()))))
            .collect();
        let (mut left, mut top) = (f32::MAX, f32::MAX);
        for it in &board.placed {
            left = left.min((it.center[0] - it.size[0] / 2.0) as f32);
            top = top.min((it.center[1] - it.size[1] / 2.0) as f32);
        }
        let right = self.doc.items.iter().map(|i| i.rect().right()).fold(f32::MIN, f32::max);
        let shift = if self.doc.items.is_empty() { vec2(0.0, 0.0) } else { vec2(right + 60.0 - left, -top) };
        let (mut pictures, mut notes, mut unreadable) = (0usize, 0usize, 0usize);
        for it in &board.placed {
            self.doc.next += 1;
            let id = self.doc.next;
            let mut item = Item {
                id,
                angle: it.angle as f32,
                flip: it.flip,
                grey: it.grey,
                opacity: it.opacity.clamp(0.05, 1.0) as f32,
                locked: it.locked,
                comment: if it.comment.is_empty() {
                    it.name.clone()
                } else if it.name.is_empty() {
                    it.comment.clone()
                } else {
                    format!("{}\n{}", it.name, it.comment)
                },
                ..Item::default()
            };
            let size = vec2(it.size[0] as f32, it.size[1] as f32);
            let centre = pos2(it.center[0] as f32, it.center[1] as f32) + shift;
            item.x = centre.x - size.x / 2.0;
            item.y = centre.y - size.y / 2.0;
            if let Some(text) = &it.note {
                item.text = text.clone();
                item.scale = (size.x / 220.0).max(0.05);
                item.stretch = (size.y / 90.0 / item.scale).max(0.05);
                self.doc.items.push(item);
                notes += 1;
                continue;
            }
            let Some((w, h, px, bytes)) = it.picture.and_then(|k| decoded[k].clone()) else {
                self.doc.next -= 1;
                unreadable += 1;
                continue;
            };
            item.w = w;
            item.h = h;
            item.crop = it.crop.map(|c| c as f32);
            let visible = vec2(w as f32 * (item.crop[2] - item.crop[0]), h as f32 * (item.crop[3] - item.crop[1]));
            item.scale = (size.x / visible.x.max(1.0)).max(0.001);
            item.stretch = (size.y / visible.y.max(1.0) / item.scale).max(0.01);
            self.pics.insert(id, Pic { rgba: px, png: bytes, tex: None, grey: None });
            self.doc.items.push(item);
            pictures += 1;
        }
        self.todo.push("fit");
        let mut said = format!("Opened {pictures} picture(s)");
        if notes > 0 {
            said.push_str(&format!(" and {notes} note(s)"));
        }
        said.push_str(" from the PureRef board");
        let skipped = board.missing + unreadable;
        if skipped > 0 {
            said.push_str(&format!(". {skipped} picture(s) could not be loaded (linked files that are gone, or formats Kiln cannot read)"));
        }
        if board.drawings > 0 {
            said.push_str(&format!(". {} drawing(s) were left out: Ref has no drawing tool", board.drawings));
        }
        notify(if skipped > 0 || board.drawings > 0 { Level::Warn } else { Level::Success }, said);
        pictures + notes > 0
    }
    fn add_file(&mut self, p: &std::path::Path) -> bool {
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pur")) {
            return self.add_pur(p);
        }
        match std::fs::read(p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b).map(|d| (d, b))) {
            Some(((w, h, px), b)) => {
                let png = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
                    b
                } else {
                    crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap_or_default()
                };
                self.add_picture(w, h, px, png);
                if let (Some(last), Some(name)) = (self.doc.items.last_mut(), p.file_name().and_then(|n| n.to_str())) {
                    last.comment = name.to_string();
                }
                true
            }
            None => {
                notify(Level::Warn, format!("{} is not a picture Kiln can read", p.display()));
                false
            }
        }
    }
    fn paste(&mut self) {
        match arboard::Clipboard::new().and_then(|mut c| c.get_image()) {
            Ok(img) => {
                let (w, h) = (img.width as u32, img.height as u32);
                let px = img.bytes.into_owned();
                let png = crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap_or_default();
                self.add_picture(w, h, px, png);
            }
            Err(_) => match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                Ok(text) if !text.trim().is_empty() => self.paste_text(&text),
                _ => notify(Level::Info, "There is nothing to paste. Copy an image, a picture link or some text first"),
            },
        }
    }
    fn note(&mut self, text: &str, at: Pos2) -> u32 {
        self.doc.next += 1;
        let id = self.doc.next;
        self.doc.items.push(Item { id, x: at.x - 110.0, y: at.y - 45.0, text: text.to_string(), ..Item::default() });
        self.sel = Some(id);
        id
    }
    fn paste_text(&mut self, text: &str) {
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = crate::ui::files::ctx();
        match picture_link(text) {
            Some(Link::File(path)) => {
                self.add_file(&path);
            }
            Some(Link::Data(data)) => match decoded(crate::util::text::unb64_lossy(data.trim())) {
                Ok((w, h, px, png)) => self.add_picture(w, h, px, png),
                Err(e) => notify(Level::Warn, format!("{e:#}")),
            },
            Some(Link::Web(url)) => {
                notify(Level::Info, "Fetching the picture…");
                std::thread::spawn(move || {
                    let got = crate::util::picture_link::fetch(&url).and_then(decoded);
                    let _ = tx.send(got);
                    if let Some(c) = wake {
                        c.request_repaint();
                    }
                });
                self.loading.push(rx);
            }
            None => {
                let at = pos2(0.0, self.doc.items.iter().map(|i| i.rect().bottom()).fold(0.0f32, f32::max) + 70.0);
                self.note(text.trim(), at);
            }
        }
    }
    fn receive(&mut self) {
        let mut done = vec![];
        self.loading.retain(|rx| match rx.try_recv() {
            Ok(r) => {
                done.push(r);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        for result in done {
            match result {
                Ok((w, h, px, png)) => self.add_picture(w, h, px, png),
                Err(e) => notify(Level::Warn, format!("{e:#}")),
            }
        }
    }
    fn sample(&self, it: &Item, at: Pos2) -> Option<[u8; 3]> {
        let pic = self.pics.get(&it.id)?;
        let r = it.rect();
        let (sn, cs) = it.angle.to_radians().sin_cos();
        let mid = r.center();
        let at = mid + vec2((at.x - mid.x) * cs + (at.y - mid.y) * sn, -(at.x - mid.x) * sn + (at.y - mid.y) * cs);
        if !r.contains(at) {
            return None;
        }
        let (mut u, mut v) = ((at.x - r.left()) / r.width(), (at.y - r.top()) / r.height());
        for _ in 0..it.turn % 4 {
            (u, v) = (v, 1.0 - u);
        }
        if it.flip {
            u = 1.0 - u;
        }
        (u, v) = (it.crop[0] + u * (it.crop[2] - it.crop[0]), it.crop[1] + v * (it.crop[3] - it.crop[1]));
        let (x, y) = (((u * it.w as f32) as u32).min(it.w - 1), ((v * it.h as f32) as u32).min(it.h - 1));
        let i = ((y * it.w + x) * 4) as usize;
        pic.rgba.get(i..i + 3).map(|c| [c[0], c[1], c[2]])
    }
    fn board_menu(&mut self, ui: &mut egui::Ui, k: Option<usize>) {
        use theme::{DANGER, GROUP_2, GROUP_4, GROUP_5, GROUP_6, GROUP_7, GROUP_8, INFO, SUCCESS, TEXT_SECONDARY, menu_item_icon};
        let mut go = |ui: &mut egui::Ui, glyph: &str, tint: Color32, label: &str, id: &'static str| {
            if menu_item_icon(ui, glyph, tint, label).clicked() {
                self.todo.push(id);
                ui.close();
            }
        };
        if let Some(k) = k {
            let (note, grey, locked) = (self.doc.items[k].w == 0, self.doc.items[k].grey, self.doc.items[k].locked);
            if note {
                go(ui, "text", GROUP_2, "Edit note   Enter", "edit");
            }
            go(ui, "mirror", INFO, "Flip   H", "flip");
            go(ui, "rotate", INFO, "Turn 90\u{b0}   R", "turn");
            go(ui, "blend", GROUP_7, if grey { "Colour   G" } else { "Greyscale   G" }, "grey");
            go(ui, "lock", TEXT_SECONDARY, if locked { "Unlock" } else { "Lock" }, "lock");
            let it = &mut self.doc.items[k];
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::hover());
                theme::glyph(ui.painter(), "blend", r.center(), GROUP_8);
                ui.label("Opacity");
                ui.add(theme::slider(&mut it.opacity, 0.1..=1.0).show_value(false));
            });
            ui.separator();
            go(ui, "plus", SUCCESS, "Bring to front   Ctrl+]", "front");
            go(ui, "minus", TEXT_SECONDARY, "Send to back   Ctrl+[", "back");
            if !note {
                go(ui, "grid", GROUP_2, "Copy colours as palette", "palette");
            }
            ui.separator();
            go(ui, "delete", DANGER, "Remove   Del", "delete");
            ui.separator();
        }
        go(ui, "plus", SUCCESS, "Add pictures\u{2026}", "import");
        go(ui, "import", GROUP_6, "Paste a picture   Ctrl+V", "paste");
        go(ui, "text", GROUP_2, "Add a note", "note");
        ui.separator();
        go(ui, "fit", GROUP_5, "Fit everything in view   F", "fit");
        go(ui, "grid", GROUP_4, "Arrange in a grid", "arrange");
        go(ui, "docks", GROUP_8, if self.on_top { "Stop keeping Kiln on top" } else { "Keep Kiln on top" }, "ontop");
    }
    fn run(&mut self, what: &str, ctx: &egui::Context, view: Rect) {
        let sel = self.sel.and_then(|id| self.doc.items.iter().position(|i| i.id == id));
        match what {
            "import" => crate::ui::files::pick_many("ref_import", || {
                crate::ui::files::Dialog::new()
                    .set_title("Add pictures to the board")
                    .add_filter("Pictures and PureRef boards", &[crate::imgfmt::EXTS.as_slice(), &["pur"]].concat())
            }),
            "paste" => self.paste(),
            "note" => {
                self.doc.next += 1;
                let id = self.doc.next;
                let c = self.to_board(view.min, view.center());
                self.doc.items.push(Item { id, x: c.x - 110.0, y: c.y - 45.0, text: "Note".into(), ..Item::default() });
                self.sel = Some(id);
                self.editing = Some(id);
            }
            "fit" => {
                let all = self.doc.items.iter().map(|i| i.rect()).reduce(|a, b| a.union(b));
                if let Some(b) = all {
                    self.zoom = ((view.width() - 60.0) / b.width()).min((view.height() - 60.0) / b.height()).clamp(0.05, 4.0);
                    self.pan = view.size() * 0.5 - b.center().to_vec2() * self.zoom;
                }
            }
            "arrange" => {
                let cols = (self.doc.items.len() as f32).sqrt().ceil().max(1.0) as usize;
                let (mut x, mut y, mut row_h) = (0.0f32, 0.0f32, 0.0f32);
                for (k, it) in self.doc.items.iter_mut().enumerate() {
                    if k > 0 && k % cols == 0 {
                        x = 0.0;
                        y += row_h + 24.0;
                        row_h = 0.0;
                    }
                    it.x = x;
                    it.y = y;
                    let s = it.size();
                    x += s.x + 24.0;
                    row_h = row_h.max(s.y);
                }
                self.todo.push("fit");
            }
            "edit" => self.editing = self.sel,
            "palette" => {
                if let Some(it) = sel.map(|k| &self.doc.items[k]) {
                    let found = self.pics.get(&it.id).map(|p| dominant(&p.rgba)).unwrap_or_default();
                    for c in found {
                        self.doc.picks.retain(|x| *x != c);
                        self.doc.picks.push(c);
                    }
                    let cap = self.doc.picks.len().saturating_sub(16);
                    self.doc.picks.drain(..cap);
                }
            }
            "flip" => {
                if let Some(k) = sel {
                    self.doc.items[k].flip ^= true;
                }
            }
            "turn" => {
                if let Some(k) = sel {
                    self.doc.items[k].turn = (self.doc.items[k].turn + 1) % 4;
                }
            }
            "grey" => {
                if let Some(k) = sel {
                    self.doc.items[k].grey ^= true;
                }
            }
            "lock" => {
                if let Some(k) = sel {
                    self.doc.items[k].locked ^= true;
                }
            }
            "front" => {
                if let Some(k) = sel {
                    let it = self.doc.items.remove(k);
                    self.doc.items.push(it);
                }
            }
            "back" => {
                if let Some(k) = sel {
                    let it = self.doc.items.remove(k);
                    self.doc.items.insert(0, it);
                }
            }
            "delete" => {
                if let Some(k) = sel {
                    let it = self.doc.items.remove(k);
                    self.pics.remove(&it.id);
                    self.sel = None;
                }
            }
            "ontop" => {
                self.on_top = !self.on_top;
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                }));
            }
            _ => {}
        }
    }
}
impl Tab for RefBoard {
    fn shell_undo(&self) -> bool {
        true
    }
    fn undo_restore(&mut self, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        let (pan, zoom, sel, top) = (self.pan, self.zoom, self.sel, self.on_top);
        self.load_entries(e, cx);
        self.todo.retain(|t| *t != "fit");
        self.pan = pan;
        self.zoom = zoom;
        self.sel = sel.filter(|id| self.doc.items.iter().any(|i| i.id == *id));
        self.on_top = top;
    }
    fn id(&self) -> &'static str {
        "ref"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(paths) = crate::ui::files::take_many("ref_import") {
            for p in paths {
                self.add_file(&p);
            }
        }
        self.receive();
        if !self.loading.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        egui::Panel::bottom("ref_status").frame(theme::dock_bar()).show(ui, |ui| self.status_bar(ui));
        egui::Panel::right("ref_side")
            .default_size(theme::size::CARD_W)
            .size_range(theme::size::CARD_W..=theme::size::CARD_W * 1.5)
            .frame(theme::flush_dock())
            .show(ui, |ui| self.side_docks(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(ui, |ui| {
            let (rect, bg) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag()); crate::wallpaper::solid(ui, rect, crate::wallpaper::Solid::Canvas); let p = ui.painter_at(rect); let org = rect.min;
            let step = 40.0 * self.zoom; if step > 8.0 { let off = vec2(self.pan.x.rem_euclid(step), self.pan.y.rem_euclid(step)); let mut y = rect.top() + off.y; while y < rect.bottom() { let mut x = rect.left() + off.x; while x < rect.right() { p.circle_filled(pos2(x, y), 1.0, theme::CONTROL); x += step; } y += step; } }
            if self.doc.items.is_empty() { p.text(rect.center(), egui::Align2::CENTER_CENTER, "Drop pictures here, paste one with Ctrl+V, or use Add pictures.\nScroll to zoom, drag the empty board to move around, right-click for everything else.", egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT_MUTED); }
            let idle: bool = !ctx.text_edit_focused(); let (pointer, picking) = ctx.input(|i| (i.pointer.hover_pos(), i.key_down(egui::Key::I) && idle));
            if bg.hovered() { let (scroll, at) = ctx.input(|i| (i.smooth_scroll_delta.y, i.pointer.hover_pos())); if scroll != 0.0 { if let Some(at) = at { let z = (self.zoom * (1.0 + scroll * 0.0022)).clamp(0.05, 8.0); self.pan = crate::ui::canvas2d::zoom_about(self.pan, at - org, self.zoom, z); self.zoom = z; } } }
            let mut hit: Option<(u32, bool)> = None; let mut hovered_comment: Option<String> = None;
            for it in &self.doc.items {
                let r = Rect::from_min_max(self.to_screen(org, it.rect().min), self.to_screen(org, it.rect().max)); if !r.expand(r.size().max_elem()).intersects(rect) { continue; }
                let (sn, cs) = it.angle.to_radians().sin_cos(); let mid = r.center(); let rotp = |q: Pos2| mid + vec2((q.x - mid.x) * cs - (q.y - mid.y) * sn, (q.x - mid.x) * sn + (q.y - mid.y) * cs); let corners = [rotp(r.left_top()), rotp(r.right_top()), rotp(r.right_bottom()), rotp(r.left_bottom())];
                if it.w == 0 { if it.angle == 0.0 { p.rect_filled(r, 6.0, crate::theme::DECORATION); } else { p.add(egui::Shape::convex_polygon(corners.to_vec(), crate::theme::DECORATION, Stroke::NONE)); } if self.editing != Some(it.id) { p.text(r.min + vec2(10.0, 8.0) * self.zoom, egui::Align2::LEFT_TOP, &it.text, egui::FontId::proportional(15.0 * it.scale * self.zoom), hearth_ink()); } }
                else if let Some(pic) = self.pics.get_mut(&it.id) {
                    let size = [it.w as usize, it.h as usize]; let rgba = pic.rgba.clone();
                    let tex = if it.grey { pic.grey.get_or_insert_with(|| { let g: Vec<u8> = rgba.chunks_exact(4).flat_map(|c| { let l = (0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32) as u8; [l, l, l, c[3]] }).collect(); crate::ui::texture::upload(&ctx, format!("ref_g{}", it.id), size, &g, egui::TextureOptions::LINEAR) }) }
                        else { pic.tex.get_or_insert_with(|| crate::ui::texture::upload(&ctx, format!("ref_{}", it.id), size, &rgba, egui::TextureOptions::LINEAR)) };
                    let mut uv = [pos2(it.crop[0], it.crop[1]), pos2(it.crop[2], it.crop[1]), pos2(it.crop[2], it.crop[3]), pos2(it.crop[0], it.crop[3])]; if it.flip { uv.swap(0, 1); uv.swap(2, 3); } uv.rotate_left((4 - it.turn as usize % 4) % 4);
                    let tint = crate::theme::NO_TINT.gamma_multiply(it.opacity);
                    let mut mesh = egui::Mesh::with_texture(tex.id());
                    for (c, u) in corners.iter().zip(uv) { mesh.vertices.push(egui::epaint::Vertex { pos: *c, uv: u, color: tint }); } mesh.add_triangle(0, 1, 2); mesh.add_triangle(0, 2, 3); p.add(mesh);
                }
                if self.sel == Some(it.id) { if it.angle == 0.0 { p.rect_stroke(r.expand(2.0), 2.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Outside); } else { p.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(1.5, theme::ACCENT))); } if !it.locked { p.rect_filled(Rect::from_center_size(corners[2], vec2(10.0, 10.0)), 2.0, theme::ACCENT); } }
                if let Some(q) = pointer { let back = mid + vec2((q.x - mid.x) * cs + (q.y - mid.y) * sn, -(q.x - mid.x) * sn + (q.y - mid.y) * cs); if r.contains(back) { hit = Some((it.id, false)); if !it.comment.is_empty() { hovered_comment = Some(it.comment.clone()); } } if self.sel == Some(it.id) && Rect::from_center_size(corners[2], vec2(16.0, 16.0)).contains(q) && !it.locked { hit = Some((it.id, true)); } }
            }
            if let Some(c) = hovered_comment { let _ = bg.clone().on_hover_text(c); }
            if picking { if let Some(q) = pointer { let b = self.to_board(org, q); let c = self.doc.items.iter().rev().filter(|i| i.w > 0).find_map(|i| self.sample(i, b));
                if let Some(c) = c { let col = Color32::from_rgb(c[0], c[1], c[2]); p.circle_filled(q + vec2(26.0, -26.0), 16.0, col); p.circle_stroke(q + vec2(26.0, -26.0), 16.0, Stroke::new(2.0, theme::TEXT));
                    p.text(q + vec2(46.0, -26.0), egui::Align2::LEFT_CENTER, format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]), egui::FontId::monospace(crate::theme::text::BODY), theme::TEXT);
                    if ctx.input(|i| i.pointer.primary_clicked()) { ctx.copy_text(format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])); self.doc.picks.retain(|x| *x != c); self.doc.picks.push(c); if self.doc.picks.len() > 16 { self.doc.picks.remove(0); } notify(Level::Success, format!("Copied #{:02X}{:02X}{:02X}", c[0], c[1], c[2])); } }
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair); } }
            else if bg.drag_started() { self.drag = hit.and_then(|(id, corner)| self.doc.items.iter().find(|i| i.id == id && !i.locked).map(|_| (id, corner, pointer.unwrap_or_default()))); if let Some((id, _)) = hit { self.sel = Some(id); } }
            if bg.dragged() && !picking { let d = bg.drag_delta();
                match self.drag { Some((id, corner, _)) => if let Some(it) = self.doc.items.iter_mut().find(|i| i.id == id) { if corner { let s = it.size(); it.scale = (it.scale * (1.0 + (d.x + d.y) / self.zoom / (s.x + s.y).max(1.0))).clamp(0.02, 20.0); } else { it.x += d.x / self.zoom; it.y += d.y / self.zoom; } },
                    None => self.pan += d } }
            if bg.drag_stopped() { self.drag = None; }
            if bg.clicked() && !picking { self.sel = hit.map(|h| h.0); if self.editing.is_some() && self.editing != self.sel { self.editing = None; } }
            if bg.double_clicked() { if let Some((id, _)) = hit { if self.doc.items.iter().any(|i| i.id == id && i.w == 0) { self.editing = Some(id); } } }
            if let Some(id) = self.editing { if let Some(k) = self.doc.items.iter().position(|i| i.id == id) { let it = &self.doc.items[k]; let r = Rect::from_min_max(self.to_screen(org, it.rect().min), self.to_screen(org, it.rect().max)).shrink(8.0); let z = self.zoom * it.scale;
                let e = ui.put(r, crate::theme::kit::TextEdit::multiline(&mut self.doc.items[k].text).frame(egui::Frame::NONE).text_color(hearth_ink()).font(egui::FontId::proportional(15.0 * z))); if e.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.editing = None; } } }
            if bg.secondary_clicked() { self.sel = hit.map(|h| h.0); }
            let k = self.sel.and_then(|id| self.doc.items.iter().position(|i| i.id == id));
            bg.context_menu(|ui| { ui.set_min_width(210.0); self.board_menu(ui, k); });
            let pill = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| { egui::Frame::new().fill(theme::FIELD).stroke(Stroke::new(1.0, theme::SEPARATOR)).corner_radius(theme::size::GAP_L).inner_margin(egui::Margin::symmetric(theme::size::GAP_M as i8, theme::size::GAP_S as i8)).show(ui, |ui| ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = theme::size::GAP_S; add(ui); })); };
            let mut want: Option<&'static str> = None; let on_top = self.on_top;
            egui::Area::new(egui::Id::unique("ref_bar")).order(egui::Order::Middle).pivot(egui::Align2::RIGHT_TOP).fixed_pos(pos2(rect.right() - theme::size::GAP_L, rect.top() + theme::size::GAP_L)).show(&ctx, |ui| pill(ui, &mut |ui| {
                let mut ot = on_top; if crate::theme::kit::checkbox(ui, &mut ot, "Keep on top").on_hover_text("Kiln stays above other windows, so the board floats over the program you draw in").clicked() { want = Some("ontop"); }
                if theme::tool_button(ui, "fit", false, "Fit everything in view", "F", "").clicked() { want = Some("fit"); }
                theme::more_menu(ui, "More", |ui| {
                        if crate::theme::btn(ui, "Paste a picture        Ctrl+V").clicked() { want = Some("paste"); ui.close(); }
                        if crate::theme::btn(ui, "Add a note").clicked() { want = Some("note"); ui.close(); }
                        ui.separator();
                        if crate::theme::btn(ui, "Arrange in a grid").clicked() { want = Some("arrange"); ui.close(); }
                    });
                if theme::primary_button(ui, "plus", "Add pictures", "Pictures from files. Dropping them on the window or pasting (Ctrl+V) works too").clicked() { want = Some("import"); }
            }));
            if let Some(k) = k {
                let sr = { let it = &self.doc.items[k]; Rect::from_min_max(self.to_screen(org, it.rect().min), self.to_screen(org, it.rect().max)) };
                let bar_at = pos2((sr.center().x - 150.0).clamp(rect.left() + theme::size::GAP_L, (rect.right() - 300.0 - theme::size::GAP_L).max(rect.left())), (sr.top() - 26.0).max(rect.top() + 48.0));
                { let it = &self.doc.items[k]; let tag = format!("{} \u{b7} {}", docks::item_name(it), docks::item_size(it)); p.text(pos2(sr.left(), (sr.top() - 6.0).max(rect.top() + 56.0)), egui::Align2::LEFT_BOTTOM, tag, egui::FontId::proportional(theme::text::SMALL), theme::TEXT_MUTED); }
                egui::Area::new(egui::Id::unique("ref_sel")).order(egui::Order::Middle).pivot(egui::Align2::LEFT_BOTTOM).fixed_pos(bar_at).show(&ctx, |ui| pill(ui, &mut |ui| {
                    let it = &self.doc.items[k];
                    for (g, id, tip, on) in [("mirror", "flip", "Mirror left to right (H)", it.flip), ("rotate", "turn", "Quarter turn (R)", it.turn != 0), ("blend", "grey", "Show in greyscale, to judge values (G)", it.grey), ("lock", "lock", "Locked pictures cannot be moved", it.locked)] { if theme::tool_button(ui, g, on, tip, "", "").clicked() { want = Some(id); } }
                    ui.label(egui::RichText::new("Opacity").color(theme::TEXT_MUTED)); ui.add(crate::theme::kit::DragValue::new(&mut self.doc.items[k].opacity).range(0.1..=1.0).speed(0.01).custom_formatter(|v, _| format!("{:.0}", v * 100.0)).custom_parser(|t| t.trim().parse::<f64>().ok().map(|v| v / 100.0)));
                    if theme::tool_button(ui, "delete", false, "Remove from the board", "Del", "").clicked() { want = Some("delete"); }
                }));
            }
            egui::Area::new(egui::Id::unique("ref_zoom")).order(egui::Order::Middle).pivot(egui::Align2::RIGHT_BOTTOM).fixed_pos(pos2(rect.right() - theme::size::GAP_L, rect.bottom() - theme::size::GAP_L)).show(&ctx, |ui| pill(ui, &mut |ui| {
                if theme::tool_button(ui, "search", false, "Zoom to 100 %. Scroll over the board to zoom", "", "").clicked() { self.zoom = 1.0; }
                ui.label(egui::RichText::new(format!("{:.0} %", self.zoom * 100.0)).color(theme::TEXT));
                if theme::tool_button(ui, "fit", false, "Fit everything in view", "F", "").clicked() { want = Some("fit"); }
            }));
            if let Some(w) = want { self.todo.push(w); }
            if !ctx.text_edit_focused() && self.editing.is_none() { let (del, f, h, r, g, fr, bk, v) = ctx.input(|i| (i.key_pressed(egui::Key::Delete), i.key_pressed(egui::Key::F), i.key_pressed(egui::Key::H), i.key_pressed(egui::Key::R), i.key_pressed(egui::Key::G), i.modifiers.command && i.key_pressed(egui::Key::CloseBracket), i.modifiers.command && i.key_pressed(egui::Key::OpenBracket), i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))) || i.modifiers.command && i.key_pressed(egui::Key::V)));
                if del { self.todo.push("delete"); } if f { self.todo.push("fit"); } if h { self.todo.push("flip"); } if r { self.todo.push("turn"); } if g { self.todo.push("grey"); } if fr { self.todo.push("front"); } if bk { self.todo.push("back"); } if v { self.todo.push("paste"); } }
            for t in std::mem::take(&mut self.todo) { self.run(t, &ctx, rect); }
        });
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    fn help(&self) -> &'static str {
        "Drop pictures on the board, paste with Ctrl+V, or Add pictures\nDrag a picture to move it, its orange corner to scale it; drag the empty board to move around; scroll to zoom\nH flip, R quarter turn, G greyscale, Del remove, F fit everything in view\nHold I over a picture to read its colour; click to copy the hex code\nDouble-click a note to type in it, Esc to finish\nKeep Kiln on top lets the board float over the program you are drawing in"
    }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pur")) {
            self.add_pur(p);
            self.rev += 1;
            return true;
        }
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e)) {
            self.add_file(p);
            self.rev += 1;
            true
        } else {
            false
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc == Doc::default() {
            return vec![];
        }
        let mut out = vec![("board.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
        for it in &self.doc.items {
            if let Some(p) = self.pics.get(&it.id) {
                out.push((format!("img/{}.png", it.id), p.png.to_vec()));
            }
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = RefBoard { rev, ..RefBoard::fresh() };
        self.doc = e.get("board.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        for it in &self.doc.items {
            if let Some(b) = e.get(&format!("img/{}.png", it.id)) {
                if let Some((_, _, px)) = crate::imgfmt::decode_rgba(b) {
                    self.pics.insert(it.id, Pic { rgba: Arc::new(px), png: Arc::new(b.clone()), tex: None, grey: None });
                }
            }
        }
        self.seen = self.doc.clone();
        self.todo.push("fit");
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        for (w, h, a, b) in [(320u32, 220u32, [190u8, 120, 70], [60u8, 70, 110]), (220, 300, [90, 140, 90], [230, 210, 160])] {
            let px: Vec<u8> = (0..w * h)
                .flat_map(|i| {
                    let t = (i % w) as f32 / w as f32 * 0.6 + (i / w) as f32 / h as f32 * 0.4;
                    [0, 1, 2].map(|k| (a[k] as f32 * (1.0 - t) + b[k] as f32 * t) as u8).into_iter().chain([255])
                })
                .collect();
            self.add_picture(w, h, px, vec![]);
        }
        self.doc.picks = vec![[190, 120, 70], [60, 70, 110]];
        self.sel = self.doc.items.first().map(|i| i.id);
        self.todo.push("fit");
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = RefBoard { rev, ..RefBoard::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Add pictures", "import"),
            ("Paste a picture", "paste"),
            ("Add a note", "note"),
            ("Fit everything in view", "fit"),
            ("Arrange in a grid", "arrange"),
            ("Keep Kiln on top", "ontop"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["import", "paste", "note", "fit", "arrange", "ontop"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}
/// The four most common colours of a picture (coarse buckets, then the bucket's mean), for "Copy colours as palette".
fn dominant(rgba: &[u8]) -> Vec<[u8; 3]> {
    let mut buckets: HashMap<u16, (u32, [u32; 3])> = HashMap::new();
    for c in rgba.chunks_exact(4).step_by(7) {
        if c[3] < 128 {
            continue;
        }
        let key = ((c[0] >> 5) as u16) << 6 | ((c[1] >> 5) as u16) << 3 | (c[2] >> 5) as u16;
        let e = buckets.entry(key).or_default();
        e.0 += 1;
        for k in 0..3 {
            e.1[k] += c[k] as u32;
        }
    }
    let mut all: Vec<(u32, [u32; 3])> = buckets.into_values().collect();
    all.sort_by(|a, b| b.0.cmp(&a.0));
    all.iter().take(4).map(|(n, s)| [0, 1, 2].map(|k| (s[k] / n) as u8)).collect()
}
fn hearth_ink() -> Color32 {
    crate::hearth::INK
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/refboard/tabs/refboard/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/modules/refboard/tabs/refboard/pur_tests.rs"]
mod pur_tests;
