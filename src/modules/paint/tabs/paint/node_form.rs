//! The settings inside a node of the board: the kit's controls, drawn in a layer of their own that grows with the zoom like
//! the node. What a kind can be set to is in nodes/specs.rs.
use super::adjust::{self, CORRECTIONS, FILTERS, GROUPS};
use super::adjust_form::{self, Row};
use super::board_files::ONE_ZIP;
use super::booklet::BookFmt;
use super::nodes::{KEEPS, Kind, Node, Set, packed};
use super::nodes_ui::{PAD, WIDTH};
use super::slots::Slots;
use super::*;
use crate::theme::{self, BarSlider};
use crate::ui::menu;
use crate::ui::nodekit::Setting;
use egui::emath::TSTransform;

const FORM_W: f32 = WIDTH - PAD * 2.0;
/// The room of a pin and the gap after it.
const PIN_W: f32 = theme::size::ICON_BUTTON + theme::size::GAP_S;
/// The room controls are given to grow into.
const FORM_ROOM: f32 = 4096.0;
/// A row of the form, until it was drawn once and its height is known.
const ROW: f32 = 26.0;
const ADJUST_ROWS: f32 = 4.0;

impl Paint {
    /// The height of a node's settings in the node's own units, with the gap under them; 0 for a kind without.
    pub(super) fn form_height(&self, node: &Node) -> f32 {
        let rows = node.kind.spec().sets.len() as f32 + if node.adjust.is_some() { ADJUST_ROWS } else { 0.0 };
        if rows == 0.0 {
            return 0.0;
        }
        self.joined.forms.get(&node.id).copied().unwrap_or(rows * ROW) + PAD
    }

    /// The settings of a node, from `at` on screen, with `k` points to one of the node's units. Its layer lies over the
    /// whole board, so only `free` of the screen is drawn on, where nothing lies over the node. On a small node the
    /// settings only show: the answer is a cover over them that takes the pointer in their place. A cover, not greyed
    /// controls: greyed says a setting does not apply, and a greyed one still keeps the pointer from the node.
    pub(super) fn node_form(
        &mut self,
        ui: &mut egui::Ui,
        cx: &TabCtx,
        node: &Node,
        at: Pos2,
        k: f32,
        free: ERect,
    ) -> Option<egui::Response> {
        if self.form_height(node) == 0.0 {
            return None;
        }
        let mut to = node.clone();
        let open = super::nodes_ui::open(super::nodes_ui::unit(self.node_rect(node)));
        let named = format!("Settings of this {} node", node.label().to_lowercase());
        let scale = self.form_scale();
        let cover = self.board_form(ui, node.id, (at, k, free, scale), (!open).then_some(&named), |this, form| {
            this.adjust_rows(form, &mut to, None);
            this.setting_rows(form, cx, &mut to);
            if matches!(node.kind, Kind::File | Kind::Booklet) {
                this.with_pin(form, node.id, None, |this, ui| this.export_button(ui, cx, node.id));
            }
        });
        self.keep_settings(node, to);
        cover
    }

    /// Keeps what a form made of the node that `was` there, when it changed something.
    pub(super) fn keep_settings(&mut self, was: &Node, mut to: Node) {
        if to == *was {
            return;
        }
        let kind = |n: &Node| n.adjust.as_ref().map(|a| a.kind);
        if kind(&to) != kind(was) {
            // The other filter has other settings.
            for g in &mut self.joined.edit().groups {
                g.shown.retain(|s| s.node != to.id);
            }
        }
        if to.kind == Kind::Palette && to.ticked(KEEPS) != was.ticked(KEEPS) {
            let now = self.joined.nodes.colours(to.id);
            to.slots = (to.ticked(KEEPS) && !now.is_empty()).then(|| Slots::of(&now));
        }
        if let Some(n) = self.joined.edit().node_mut(to.id) {
            *n = to;
        }
    }

    /// How much smaller the controls are than their node: in a group there are pins beside them, and no name is cut for that.
    pub(super) fn form_scale(&self) -> f32 {
        if self.board.inside.is_empty() { 1.0 } else { FORM_W / (FORM_W + PIN_W) }
    }

    /// Controls on the board that grow with the zoom, `add`ed from `at` on screen with `k` points to a unit, where `free`
    /// is not covered; `scale` makes them smaller than their node. How high they were is kept under `key`. With a name for it a cover over them takes the pointer.
    pub(super) fn board_form(
        &mut self,
        ui: &mut egui::Ui,
        key: u32,
        (at, k, free, scale): (Pos2, f32, ERect, f32),
        cover: Option<&str>,
        add: impl FnOnce(&mut Self, &mut egui::Ui),
    ) -> Option<egui::Response> {
        let ctx = ui.ctx().clone();
        let layer = egui::LayerId::new(ui.layer_id().order, egui::Id::unique(("paint_board_node_form", key)));
        let on_screen = TSTransform::new(at.to_vec2(), k * scale);
        ctx.set_transform_layer(layer, on_screen);
        ctx.set_sublayer(ui.layer_id(), layer);
        let room = ERect::from_min_size(Pos2::ZERO, vec2(FORM_W / scale, FORM_ROOM));
        let form = egui::UiBuilder::new().id_salt(("paint_node_form", key)).layer_id(layer).max_rect(room);
        let mut form = ui.new_child(form.layout(egui::Layout::top_down(egui::Align::Min)));
        form.set_clip_rect(on_screen.inverse() * free);
        form.spacing_mut().item_spacing.y = theme::size::GAP_M;
        form.spacing_mut().combo_width = FORM_W / scale;
        add(self, &mut form);
        let height = form.min_rect().height() * scale;
        let cover = cover.map(|named| {
            let id = egui::Id::unique(("paint_board_node_cover", key));
            let cover = form.interact(form.min_rect(), id, Sense::click_and_drag());
            theme::kit::name(&mut form, cover, named)
        });
        if self.joined.forms.insert(key, height) != Some(height) {
            ctx.request_repaint();
        }
        cover
    }

    fn adjust_kind(&mut self, ui: &mut egui::Ui, node: &mut Node) {
        let Some(a) = &mut node.adjust else { return };
        let was = a.kind;
        let shown = menu::drop_down(ui, was.name(), |ui| {
            let mut row = |ui: &mut egui::Ui, kind: adjust::Kind| {
                if menu::choice(ui, kind == was, kind.name()).on_hover_text(kind.tip()).clicked() {
                    a.kind = kind;
                    ui.close();
                }
            };
            if node.kind == Kind::Correction {
                CORRECTIONS.into_iter().for_each(|kind| row(ui, kind));
                return;
            }
            for (n, (icon, name)) in GROUPS.into_iter().enumerate() {
                menu::sub(ui, icon, name, |ui| FILTERS.into_iter().filter(|k| k.group() == n).for_each(|kind| row(ui, kind)));
            }
        });
        shown.on_hover_text(was.tip());
        if a.kind != was && a.kind == adjust::Kind::Halftone {
            a.params.halftone.colour = self.col.c1;
        }
    }

    /// Which filter or correction it is, and that one's settings; or `only` those with these keys.
    pub(super) fn adjust_rows(&mut self, ui: &mut egui::Ui, node: &mut Node, only: Option<&[&str]>) {
        if only.is_none() {
            self.with_pin(ui, node.id, None, |this, ui| this.adjust_kind(ui, node));
        }
        let id = node.id;
        let Some(a) = &mut node.adjust else { return };
        let kept = a.params.clone();
        a.params.show_as(&self.adjust);
        let looked = self.joined.nodes.looked(node.id);
        // A screentone keeps the colour it was picked with, or it would change with the brush.
        let first = if a.kind == adjust::Kind::Halftone { a.params.halftone.colour } else { self.col.c1 };
        let picture = adjust_form::Picture {
            hist: looked.map_or([[0; 256]; 4], |l| l.hist),
            size: looked.map_or([1.0; 2], |l| l.size),
            brush: [self.col.c2, first],
        };
        adjust_form::form_by(ui, a.kind, &mut a.params, &picture, &mut |ui, what, row| {
            let key = if let Row::Set(key) = what { Some(key) } else { None };
            match only {
                None => self.with_pin(ui, id, key.map(|k| Setting::Key(k.into())), |_, ui| row(ui)),
                Some(only) if what == Row::Tabs || key.is_some_and(|k| only.contains(&k)) => row(ui),
                Some(_) => {}
            }
        });
        self.adjust.show_as(&a.params);
        a.params.show_as(&kept);
    }

    /// The settings of its kind.
    fn setting_rows(&mut self, ui: &mut egui::Ui, cx: &TabCtx, node: &mut Node) {
        for (n, set) in node.kind.spec().sets.iter().enumerate() {
            let top = ui.min_rect().bottom();
            self.with_pin(ui, node.id, Some(Setting::Nth(n as u8)), |this, ui| this.wired_row(ui, cx, node, (n, set)));
            let gap = if n == 0 { 0.0 } else { ui.spacing().item_spacing.y };
            let middle = (top + gap + ui.min_rect().bottom()) * 0.5 * self.form_scale();
            if self.joined.rows.insert((node.id, n), middle) != Some(middle) {
                ui.ctx().request_repaint();
            }
        }
    }

    /// A setting of a node. One that a wire sets shows what it is set to and takes no change; its own value stays for when
    /// the wire is cut.
    pub(super) fn wired_row(&mut self, ui: &mut egui::Ui, cx: &TabCtx, node: &mut Node, (n, set): (usize, &Set)) {
        match self.wire_sets(cx, node.id, n, set) {
            None => self.setting_row(ui, cx, node, (n, set)),
            Some(to) => {
                let mut shown = node.clone();
                if let Some(to) = to {
                    shown.set(n, to);
                }
                let why = "A wire sets this: right-click its dot to cut it";
                theme::enabled_group(ui, false, why, |ui| self.setting_row(ui, cx, &mut shown, (n, set)));
            }
        }
    }

    /// Whether a wire sets setting `n` of a node, and to what, once something came through it.
    fn wire_sets(&self, cx: &TabCtx, id: u32, n: usize, set: &Set) -> Option<Option<f32>> {
        let at = links::End::Node(id);
        let wire = self.joined.links.arrows.iter().find(|a| a.to == at && a.into.setting() == Some(n))?;
        Some(self.value_out(cx, wire.from, wire.out).and_then(|v| set.read(&v.value)))
    }

    fn setting_row(&mut self, ui: &mut egui::Ui, cx: &TabCtx, node: &mut Node, (n, set): (usize, &Set)) {
        match *set {
            Set::Amount { name, least, most, unit, .. } => {
                let mut v = node.value(n);
                ui.add(BarSlider::new(&mut v, least..=most, name).suffix(unit).in_row());
                if v != node.value(n) {
                    node.set(n, v);
                }
            }
            Set::Number { name, .. } => {
                let mut v = node.value(n);
                const HELP: &str = "Drag to change it, click to type";
                let mut field = |ui: &mut egui::Ui, wide: f32| {
                    let field = ui.add(theme::drag_value(&mut v).speed(0.1).max_decimals(3).min_size(vec2(wide, 0.0)));
                    theme::kit::name(ui, field, name).on_hover_text(HELP);
                };
                // The title of a Number node says it already.
                if node.label() == name {
                    let wide = ui.available_width();
                    field(ui, wide);
                } else {
                    theme::kit::prop_row(ui, name, HELP, |ui| {
                        let wide = ui.spacing().slider_width;
                        field(ui, wide);
                    });
                }
                if v != node.value(n) {
                    node.set(n, v);
                }
            }
            Set::Choice { name, of, .. } => {
                // Without choices of its own it lists the node's names, or what is wired to it.
                let own: Vec<String> = match node.kind {
                    _ if !of.is_empty() => vec![],
                    Kind::Variations => node.variations().into_iter().map(String::from).collect(),
                    _ => self.input_names(cx, node.id),
                };
                let names: Vec<&str> = if of.is_empty() { own.iter().map(String::as_str).collect() } else { of.to_vec() };
                let Some(last) = names.len().checked_sub(1) else { return };
                let picked = node.picked(n).min(last);
                let row = menu::drop_down(ui, names[picked], |ui| {
                    for (i, what) in names.iter().enumerate() {
                        if menu::choice(ui, i == picked, what).clicked() {
                            node.set(n, i as f32);
                            ui.close();
                        }
                    }
                });
                row.on_hover_text(name);
            }
            Set::Tick { name, .. } => {
                let mut on = node.ticked(n);
                // A canvas would change with every stroke on the picture the colours are from.
                let mut free = node.kind != Kind::Palette || !on || !self.joined.links.colours_a_canvas(node.id);
                let mut why = "A canvas takes these colours, so the palette keeps them";
                if node.kind == Kind::Booklet && n == ONE_ZIP && BookFmt::ALL[node.picked(0).min(3)] != BookFmt::Pictures {
                    (free, why) = (false, "Only PNG pages can go into a ZIP");
                }
                let wired =
                    |n: u8| self.joined.links.arrows.iter().any(|a| a.to == links::End::Node(node.id) && a.into == dots::Dot::Set(n));
                if node.kind == Kind::Random && !node.has_whole() && !wired(0) && !wired(1) {
                    (free, why) = (false, "There is no whole number between From and To");
                }
                if theme::enabled_group(ui, free, why, |ui| theme::kit::checkbox(ui, &mut on, name).changed()).inner {
                    node.set(n, f32::from(u8::from(on)));
                }
            }
            Set::Words { name } => {
                let own = match node.kind {
                    Kind::Variations => node.variations().join(", "),
                    _ => self.file_stem(cx, &Node { text: String::new(), ..node.clone() }),
                };
                let field = theme::kit::TextEdit::singleline(&mut node.text).hint_text(own).desired_width(f32::INFINITY);
                let field = ui.add(field);
                self.joined.naming |= field.has_focus();
                theme::kit::name(ui, field, name).on_hover_text(name);
            }
            Set::Colour { name, .. } => {
                ui.horizontal(|ui| {
                    let mut c = node.ink(n);
                    if crate::ui::colour::button(ui, &mut c).changed() {
                        node.set(n, packed(c));
                    }
                    ui.label(name);
                    if theme::btn(ui, "Use brush colour").on_hover_text("Take the colour you paint with").clicked() {
                        node.set(n, packed(self.col.c1));
                    }
                });
            }
        }
    }

    /// Opens the Export card with this node's file picked: the one place files are saved from.
    fn export_button(&mut self, ui: &mut egui::Ui, cx: &TabCtx, id: u32) {
        let off = self.board_files(cx).into_iter().find(|l| l.node == id).and_then(|l| l.off);
        let button = theme::btn_if(ui, off.is_none(), "Export…");
        if button.on_hover_text("Open Export with this file picked").on_disabled_hover_text(off.unwrap_or_default()).clicked() {
            self.canvases.export_pick.0 = exporting::Out::Board(Some(id));
            crate::ui::export_card::open(ui.ctx(), "paint");
        }
    }

    /// What is wired to a node, in the order it was.
    fn input_names(&self, cx: &TabCtx, id: u32) -> Vec<String> {
        let at = links::End::Node(id);
        let into = self.joined.links.arrows.iter().filter(|a| a.to == at && a.into.setting().is_none());
        into.map(|a| self.output_name(a.from, a.out, cx)).collect()
    }
}
