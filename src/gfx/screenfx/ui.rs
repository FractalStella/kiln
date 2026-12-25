use super::{
    lang,
    lib::{self, PKind},
    render::FxRenderer,
    stack::{FxItem, FxStack},
};
use crate::gpu::{Gpu, GpuTex};
use crate::modules::TabCtx;
use crate::ui::window::StillPanel as _;
use eframe::{egui, egui_wgpu, wgpu};
use egui::{RichText, pos2, vec2};

pub trait ParamAnim {
    fn animated(&self, _uid: u32, _key: &str) -> bool {
        false
    }
    fn can_key(&self) -> bool {
        false
    }
    fn key(&mut self, _uid: u32, _key: &str, _v: f32) {}
    fn clear(&mut self, _uid: u32, _key: &str) {}
}
pub struct NoAnim;
impl ParamAnim for NoAnim {}

fn key_ui(ui: &mut egui::Ui, anim: &mut dyn ParamAnim, uid: u32, key: &str, v: f32, rel: &mut bool, slider: Option<&egui::Response>) {
    if !anim.can_key() {
        return;
    }
    let on = anim.animated(uid, key);
    let b = crate::theme::small(ui, if on { "*key" } else { "key" })
        .on_hover_text("Set a keyframe for this value at the current time (right-click: remove keys)");
    if b.clicked() {
        anim.key(uid, key, v);
        *rel = true;
    }
    let mut menu = |ui: &mut egui::Ui| {
        if crate::theme::btn(ui, "Key this parameter").clicked() {
            anim.key(uid, key, v);
            *rel = true;
            ui.close();
        }
        if crate::theme::btn_if(ui, on, crate::theme::danger("Remove keys")).on_disabled_hover_text("This setting has no keys").clicked() {
            anim.clear(uid, key);
            *rel = true;
            ui.close();
        }
    };
    crate::ui::menu::right_click(&b, &mut menu);
    if let Some(r) = slider {
        crate::ui::menu::right_click(&r, &mut menu);
    }
}

pub fn add_menu(ui: &mut egui::Ui, stack: &mut FxStack) -> Option<u32> {
    let mut added = None;
    for g in lib::GROUPS {
        ui.label(RichText::new(g).small().color(crate::theme::TEXT_SECONDARY));
        for t in lib::TEMPLATES.iter().filter(|t| t.group == g) {
            if crate::ui::menu::item(ui, "", &t.label).on_hover_text(t.desc).clicked() {
                added = Some(stack.add(t.id));
                ui.close();
            }
        }
    }
    added
}

pub fn stack_editor(
    ui: &mut egui::Ui,
    stack: &mut FxStack,
    salt: &str,
    anim: &mut dyn ParamAnim,
    sel_light: &mut Option<u32>,
) -> (bool, bool) {
    let (mut changed, mut released) = (false, false);
    let mut remove = None;
    let mut mv: Option<(usize, i32)> = None;
    let n = stack.items.len();
    ui.spacing_mut().slider_width = 90.0;
    let mem = egui::Id::unique((salt, "fx_open"));
    let (mut open, seen) = ui.ctx().data(|d| d.get_temp::<(Option<u32>, u32)>(mem)).unwrap_or((None, u32::MAX));
    let newest = stack.items.iter().map(|i| i.uid).max().unwrap_or(0);
    if seen != u32::MAX && newest > seen {
        open = Some(newest);
    }
    if seen == u32::MAX || open.is_some_and(|u| !stack.items.iter().any(|i| i.uid == u)) {
        open = stack.items.last().map(|i| i.uid);
    }
    for idx in 0..n {
        let it = &mut stack.items[idx];
        let Some(t) = it.template() else { continue };
        let uid = it.uid;
        crate::theme::group_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                if crate::theme::kit::checkbox(ui, &mut it.on, "").on_hover_text("Enable (keyable: right-click the key button)").changed() {
                    changed = true;
                    released = true;
                }
                {
                    let mut rel = false;
                    key_ui(ui, anim, uid, "on", it.on as u32 as f32, &mut rel, None);
                    if rel {
                        released = true;
                    }
                }
                let is_open = open == Some(uid);
                if crate::theme::disclosure(
                    ui,
                    is_open,
                    RichText::new(t.label).strong().color(if it.on { crate::theme::TEXT } else { crate::theme::TEXT_MUTED }),
                )
                .on_hover_text(format!("{}\n(click to {} the settings)", t.desc, if is_open { "hide" } else { "show" }))
                .clicked()
                {
                    open = if is_open { None } else { Some(uid) };
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::theme::icon_btn(ui, "close", "").on_hover_text("remove").clicked() {
                        remove = Some(idx);
                    }
                    if crate::theme::icon_btn_if(ui, idx + 1 < n, "down", "").on_hover_text("move down").clicked() {
                        mv = Some((idx, 1));
                    }
                    if crate::theme::icon_btn_if(ui, idx > 0, "up", "").on_hover_text("move up").clicked() {
                        mv = Some((idx, -1));
                    }
                });
            });
            if open == Some(uid) {
                ui.scope(|ui| {
                    ui.add_space(2.0);
                    ui.label(RichText::new(t.desc).small().color(crate::theme::TEXT_MUTED));
                    ui.add_space(4.0);
                    let mut row =
                        |ui: &mut egui::Ui, label: &str, key: &str, v: &mut f32, min: f32, max: f32, ch: &mut bool, rel: &mut bool| {
                            ui.horizontal(|ui| {
                                let r = ui.add(crate::theme::slider(v, min..=max).text(label).max_decimals(3));
                                if r.changed() {
                                    *ch = true;
                                }
                                if r.drag_stopped() || (r.changed() && !r.dragged()) {
                                    *rel = true;
                                }
                                key_ui(ui, anim, uid, key, *v, rel, Some(&r));
                            });
                        };
                    let mut amount = it.amount;
                    row(ui, "Mix", "amount", &mut amount, 0.0, 1.0, &mut changed, &mut released);
                    it.amount = amount;
                    for p in t.params {
                        match p.kind {
                            PKind::Float => {
                                let mut v = it.param(p.key);
                                let b = v;
                                row(ui, p.label, p.key, &mut v, p.min, p.max, &mut changed, &mut released);
                                if v != b {
                                    it.params.insert(p.key.into(), v);
                                }
                            }
                            PKind::Toggle => {
                                let mut on = it.param(p.key) > 0.5;
                                if crate::theme::kit::checkbox(ui, &mut on, p.label).changed() {
                                    it.params.insert(p.key.into(), on as u32 as f32);
                                    changed = true;
                                    released = true;
                                }
                            }
                            PKind::Choice(opts) => {
                                let mut ix = (it.param(p.key).round() as usize).min(opts.len() - 1);
                                let b = ix;
                                ui.horizontal(|ui| {
                                    ui.label(p.label);
                                    crate::theme::kit::ComboBox::from_id_salt((salt, uid, p.key)).selected_text(opts[ix]).show_ui(
                                        ui,
                                        |ui| {
                                            for (k, o) in opts.iter().enumerate() {
                                                crate::theme::kit::selectable_value(ui, &mut ix, k, *o);
                                            }
                                        },
                                    );
                                });
                                if ix != b {
                                    it.params.insert(p.key.into(), ix as f32);
                                    changed = true;
                                    released = true;
                                }
                            }
                            PKind::Color => {
                                let mut c = it.color(p.key);
                                ui.horizontal(|ui| {
                                    if crate::ui::colour::button(ui, &mut c).changed() {
                                        it.colors.insert(p.key.into(), c);
                                        changed = true;
                                        released = true;
                                    }
                                    ui.label(p.label);
                                });
                            }
                        }
                    }
                    crate::theme::kit::Fold::new(RichText::new("Animation").small().strong())
                        .id_salt((salt, uid, "anim"))
                        .default_open(false)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if crate::theme::kit::checkbox(ui, &mut it.play, "Play")
                                    .on_hover_text("Off = the effect holds one frame (set by the time offset)")
                                    .changed()
                                {
                                    changed = true;
                                    released = true;
                                }
                                if !it.play {
                                    ui.weak("paused at the time offset");
                                }
                            });
                            let (mut sp, mut off, mut lp) = (it.tspeed, it.toffset, it.tloop);
                            row(ui, "speed x", "tspeed", &mut sp, 0.0, 4.0, &mut changed, &mut released);
                            row(ui, "time offset (s)", "toffset", &mut off, 0.0, 60.0, &mut changed, &mut released);
                            row(ui, "loop length (s, 0 = off)", "tloop", &mut lp, 0.0, 60.0, &mut changed, &mut released);
                            it.tspeed = sp;
                            it.toffset = off;
                            it.tloop = lp;
                            ui.label(RichText::new("For looping exports, set Loop length to the clip length.").small().weak());
                        });
                    if t.uses_light {
                        let mut l = it.light_pos();
                        let (mut cx, mut cy) = (false, false);
                        row(ui, "light x", "lx", &mut l[0], -0.5, 1.5, &mut cx, &mut released);
                        row(ui, "light y", "ly", &mut l[1], -0.5, 1.5, &mut cy, &mut released);
                        if cx || cy {
                            it.light = Some(l);
                            changed = true;
                        }
                        if crate::theme::kit::selectable_label(ui, *sel_light == Some(uid), "show handle in preview").clicked() {
                            *sel_light = if *sel_light == Some(uid) { None } else { Some(uid) };
                        }
                    }
                    ui.horizontal(|ui| {
                        let mut b = it.blend as usize;
                        crate::theme::kit::ComboBox::from_id_salt((salt, uid, "blend"))
                            .selected_text(format!("blend: {}", lang::BLEND_NAMES[b.min(8)]))
                            .width(130.0)
                            .show_ui(ui, |ui| {
                                for (k, nme) in lang::BLEND_NAMES.iter().enumerate() {
                                    crate::theme::kit::selectable_value(ui, &mut b, k, *nme);
                                }
                            });
                        if b as u8 != it.blend {
                            it.blend = b as u8;
                            changed = true;
                            released = true;
                        }
                        {
                            let mut rel = false;
                            key_ui(ui, anim, uid, "blend", it.blend as f32, &mut rel, None);
                            if rel {
                                released = true;
                            }
                        }
                        let mut m = it.mask as usize;
                        crate::theme::kit::ComboBox::from_id_salt((salt, uid, "mask"))
                            .selected_text(format!("mask: {}", ["all", "on content", "behind"][m.min(2)]))
                            .width(130.0)
                            .show_ui(ui, |ui| {
                                for (k, nme) in lang::MASK_NAMES.iter().enumerate() {
                                    crate::theme::kit::selectable_value(ui, &mut m, k, *nme);
                                }
                            });
                        if m as u8 != it.mask {
                            it.mask = m as u8;
                            changed = true;
                            released = true;
                        }
                    });
                });
            }
        });
    }
    ui.ctx().data_mut(|d| d.insert_temp(mem, (open, newest)));
    if let Some(i) = remove {
        stack.items.remove(i);
        changed = true;
        released = true;
    }
    if let Some((i, d)) = mv {
        let j = (i as i32 + d) as usize;
        if j < stack.items.len() {
            stack.items.swap(i, j);
            changed = true;
            released = true;
        }
    }
    (changed, released)
}

pub struct FxLab {
    gpu: Gpu,
    rs: egui_wgpu::RenderState,
    r: FxRenderer,
    pub stacks: Vec<FxStack>,
    pub cur: usize,
    sel_light: Option<u32>,
    src: Option<u32>,
    input: Option<(GpuTex, Option<(u32, u32)>)>,
    out: Option<(wgpu::Texture, wgpu::TextureView, egui::TextureId, (u32, u32))>,
    time: f32,
    play: bool,
    show_code: usize,
    pub status: String,
    pub drawn: bool,
}
impl FxLab {
    pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let mut s = FxStack::new("God rays");
        s.add("god_rays");
        s.add("bloom");
        s.add("vignette");
        Self {
            gpu: gpu.clone(),
            rs: rs.clone(),
            r: FxRenderer::new(gpu),
            stacks: vec![s],
            cur: 0,
            sel_light: None,
            src: None,
            input: None,
            out: None,
            time: 0.0,
            play: true,
            show_code: 0,
            status: String::new(),
            drawn: false,
        }
    }
    pub fn save(&self) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({"stacks": self.stacks, "cur": self.cur})).unwrap_or_default()
    }
    pub fn load(&mut self, b: &[u8]) {
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(b) else { return };
        if let Ok(s) = serde_json::from_value::<Vec<FxStack>>(v["stacks"].clone()) {
            self.stacks = s;
        }
        self.cur = (v["cur"].as_u64().unwrap_or(0) as usize).min(self.stacks.len().saturating_sub(1));
        self.sel_light = None;
    }
    #[cfg(test)]
    pub fn set_time(&mut self, t: f32, play: bool) {
        self.time = t;
        self.play = play;
    }
    #[cfg(test)]
    pub fn select_template_for_test(&mut self, tpl: &str) {
        let mut s = FxStack::new(tpl);
        s.add(tpl);
        self.stacks.push(s);
        self.cur = self.stacks.len() - 1;
    }

    fn left(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.label(RichText::new("Screen FX stacks").strong());
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "+ New").clicked() {
                self.stacks.push(FxStack::new(&format!("Stack {}", self.stacks.len() + 1)));
                self.cur = self.stacks.len() - 1;
            }
            if crate::theme::btn(ui, "Duplicate").clicked() {
                if let Some(s) = self.stacks.get(self.cur).cloned() {
                    let mut c = s;
                    c.name += " copy";
                    self.stacks.push(c);
                    self.cur = self.stacks.len() - 1;
                }
            }
            if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER)).clicked()
                && !self.stacks.is_empty()
            {
                self.stacks.remove(self.cur);
                self.cur = self.cur.saturating_sub(1);
            }
        });
        egui::ScrollArea::vertical().id_salt("fx_stacks").max_height(120.0).show(ui, |ui| {
            for i in 0..self.stacks.len() {
                if crate::theme::kit::selectable_label(ui, self.cur == i, &self.stacks[i].name).clicked() {
                    self.cur = i;
                    self.sel_light = None;
                }
            }
        });
        ui.separator();
        ui.label(RichText::new("Templates").strong()).on_hover_text("Click one to add it to the stack");
        egui::ScrollArea::vertical().id_salt("fx_tpls").show(ui, |ui| {
            for g in lib::GROUPS {
                ui.add_space(4.0);
                ui.label(RichText::new(g).small().color(crate::theme::TEXT_SECONDARY));
                for t in lib::TEMPLATES.iter().filter(|t| t.group == g) {
                    if ui
                        .add_sized(
                            [ui.available_width(), 20.0],
                            crate::theme::kit::Button::new(t.label).wrap_mode(egui::TextWrapMode::Truncate),
                        )
                        .on_hover_text(t.desc)
                        .clicked()
                    {
                        if self.stacks.is_empty() {
                            self.stacks.push(FxStack::new("Stack 1"));
                            self.cur = 0;
                        }
                        let uid = self.stacks[self.cur].add(t.id);
                        if t.uses_light {
                            self.sel_light = Some(uid);
                        }
                    }
                }
            }
        });
    }
    fn right(&mut self, ui: &mut egui::Ui) {
        let Some(st) = self.stacks.get_mut(self.cur) else {
            ui.weak("No stack. Create one on the left.");
            return;
        };
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Name");
            crate::theme::kit::text_edit_singleline(ui, &mut st.name);
        });
        if st.items.is_empty() {
            ui.weak("Empty - pick templates on the left.");
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            stack_editor(ui, st, "fxlab", &mut NoAnim, &mut self.sel_light);
        });
    }
    fn bottom(&mut self, ui: &mut egui::Ui) {
        let Some(st) = self.stacks.get(self.cur).cloned() else { return };
        ui.horizontal(|ui| {
            ui.label(RichText::new("Godot screen shader").small().color(crate::theme::GROUP_6));
            if crate::theme::btn(ui, "Export stack (.gdshader + .tres + .tscn)…")
                .on_hover_text("One shader + ShaderMaterial per effect and a CanvasLayer scene that stacks them")
                .clicked()
            {
                let files = super::godot_files(&st, "shaders/fx");
                crate::ui::files::save_into(
                    || crate::ui::files::Dialog::new().set_title("Save the stack into this folder (inside your Godot project)"),
                    move |dir| {
                        let mut n = 0;
                        for (name, data) in &files {
                            let p = dir.join(name);
                            if let Some(d) = p.parent() {
                                let _ = std::fs::create_dir_all(d);
                            }
                            if crate::util::files::save_file(p, data).is_ok() {
                                n += 1;
                            }
                        }
                        Ok(crate::util::text::pl(format!("Wrote {n} file(s) to {}", dir.display())))
                    },
                );
            }
            let act: Vec<&FxItem> = st.items.iter().filter(|i| i.active()).collect();
            if crate::theme::btn(ui, "Copy shader").clicked() {
                if let Some(it) = act.get(self.show_code.min(act.len().saturating_sub(1))) {
                    let src = lang::godot_shader(it.template().unwrap(), it, &st.name);
                    ui.ctx().copy_text(src);
                    self.status = "Shader copied".into();
                }
            }
            ui.weak(&self.status);
        });
        let act: Vec<&FxItem> = st.items.iter().filter(|i| i.active()).collect();
        ui.horizontal_wrapped(|ui| {
            for (i, it) in act.iter().enumerate() {
                crate::theme::kit::selectable_value(ui, &mut self.show_code, i, it.template().unwrap().label);
            }
        });
        if let Some(it) = act.get(self.show_code.min(act.len().saturating_sub(1))) {
            let code = lang::godot_shader(it.template().unwrap(), it, &st.name);
            crate::theme::bars_beside(ui);
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                ui.add(
                    egui::Label::new(RichText::new(code).monospace().size(crate::theme::text::SMALL))
                        .selectable(true)
                        .wrap_mode(egui::TextWrapMode::Extend),
                );
            });
        } else {
            ui.weak("Enable an effect to see its generated shader.");
        }
    }
    fn ensure_input(&mut self, cx: &TabCtx) {
        let key = self.src.and_then(|id| cx.shared.texture(id)).map(|t| (t.id, t.rev));
        let want = key.map(|k| k.0 * 1000 + k.1);
        let cur = self.input.as_ref().and_then(|i| i.1).map(|k| k.0 * 1000 + k.1);
        if self.input.is_some() && cur == want && (key.is_some() || self.input.as_ref().unwrap().1.is_none()) {
            return;
        }
        if let Some(t) = self.src.and_then(|id| cx.shared.texture(id)) {
            self.input = Some((GpuTex::rgba8(&self.gpu, t.w, t.h, &t.rgba), Some((t.id, t.rev))));
        } else {
            let (w, h) = (960, 540);
            self.input = Some((GpuTex::rgba8(&self.gpu, w, h, &super::demo_scene(w, h)), None));
        }
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        egui::Panel::left("fx_left").default_size(230.0).resizable(false).show(ui, |ui| crate::theme::fixed_panel(ui, |ui| self.left(ui)));
        egui::Panel::right("fx_right")
            .default_size(360.0)
            .resizable(false)
            .show(ui, |ui| crate::theme::fixed_panel(ui, |ui| self.right(ui)));
        egui::Panel::bottom("fx_bottom").default_size(150.0).resizable(true).show_still(ui, |ui| self.bottom(ui));
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.preview(ui, cx));
        super::publish_stacks(&self.stacks);
    }
    fn preview(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        ui.painter().rect_filled(rect, 0.0, crate::theme::BAR);
        self.ensure_input(cx);
        if self.play {
            self.time += cx.dt;
        }
        let (w, h) = {
            let i = &self.input.as_ref().unwrap().0;
            (i.w, i.h)
        };
        if self.out.as_ref().is_none_or(|o| o.3 != (w, h)) {
            if let Some(o) = self.out.take() {
                self.rs.renderer.write().free_texture(&o.2);
            }
            let tex = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("fx-prev"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = tex.create_view(&Default::default());
            let id = self.rs.renderer.write().register_native_texture(&self.gpu.device, &view, wgpu::FilterMode::Linear);
            self.out = Some((tex, view, id, (w, h)));
        }
        let stack = self.stacks.get(self.cur).cloned().unwrap_or_default();
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        let mid = self.r.slot(w, h, 2);
        let input = &self.input.as_ref().unwrap().0;
        self.r.record(&mut enc, &stack, &input.view, (w, h), self.time, &mid, true, false);
        let out = self.out.as_ref().unwrap();
        self.r.present(&mut enc, &mid, &out.1, [0.078, 0.067, 0.055], self.src.is_some());
        self.gpu.queue.submit([enc.finish()]);
        self.drawn = true;
        let avail = rect.shrink(8.0);
        let s = (avail.width() / w as f32).min(avail.height() / h as f32);
        let img = egui::Rect::from_center_size(avail.center(), vec2(w as f32 * s, h as f32 * s));
        ui.painter().image(out.2, img, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
        if let Some(uid) = self.sel_light {
            if let Some(it) = self.stacks.get_mut(self.cur).and_then(|s| s.items.iter_mut().find(|i| i.uid == uid)) {
                let l = it.light_pos();
                let p = pos2(img.min.x + l[0] * img.width(), img.min.y + l[1] * img.height());
                if let (true, Some(m)) = (resp.dragged() || resp.clicked(), resp.interact_pointer_pos()) {
                    let n = [((m.x - img.min.x) / img.width()).clamp(-0.5, 1.5), ((m.y - img.min.y) / img.height()).clamp(-0.5, 1.5)];
                    it.light = Some(n);
                }
                let pp = ui.painter();
                pp.circle_stroke(p, 11.0, egui::Stroke::new(2.0, crate::theme::DECORATION));
                pp.circle_filled(p, 3.0, crate::theme::DECORATION);
                pp.text(
                    p + vec2(14.0, -14.0),
                    egui::Align2::LEFT_BOTTOM,
                    "light (drag)",
                    egui::FontId::proportional(crate::theme::text::BODY),
                    crate::theme::DECORATION,
                );
            }
        }
        egui::Area::new(ui.scope_id().with("fx_bar")).order(egui::Order::Foreground).fixed_pos(rect.min + vec2(10.0, 10.0)).show(
            ui.ctx(),
            |ui| {
                egui::Frame::window(ui.style()).inner_margin(6.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Preview on");
                        let cur = self.src.and_then(|id| cx.shared.texture(id)).map_or("demo scene".to_string(), |t| t.name.clone());
                        crate::theme::kit::ComboBox::from_id_salt("fx_src").selected_text(cur).width(130.0).show_ui(ui, |ui| {
                            if crate::theme::kit::selectable_label(ui, self.src.is_none(), "demo scene").clicked() {
                                self.src = None;
                            }
                            for t in &cx.shared.textures {
                                if crate::theme::kit::selectable_label(ui, self.src == Some(t.id), &t.name).clicked() {
                                    self.src = Some(t.id);
                                }
                            }
                        });
                        crate::theme::kit::checkbox(ui, &mut self.play, "Animate");
                        ui.weak(format!("t = {:.1}s", self.time));
                    })
                });
            },
        );
        ui.ctx().request_repaint();
    }
}
