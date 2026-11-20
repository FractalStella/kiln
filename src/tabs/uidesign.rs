//! UI: design game menus (title screen, pause, options, HUD) and export them as Godot Control scenes. Layout after Figma / Godot's 2D
//! editor: screens and the node tree left, the screen on the canvas, the selected control's properties right, Export to Godot top right.
//! A project holds several screens; buttons can switch screen, open a scene, quit, or emit a signal, and the export writes one `.tscn`
//! plus a small `.gd` per screen that wires those buttons, so a menu works the moment it is run.
use crate::{tabs::{fd, notify, Level, Tab, TabCtx}, theme};
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Sense, Stroke};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum K { #[default] Panel, Color, Image, Label, Button, Check, Slider, Progress, VBox, HBox, Center }
impl K {
    const ALL: [K; 11] = [K::Button, K::Label, K::Panel, K::Image, K::Color, K::VBox, K::HBox, K::Center, K::Check, K::Slider, K::Progress];
    fn label(self) -> &'static str { match self { K::Panel => "Panel", K::Color => "Colour", K::Image => "Image", K::Label => "Text", K::Button => "Button", K::Check => "Check box", K::Slider => "Slider", K::Progress => "Bar", K::VBox => "Column", K::HBox => "Row", K::Center => "Centre" } }
    fn tip(self) -> &'static str { match self { K::Panel => "A box with a colour, rounded corners and a border (Panel)", K::Color => "A plain coloured rectangle (ColorRect), e.g. a background", K::Image => "A picture (TextureRect)", K::Label => "Text (Label)", K::Button => "A button: switch screen, open a scene, quit or send a signal", K::Check => "A check box (CheckBox)", K::Slider => "A horizontal slider (HSlider), e.g. volume", K::Progress => "A progress / health bar (ProgressBar)", K::VBox => "Stacks what you put in it top to bottom (VBoxContainer): the easy way to line up menu buttons", K::HBox => "Lines up what you put in it left to right (HBoxContainer)", K::Center => "Keeps what you put in it in the middle (CenterContainer)" } }
    fn godot(self) -> &'static str { match self { K::Panel => "Panel", K::Color => "ColorRect", K::Image => "TextureRect", K::Label => "Label", K::Button => "Button", K::Check => "CheckBox", K::Slider => "HSlider", K::Progress => "ProgressBar", K::VBox => "VBoxContainer", K::HBox => "HBoxContainer", K::Center => "CenterContainer" } }
    fn container(self) -> bool { matches!(self, K::VBox | K::HBox | K::Center) }
    fn holds(self) -> bool { matches!(self, K::VBox | K::HBox | K::Center | K::Panel | K::Color | K::Image) }
    fn has_text(self) -> bool { matches!(self, K::Label | K::Button | K::Check) }
}
/// What a button does when pressed.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub enum Action { #[default] None, Screen(u32), Scene(String), Quit, Signal(String) }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Node { pub id: u32, pub parent: Option<u32>, pub kind: K, pub name: String, /** px from the parent's top-left (ignored inside Column / Row / Centre) */ pub pos: [f32; 2], pub size: [f32; 2],
    /** 0..8 = top-left, top, top-right, left, centre, right, bottom-left, bottom, bottom-right; 9 = fill the parent */ pub anchor: u8,
    pub text: String, pub font: f32, pub fg: [f32; 4], pub bg: [f32; 4], pub hover: [f32; 4], pub radius: f32, pub border: f32, pub border_col: [f32; 4],
    pub image: Option<u32>, /** text / children alignment: 0 start, 1 centre, 2 end */ pub align: u8, pub sep: f32, pub action: Action, pub value: f32, pub visible: bool }
impl Default for Node { fn default() -> Self { Node { id: 0, parent: None, kind: K::Panel, name: String::new(), pos: [0.0; 2], size: [200.0, 60.0], anchor: 0, text: String::new(), font: 24.0, fg: [1.0; 4], bg: [0.15, 0.13, 0.12, 0.9], hover: [0.85, 0.42, 0.18, 1.0], radius: 8.0, border: 0.0, border_col: [1.0, 1.0, 1.0, 0.3], image: None, align: 1, sep: 12.0, action: Action::None, value: 50.0, visible: true } } }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Screen { pub id: u32, pub name: String, pub nodes: Vec<Node> }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Doc { pub screens: Vec<Screen>, pub w: f32, pub h: f32, pub next: u32, /** export folder inside the Godot project, as res:// (remembered) */ pub out: String }
impl Default for Doc { fn default() -> Self { Doc { screens: vec![], w: 1920.0, h: 1080.0, next: 1, out: String::new() } } }
impl Doc { fn id(&mut self) -> u32 { self.next += 1; self.next } }

struct Img { png: Vec<u8>, w: u32, h: u32, rgba: Vec<u8>, tex: Option<egui::TextureHandle> }
pub struct UiDesign { doc: Doc, imgs: HashMap<u32, Img>, scr: usize, sel: Option<u32>, drag: Option<(u32, u8, [f32; 2], [f32; 2], Pos2)>, preview: bool, undo: Vec<Doc>, redo: Vec<Doc>, last: Doc, rev: u64, snap: bool, img_for: Option<u32> }
pub fn new() -> Box<dyn Tab> { Box::new(UiDesign::fresh()) }

fn c32(c: [f32; 4]) -> Color32 { let t = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8; Color32::from_rgba_unmultiplied(t(c[0]), t(c[1]), t(c[2]), t(c[3])) }
fn anchor_frac(a: u8) -> (f32, f32) { ((a % 3) as f32 * 0.5, (a / 3).min(2) as f32 * 0.5) }
const ANCHORS: [&str; 10] = ["Top left", "Top", "Top right", "Left", "Centre", "Right", "Bottom left", "Bottom", "Bottom right", "Fill parent"];

/// Where every node sits on the screen (design pixels), the way Godot lays it out: containers stack or centre their visible children.
pub fn layout(s: &Screen, w: f32, h: f32) -> HashMap<u32, Rect> {
    fn go(s: &Screen, parent: Option<u32>, pr: Rect, pn: Option<&Node>, out: &mut HashMap<u32, Rect>) {
        let kids: Vec<&Node> = s.nodes.iter().filter(|n| n.parent == parent).collect(); let pk = pn.map(|n| n.kind);
        let shown: Vec<&&Node> = kids.iter().filter(|n| n.visible).collect(); let (sep, al) = pn.map_or((0.0, 0), |n| (n.sep, n.align));
        let total_v: f32 = shown.iter().map(|n| n.size[1]).sum::<f32>() + sep * shown.len().saturating_sub(1) as f32; let total_h: f32 = shown.iter().map(|n| n.size[0]).sum::<f32>() + sep * shown.len().saturating_sub(1) as f32;
        let mut cur = match pk { Some(K::VBox) => pr.min.y + [0.0, (pr.height() - total_v) / 2.0, pr.height() - total_v][al.min(2) as usize], Some(K::HBox) => pr.min.x + [0.0, (pr.width() - total_h) / 2.0, pr.width() - total_h][al.min(2) as usize], _ => 0.0 };
        for k in kids {
            let r = match pk {
                Some(K::VBox) if k.visible => { let r = Rect::from_min_size(pos2(pr.min.x, cur), vec2(pr.width(), k.size[1])); cur += k.size[1] + sep; r }
                Some(K::HBox) if k.visible => { let r = Rect::from_min_size(pos2(cur, pr.min.y), vec2(k.size[0], pr.height())); cur += k.size[0] + sep; r }
                Some(K::Center) => Rect::from_center_size(pr.center(), vec2(k.size[0], k.size[1])),
                Some(K::VBox | K::HBox) => Rect::from_min_size(pr.min, vec2(k.size[0], k.size[1])),
                _ => if k.anchor == 9 { pr } else { Rect::from_min_size(pr.min + vec2(k.pos[0], k.pos[1]), vec2(k.size[0], k.size[1])) },
            };
            out.insert(k.id, r); go(s, Some(k.id), r, Some(k), out);
        }
    }
    let mut out = HashMap::new(); go(s, None, Rect::from_min_size(Pos2::ZERO, vec2(w, h)), None, &mut out); out
}
/// Nodes in draw order (parents before children) with their depth.
fn order(s: &Screen) -> Vec<(usize, usize)> {
    fn go(s: &Screen, p: Option<u32>, d: usize, out: &mut Vec<(usize, usize)>) { for (i, n) in s.nodes.iter().enumerate() { if n.parent == p { out.push((i, d)); go(s, Some(n.id), d + 1, out); } } }
    let mut v = vec![]; go(s, None, 0, &mut v); v
}

impl UiDesign {
    #[cfg(test)] pub fn test_new() -> UiDesign { UiDesign::fresh() }
    fn fresh() -> UiDesign { UiDesign { doc: Doc::default(), imgs: HashMap::new(), scr: 0, sel: None, drag: None, preview: false, undo: vec![], redo: vec![], last: Doc::default(), rev: 0, snap: true, img_for: None } }
    fn screen(&mut self) -> Option<&mut Screen> { let i = self.scr.min(self.doc.screens.len().saturating_sub(1)); self.doc.screens.get_mut(i) }
    fn node(&mut self, id: u32) -> Option<&mut Node> { self.screen()?.nodes.iter_mut().find(|n| n.id == id) }
    fn cur(&self) -> Option<&Node> { let id = self.sel?; self.doc.screens.get(self.scr)?.nodes.iter().find(|n| n.id == id) }
    fn add_screen(&mut self, name: &str) -> usize { let id = self.doc.id(); let n = self.doc.screens.len(); let name = if self.doc.screens.iter().any(|s| s.name == name) { format!("{name} {}", n + 1) } else { name.to_string() }; self.doc.screens.push(Screen { id, name, nodes: vec![] }); self.scr = n; self.sel = None; n }
    /// Add a control inside the selection when it can hold one (else next to it), at a sensible spot.
    fn add(&mut self, kind: K) -> u32 {
        if self.doc.screens.is_empty() { self.add_screen("Main menu"); }
        let parent = self.cur().and_then(|n| if n.kind.holds() { Some(n.id) } else { n.parent });
        let id = self.doc.id(); let (w, h) = (self.doc.w, self.doc.h);
        let mut n = Node { id, parent, kind, name: kind.label().replace(' ', ""), ..Node::default() };
        match kind {
            K::Button => { n.text = "Button".into(); n.size = [320.0, 64.0]; }
            K::Label => { n.text = "Title".into(); n.size = [480.0, 80.0]; n.font = 48.0; n.bg = [0.0; 4]; }
            K::Check => { n.text = "Option".into(); n.size = [320.0, 48.0]; }
            K::Slider | K::Progress => { n.size = [320.0, 32.0]; n.fg = [0.85, 0.42, 0.18, 1.0]; }
            K::Color => { n.anchor = 9; n.size = [w, h]; n.bg = [0.08, 0.07, 0.07, 1.0]; }
            K::Image => { n.size = [256.0, 256.0]; }
            K::VBox => { n.size = [360.0, 320.0]; n.anchor = 4; }
            K::HBox => { n.size = [640.0, 80.0]; n.anchor = 4; }
            K::Center => { n.anchor = 9; n.size = [w, h]; }
            K::Panel => { n.size = [480.0, 360.0]; n.anchor = 4; }
        }
        let pr = parent.and_then(|p| self.doc.screens.get(self.scr).and_then(|s| layout(s, w, h).get(&p).copied())).unwrap_or(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
        if n.anchor != 9 { n.pos = [((pr.width() - n.size[0]) / 2.0).round(), ((pr.height() - n.size[1]) / 2.0).round()]; }
        if let Some(s) = self.screen() { let base = n.name.clone(); let mut k = 1; while s.nodes.iter().any(|m| m.name == n.name) { k += 1; n.name = format!("{base}{k}"); } s.nodes.push(n); }
        self.sel = Some(id); id
    }
    fn delete(&mut self, id: u32) { let Some(s) = self.screen() else { return }; let mut gone = vec![id]; let mut k = 0; while k < gone.len() { let p = gone[k]; gone.extend(s.nodes.iter().filter(|n| n.parent == Some(p)).map(|n| n.id)); k += 1; } s.nodes.retain(|n| !gone.contains(&n.id)); self.sel = None; }
    fn duplicate(&mut self, id: u32) {
        let Some(s) = self.doc.screens.get(self.scr).cloned() else { return }; let mut map: HashMap<u32, u32> = HashMap::new(); let mut todo = vec![id]; let mut copies = vec![];
        while let Some(p) = todo.pop() { let Some(n) = s.nodes.iter().find(|n| n.id == p) else { continue }; let nid = self.doc.id(); map.insert(p, nid); let mut c = n.clone(); c.id = nid; if p == id { c.pos[0] += 16.0; c.pos[1] += 16.0; c.name = format!("{}Copy", c.name); } copies.push(c); todo.extend(s.nodes.iter().filter(|n| n.parent == Some(p)).map(|n| n.id)); }
        for c in copies.iter_mut() { if c.id != map[&id] { c.parent = c.parent.and_then(|p| map.get(&p).copied()); } }
        if let Some(sc) = self.screen() { let at = sc.nodes.iter().rposition(|n| n.id == id).map_or(sc.nodes.len(), |i| i + 1); for (k, c) in copies.into_iter().enumerate() { sc.nodes.insert((at + k).min(sc.nodes.len()), c); } }
        self.sel = map.get(&id).copied();
    }
    /// Starter screens: a title menu, a pause menu and an options screen, linked to each other.
    pub(crate) fn template(&mut self, which: &str) {
        let accent = [0.85, 0.42, 0.18, 1.0];
        let btn = |me: &mut UiDesign, t: &str, a: Action| { let id = me.add(K::Button); if let Some(n) = me.node(id) { n.text = t.into(); n.name = t.replace(' ', ""); n.action = a; } };
        match which {
            "title" => {
                self.add_screen("Main menu"); self.add(K::Color); self.sel = None; let c = self.add(K::Center); let _ = c; let v = self.add(K::VBox); if let Some(n) = self.node(v) { n.size = [420.0, 460.0]; n.name = "Menu".into(); }
                let t = self.add(K::Label); if let Some(n) = self.node(t) { n.text = "My Game".into(); n.font = 72.0; n.size = [420.0, 120.0]; n.fg = accent; }
                self.sel = Some(v); btn(self, "Play", Action::Scene("res://main.tscn".into())); self.sel = Some(v); btn(self, "Options", Action::None); self.sel = Some(v); btn(self, "Quit", Action::Quit);
            }
            "pause" => { self.add_screen("Pause"); let c = self.add(K::Color); if let Some(n) = self.node(c) { n.bg = [0.0, 0.0, 0.0, 0.6]; } self.sel = None; self.add(K::Center); let p = self.add(K::Panel); if let Some(n) = self.node(p) { n.size = [480.0, 420.0]; }
                let v = self.add(K::VBox); if let Some(n) = self.node(v) { n.anchor = 9; } let t = self.add(K::Label); if let Some(n) = self.node(t) { n.text = "Paused".into(); n.size = [400.0, 90.0]; }
                self.sel = Some(v); btn(self, "Resume", Action::Signal("resume".into())); self.sel = Some(v); btn(self, "Main menu", Action::None); self.sel = Some(v); btn(self, "Quit", Action::Quit); }
            _ => { self.add_screen("Options"); self.add(K::Color); self.sel = None; self.add(K::Center); let v = self.add(K::VBox); if let Some(n) = self.node(v) { n.size = [520.0, 420.0]; }
                let t = self.add(K::Label); if let Some(n) = self.node(t) { n.text = "Options".into(); } for l in ["Music volume", "Sound volume"] { self.sel = Some(v); let x = self.add(K::Label); if let Some(n) = self.node(x) { n.text = l.into(); n.font = 22.0; n.size = [520.0, 36.0]; n.align = 0; } self.sel = Some(v); let s = self.add(K::Slider); if let Some(n) = self.node(s) { n.name = l.replace(' ', ""); } }
                self.sel = Some(v); let c = self.add(K::Check); if let Some(n) = self.node(c) { n.text = "Full screen".into(); n.name = "Fullscreen".into(); } self.sel = Some(v); btn(self, "Back", Action::None); }
        }
        // link "Options" / "Main menu" / "Back" buttons to the matching screens when they exist
        let ids: Vec<(u32, String)> = self.doc.screens.iter().map(|s| (s.id, s.name.clone())).collect(); let find = |n: &str| ids.iter().find(|(_, m)| m == n).map(|(i, _)| *i);
        for s in self.doc.screens.iter_mut() { for n in s.nodes.iter_mut().filter(|n| n.kind == K::Button && n.action == Action::None) { let to = match n.text.as_str() { "Options" => find("Options"), "Main menu" | "Back" => find("Main menu"), _ => None }; if let Some(t) = to { n.action = Action::Screen(t); } } }
        self.sel = None;
    }
    fn tex(&mut self, ctx: &egui::Context, id: u32) -> Option<egui::TextureHandle> { let i = self.imgs.get_mut(&id)?; Some(i.tex.get_or_insert_with(|| ctx.load_texture(format!("ui_img_{id}"), egui::ColorImage::from_rgba_unmultiplied([i.w as usize, i.h as usize], &i.rgba), egui::TextureOptions::LINEAR)).clone()) }
    fn add_image_file(&mut self, p: &std::path::Path) -> Option<u32> { let b = std::fs::read(p).ok()?; let (w, h, rgba) = crate::project::decode_rgba(&b)?; let id = self.doc.id(); let png = crate::project::png(w, h, &rgba, image::ExtendedColorType::Rgba8).ok()?; self.imgs.insert(id, Img { png, w, h, rgba, tex: None }); Some(id) }

    // ------------------------------------------------------------------ export
    /// Files for Godot (relative to the export folder) given that folder's res:// path.
    pub fn godot_files(&self, res: &str) -> Vec<(String, Vec<u8>)> {
        let res = { let r = res.trim_end_matches('/'); if r == "res:" { "res:/".to_string() } else { r.to_string() } };
        let mut files = vec![]; let slug = |s: &str| crate::export::slug(s).to_lowercase(); let mut used_imgs = std::collections::HashSet::new();
        let (w, h) = (self.doc.w, self.doc.h);
        for s in &self.doc.screens {
            let rects = layout(s, w, h); let base = slug(&s.name); let mut ext = vec![format!("[ext_resource type=\"Script\" path=\"{res}/{base}.gd\" id=\"script\"]")]; let mut subs = String::new(); let mut body = String::new();
            body += &format!("[node name=\"{}\" type=\"Control\"]\nlayout_mode = 3\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\ngrow_horizontal = 2\ngrow_vertical = 2\nscript = ExtResource(\"script\")\n", crate::export::slug(&s.name));
            // unique names among siblings, and every node's path from the root
            let mut paths: HashMap<u32, String> = HashMap::new(); let mut taken: HashMap<(Option<u32>, String), u32> = HashMap::new(); let mut wires = String::new();
            for (i, _) in order(s) { let n = &s.nodes[i]; let mut nm = crate::export::slug(if n.name.is_empty() { n.kind.label() } else { &n.name }); let c = taken.entry((n.parent, nm.clone())).or_insert(0); *c += 1; if *c > 1 { nm = format!("{nm}{c}"); }
                let ppath = n.parent.and_then(|p| paths.get(&p).cloned()); let parent = ppath.clone().unwrap_or_else(|| ".".into()); paths.insert(n.id, match &ppath { Some(p) => format!("{p}/{nm}"), None => nm.clone() });
                let in_box = n.parent.and_then(|p| s.nodes.iter().find(|m| m.id == p)).is_some_and(|p| p.kind.container());
                body += &format!("\n[node name=\"{nm}\" type=\"{}\" parent=\"{parent}\"]\n", n.kind.godot());
                if !n.visible { body += "visible = false\n"; }
                if in_box { body += &format!("custom_minimum_size = Vector2({}, {})\nlayout_mode = 2\n", f(n.size[0]), f(n.size[1])); }
                else if n.anchor == 9 { body += "layout_mode = 1\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\ngrow_horizontal = 2\ngrow_vertical = 2\n"; }
                else { let (ax, ay) = anchor_frac(n.anchor); let pr = n.parent.and_then(|p| rects.get(&p)).copied().unwrap_or(Rect::from_min_size(Pos2::ZERO, vec2(w, h))); let (ol, ot) = (n.pos[0] - ax * pr.width(), n.pos[1] - ay * pr.height());
                    let preset = [0, 5, 1, 4, 8, 6, 2, 7, 3][n.anchor as usize];
                    body += &format!("layout_mode = 1\nanchors_preset = {preset}\nanchor_left = {ax}\nanchor_top = {ay}\nanchor_right = {ax}\nanchor_bottom = {ay}\noffset_left = {}\noffset_top = {}\noffset_right = {}\noffset_bottom = {}\ngrow_horizontal = {}\ngrow_vertical = {}\n", f(ol), f(ot), f(ol + n.size[0]), f(ot + n.size[1]), [1, 2, 0][(n.anchor % 3) as usize], [1, 2, 0][(n.anchor / 3) as usize]); }
                let sb = |id: &str, c: [f32; 4], subs: &mut String| { *subs += &format!("[sub_resource type=\"StyleBoxFlat\" id=\"{id}\"]\nbg_color = {}\ncorner_radius_top_left = {r}\ncorner_radius_top_right = {r}\ncorner_radius_bottom_right = {r}\ncorner_radius_bottom_left = {r}\nborder_width_left = {b}\nborder_width_top = {b}\nborder_width_right = {b}\nborder_width_bottom = {b}\nborder_color = {}\ncontent_margin_left = 12.0\ncontent_margin_right = 12.0\n\n", col(c), col(n.border_col), r = n.radius.round() as i32, b = n.border.round() as i32); };
                if n.kind.has_text() { body += &format!("text = \"{}\"\ntheme_override_font_sizes/font_size = {}\ntheme_override_colors/font_color = {}\n", esc(&n.text), n.font.round() as i32, col(n.fg)); }
                match n.kind {
                    K::Label => { body += &format!("horizontal_alignment = {}\nvertical_alignment = 1\nautowrap_mode = 3\n", n.align.min(2)); if n.bg[3] > 0.0 { sb(&format!("sb{}", n.id), n.bg, &mut subs); body += &format!("theme_override_styles/normal = SubResource(\"sb{}\")\n", n.id); } }
                    K::Button => { sb(&format!("sb{}", n.id), n.bg, &mut subs); sb(&format!("sh{}", n.id), n.hover, &mut subs); body += &format!("theme_override_colors/font_hover_color = {}\ntheme_override_styles/normal = SubResource(\"sb{i}\")\ntheme_override_styles/hover = SubResource(\"sh{i}\")\ntheme_override_styles/pressed = SubResource(\"sh{i}\")\ntheme_override_styles/focus = SubResource(\"sh{i}\")\nalignment = {}\n", col(n.fg), n.align.min(2), i = n.id); }
                    K::Panel => { sb(&format!("sb{}", n.id), n.bg, &mut subs); body += &format!("theme_override_styles/panel = SubResource(\"sb{}\")\n", n.id); }
                    K::Color => body += &format!("color = {}\n", col(n.bg)),
                    K::Image => if let Some(im) = n.image.filter(|i| self.imgs.contains_key(i)) { let rel = format!("img/{im}.png"); if used_imgs.insert(im) { files.push((rel.clone(), self.imgs[&im].png.clone())); } ext.push(format!("[ext_resource type=\"Texture2D\" path=\"{res}/{rel}\" id=\"img{im}\"]")); body += &format!("texture = ExtResource(\"img{im}\")\nexpand_mode = 1\nstretch_mode = 5\n"); },
                    K::Check => body += &format!("button_pressed = {}\n", n.value > 0.5),
                    K::Slider | K::Progress => body += &format!("value = {}\n", f(n.value)),
                    K::VBox | K::HBox => body += &format!("theme_override_constants/separation = {}\nalignment = {}\n", n.sep.round() as i32, n.align.min(2)),
                    K::Center => {}
                }
                if n.kind == K::Button { let p = &paths[&n.id]; let call = match &n.action {
                    Action::Screen(t) => self.doc.screens.iter().find(|x| x.id == *t).map(|x| format!("get_tree().change_scene_to_file(\"{res}/{}.tscn\")", slug(&x.name))),
                    Action::Scene(sc) if !sc.trim().is_empty() => Some(format!("get_tree().change_scene_to_file(\"{}\")", esc(sc.trim()))),
                    Action::Quit => Some("get_tree().quit()".into()), Action::Signal(sg) if !sg.trim().is_empty() => Some(format!("ui_action.emit(\"{}\")", esc(sg.trim()))), _ => None };
                  if let Some(c) = call { wires += &format!("\t$\"{p}\".pressed.connect(func(): {c})\n"); } }
            }
            let tscn = format!("[gd_scene load_steps={} format=3]\n\n{}\n\n{subs}{body}", ext.len() + subs.matches("[sub_resource").count() + 1, ext.join("\n"));
            let gd = format!("extends Control\n## {} — made in Kiln UI. Buttons switch screens, open scenes or quit; a button set to \"Signal\" emits ui_action with its name.\n\nsignal ui_action(action: String)\n\nfunc _ready() -> void:\n{}", s.name, if wires.is_empty() { "\tpass\n".to_string() } else { wires });
            files.push((format!("{base}.tscn"), tscn.into_bytes())); files.push((format!("{base}.gd"), gd.into_bytes()));
        }
        files
    }
    fn export_to(&mut self, dir: &std::path::Path) {
        let res = crate::export::res_path(dir); let files = self.godot_files(&res); let mut n = 0;
        for (rel, b) in &files { let p = dir.join(rel); if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } if std::fs::write(&p, b).is_ok() { n += 1; } }
        self.doc.out = res.clone(); notify(Level::Success, format!("Wrote {n} files to {} (open a screen's .tscn in Godot, or set it as the main scene)", dir.display()));
    }

    // ------------------------------------------------------------------ UI
    fn left(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Screens");
        let mut go = None; let mut del = None;
        for (i, s) in self.doc.screens.iter_mut().enumerate() { ui.horizontal(|ui| {
            if ui.selectable_label(i == self.scr, &s.name).clicked() { go = Some(i); }
            ui.menu_button("⋯", |ui| { ui.label("Name"); ui.text_edit_singleline(&mut s.name); if ui.button("Delete screen").clicked() { del = Some(i); ui.close(); } });
        }); }
        if let Some(i) = go { self.scr = i; self.sel = None; } if let Some(i) = del { self.doc.screens.remove(i); self.scr = self.scr.min(self.doc.screens.len().saturating_sub(1)); self.sel = None; }
        ui.horizontal_wrapped(|ui| { if ui.button("+ Screen").clicked() { self.add_screen("Screen"); } ui.menu_button("+ From template", |ui| { for (k, l) in [("title", "Title menu"), ("pause", "Pause menu"), ("options", "Options")] { if ui.button(l).clicked() { self.template(k); ui.close(); } } }); });
        theme::section(ui, "Add");
        ui.horizontal_wrapped(|ui| { for k in K::ALL { if ui.button(k.label()).on_hover_text(k.tip()).clicked() { self.add(k); } } });
        theme::section(ui, "Layers");
        let Some(s) = self.doc.screens.get(self.scr) else { ui.label(egui::RichText::new("No screen yet").color(theme::BONE3)); return };
        let rows: Vec<(u32, String, usize, K, bool)> = order(s).into_iter().map(|(i, d)| { let n = &s.nodes[i]; (n.id, n.name.clone(), d, n.kind, n.visible) }).collect();
        let mut pick = None; let mut eye = None;
        egui::ScrollArea::vertical().id_salt("ui_layers").auto_shrink([false, false]).show(ui, |ui| { for (id, name, d, k, vis) in rows { ui.horizontal(|ui| { ui.add_space(d as f32 * 12.0);
            if ui.small_button(if vis { "◉" } else { "○" }).on_hover_text("Show / hide").clicked() { eye = Some(id); }
            if ui.selectable_label(self.sel == Some(id), format!("{name}  ·  {}", k.label())).clicked() { pick = Some(id); } }); } });
        if let Some(i) = pick { self.sel = Some(i); } if let Some(i) = eye { if let Some(n) = self.node(i) { n.visible = !n.visible; } }
    }
    fn inspector(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.sel else { ui.label(egui::RichText::new("Select a control on the screen or in Layers to edit it.").color(theme::BONE3));
            theme::section(ui, "Screen size"); let (mut w, mut h) = (self.doc.w, self.doc.h);
            ui.horizontal(|ui| { ui.add(theme::drag_value(&mut w).range(160.0..=7680.0)); ui.label("x"); ui.add(theme::drag_value(&mut h).range(160.0..=7680.0)); }); self.doc.w = w; self.doc.h = h;
            ui.horizontal_wrapped(|ui| { for (l, a, b) in [("1080p", 1920.0, 1080.0), ("720p", 1280.0, 720.0), ("Phone", 1080.0, 1920.0), ("Pixel", 640.0, 360.0)] { if ui.small_button(l).clicked() { self.doc.w = a; self.doc.h = b; } } }); return };
        let screens: Vec<(u32, String)> = self.doc.screens.iter().map(|s| (s.id, s.name.clone())).collect();
        let parents: Vec<(u32, String)> = self.doc.screens.get(self.scr).map(|s| s.nodes.iter().filter(|n| n.kind.holds() && n.id != id).map(|n| (n.id, n.name.clone())).collect()).unwrap_or_default();
        let in_box = { let s = &self.doc.screens[self.scr]; s.nodes.iter().find(|n| n.id == id).and_then(|n| n.parent).and_then(|p| s.nodes.iter().find(|m| m.id == p)).is_some_and(|p| p.kind.container()) };
        let mut act = None; let mut pick_img = false; let imgs: Vec<u32> = { let mut v: Vec<u32> = self.imgs.keys().copied().collect(); v.sort(); v };
        let Some(n) = self.node(id) else { return };
        ui.label(egui::RichText::new(n.kind.label()).font(egui::FontId::new(16.0, theme::semibold())).color(theme::BONE)); ui.label(egui::RichText::new(format!("Godot {}", n.kind.godot())).small().color(theme::BONE3));
        egui::Grid::new("ui_insp").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
            ui.label("Name"); ui.text_edit_singleline(&mut n.name); ui.end_row();
            ui.label("Inside"); egui::ComboBox::from_id_salt("ui_par").width(150.0).selected_text(n.parent.and_then(|p| parents.iter().find(|x| x.0 == p)).map_or("The screen".to_string(), |x| x.1.clone())).show_ui(ui, |ui| { ui.selectable_value(&mut n.parent, None, "The screen"); for (pid, pn) in &parents { ui.selectable_value(&mut n.parent, Some(*pid), pn); } }); ui.end_row();
            if !in_box {
                ui.label("Stick to").on_hover_text("Where it stays when the game window is a different size (Godot anchors)"); egui::ComboBox::from_id_salt("ui_anchor").width(150.0).selected_text(ANCHORS[n.anchor.min(9) as usize]).show_ui(ui, |ui| { for (i, a) in ANCHORS.iter().enumerate() { ui.selectable_value(&mut n.anchor, i as u8, *a); } }); ui.end_row();
                if n.anchor != 9 { ui.label("Position"); ui.horizontal(|ui| { ui.add(theme::drag_value(&mut n.pos[0]).speed(1.0)); ui.add(theme::drag_value(&mut n.pos[1]).speed(1.0)); }); ui.end_row(); }
            }
            if n.anchor != 9 || in_box { ui.label(if in_box { "Min size" } else { "Size" }); ui.horizontal(|ui| { ui.add(theme::drag_value(&mut n.size[0]).speed(1.0).range(1.0..=8000.0)); ui.add(theme::drag_value(&mut n.size[1]).speed(1.0).range(1.0..=8000.0)); }); ui.end_row(); }
            if n.kind.has_text() { ui.label("Text"); ui.text_edit_multiline(&mut n.text); ui.end_row(); ui.label("Font size"); ui.add(theme::drag_value(&mut n.font).range(6.0..=300.0)); ui.end_row(); ui.label("Text colour"); theme::color_rgba(ui, &mut n.fg); ui.end_row(); }
            if matches!(n.kind, K::Label | K::Button | K::VBox | K::HBox) { ui.label("Align"); theme::segmented(ui, &mut n.align, &[(0u8, "Start", "Left / top"), (1, "Centre", "Centre"), (2, "End", "Right / bottom")]); ui.end_row(); }
            if matches!(n.kind, K::Panel | K::Button | K::Label | K::Color) { ui.label(if n.kind == K::Color { "Colour" } else { "Fill" }); theme::color_rgba(ui, &mut n.bg); ui.end_row(); }
            if n.kind == K::Button { ui.label("Hover fill"); theme::color_rgba(ui, &mut n.hover); ui.end_row(); }
            if matches!(n.kind, K::Panel | K::Button | K::Label) { ui.label("Corners"); ui.add(theme::slider(&mut n.radius, 0.0..=64.0)); ui.end_row(); ui.label("Border"); ui.horizontal(|ui| { ui.add(theme::drag_value(&mut n.border).range(0.0..=16.0).suffix(" px")); theme::color_rgba(ui, &mut n.border_col); }); ui.end_row(); }
            if matches!(n.kind, K::VBox | K::HBox) { ui.label("Gap"); ui.add(theme::drag_value(&mut n.sep).range(0.0..=400.0).suffix(" px")); ui.end_row(); }
            if matches!(n.kind, K::Slider | K::Progress) { ui.label("Value"); ui.add(theme::slider(&mut n.value, 0.0..=100.0)); ui.end_row(); ui.label("Colour"); theme::color_rgba(ui, &mut n.fg); ui.end_row(); }
            if n.kind == K::Check { let mut on = n.value > 0.5; ui.label("Ticked"); if ui.checkbox(&mut on, "").changed() { n.value = if on { 1.0 } else { 0.0 }; } ui.end_row(); }
            if n.kind == K::Image { ui.label("Picture"); ui.horizontal(|ui| { if ui.button("Choose…").clicked() { pick_img = true; } egui::ComboBox::from_id_salt("ui_img").width(80.0).selected_text(n.image.map_or("none".to_string(), |i| format!("#{i}"))).show_ui(ui, |ui| { ui.selectable_value(&mut n.image, None, "none"); for i in &imgs { ui.selectable_value(&mut n.image, Some(*i), format!("#{i}")); } }); }); ui.end_row(); }
            if n.kind == K::Button {
                ui.label("When pressed"); let cur = match &n.action { Action::None => "Nothing", Action::Screen(_) => "Go to screen", Action::Scene(_) => "Open scene", Action::Quit => "Quit the game", Action::Signal(_) => "Send signal" };
                egui::ComboBox::from_id_salt("ui_act").width(150.0).selected_text(cur).show_ui(ui, |ui| {
                    if ui.selectable_label(matches!(n.action, Action::None), "Nothing").clicked() { n.action = Action::None; }
                    if ui.selectable_label(matches!(n.action, Action::Screen(_)), "Go to screen").clicked() { n.action = Action::Screen(screens.first().map_or(0, |s| s.0)); }
                    if ui.selectable_label(matches!(n.action, Action::Scene(_)), "Open scene").on_hover_text("Any Godot scene, e.g. your game or a Kiln Scenes export").clicked() { n.action = Action::Scene("res://main.tscn".into()); }
                    if ui.selectable_label(matches!(n.action, Action::Quit), "Quit the game").clicked() { n.action = Action::Quit; }
                    if ui.selectable_label(matches!(n.action, Action::Signal(_)), "Send signal").on_hover_text("The screen's script emits ui_action(name): connect it in your own code").clicked() { n.action = Action::Signal(n.name.to_lowercase()); }
                }); ui.end_row();
                match &mut n.action { Action::Screen(t) => { ui.label("Screen"); egui::ComboBox::from_id_salt("ui_to").width(150.0).selected_text(screens.iter().find(|s| s.0 == *t).map_or("?", |s| s.1.as_str())).show_ui(ui, |ui| { for (sid, sn) in &screens { ui.selectable_value(t, *sid, sn); } }); ui.end_row(); }
                    Action::Scene(p) => { ui.label("Scene"); ui.text_edit_singleline(p).on_hover_text("res:// path of the scene"); ui.end_row(); }
                    Action::Signal(sg) => { ui.label("Signal name"); ui.text_edit_singleline(sg); ui.end_row(); } _ => {} }
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| { if ui.button("Duplicate").on_hover_text("Ctrl+D").clicked() { act = Some(1); } if ui.button("Delete").on_hover_text("Del").clicked() { act = Some(2); } if ui.button("Up").on_hover_text("Earlier in its parent (drawn below, first in a column)").clicked() { act = Some(3); } if ui.button("Down").clicked() { act = Some(4); } });
        if pick_img { self.img_for = Some(id); fd::pick("ui_img", || rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])); }
        match act { Some(1) => self.duplicate(id), Some(2) => self.delete(id), Some(k @ (3 | 4)) => self.reorder(id, k == 3), _ => {} }
    }
    fn reorder(&mut self, id: u32, up: bool) { let Some(s) = self.screen() else { return }; let Some(i) = s.nodes.iter().position(|n| n.id == id) else { return }; let p = s.nodes[i].parent;
        let sib: Vec<usize> = (0..s.nodes.len()).filter(|k| s.nodes[*k].parent == p).collect(); let Some(at) = sib.iter().position(|k| *k == i) else { return };
        let other = if up { at.checked_sub(1) } else { (at + 1 < sib.len()).then_some(at + 1) }; if let Some(o) = other { s.nodes.swap(i, sib[o]); } }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag()); let area = resp.rect;
        painter.rect_filled(area, 0.0, theme::INK0);
        let Some(s) = self.doc.screens.get(self.scr).cloned() else {
            if let Some(b) = theme::empty_state(ui, area, "Design a game menu", "Start from a template (title, pause, options) or add an empty screen. Export writes Godot Control scenes with working buttons.", &["Title menu", "Empty screen"]) { if b == 0 { self.template("title"); } else { self.add_screen("Main menu"); } }
            return };
        let (w, h) = (self.doc.w, self.doc.h); let z = ((area.width() - 40.0) / w).min((area.height() - 40.0) / h).max(0.05);
        let origin = area.center() - vec2(w, h) * z / 2.0; let to = |p: Pos2| origin + p.to_vec2() * z; let tr = |r: Rect| Rect::from_min_max(to(r.min), to(r.max));
        let screen = Rect::from_min_size(origin, vec2(w, h) * z);
        painter.rect_filled(screen, 0.0, Color32::from_rgb(24, 22, 26)); painter.rect_stroke(screen, 0.0, Stroke::new(1.0, theme::LINE), egui::StrokeKind::Outside);
        let rects = layout(&s, w, h); let ptr = resp.hover_pos(); let p = painter.with_clip_rect(screen);
        let mut hovered_btn = None;
        for (i, _) in order(&s) {
            let n = &s.nodes[i]; if !n.visible { continue; } let hidden_parent = { let mut q = n.parent; let mut h = false; while let Some(pid) = q { let Some(m) = s.nodes.iter().find(|m| m.id == pid) else { break }; if !m.visible { h = true; break; } q = m.parent; } h }; if hidden_parent { continue; }
            let r = tr(rects[&n.id]); let hot = ptr.is_some_and(|q| r.contains(q)); let rad = n.radius * z;
            match n.kind {
                K::Color => { p.rect_filled(r, 0.0, c32(n.bg)); }
                K::Panel => { p.rect_filled(r, rad, c32(n.bg)); if n.border > 0.0 { p.rect_stroke(r, rad, Stroke::new(n.border * z, c32(n.border_col)), egui::StrokeKind::Inside); } }
                K::Button => { if self.preview && hot { hovered_btn = Some(n.id); } let fill = if self.preview && hot { n.hover } else { n.bg }; p.rect_filled(r, rad, c32(fill)); if n.border > 0.0 { p.rect_stroke(r, rad, Stroke::new(n.border * z, c32(n.border_col)), egui::StrokeKind::Inside); }
                    let a = [egui::Align2::LEFT_CENTER, egui::Align2::CENTER_CENTER, egui::Align2::RIGHT_CENTER][n.align.min(2) as usize]; let x = [r.min.x + 12.0 * z, r.center().x, r.max.x - 12.0 * z][n.align.min(2) as usize];
                    p.text(pos2(x, r.center().y), a, &n.text, egui::FontId::proportional((n.font * z).max(4.0)), c32(n.fg)); }
                K::Label => { if n.bg[3] > 0.0 { p.rect_filled(r, rad, c32(n.bg)); } let a = [egui::Align2::LEFT_CENTER, egui::Align2::CENTER_CENTER, egui::Align2::RIGHT_CENTER][n.align.min(2) as usize]; let x = [r.min.x, r.center().x, r.max.x][n.align.min(2) as usize]; p.text(pos2(x, r.center().y), a, &n.text, egui::FontId::proportional((n.font * z).max(4.0)), c32(n.fg)); }
                K::Check => { let b = Rect::from_min_size(pos2(r.min.x, r.center().y - 10.0 * z), vec2(20.0, 20.0) * z); p.rect_stroke(b, 3.0 * z, Stroke::new(1.5, c32(n.fg)), egui::StrokeKind::Inside); if n.value > 0.5 { p.rect_filled(b.shrink(4.0 * z), 2.0 * z, c32(n.fg)); } p.text(pos2(b.max.x + 8.0 * z, r.center().y), egui::Align2::LEFT_CENTER, &n.text, egui::FontId::proportional((n.font * z).max(4.0)), c32(n.fg)); }
                K::Slider => { let y = r.center().y; p.line_segment([pos2(r.min.x, y), pos2(r.max.x, y)], Stroke::new(4.0 * z, Color32::from_gray(90))); let x = r.min.x + r.width() * n.value / 100.0; p.line_segment([pos2(r.min.x, y), pos2(x, y)], Stroke::new(4.0 * z, c32(n.fg))); p.circle_filled(pos2(x, y), 9.0 * z, Color32::WHITE); }
                K::Progress => { p.rect_filled(r, 4.0 * z, Color32::from_gray(50)); p.rect_filled(Rect::from_min_size(r.min, vec2(r.width() * n.value / 100.0, r.height())), 4.0 * z, c32(n.fg)); }
                K::Image => { match n.image.and_then(|im| self.tex(ui.ctx(), im)) { Some(t) => { let sz = t.size_vec2(); let k = (r.width() / sz.x).min(r.height() / sz.y); p.image(t.id(), Rect::from_center_size(r.center(), sz * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); } None => { p.rect_stroke(r, 0.0, Stroke::new(1.0, theme::BONE3), egui::StrokeKind::Inside); p.text(r.center(), egui::Align2::CENTER_CENTER, "Image", egui::FontId::proportional(12.0), theme::BONE3); } } }
                K::VBox | K::HBox | K::Center => { if !self.preview { p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(120, 200, 255, 40)), egui::StrokeKind::Inside); } }
            }
        }
        // selection, handle and interaction
        let handle = |r: Rect| Rect::from_center_size(r.max, vec2(10.0, 10.0));
        if !self.preview { if let Some(r) = self.sel.and_then(|i| rects.get(&i)).map(|r| tr(*r)) { painter.rect_stroke(r, 0.0, Stroke::new(1.5, theme::EMBER), egui::StrokeKind::Outside); painter.rect_filled(handle(r), 2.0, theme::EMBER); } }
        let hit = |q: Pos2| order(&s).into_iter().rev().map(|(i, _)| &s.nodes[i]).find(|n| n.visible && rects.get(&n.id).is_some_and(|r| tr(*r).contains(q))).map(|n| n.id);
        if self.preview {
            if resp.clicked() { if let Some(b) = hovered_btn.and_then(|i| s.nodes.iter().find(|n| n.id == i)) { match &b.action {
                Action::Screen(t) => { if let Some(k) = self.doc.screens.iter().position(|x| x.id == *t) { self.scr = k; } }
                Action::Scene(sc) => notify(Level::Info, format!("In the game this opens {sc}")), Action::Quit => notify(Level::Info, "In the game this quits"), Action::Signal(sg) => notify(Level::Info, format!("In the game this emits ui_action(\"{sg}\")")), Action::None => {} } } }
            if hovered_btn.is_some() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
            return;
        }
        if resp.drag_started() { if let Some(q) = resp.interact_pointer_pos() {
            let on_handle = self.sel.and_then(|i| rects.get(&i)).is_some_and(|r| handle(tr(*r)).expand(3.0).contains(q));
            let target = if on_handle { self.sel } else { hit(q) };
            if let Some(id) = target { self.sel = Some(id); if let Some(n) = s.nodes.iter().find(|n| n.id == id) { self.drag = Some((id, on_handle as u8, n.pos, n.size, q)); } } } }
        if let (Some((id, mode, p0, s0, q0)), Some(q)) = (self.drag, resp.interact_pointer_pos()) { if resp.dragged() {
            let d = (q - q0) / z; let on = self.snap && !ui.input(|i| i.modifiers.alt); let snap = |v: f32| if on { (v / 8.0).round() * 8.0 } else { v.round() };
            let in_box = s.nodes.iter().find(|n| n.id == id).and_then(|n| n.parent).and_then(|pp| s.nodes.iter().find(|m| m.id == pp)).is_some_and(|pp| pp.kind.container());
            if let Some(n) = self.node(id) { if mode == 1 { n.size = [snap(s0[0] + d.x).max(4.0), snap(s0[1] + d.y).max(4.0)]; if n.anchor == 9 { n.anchor = 0; n.pos = [0.0, 0.0]; } } else if !in_box && n.anchor != 9 { n.pos = [snap(p0[0] + d.x), snap(p0[1] + d.y)]; } } } }
        if resp.drag_stopped() { self.drag = None; }
        if resp.clicked() { self.sel = resp.interact_pointer_pos().and_then(hit); }
        painter.text(screen.left_bottom() + vec2(0.0, 6.0), egui::Align2::LEFT_TOP, format!("{} x {}  ·  drag to move, corner to resize, Alt = no snap", w, h), egui::FontId::proportional(11.0), theme::BONE3);
    }
}
fn f(v: f32) -> String { crate::rigasset::num(v) }
fn col(c: [f32; 4]) -> String { format!("Color({}, {}, {}, {})", f(c[0]), f(c[1]), f(c[2]), f(c[3])) }
fn esc(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n") }

impl Tab for UiDesign {
    fn id(&self) -> &'static str { "uidesign" }
    fn title(&self) -> &'static str { "UI" }
    fn help(&self) -> &'static str { "Screens left: add one or start from a template (title / pause / options). Add controls with the buttons under Add: they go inside the selected Panel / Column / Row / Centre.\nCanvas: click to select, drag to move, drag the orange corner to resize (Alt = no 8 px snap). Arrow keys nudge, Del deletes, Ctrl+D duplicates, Ctrl+Z undoes.\nColumn / Row line their contents up like Godot's VBox / HBox: put menu buttons in a Column.\nButtons: When pressed = go to another screen, open a scene, quit, or send a signal. Preview tries them.\nExport to Godot writes one .tscn + .gd per screen (and the pictures) into a folder of your project." }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if let Some(p) = fd::take("ui_img") { if let Some(img) = self.add_image_file(&p) { if let Some(id) = self.img_for.take() { if let Some(n) = self.node(id) { n.image = Some(img); } } } else { notify(Level::Warn, "That file is not an image Kiln can read"); } }
        if let Some(d) = fd::take("ui_export") { self.export_to(&d); }
        // keys
        let typing = ui.ctx().text_edit_focused();
        if !typing { let (undo, redo, dup, del, arrows) = ui.input(|i| (i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z), i.modifiers.command && (i.key_pressed(egui::Key::Y) || (i.modifiers.shift && i.key_pressed(egui::Key::Z))), i.modifiers.command && i.key_pressed(egui::Key::D), i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
                [(egui::Key::ArrowLeft, -1.0, 0.0), (egui::Key::ArrowRight, 1.0, 0.0), (egui::Key::ArrowUp, 0.0, -1.0), (egui::Key::ArrowDown, 0.0, 1.0)].iter().filter(|k| i.key_pressed(k.0)).map(|k| (k.1 * if i.modifiers.shift { 8.0 } else { 1.0 }, k.2 * if i.modifiers.shift { 8.0 } else { 1.0 })).fold((0.0f32, 0.0f32), |a, b| (a.0 + b.0, a.1 + b.1))));
            if undo { if let Some(d) = self.undo.pop() { self.redo.push(std::mem::replace(&mut self.doc, d)); self.last = self.doc.clone(); self.sel = None; } }
            if redo { if let Some(d) = self.redo.pop() { self.undo.push(std::mem::replace(&mut self.doc, d)); self.last = self.doc.clone(); self.sel = None; } }
            if let Some(id) = self.sel { if dup { self.duplicate(id); } if del { self.delete(id); } if arrows != (0.0, 0.0) { if let Some(n) = self.node(id) { n.pos[0] += arrows.0; n.pos[1] += arrows.1; } } } }
        theme::top_bar(ui, "uidesign", |ui| {
            let name = self.doc.screens.get(self.scr).map_or("No screen".to_string(), |s| s.name.clone()); ui.label(egui::RichText::new(name).font(egui::FontId::new(15.0, theme::semibold())).color(theme::BONE));
            ui.add_space(8.0); theme::segmented(ui, &mut self.preview, &[(false, "Design", "Select, move and resize controls"), (true, "Preview", "Hover and click buttons as the player would")]);
            ui.checkbox(&mut self.snap, "Snap").on_hover_text("Moves and sizes snap to 8 px (hold Alt to place freely)");
        }, |ui| {
            if theme::primary_button(ui, "export", "Export to Godot", "Pick a folder inside your Godot project: every screen becomes a .tscn with a script that wires its buttons").clicked() { if self.doc.screens.is_empty() { notify(Level::Info, "Add a screen first"); } else { fd::pick_folder("ui_export", || rfd::FileDialog::new().set_title("Export the menus into this folder of your Godot project")); } }
        });
        egui::Panel::left("ui_left").default_size(250.0).min_size(210.0).max_size(340.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| self.left(ui)));
        egui::Panel::right("ui_right").default_size(290.0).min_size(240.0).max_size(360.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.inspector(ui)); }));
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK0).inner_margin(egui::Margin::same(5))).show(ui, |ui| self.canvas(ui));
        // undo snapshots: one per finished edit (a drag counts once, when the mouse is let go)
        if self.doc != self.last && !ui.input(|i| i.pointer.any_down()) { self.undo.push(std::mem::replace(&mut self.last, self.doc.clone())); if self.undo.len() > 200 { self.undo.remove(0); } self.redo.clear(); self.rev += 1; }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc.screens.is_empty() { return vec![]; } let mut v = vec![("ui.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
        for (id, i) in &self.imgs { v.push((format!("uiimg/{id}.png"), i.png.clone())); } v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1; *self = UiDesign { rev, ..UiDesign::fresh() }; self.doc = e.get("ui.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        for (k, b) in e { if let Some(id) = k.strip_prefix("uiimg/").and_then(|s| s.strip_suffix(".png")).and_then(|s| s.parse::<u32>().ok()) { if let Some((w, h, rgba)) = crate::project::decode_rgba(b) { self.imgs.insert(id, Img { png: b.clone(), w, h, rgba, tex: None }); } } }
        self.last = self.doc.clone();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = UiDesign { rev, ..UiDesign::fresh() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn template_exports_wired_screens() {
        let mut u = UiDesign::fresh(); u.template("title"); u.template("options");
        let files = u.godot_files("res://ui"); let main = String::from_utf8(files.iter().find(|f| f.0 == "main_menu.tscn").unwrap().1.clone()).unwrap();
        assert!(main.contains("type=\"VBoxContainer\"") && main.contains("custom_minimum_size") && main.contains("res://ui/main_menu.gd"));
        let gd = String::from_utf8(files.iter().find(|f| f.0 == "main_menu.gd").unwrap().1.clone()).unwrap();
        assert!(gd.contains("get_tree().quit()") && gd.contains("res://ui/options.tscn"), "{gd}");
        let r = layout(&u.doc.screens[0], 1920.0, 1080.0); assert!(r.values().all(|r| r.width() > 0.0));
    }
}
