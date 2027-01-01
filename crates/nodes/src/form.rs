//! What a wire can carry. Each module adds its own forms; the base only knows a number and a yes or no.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

/// Something that can go through a wire, such as a picture.
#[derive(Clone, Copy, Debug)]
pub struct Form {
    /// What tells it apart from the others. Never changes.
    pub key: &'static str,
    /// What the user reads, such as "picture".
    pub name: &'static str,
    /// Which of the colours for groups its wires have.
    pub colour: u8,
    /// The settings of a node that it can set. None for what sets none.
    pub sets: Option<Sets>,
}

impl PartialEq for Form {
    /// Two modules that give the same form understand each other, whatever they call it.
    fn eq(&self, other: &Form) -> bool {
        self.key == other.key
    }
}

/// The type of setting that a form can set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sets {
    /// A number, or which choice: they count from 1.
    Number,
    /// A tick.
    YesNo,
    Colour,
}

/// What a thing sets a setting to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plain {
    Number(f64),
    YesNo(bool),
    Colour([u8; 3]),
}

/// What goes through a wire. Large ones are shared, never copied.
pub trait Thing: Any + Send + Sync {
    /// Whether `other` would do in its place: then what comes after is not worked out again. Saying no is always right, and
    /// best for what takes long to compare.
    fn is_same(&self, other: &dyn Thing) -> bool {
        let _ = other;
        false
    }
    /// What it sets a setting to. None when it sets none.
    fn plain(&self) -> Option<Plain> {
        None
    }
}

/// `thing` as what it is. None when it is something else.
pub fn is<T: Thing>(thing: &dyn Thing) -> Option<&T> {
    (thing as &dyn Any).downcast_ref()
}

impl fmt::Debug for dyn Thing {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Thing({:?})", self.plain())
    }
}

pub const NUMBER: Form = Form { key: "number", name: "number", colour: 1, sets: Some(Sets::Number) };
pub const YES_NO: Form = Form { key: "yes_no", name: "yes or no", colour: 2, sets: Some(Sets::YesNo) };

/// What a `NUMBER` wire brings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number(pub f64);

/// What a `YES_NO` wire brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct YesNo(pub bool);

impl Number {
    /// To go through a wire. Dividing by zero gives 0, as anything else would spoil every node after it.
    pub fn thing(value: f64) -> Arc<dyn Thing> {
        Arc::new(Number(if value.is_finite() { value } else { 0.0 }))
    }
}

impl Thing for Number {
    fn is_same(&self, other: &dyn Thing) -> bool {
        is::<Number>(other) == Some(self)
    }
    fn plain(&self) -> Option<Plain> {
        Some(Plain::Number(self.0))
    }
}

impl Thing for YesNo {
    fn is_same(&self, other: &dyn Thing) -> bool {
        is::<YesNo>(other) == Some(self)
    }
    fn plain(&self) -> Option<Plain> {
        Some(Plain::YesNo(self.0))
    }
}
