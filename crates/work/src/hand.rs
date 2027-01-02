//! What the hand does to a view, the same in every work area: the wheel zooms, two fingers on a touchpad slide, a pinch
//! zooms, and the middle button or Space with a drag slide too. Shift and the wheel slide sideways.
use egui::{Context, CursorIcon, Event, Id, Key, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, Rect, Response, Ui, Vec2};

/// What a frame asks of a view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    /// How far the content follows the hand, in points.
    pub slide: Vec2,
    /// How much larger the content gets; 1 for no change.
    pub zoom: f32,
    /// What stays in place while it zooms.
    pub at: Pos2,
    /// The view is being moved, or Space is held to do so: a tool leaves the pointer alone.
    pub moves_view: bool,
    /// It was pressed with Shift and Space: where a view can be turned, the drag turns it and does not slide.
    pub turns: bool,
}

impl Hand {
    /// Whether the view has to change.
    pub fn did_something(&self) -> bool {
        self.slide != Vec2::ZERO || self.zoom != 1.0
    }
}

/// Reads the hand over the view at `rect`. `over` says whether the pointer is on it, and not on something above it. A
/// drag that began there goes on wherever the pointer goes. `id` is that of the view.
pub fn read(ui: &Ui, id: Id, rect: Rect, over: bool) -> Hand {
    let held = id.with("moves_view");
    let typing = ui.ctx().text_edit_focused();
    let (middle, primary) = (PointerButton::Middle, PointerButton::Primary);
    // The button that moves the view now.
    let (mut button, mut turns): (Option<PointerButton>, bool) = ui.data(|d| d.get_temp(held)).unwrap_or_default();
    let was_moving = button.is_some();
    let (space, resting) = ui.input(|i| (!typing && i.key_down(Key::Space), !i.pointer.any_down() && !i.pointer.any_released()));
    if button.is_none() && over {
        button = ui.input(|i| {
            let presses = |b| i.pointer.button_pressed(b);
            if presses(middle) { Some(middle) } else { (space && presses(primary)).then_some(primary) }
        });
        turns = button == Some(primary) && ui.input(|i| i.modifiers.shift);
    }
    let turns_now = turns && button.is_some();
    let moving = button.is_some();
    let mut slide = if moving { ui.input(|i| i.pointer.delta()) } else { Vec2::ZERO };
    if let Some(b) = button
        && !ui.input(|i| i.pointer.button_down(b))
    {
        button = None;
    }
    if moving || was_moving {
        ui.data_mut(|d| d.insert_temp(held, (button, turns)));
    }
    // Space pressed in the middle of a stroke does not take the stroke away, nor its end.
    let ready = over && space && resting;
    if moving {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if ready {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    let mut zoom = 1.0;
    if over {
        let scroll = Scroll::of(ui.ctx());
        slide += scroll.slide;
        let speed = ui.ctx().options(|o| o.input_options.scroll_zoom_speed);
        zoom = (scroll.wheel * speed).exp() * ui.input(|i| i.zoom_delta());
    }
    let at = ui.input(|i| i.pointer.latest_pos()).unwrap_or(rect.center());
    Hand { slide, zoom, at, moves_view: moving || ready, turns: turns_now }
}

/// What was scrolled this frame, by what did it: egui itself makes no difference between a wheel and a touchpad.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    /// How far a mouse wheel turned, up is more. For zooming.
    pub wheel: f32,
    /// How far the content follows two fingers, or a wheel that Shift turned sideways.
    pub slide: Vec2,
}

impl Scroll {
    /// The scroll of this frame.
    pub fn of(ctx: &Context) -> Scroll {
        let id = Id::unique("scrolled_by_touchpad");
        let (smooth, last) = ctx.input(|i| (i.smooth_scroll_delta, i.events.iter().filter_map(touchpad_scrolled).next_back()));
        // egui spreads one turn of the wheel over a few frames, so what did it last is remembered.
        if let Some(touchpad) = last {
            ctx.data_mut(|d| d.insert_temp(id, touchpad));
        }
        let touchpad = last.or_else(|| ctx.data(|d| d.get_temp(id))).unwrap_or(false);
        if touchpad { Scroll { wheel: 0.0, slide: smooth } } else { Scroll { wheel: smooth.y, slide: Vec2::new(smooth.x, 0.0) } }
    }
}

/// Whether a scroll came from a touchpad; `None` for other events, and for a scroll with Ctrl, which egui makes a zoom.
fn touchpad_scrolled(event: &Event) -> Option<bool> {
    match event {
        Event::MouseWheel { unit, delta, modifiers, source, .. } if !modifiers.command && !modifiers.ctrl => {
            Some(is_touchpad(*source, *unit, *delta))
        }
        _ => None,
    }
}

/// What the system says did it, or else a guess: a wheel turns by whole lines, a touchpad by points or parts of a line
/// (Windows), and in both directions at once.
pub fn is_touchpad(source: MouseWheelSource, unit: MouseWheelUnit, delta: Vec2) -> bool {
    match (source, unit) {
        (MouseWheelSource::Wheel, _) => false,
        (MouseWheelSource::Trackpad | MouseWheelSource::Momentum, _) => true,
        (MouseWheelSource::Unknown, MouseWheelUnit::Point) => true,
        (MouseWheelSource::Unknown, MouseWheelUnit::Page) => false,
        (MouseWheelSource::Unknown, MouseWheelUnit::Line) => delta.x != 0.0 || delta.y.fract() != 0.0,
    }
}

/// Where the button went down for the drag that starts in this frame. egui calls it a drag only once the pointer moved
/// a little, so the pointer itself is already somewhere else.
pub fn drag_start(resp: &Response) -> Option<Pos2> {
    let pressed = resp.ctx.input(|i| i.pointer.press_origin()).filter(|_| resp.drag_started())?;
    Some(resp.ctx.layer_transform_from_global(resp.layer_id).map_or(pressed, |to_layer| to_layer * pressed))
}

/// How far the drag went since the last frame. The first step holds the way from the press too, so all steps together are
/// the whole drag.
pub fn drag_step(resp: &Response) -> Vec2 {
    if resp.drag_started() { resp.total_drag_delta().unwrap_or_default() } else { resp.drag_delta() }
}

/// Nothing is being dragged or typed: the moment to make one step of undo of what changed, so a whole drag or a whole
/// text is one.
pub fn rests(ctx: &Context) -> bool {
    !ctx.input(|i| i.pointer.any_down()) && !ctx.text_edit_focused()
}

/// Shows an open hand over what can be dragged, and a closed one while it is.
pub(crate) fn shows_grab(ui: &Ui, over: bool, held: bool) {
    if held {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if over {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
}
