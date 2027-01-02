//! What is left of the settings of a node. The rest is in `crates/work/src/board/form.rs`.

impl Paint {
    /// Opens the Export card with this node's file picked: the one place files are saved from.
    fn export_button(&mut self, ui: &mut egui::Ui, cx: &TabCtx, id: u32) {
        let off = self.board_files(cx).into_iter().find(|l| l.node == id).and_then(|l| l.off);
        let button = theme::btn_if(ui, off.is_none(), "Export…");
        if button.on_hover_text("Open Export with this file picked").on_disabled_hover_text(off.unwrap_or_default()).clicked() {
            self.canvases.export_pick.0 = exporting::Out::Board(Some(id));
            crate::ui::export_card::open(ui.ctx(), "paint");
        }
    }

    /// Why the tick for one ZIP file is off.
    fn why_no_zip(node: &Node, n: usize) -> Option<&'static str> {
        let is_off = node.kind == Kind::Booklet && n == ONE_ZIP && BookFmt::ALL[node.picked(0).min(3)] != BookFmt::Pictures;
        is_off.then_some("Only PNG pages can go into a ZIP")
    }
}
