use super::*;
use crate::screenfx::{FxStack, rigdoc};
use crate::theme;
use std::cell::{Cell, RefCell};

#[derive(Clone, Debug)]
enum FDrag {
    None,
    Move { anchor: f32 },
    Val { name: String, t: i64 },
}
thread_local! {
    static EXPANDED: Cell<bool> = const { Cell::new(true) };
    static CURVES: Cell<bool> = const { Cell::new(false) };
    static FSEL: RefCell<Vec<(String, i64)>> = const { RefCell::new(vec![]) };
    static FDRAG: RefCell<FDrag> = const { RefCell::new(FDrag::None) };
}
fn tq(t: f32) -> i64 {
    (t * 10000.0).round() as i64
}

pub struct FxRow {
    pub label: String,
    pub name: Option<String>,
}

fn sel_node(app: &Rig2d) -> Option<usize> {
    if let Sel::Node(i) = app.sel { Some(i) } else { None }
}
fn stack_of(app: &Rig2d, id: usize) -> Option<&FxStack> {
    let d = app.doc.as_ref()?;
    d.fx.effect_layers.get(&id).map(|e| &e.stack).or_else(|| d.fx.layer_stacks.get(&id))
}

fn info(app: &Rig2d, id: usize, name: &str) -> (String, f32, f32) {
    if let Some(i) = super::scene_tracks::info(name) {
        return i;
    }
    let pre = rigdoc::prefix(id);
    let rest = name.strip_prefix(&pre).unwrap_or(name);
    let (uid, key) = rest.split_once(':').unwrap_or(("0", rest));
    let uid: u32 = uid.parse().unwrap_or(0);
    let it = stack_of(app, id).and_then(|s| s.items.iter().find(|i| i.uid == uid));
    let tl = it.and_then(|i| i.template()).map_or("?", |t| t.label);
    let (l, lo, hi) = match key {
        "amount" => ("amount".to_string(), 0.0, 1.0),
        "on" => ("enabled".into(), 0.0, 1.0),
        "blend" => ("blend".into(), 0.0, 8.0),
        "tspeed" => ("anim speed".into(), 0.0, 4.0),
        "toffset" => ("time offset".into(), 0.0, 60.0),
        "tloop" => ("loop length".into(), 0.0, 60.0),
        "lx" => ("light x".into(), -0.5, 1.5),
        "ly" => ("light y".into(), -0.5, 1.5),
        k => match it.and_then(|i| i.template()).and_then(|t| t.params.iter().find(|p| p.key == k)) {
            Some(p) => (p.label.to_string(), p.min, p.max.max(p.min + 1e-3)),
            None => (k.to_string(), 0.0, 1.0),
        },
    };
    (format!("{tl}: {l}"), lo, hi)
}
fn keyed(app: &Rig2d, id: usize) -> Vec<String> {
    let Some(a) = app.cur_anim() else { return vec![] };
    let pre = rigdoc::prefix(id);
    let mut v: Vec<String> = a.params.iter().filter(|(k, ks)| k.starts_with(&pre) && !ks.is_empty()).map(|(k, _)| k.clone()).collect();
    v.sort_by_key(|k| {
        let (u, _) = k[pre.len()..].split_once(':').unwrap_or(("0", ""));
        (u.parse::<u32>().unwrap_or(0), k.clone())
    });
    v
}

pub fn rows(app: &Rig2d) -> Vec<FxRow> {
    let mut env = super::scene_tracks::rows(app);
    let Some(id) = sel_node(app) else { return env };
    if stack_of(app, id).is_none() {
        return env;
    }
    let exp = EXPANDED.with(|e| e.get());
    let names = keyed(app, id);
    let mut v = std::mem::take(&mut env);
    v.push(FxRow { label: format!("{}Effects ({})", if exp { "\u{2}" } else { "\u{3}" }, names.len()), name: None });
    if exp {
        if names.is_empty() {
            v.push(FxRow { label: "  (press key next to a slider, Animate mode)".into(), name: None });
        }
        for n in names {
            v.push(FxRow { label: format!("  {}", info(app, id, &n).0), name: Some(n) });
        }
    }
    v
}

pub fn draw_row(app: &Rig2d, painter: &egui::Painter, y: f32, name: &str, t2x: &dyn Fn(f32) -> f32, out: &mut Vec<(Pos2, String, i64)>) {
    let Some(a) = app.cur_anim() else { return };
    let Some(ks) = a.params.get(name) else { return };
    let sel = FSEL.with(|s| s.borrow().clone());
    for k in ks {
        let p = pos2(t2x(k.t), y);
        let on = sel.iter().any(|(n, t)| n == name && *t == tq(k.t));
        let col = if on {
            theme::EMBER_HI
        } else if k.e == Ease::Step {
            Color32::from_rgb(229, 140, 255)
        } else if k.e == Ease::Bezier {
            theme::MOSS
        } else {
            theme::EMBER_HI
        };
        painter.add(egui::Shape::convex_polygon(
            vec![p + vec2(0.0, -5.0), p + vec2(5.0, 0.0), p + vec2(0.0, 5.0), p + vec2(-5.0, 0.0)],
            col,
            Stroke::new(1.0, if on { theme::BONE } else { Color32::BLACK }),
        ));
        out.push((p, name.to_string(), tq(k.t)));
    }
}

fn apply_move(app: &mut Rig2d, dt: f32) -> f32 {
    let sel = FSEL.with(|s| s.borrow().clone());
    if sel.is_empty() {
        return 0.0;
    }
    let len = app.cur_anim().map_or(0.0, |a| a.length);
    let mn = sel.iter().map(|s| s.1).min().unwrap();
    let mx = sel.iter().map(|s| s.1).max().unwrap();
    let dq = tq(dt).max(-mn).min(tq(len) - mx).max(-mn);
    if dq == 0 {
        return 0.0;
    }
    if let Some(a) = app.anim_mut() {
        for (n, ks) in a.params.iter_mut() {
            let times: Vec<i64> = sel.iter().filter(|s| &s.0 == n).map(|s| s.1).collect();
            if times.is_empty() {
                continue;
            }
            let moved: Vec<bool> = ks.iter().map(|k| times.contains(&tq(k.t))).collect();
            for (k, m) in ks.iter_mut().zip(&moved) {
                if *m {
                    k.t = (tq(k.t) + dq) as f32 / 10000.0;
                }
            }
            let dest: Vec<i64> = ks.iter().zip(&moved).filter(|(_, m)| **m).map(|(k, _)| tq(k.t)).collect();
            let mut i = 0;
            ks.retain(|k| {
                let keep = moved[i] || !dest.contains(&tq(k.t));
                i += 1;
                keep
            });
            ks.sort_by(|p, q| p.t.total_cmp(&q.t));
        }
    }
    FSEL.with(|s| {
        for e in s.borrow_mut().iter_mut() {
            e.1 += dq;
        }
    });
    bump_rev();
    dq as f32 / 10000.0
}
fn delete_sel(app: &mut Rig2d) -> bool {
    let sel = FSEL.with(|s| std::mem::take(&mut *s.borrow_mut()));
    if sel.is_empty() {
        return false;
    }
    if let Some(a) = app.anim_mut() {
        for (n, t) in &sel {
            if let Some(ks) = a.params.get_mut(n) {
                ks.retain(|k| tq(k.t) != *t);
            }
        }
        a.params.retain(|_, k| !k.is_empty());
    }
    bump_rev();
    app.commit();
    app.dirty = true;
    app.refresh_pose();
    true
}
fn select(sel_key: (String, i64), shift: bool) {
    FSEL.with(|s| {
        let mut s = s.borrow_mut();
        if shift {
            if let Some(i) = s.iter().position(|e| *e == sel_key) {
                s.remove(i);
            } else {
                s.push(sel_key);
            }
        } else if !s.contains(&sel_key) {
            *s = vec![sel_key];
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub fn dope_interact(
    app: &mut Rig2d,
    ui: &egui::Ui,
    resp: &egui::Response,
    keys: &[(Pos2, String, i64)],
    header: Option<Rect>,
    x2t: &dyn Fn(f32) -> f32,
    fps: f32,
    shift: bool,
) -> bool {
    let snap = |t: f32| (t * fps).round() / fps;
    let hit = |p: Pos2| {
        keys.iter()
            .filter(|(k, _, _)| (k.x - p.x).abs() < 8.0 && (k.y - p.y).abs() < 8.0)
            .min_by(|a, b| (a.0.x - p.x).abs().total_cmp(&(b.0.x - p.x).abs()))
            .map(|(_, n, t)| (n.clone(), *t))
    };
    if resp.hovered()
        && !ui.ctx().text_edit_focused()
        && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
        && FSEL.with(|s| !s.borrow().is_empty())
        && app.x.ksel.is_empty()
    {
        return delete_sel(app);
    }
    if resp.drag_started() {
        if let Some(p) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()) {
            if let Some(k) = hit(p) {
                app.x.ksel.clear();
                select(k.clone(), shift);
                FDRAG.with(|d| *d.borrow_mut() = FDrag::Move { anchor: k.1 as f32 / 1e4 });
                return true;
            }
        }
    }
    let d = FDRAG.with(|d| d.borrow().clone());
    if let FDrag::Move { anchor } = d {
        if resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                let dt = snap(x2t(p.x)) - anchor;
                if dt.abs() > 1e-5 {
                    let ap = apply_move(app, dt);
                    FDRAG.with(|d| *d.borrow_mut() = FDrag::Move { anchor: anchor + ap });
                    app.t = (anchor + ap).max(0.0);
                    app.dirty = true;
                    app.refresh_pose();
                }
            }
        }
        if resp.drag_stopped() {
            FDRAG.with(|d| *d.borrow_mut() = FDrag::None);
            bump_rev();
            app.commit();
        }
        return true;
    }
    if resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            if let Some(h) = header {
                if h.contains(p) && p.x < h.min.x + 150.0 {
                    EXPANDED.with(|e| e.set(!e.get()));
                    return true;
                }
            }
            if let Some(k) = hit(p) {
                app.x.ksel.clear();
                select(k.clone(), shift);
                app.t = k.1 as f32 / 1e4;
                app.dirty = true;
                app.refresh_pose();
                return true;
            }
        }
    }
    false
}

pub fn toolbar(app: &mut Rig2d, ui: &mut egui::Ui) {
    let Some(id) = sel_node(app) else { return };
    if stack_of(app, id).is_none() {
        return;
    }
    let mut cv = CURVES.with(|c| c.get());
    if crate::forge_ui::toggle(
        ui,
        &mut cv,
        "Effect curves",
        "Curves view shows the keyed effect parameters (normalised to each slider's range) instead of bone / layer channels",
    ) {
        CURVES.with(|c| c.set(cv));
    }
    let sel = FSEL.with(|s| s.borrow().clone());
    if !sel.is_empty() {
        ui.label(egui::RichText::new(format!("{} effect keys", sel.len())).color(theme::EMBER_HI));
        let first = app
            .cur_anim()
            .and_then(|a| a.params.get(&sel[0].0).and_then(|ks| ks.iter().find(|k| tq(k.t) == sel[0].1)).map(|k| k.e))
            .unwrap_or(Ease::Linear);
        let mut e = first;
        egui::ComboBox::from_id_salt("fx_ease").selected_text(format!("fx ease: {e:?}")).show_ui(ui, |ui| {
            for x in [Ease::Linear, Ease::Smooth, Ease::In, Ease::Out, Ease::Step, Ease::Bezier] {
                ui.selectable_value(&mut e, x, format!("{x:?}"));
            }
        });
        if e != first {
            if let Some(a) = app.anim_mut() {
                for (n, t) in &sel {
                    if let Some(k) = a.params.get_mut(n).and_then(|ks| ks.iter_mut().find(|k| tq(k.t) == *t)) {
                        k.e = e;
                        if e == Ease::Bezier {
                            k.ht = Hnd::Auto;
                        }
                    }
                }
            }
            bump_rev();
            app.commit();
            app.dirty = true;
            app.refresh_pose();
        }
        if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete fx keys").color(crate::theme::DANGER)).clicked() {
            delete_sel(app);
        }
        if crate::theme::btn(ui, "None").clicked() {
            FSEL.with(|s| s.borrow_mut().clear());
        }
    }
}

pub fn curves_active(app: &Rig2d) -> bool {
    CURVES.with(|c| c.get()) && sel_node(app).is_some_and(|i| stack_of(app, i).is_some())
}

pub fn curves(app: &mut Rig2d, ui: &mut egui::Ui) {
    let Some(id) = sel_node(app) else { return };
    let Some(a) = app.cur_anim().cloned() else {
        ui.weak("Add an animation first.");
        return;
    };
    let names = keyed(app, id);
    let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
    let rect = resp.rect;
    painter.rect_filled(rect, 0.0, theme::INK1);
    if names.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No keyed effect parameters: in Animate mode press 'key' next to a slider (or right-click it).",
            egui::FontId::proportional(crate::theme::text::BODY),
            theme::BONE3,
        );
        return;
    }
    let lm = 150.0;
    let plot = Rect::from_min_max(rect.min + vec2(lm, 8.0), rect.max - vec2(10.0, 14.0));
    let len = a.length.max(0.1);
    let t2x = |t: f32| plot.min.x + t / len * plot.width();
    let x2t = |x: f32| ((x - plot.min.x) / plot.width() * len).clamp(0.0, len);
    let v2y = |n: f32| plot.max.y - n * plot.height();
    let y2n = |y: f32| ((plot.max.y - y) / plot.height()).clamp(0.0, 1.0);
    for g in [0.0, 0.25, 0.5, 0.75, 1.0] {
        painter.line_segment([pos2(plot.min.x, v2y(g)), pos2(plot.max.x, v2y(g))], Stroke::new(1.0, theme::INK3));
    }
    let mut t = 0.0;
    let st = if len > 8.0 { 1.0 } else { 0.5 };
    while t <= len + 1e-3 {
        let x = t2x(t);
        painter.line_segment([pos2(x, plot.min.y), pos2(x, plot.max.y)], Stroke::new(1.0, theme::INK3));
        painter.text(
            pos2(x + 2.0, plot.max.y + 7.0),
            egui::Align2::LEFT_CENTER,
            format!("{t:.1}"),
            egui::FontId::proportional(crate::theme::text::SMALL),
            theme::BONE3,
        );
        t += st;
    }
    let pal = [
        theme::EMBER_HI,
        theme::EMBER_HI,
        theme::MOSS,
        theme::RUST,
        theme::BONE,
        Color32::from_rgb(229, 140, 255),
        Color32::from_rgb(255, 214, 90),
        Color32::from_rgb(120, 190, 255),
    ];
    let sel = FSEL.with(|s| s.borrow().clone());
    let mut pts: Vec<(Pos2, String, i64)> = vec![];
    for (ci, n) in names.iter().enumerate() {
        let Some(ks) = a.params.get(n) else { continue };
        let (label, lo, hi) = info(app, id, n);
        let col = pal[ci % pal.len()];
        let norm = |v: f32| (v - lo) / (hi - lo);
        painter.text(
            pos2(rect.min.x + 6.0, plot.min.y + 6.0 + ci as f32 * 13.0),
            egui::Align2::LEFT_CENTER,
            format!("{label} [{lo:.2}..{hi:.2}]"),
            egui::FontId::proportional(crate::theme::text::SMALL),
            col,
        );
        let mut line = vec![];
        let mut x = plot.min.x;
        while x <= plot.max.x {
            line.push(pos2(x, v2y(norm(sample_keys(ks, x2t(x), 0.0)).clamp(-0.02, 1.02))));
            x += 3.0;
        }
        painter.add(egui::Shape::line(line, Stroke::new(1.6, col)));
        for k in ks {
            let p = pos2(t2x(k.t), v2y(norm(k.v).clamp(0.0, 1.0)));
            let on = sel.iter().any(|(m, t)| m == n && *t == tq(k.t));
            painter.circle(
                p,
                if on { 5.0 } else { 3.5 },
                if on { theme::EMBER_HI } else { col },
                Stroke::new(1.0, if on { theme::BONE } else { Color32::BLACK }),
            );
            pts.push((p, n.clone(), tq(k.t)));
        }
    }
    painter.line_segment([pos2(t2x(app.t), plot.min.y), pos2(t2x(app.t), plot.max.y)], Stroke::new(1.5, theme::EMBER));
    let shift = ui.input(|i| i.modifiers.shift || i.modifiers.command);
    let hit = |p: Pos2| {
        pts.iter()
            .filter(|(k, _, _)| (*k - p).length() < 9.0)
            .min_by(|x, y| (x.0 - p).length().total_cmp(&(y.0 - p).length()))
            .map(|(_, n, t)| (n.clone(), *t))
    };
    let fps = a.fps;
    let snap = |t: f32| (t * fps).round() / fps;
    if resp.drag_started() {
        if let Some(p) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()) {
            if let Some(k) = hit(p) {
                select(k.clone(), shift);
                FDRAG.with(|d| *d.borrow_mut() = FDrag::Val { name: k.0, t: k.1 });
            } else if p.x >= plot.min.x {
                app.t = snap(x2t(p.x));
                app.dirty = true;
                app.refresh_pose();
            }
        }
    }
    let d = FDRAG.with(|d| d.borrow().clone());
    if let FDrag::Val { name, t } = d {
        if resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                let (_, lo, hi) = info(app, id, &name);
                let nt = tq(snap(x2t(p.x)));
                let nv = lo + y2n(p.y) * (hi - lo);
                let mut newt = t;
                if let Some(an) = app.anim_mut() {
                    if let Some(ks) = an.params.get_mut(&name) {
                        if let Some(i) = ks.iter().position(|k| tq(k.t) == t) {
                            ks[i].v = nv;
                            if nt != t && !ks.iter().any(|k| tq(k.t) == nt) {
                                ks[i].t = nt as f32 / 1e4;
                                newt = nt;
                                ks.sort_by(|p, q| p.t.total_cmp(&q.t));
                            }
                        }
                    }
                }
                if newt != t {
                    FSEL.with(|s| {
                        for e in s.borrow_mut().iter_mut() {
                            if e.0 == name && e.1 == t {
                                e.1 = newt;
                            }
                        }
                    });
                    FDRAG.with(|d| *d.borrow_mut() = FDrag::Val { name, t: newt });
                }
                bump_rev();
                app.dirty = true;
                app.refresh_pose();
            }
        }
        if resp.drag_stopped() {
            FDRAG.with(|d| *d.borrow_mut() = FDrag::None);
            bump_rev();
            app.commit();
        }
    } else if resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            if let Some(k) = hit(p) {
                select(k.clone(), shift);
                app.t = k.1 as f32 / 1e4;
            } else {
                if !shift {
                    FSEL.with(|s| s.borrow_mut().clear());
                }
                if p.x >= plot.min.x {
                    app.t = snap(x2t(p.x));
                }
            }
            app.dirty = true;
            app.refresh_pose();
        }
    }
    if resp.hovered() && !ui.ctx().text_edit_focused() && ui.input(|i| i.key_pressed(egui::Key::Delete)) {
        delete_sel(app);
    }
}
