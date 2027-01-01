//! What the hands of a user send, for the tests of the work areas.
#![allow(dead_code)]
#[path = "../../../controls/tests/common/mod.rs"]
pub mod common;
pub mod desk;
pub mod project;

use egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, TouchPhase, Vec2, vec2};

fn scrolled(source: MouseWheelSource, unit: MouseWheelUnit, delta: Vec2, modifiers: Modifiers) -> Vec<Event> {
    vec![Event::MouseWheel { unit, delta, modifiers, phase: TouchPhase::Move, source }]
}

/// Turns a mouse wheel by this many notches.
pub fn wheel(notches: f32) -> Vec<Event> {
    scrolled(MouseWheelSource::Unknown, MouseWheelUnit::Line, vec2(0.0, notches), Modifiers::NONE)
}

/// Turns the wheel with Shift held.
pub fn wheel_with_shift(notches: f32) -> Vec<Event> {
    scrolled(MouseWheelSource::Unknown, MouseWheelUnit::Line, vec2(0.0, notches), Modifiers::SHIFT)
}

/// Slides two fingers over a touchpad.
pub fn fingers(by: Vec2) -> Vec<Event> {
    scrolled(MouseWheelSource::Trackpad, MouseWheelUnit::Point, by, Modifiers::NONE)
}

/// Two fingers that move apart, or together below 1.
pub fn pinch(by: f32) -> Vec<Event> {
    vec![Event::Zoom(by)]
}

pub fn moved(to: Pos2) -> Vec<Event> {
    vec![Event::PointerMoved(to)]
}

pub fn button(which: PointerButton, at: Pos2, pressed: bool) -> Vec<Event> {
    vec![Event::PointerButton { pos: at, button: which, pressed, modifiers: Modifiers::NONE }]
}

pub fn left(at: Pos2, pressed: bool) -> Vec<Event> {
    button(PointerButton::Primary, at, pressed)
}

pub fn key(key: Key, pressed: bool) -> Vec<Event> {
    vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }]
}
