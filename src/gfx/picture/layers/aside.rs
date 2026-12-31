//! State kept outside the layers that undoes in order with them: Paint's selection, guides and reference images.
//! The history only holds it and hands it back; what it is stays with whoever keeps it.
use std::any::Any;
use std::sync::Arc;

pub trait Aside: Any + Send + Sync {
    /// The History panel's icon and words for a step that turned `self` into `after`.
    fn label(&self, after: &dyn Aside) -> (&'static str, String);
    /// The icon and the word for a step that changed it together with a layer's pixels.
    fn with_pixels(&self) -> (&'static str, &'static str);
    /// The big things a step from `self` to `after` keeps alive, each as where it lies in memory and its bytes, so
    /// one that several steps share counts once.
    fn weighs(&self, after: &dyn Aside) -> Vec<(usize, usize)>;
}

/// Before and after a step.
pub(super) type Pair = (Arc<dyn Aside>, Arc<dyn Aside>);

pub(super) fn pair(before: impl Aside, after: impl Aside) -> Pair {
    (Arc::new(before), Arc::new(after))
}

/// The one an undo (`back`) or a redo puts back.
pub(super) fn wanted(pair: &Pair, back: bool) -> Arc<dyn Aside> {
    if back { pair.0.clone() } else { pair.1.clone() }
}
