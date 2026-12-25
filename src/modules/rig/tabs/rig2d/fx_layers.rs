use super::*;
use crate::screenfx::{
    self, FxStack,
    rigdoc::{self, EffectLayer, FxDoc},
    stack::FxItem,
    ui::{self as fxui, ParamAnim},
};
use std::cell::Cell;

thread_local! { static LIGHT_DRAG: Cell<Option<(usize, u32)>> = const { Cell::new(None) }; static LIVE: Cell<bool> = const { Cell::new(true) }; static T0: std::time::Instant = std::time::Instant::now();
static FILTER_PENDING: Cell<bool> = const { Cell::new(false) }; }

pub fn decorate(doc: &Doc, id: Id, name: &str) -> String {
    let name = crate::gfx::rig2d::rig::display_name(name);
    if doc.fx.is_effect(id) {
        format!("[fx] {name}")
    } else if doc.fx.layer_stacks.get(&id).is_some_and(|s| !s.items.is_empty()) {
        format!("{name}  (shader)")
    } else {
        name.to_string()
    }
}

pub fn tick(app: &mut Rig2d, ctx: &egui::Context) {
    if let Some(d) = app.doc.as_mut() {
        if let Some(id) = d.ext.filter_layer.filter(|id| *id < d.nodes.len()) {
            if let Some(p) = d.nodes[id].parent.filter(|p| *p < d.nodes.len() && d.children(*p).contains(&id) && linked(d, *p)) {
                if let Kind::Group { children } = &mut d.nodes[p].kind {
                    children.retain(|x| *x != id);
                }
                d.nodes[id].parent = None;
                d.nodes[id].xf = Xf::default();
                d.roots.push(id);
                app.dirty = true;
            }
            if d.roots.last() != Some(&id) && d.roots.contains(&id) {
                d.roots.retain(|x| *x != id);
                d.roots.push(id);
                app.dirty = true;
            }
        }
    }
    if FILTER_PENDING.with(|f| f.get()) && !ctx.input(|i| i.pointer.any_down()) {
        FILTER_PENDING.with(|f| f.set(false));
        app.commit();
    }
    let Some(doc) = &app.doc else { return };
    // Hidden effects draw nothing, so they need no clock.
    let has = doc.fx.any_effect_active(doc)
        || doc.fx.layer_stacks.iter().any(|(id, s)| s.any_active() && doc.is_live(*id) && !doc.nodes[*id].hidden);
    if has && LIVE.with(|l| l.get()) && !app.playing {
        screenfx::set_clock(Some(T0.with(|t| t.elapsed().as_secs_f32())));
        app.dirty = true;
        ctx.request_repaint();
    } else {
        screenfx::set_clock(None);
    }
}

pub fn current_filter(app: &Rig2d) -> Option<FxStack> {
    let d = app.doc.as_ref()?;
    let id = live_filter(d)?;
    d.fx.effect_layers.get(&id).map(|e| e.stack.clone())
}
/// The Look panel: a look for the whole picture.
pub fn look_panel(app: &mut Rig2d, ui: &mut egui::Ui) {
    if app.doc.is_none() {
        crate::theme::empty_note(ui, "filter", "No rig open", "Open a file first");
        return;
    }
    use crate::screenfx::filter::{Previews, filter_ui};
    let mut look = current_filter(app);
    let (gpu, rs) = (&app.gpu, &app.rs);
    let pictures = app.looks.get_or_insert_with(|| Previews::new(gpu, rs));
    if filter_ui(ui, "rig2d", &mut look, pictures) {
        if ui.input(|i| i.pointer.any_down()) {
            set_filter_live(app, look);
        } else {
            set_filter(app, look);
        }
    }
}
fn live_filter(d: &Doc) -> Option<Id> {
    d.ext.filter_layer.filter(|id| *id < d.nodes.len() && d.fx.effect_layers.contains_key(id) && linked(d, *id))
}
fn linked(d: &Doc, id: Id) -> bool {
    match d.nodes[id].parent {
        None => d.roots.contains(&id),
        Some(p) => p < d.nodes.len() && d.children(p).contains(&id) && linked(d, p),
    }
}
#[cfg(test)]
pub fn filter_label(app: &Rig2d) -> Option<String> {
    current_filter(app).map(|f| f.name)
}
pub fn set_filter(app: &mut Rig2d, f: Option<FxStack>) {
    apply_filter(app, f);
    FILTER_PENDING.with(|p| p.set(false));
    app.commit();
}
pub fn set_filter_live(app: &mut Rig2d, f: Option<FxStack>) {
    apply_filter(app, f);
    FILTER_PENDING.with(|p| p.set(true));
}
fn apply_filter(app: &mut Rig2d, f: Option<FxStack>) {
    let existing = app.doc.as_ref().and_then(live_filter);
    match (f, existing) {
        (Some(st), Some(id)) => {
            if let Some(d) = app.doc.as_mut() {
                d.nodes[id].name = format!("Filter: {}", st.name);
                if let Some(e) = d.fx.effect_layers.get_mut(&id) {
                    e.stack = st;
                }
            }
        }
        (Some(st), None) => {
            let keep = app.sel;
            app.sel = Sel::None;
            add_effect_layer_nc(app);
            if let Sel::Node(id) = app.sel {
                if let Some(d) = app.doc.as_mut() {
                    d.nodes[id].name = format!("Filter: {}", st.name);
                    if let Some(e) = d.fx.effect_layers.get_mut(&id) {
                        e.stack = st;
                    }
                    d.ext.filter_layer = Some(id);
                }
            }
            app.sel = keep;
        }
        (None, Some(id)) => {
            if let Some(d) = app.doc.as_mut() {
                d.roots.retain(|x| *x != id);
                if let Some(p) = d.nodes[id].parent {
                    if let Kind::Group { children } = &mut d.nodes[p].kind {
                        children.retain(|x| *x != id);
                    }
                }
                d.fx.effect_layers.remove(&id);
                d.ext.filter_layer = None;
            }
        }
        (None, None) => {}
    }
    app.dirty = true;
    app.status = match app.doc.as_ref().and_then(live_filter).and_then(|id| app.doc.as_ref().map(|d| d.nodes[id].name.clone())) {
        Some(n) => format!("{n}: applies to the whole picture (and to video / GIF / sprite exports)."),
        None => "Filter removed.".into(),
    };
}
pub fn add_effect_layer(app: &mut Rig2d) {
    add_effect_layer_nc(app);
    app.commit();
}
fn add_effect_layer_nc(app: &mut Rig2d) {
    let g = app.gpu.clone();
    let sel = app.sel;
    let Some(doc) = app.doc.as_mut() else { return };
    let id = doc.nodes.len();
    let (parent, after) = match sel {
        Sel::Node(i) if i < doc.nodes.len() => {
            if matches!(doc.nodes[i].kind, Kind::Group { .. }) {
                (Some(i), None)
            } else {
                (doc.nodes[i].parent, Some(i))
            }
        }
        _ => (None, None),
    };
    let color = GpuTex::rgba8(&g, 1, 1, &[0, 0, 0, 0]);
    let ld = LayerData {
        w: 1,
        h: 1,
        pivot: [0.5, 0.5],
        src: [0.0, 0.0, 1.0, 1.0],
        blend: Blend::Normal,
        tint: [1.0; 3],
        color,
        geo: LayerGeo::new(&g, 1, 1),
        masks: vec![],
        clip: None,
        mesh: Mesh { cols: 1, rows: 1, ..Default::default() },
        bind: None,
        fx: vec![],
        pick: PickMask::from_rgba(1, 1, &[0, 0, 0, 0]),
    };
    doc.nodes.push(Node { name: "Effect layer".into(), parent, hidden: false, xf: Xf::default(), kind: Kind::Layer(ld) });
    let siblings = match parent {
        Some(p) => {
            if let Kind::Group { children } = &mut doc.nodes[p].kind {
                children
            } else {
                return;
            }
        }
        None => &mut doc.roots,
    };
    match after.and_then(|a| siblings.iter().position(|x| *x == a)) {
        Some(pos) => siblings.insert(pos + 1, id),
        None => siblings.push(id),
    }
    let mut st = FxStack::new("Effects");
    st.add("god_rays");
    st.add("vignette");
    doc.fx.effect_layers.insert(id, EffectLayer { stack: st, alpha_mask: false });
    app.sel = Sel::Node(id);
    app.dirty = true;
    app.status = "Effect layer added: it affects everything below it. Drag its light handle in the view.".into();
}

struct Hook {
    params: HashMap<String, Vec<Key>>,
    node: usize,
    can: bool,
    pending: Vec<(u32, String, f32)>,
    clears: Vec<(u32, String)>,
}
impl ParamAnim for Hook {
    fn animated(&self, uid: u32, key: &str) -> bool {
        self.params.get(&FxStack::anim_name(&rigdoc::prefix(self.node), uid, key)).is_some_and(|k| !k.is_empty())
    }
    fn can_key(&self) -> bool {
        self.can
    }
    fn key(&mut self, uid: u32, key: &str, v: f32) {
        self.pending.push((uid, key.to_string(), v));
    }
    fn clear(&mut self, uid: u32, key: &str) {
        self.clears.push((uid, key.to_string()));
    }
}
use std::collections::HashMap;

fn vals(it: &FxItem) -> Vec<(String, f32)> {
    let Some(t) = it.template() else { return vec![] };
    let mut v = vec![
        ("amount".to_string(), it.amount),
        ("on".to_string(), it.on as u32 as f32),
        ("blend".to_string(), it.blend as f32),
        ("tspeed".to_string(), it.tspeed),
        ("toffset".to_string(), it.toffset),
        ("tloop".to_string(), it.tloop),
    ];
    for p in t.params {
        if p.kind != screenfx::lib::PKind::Color {
            v.push((p.key.to_string(), it.param(p.key)));
        }
    }
    if t.uses_light {
        let l = it.light_pos();
        v.push(("lx".into(), l[0]));
        v.push(("ly".into(), l[1]));
    }
    v
}
fn set_val(it: &mut FxItem, key: &str, x: f32) {
    match key {
        "amount" => it.amount = x,
        "on" => it.on = x > 0.5,
        "blend" => it.blend = x.round().clamp(0.0, 8.0) as u8,
        "tspeed" => it.tspeed = x,
        "toffset" => it.toffset = x,
        "tloop" => it.tloop = x,
        "lx" => {
            let mut l = it.light_pos();
            l[0] = x;
            it.light = Some(l);
        }
        "ly" => {
            let mut l = it.light_pos();
            l[1] = x;
            it.light = Some(l);
        }
        k => {
            it.params.insert(k.into(), x);
        }
    }
}
fn stack_mut(doc: &mut Doc, id: Id) -> Option<&mut FxStack> {
    if doc.fx.effect_layers.contains_key(&id) {
        doc.fx.effect_layers.get_mut(&id).map(|e| &mut e.stack)
    } else {
        doc.fx.layer_stacks.get_mut(&id)
    }
}
fn stack_ref(doc: &Doc, id: Id) -> Option<&FxStack> {
    doc.fx.effect_layers.get(&id).map(|e| &e.stack).or_else(|| doc.fx.layer_stacks.get(&id))
}

fn put_key(app: &mut Rig2d, id: Id, uid: u32, key: &str, v: f32) {
    if app.ensure_anim().is_none() {
        return;
    }
    let (aid, t) = (app.anim, app.t);
    let name = FxStack::anim_name(&rigdoc::prefix(id), uid, key);
    let step = key == "on" || key == "blend";
    if let Some(a) = app.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| Some(a.id) == aid)) {
        let ks = a.params.entry(name).or_default();
        set_key(ks, t, v);
        if step {
            for k in ks.iter_mut() {
                k.e = Ease::Step;
            }
        }
    }
}
fn set_value(app: &mut Rig2d, id: Id, uid: u32, key: &str, v: f32) {
    let animated = app.show_anim() && FxDoc::animated(app.cur_anim(), id, uid, key);
    if animated {
        put_key(app, id, uid, key, v);
    } else if let Some(it) = app.doc.as_mut().and_then(|d| stack_mut(d, id)).and_then(|s| s.items.iter_mut().find(|i| i.uid == uid)) {
        set_val(it, key, v);
    }
    app.dirty = true;
}

fn edit_stack(app: &mut Rig2d, ui: &mut egui::Ui, id: Id) -> bool {
    let Some(base) = app.doc.as_ref().and_then(|d| stack_ref(d, id)).cloned() else { return false };
    let show = app.show_anim();
    let t = app.t;
    let anim = app.cur_anim();
    let shown = if show { rigdoc::resolve(&base, id, anim, t) } else { base.clone() };
    let mut hook = Hook {
        params: if show { anim.map(|a| a.params.clone()).unwrap_or_default() } else { HashMap::new() },
        node: id,
        can: app.mode == Mode::Animate && anim.is_some(),
        pending: vec![],
        clears: vec![],
    };
    let mut edited = shown.clone();
    let mut none = None;
    let (ch, rel) = fxui::stack_editor(ui, &mut edited, &format!("fx{id}"), &mut hook, &mut none);
    if app.mode == Mode::Animate && anim.is_none() {
        crate::theme::note(ui, crate::theme::Tone::Gold, "Add an animation (+ in the timeline) to keyframe effect values.");
    }
    if !hook.clears.is_empty() {
        let (aid, cl) = (app.anim, std::mem::take(&mut hook.clears));
        if let Some(an) = app.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|x| Some(x.id) == aid)) {
            for (uid, k) in &cl {
                an.params.remove(&FxStack::anim_name(&rigdoc::prefix(id), *uid, k));
            }
        }
        app.dirty = true;
        app.commit();
        if !ch && hook.pending.is_empty() {
            return true;
        }
    }
    if !ch && hook.pending.is_empty() {
        return false;
    }
    let mut new_base = edited.clone();
    let mut keys: Vec<(u32, String, f32)> = std::mem::take(&mut hook.pending);
    for it in &mut new_base.items {
        let (Some(b), Some(s), Some(e)) = (
            base.items.iter().find(|x| x.uid == it.uid),
            shown.items.iter().find(|x| x.uid == it.uid),
            edited.items.iter().find(|x| x.uid == it.uid),
        ) else {
            continue;
        };
        let (vb, vs, ve) = (vals(b), vals(s), vals(e));
        for ((k, bv), ((_, sv), (_, nv))) in vb.iter().zip(vs.iter().zip(ve.iter())) {
            if hook.animated(it.uid, k) {
                set_val(it, k, *bv);
                if nv != sv {
                    keys.push((it.uid, k.clone(), *nv));
                }
            }
        }
    }
    if let Some(s) = app.doc.as_mut().and_then(|d| stack_mut(d, id)) {
        *s = new_base;
    }
    for (uid, k, v) in keys {
        put_key(app, id, uid, &k, v);
    }
    app.dirty = true;
    if rel {
        app.commit();
    }
    true
}

fn keys_strip(app: &mut Rig2d, ui: &mut egui::Ui, id: Id) {
    let Some(a) = app.cur_anim().cloned() else { return };
    let pre = rigdoc::prefix(id);
    let mut names: Vec<&String> = a.params.keys().filter(|k| k.starts_with(&pre) && !a.params[*k].is_empty()).collect();
    names.sort();
    if names.is_empty() {
        return;
    }
    ui.label(egui::RichText::new("Animated effect values").small().strong());
    let width: f32 = 170.0;
    let mut jump = None;
    let mut clear: Option<String> = None;
    for n in names {
        ui.horizontal(|ui| {
            let short = n.trim_start_matches(&pre).to_string();
            ui.add_sized([62.0, 14.0], egui::Label::new(egui::RichText::new(short).small()).truncate());
            let (r, p) = ui.allocate_painter(vec2(width.max(40.0), 14.0), egui::Sense::click());
            p.rect_filled(r.rect, 2.0, crate::theme::DOCK);
            let x = |t: f32| r.rect.min.x + t / a.length.max(0.1) * r.rect.width();
            for k in &a.params[n] {
                let c = pos2(x(k.t), r.rect.center().y);
                p.add(egui::Shape::convex_polygon(
                    vec![c + vec2(0.0, -5.0), c + vec2(5.0, 0.0), c + vec2(0.0, 5.0), c + vec2(-5.0, 0.0)],
                    crate::theme::INFO,
                    Stroke::new(1.0, crate::theme::BACKGROUND),
                ));
            }
            p.line_segment([pos2(x(app.t), r.rect.min.y), pos2(x(app.t), r.rect.max.y)], Stroke::new(1.5, crate::theme::ACCENT));
            if r.clicked() {
                if let Some(m) = r.interact_pointer_pos() {
                    let near = a.params[n].iter().min_by(|p, q| (x(p.t) - m.x).abs().total_cmp(&(x(q.t) - m.x).abs()));
                    if let Some(k) = near {
                        if (x(k.t) - m.x).abs() < 9.0 {
                            jump = Some(k.t);
                        }
                    }
                }
            }
            if crate::theme::small(ui, "clear").on_hover_text("remove all keys of this value").clicked() {
                clear = Some(n.clone());
            }
        });
    }
    if let Some(t) = jump {
        app.t = t;
        app.dirty = true;
        app.refresh_pose();
    }
    if let Some(n) = clear {
        let aid = app.anim;
        if let Some(an) = app.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|x| Some(x.id) == aid)) {
            an.params.remove(&n);
        }
        app.dirty = true;
        app.commit();
    }
}

pub fn effect_inspector(app: &mut Rig2d, ui: &mut egui::Ui, id: Id) {
    ui.separator();
    ui.label(egui::RichText::new("Effect layer").strong().color(accent()));
    crate::theme::note(
        ui,
        crate::theme::Tone::Gold,
        "Applies the stack to everything composited below it (the whole scene). Opacity = Alpha above.",
    );
    let (mut blend, mut mask, mut name_stack) = {
        let d = app.doc.as_ref().unwrap();
        (
            d.layer(id).map_or(Blend::Normal, |l| l.blend),
            d.fx.effect_layers.get(&id).is_some_and(|e| e.alpha_mask),
            d.fx.effect_layers.get(&id).map(|e| e.stack.name.clone()).unwrap_or_default(),
        )
    };
    let before = blend;
    crate::theme::kit::ComboBox::from_label("blend").selected_text(blend.label()).show_ui(ui, |ui| {
        for b in Blend::ALL {
            crate::theme::kit::selectable_value(ui, &mut blend, b, b.label());
        }
    });
    if blend != before {
        if let Some(l) = app.doc.as_mut().and_then(|d| d.layer_mut(id)) {
            l.blend = blend;
        }
        app.dirty = true;
        app.commit();
    }
    if crate::forge_ui::toggle(ui, &mut mask, "Mask by alpha (only where pixels exist)", "") {
        if let Some(e) = app.doc.as_mut().and_then(|d| d.fx.effect_layers.get_mut(&id)) {
            e.alpha_mask = mask;
        }
        app.dirty = true;
        app.commit();
    }
    let mut live = LIVE.with(|l| l.get());
    if crate::forge_ui::toggle(ui, &mut live, "Live preview (animate time-based effects while idle)", "") {
        LIVE.with(|l| l.set(live));
        app.dirty = true;
    }
    ui.horizontal(|ui| {
        ui.label("Name");
        if crate::theme::kit::text_edit_singleline(ui, &mut name_stack).changed() {
            if let Some(e) = app.doc.as_mut().and_then(|d| d.fx.effect_layers.get_mut(&id)) {
                e.stack.name = name_stack;
            }
        }
    });
    ui.horizontal(|ui| {
        let mut added = None;
        crate::theme::kit::menu_button(ui, "+ Add effect", |ui| {
            if let Some(e) = app.doc.as_mut().and_then(|d| d.fx.effect_layers.get_mut(&id)) {
                added = fxui::add_menu(ui, &mut e.stack);
            }
        });
        if added.is_some() {
            app.dirty = true;
            app.commit();
        }
        let mut pick = app.doc.as_ref().and_then(|d| d.fx.effect_layers.get(&id)).map(|e| Some(e.stack.clone())).unwrap_or(None);
        if shader_picker(ui, ("fxpick", id), &mut pick) {
            if let (Some(p), Some(d)) = (pick, app.doc.as_mut()) {
                super::docops::drop_effect_keys(d, id);
                if let Some(e) = d.fx.effect_layers.get_mut(&id) {
                    e.stack = p;
                }
                app.dirty = true;
                app.commit();
            }
        }
    });
    edit_stack(app, ui, id);
    keys_strip(app, ui, id);
    crate::theme::note(
        ui,
        crate::theme::Tone::Gold,
        "Light handles are drawn in the view: drag them (in Animate mode a handle that has keys writes a key).",
    );
}

pub fn layer_shader_section(app: &mut Rig2d, ui: &mut egui::Ui, id: Id) {
    ui.separator();
    crate::theme::kit::Fold::new(egui::RichText::new("Shader / FX (this layer only)").strong())
        .id_salt(("fxl", id))
        .default_open(app.doc.as_ref().is_some_and(|d| d.fx.layer_stacks.contains_key(&id)))
        .show(ui, |ui| {
            let mut cur = app.doc.as_ref().and_then(|d| d.fx.layer_stacks.get(&id).cloned());
            if shader_picker(ui, ("lsh", id), &mut cur) {
                if let Some(d) = app.doc.as_mut() {
                    super::docops::drop_effect_keys(d, id);
                    match cur.clone() {
                        Some(s) => {
                            d.fx.layer_stacks.insert(id, s);
                        }
                        None => {
                            d.fx.layer_stacks.remove(&id);
                        }
                    }
                }
                app.dirty = true;
                app.commit();
            }
            if cur.is_some() {
                let mut added = false;
                crate::theme::kit::menu_button(ui, "+ Add effect", |ui| {
                    if let Some(s) = app.doc.as_mut().and_then(|d| d.fx.layer_stacks.get_mut(&id)) {
                        added = fxui::add_menu(ui, s).is_some();
                    }
                });
                if added {
                    app.dirty = true;
                    app.commit();
                }
                edit_stack(app, ui, id);
                keys_strip(app, ui, id);
                crate::theme::note(ui, crate::theme::Tone::Gold, "Clipped to this layer. For glows or shadows use an effect layer.");
            } else {
                ui.horizontal_wrapped(|ui| {
                    let mut tmp = FxStack::new("Layer effects");
                    let mut added = false;
                    crate::ui::menu::icon(ui, "plus", "Add a shader effect to this layer (sweat, glow, outline, god rays...)", |ui| {
                        added = fxui::add_menu(ui, &mut tmp).is_some();
                    });
                    crate::theme::note(ui, crate::theme::Tone::Gold, "Add an effect, or pick a saved stack above.");
                    if added {
                        if let Some(d) = app.doc.as_mut() {
                            d.fx.layer_stacks.insert(id, tmp);
                        }
                        app.dirty = true;
                        app.commit();
                    }
                });
            }
        });
}

pub fn shader_picker(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, current: &mut Option<FxStack>) -> bool {
    let mut changed = false;
    let label = current.as_ref().map_or("(none)".to_string(), |s| if s.name.is_empty() { "stack".into() } else { s.name.clone() });
    crate::theme::kit::ComboBox::from_id_salt(salt).selected_text(format!("shader: {label}")).width(190.0).show_ui(ui, |ui| {
        if crate::theme::kit::selectable_label(ui, current.is_none(), "(none)").clicked() {
            *current = None;
            changed = true;
        }
        if crate::theme::kit::selectable_label(ui, false, "New empty stack").clicked() {
            *current = Some(FxStack::new("Stack"));
            changed = true;
        }
        let (_, stacks) = screenfx::published_stacks();
        if !stacks.is_empty() {
            crate::theme::note(ui, crate::theme::Tone::Gold, "Screen FX stacks");
        }
        for s in stacks.iter() {
            if crate::theme::kit::selectable_label(ui, false, &s.name).clicked() {
                *current = Some(s.clone());
                changed = true;
            }
        }
        let (_, defs) = crate::gfx::shaderdef::published_shaders();
        if !defs.is_empty() {
            crate::theme::note(
                ui,
                crate::theme::Tone::Gold,
                "3D shaders as 2D (tint, emission, tile/scroll, wave, snap, colour depth, toon)",
            );
        }
        for d in defs.iter() {
            if crate::theme::kit::selectable_label(ui, false, &d.name).clicked() {
                *current = Some(screenfx::stack_from_shader_def(d));
                changed = true;
            }
        }
    });
    changed
}

pub fn glb_warning(app: &Rig2d, ui: &mut egui::Ui) -> Option<u8> {
    let d = app.doc.as_ref()?;
    if !d.fx.any_effect(d) {
        return None;
    }
    let mut run = None;
    ui.label(egui::RichText::new("Screen effects are exported as a live Godot shader inside the .glb (drag the .tscn saved next to it into your scene). Or bake the animation:").small().color(crate::theme::WARNING));
    ui.horizontal(|ui| {
        if crate::theme::small(ui, "Bake to sprite sheet").clicked() {
            run = Some(1);
        }
        if crate::theme::small(ui, "Bake to GIF").clicked() {
            run = Some(3);
        }
    });
    run
}

fn light_handles(app: &Rig2d) -> Option<(Id, Vec<(u32, [f32; 2], &'static str)>)> {
    let Sel::Node(id) = app.sel else { return None };
    let doc = app.doc.as_ref()?;
    let st = stack_ref(doc, id)?;
    let shown = if app.show_anim() { rigdoc::resolve(st, id, app.cur_anim(), app.t) } else { st.clone() };
    let v: Vec<_> = shown
        .items
        .iter()
        .filter(|i| i.active() && i.template().is_some_and(|t| t.uses_light))
        .map(|i| (i.uid, i.light_pos(), i.template().unwrap().label))
        .collect();
    if v.is_empty() { None } else { Some((id, v)) }
}
pub fn light_interact(app: &mut Rig2d, ui: &egui::Ui, resp: &egui::Response, origin: Pos2) -> bool {
    let Some((id, hs)) = light_handles(app) else {
        LIGHT_DRAG.with(|d| d.set(None));
        return false;
    };
    let dsz = {
        let d = app.doc.as_ref().unwrap();
        vec2(d.width as f32, d.height as f32)
    };
    let z = app.view.zoom;
    let scr = |l: [f32; 2]| origin + vec2(l[0] * dsz.x, l[1] * dsz.y) * z;
    if resp.drag_started() {
        if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
            if let Some((uid, _, _)) = hs.iter().find(|(_, l, _)| (scr(*l) - p).length() < 16.0) {
                LIGHT_DRAG.with(|d| d.set(Some((id, *uid))));
            }
        }
    }
    let Some((nid, uid)) = LIGHT_DRAG.with(|d| d.get()) else { return false };
    if nid != id {
        LIGHT_DRAG.with(|d| d.set(None));
        return false;
    }
    if resp.dragged() {
        if let Some(p) = resp.interact_pointer_pos() {
            let q = (p - origin) / z;
            let (lx, ly) = (q.x / dsz.x, q.y / dsz.y);
            set_value(app, id, uid, "lx", lx);
            set_value(app, id, uid, "ly", ly);
        }
    }
    if resp.drag_stopped() {
        LIGHT_DRAG.with(|d| d.set(None));
        app.commit();
    }
    true
}
pub fn light_overlay(app: &Rig2d, painter: &egui::Painter, origin: Pos2) {
    let Some((_, hs)) = light_handles(app) else { return };
    let d = app.doc.as_ref().unwrap();
    let dsz = vec2(d.width as f32, d.height as f32);
    for (_, l, label) in hs {
        let p = origin + vec2(l[0] * dsz.x, l[1] * dsz.y) * app.view.zoom;
        let c = crate::theme::DECORATION;
        painter.circle_stroke(p, 12.0, Stroke::new(2.0, c));
        painter.circle_filled(p, 3.5, c);
        painter.circle_stroke(p, 13.5, Stroke::new(1.0, crate::theme::BACKGROUND));
        painter.text(
            p + vec2(16.0, -14.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{label} light"),
            egui::FontId::proportional(crate::theme::text::BODY),
            c,
        );
    }
}
