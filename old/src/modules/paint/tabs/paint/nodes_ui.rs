//! What is left of the nodes on screen. The rest is in `crates/work/src/board/` and `crates/paint_module/src/node_faces.rs`.

impl Paint {
    /// The tag over a node that saves a file, which is known by the name of the file.
    fn export_tag(&self, painter: &egui::Painter, cx: &TabCtx, node: &Node, rect: ERect, k: f32) {
        let spec = node.kind.spec();
        let file = matches!(node.kind, Kind::File | Kind::Booklet).then(|| self.file_name_of(cx, node));
        let (label, colour) = (file.as_deref().unwrap_or(node.label()), spec.used_for.colour());
        // Where the board's files leave it, as Start says where a picture begins.
        if spec.used_for == theme::NodeUse::Export {
            let font = font(text::SMALL, k);
            let said = painter.layout_no_wrap("Export".into(), font, theme::DOCK);
            let tall = TAG_H * k;
            let tag = ERect::from_min_size(rect.left_top() - vec2(0.0, tall + PAD * 0.5 * k), vec2(said.size().x + PAD * 2.0 * k, tall));
            painter.rect_filled(tag, tall * 0.5, colour);
            painter.galley(tag.center() - said.size() * 0.5, said, theme::DOCK);
        }
    }

    /// The rows of a node's menu that have not moved.
    fn node_menu(&mut self, ui: &mut egui::Ui, node: &Node) {
        let wants = node.wants();
        let gives = |what: Carries| node.kind.gives().iter().any(|g| g.what == what);
        if gives(Carries::Picture) {
            let ready = matches!(self.joined.nodes.made(node.id), Some(Made::Picture(..)));
            if menu::item_if(ui, ready, "plus", "Make a canvas of it").on_disabled_hover_text(wants).clicked() {
                self.joined.wanted.push(Want::Copy(node.id));
                ui.close();
            }
        }
        if gives(Carries::Colours) {
            let colours = self.joined.nodes.colours(node.id);
            if node.kind == Kind::Palette {
                let take = menu::item_if(ui, !self.col.palette.is_empty(), "import", "Take Paint's palette");
                if take.on_disabled_hover_text("Paint's palette is empty").clicked() {
                    let to = node.slots.as_ref().filter(|_| node.holds()).and_then(|h| h.placed(&self.col.palette));
                    if let Some(n) = self.joined.edit().node_mut(node.id) {
                        n.hold(to.unwrap_or_else(|| Slots::of(&self.col.palette)));
                    }
                    ui.close();
                }
            }
            if menu::item_if(ui, !colours.is_empty(), "apply", "Use as palette").on_disabled_hover_text(wants).clicked() {
                self.joined.wanted.push(Want::Palette(colours));
                ui.close();
            }
        }
    }
}
