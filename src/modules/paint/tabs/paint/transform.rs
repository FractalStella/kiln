//! Ctrl+T (QA-0092), as in painting apps: selects what is on the current layer and shows the Transform settings.
use super::{Doc, Paint, Tool};

impl Paint {
    /// Keeps the selection if there is one, else selects the drawn part of the current layer; then switches to the
    /// Select tool (unless a selection tool is in use) and opens Tool properties, where Turn, Wide and Tall are.
    pub(super) fn start_transform(&mut self, doc: &Doc) {
        if self.sel.is_none() {
            let Some(drawn) = doc.buf.drawn_area() else {
                crate::modules::notify(crate::modules::Level::Info, "Nothing to transform: draw on this layer or select an area first");
                return;
            };
            self.shape = None;
            self.sel = Some(drawn);
        }
        if !matches!(self.tool, Tool::Select | Tool::Lasso | Tool::Wand) {
            self.set_tool(Tool::Select);
            self.spring = None;
        }
        self.props_open = true;
    }
}
