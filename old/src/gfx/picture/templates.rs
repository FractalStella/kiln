//! What is left of the templates: how large one is, and making its pictures as large as the one they go with. The rest is in
//! `crates/nodes/src/templates.rs`.
mod ready;
pub use ready::{Ready, ready};

/// How many widths of a node are kept free under the lowest one: how high it is depends on its picture.
const LOWEST: f32 = 1.5;

impl Template {
    /// The width its places are measured by: that of its first node that is not a note.
    fn unit(&self) -> f32 {
        self.nodes.iter().find(|n| n.kind != Kind::Note).or(self.nodes.first()).map_or(1.0, |n| n.width.max(1) as f32)
    }

    /// How wide and about how high it is, in widths of a node.
    pub fn shape(&self) -> [f32; 2] {
        let most = |of: &dyn Fn(&Node) -> f32| self.nodes.iter().map(of).fold(0.0, f32::max) / self.unit();
        [most(&|n| n.at[0] as f32 + n.width as f32), most(&|n| n.at[1] as f32) + LOWEST]
    }

    /// Makes the pictures it draws by itself as large as the one they go with.
    fn sized(&mut self, [w, h]: [u32; 2]) {
        for n in self.nodes.iter_mut().filter(|n| n.kind.takes().is_empty()) {
            for (name, side) in [("Width", w), ("Height", h)] {
                if let Some(k) = n.kind.spec().sets.iter().position(|s| matches!(s, Set::Amount { name: n, .. } if *n == name)) {
                    n.set(k, side as f32);
                }
            }
        }
    }
}
