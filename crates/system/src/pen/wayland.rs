//! Pens on Wayland, through the protocol `zwp_tablet_v2`.
use super::{Button, PenFrame, Said, say};
use crate::wayland::{Reading, connect, read};
use crate::window::{Host, Screen};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use wayland_backend::client::ObjectId;
use wayland_client::protocol::{wl_callback::WlCallback, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, event_created_child};
use wayland_protocols::wp::tablet::zv2::client::{
    zwp_tablet_manager_v2::ZwpTabletManagerV2,
    zwp_tablet_pad_dial_v2::ZwpTabletPadDialV2,
    zwp_tablet_pad_group_v2::{self, ZwpTabletPadGroupV2},
    zwp_tablet_pad_ring_v2::ZwpTabletPadRingV2,
    zwp_tablet_pad_strip_v2::ZwpTabletPadStripV2,
    zwp_tablet_pad_v2::{self, ZwpTabletPadV2},
    zwp_tablet_seat_v2::{self, ZwpTabletSeatV2},
    zwp_tablet_tool_v2::{self, ButtonState, ZwpTabletToolV2},
    zwp_tablet_v2::ZwpTabletV2,
};

/// The pressure goes from 0 to this, and the wheel from minus this to this.
const MOST: f32 = 65535.0;
/// The numbers that Linux has for the buttons on a pen.
const LOWER: u32 = 0x14b;
const UPPER: u32 = 0x14c;

/// What is known of the tablets.
pub struct Reader {
    manager: Option<ZwpTabletManagerV2>,
    seats: Vec<wl_seat::WlSeat>,
    /// For each end of a pen: whether it is over one of Kiln's windows, and what it said since the last frame.
    ends: HashMap<ObjectId, (bool, PenFrame)>,
    to: Sender<PenFrame>,
    host: Arc<dyn Host>,
}

/// Begins to read the pens. None when Kiln is not on Wayland.
pub fn start(screen: Screen, to: Sender<PenFrame>, host: Arc<dyn Host>) -> Option<Reading<Reader>> {
    let connection = connect(screen)?;
    let reader = Reader { manager: None, seats: vec![], ends: HashMap::new(), to, host };
    let display = connection.display();
    read("pens", connection, reader, move |queue, reader, _| {
        let handle = queue.handle();
        display.get_registry(&handle, ());
        // Not every desktop knows tablets.
        let Some(manager) = queue.roundtrip(reader).ok().and(reader.manager.as_ref()) else { return false };
        for seat in &reader.seats {
            manager.get_tablet_seat(seat, &handle, ());
        }
        !reader.seats.is_empty()
    })
}

impl Reader {
    /// Passes on what the end of a pen said, and draws its window.
    fn pass(&self, frame: PenFrame) {
        let window = frame.window;
        if self.to.send(frame).is_ok() {
            self.host.draw(window);
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for Reader {
    fn event(r: &mut Self, reg: &wl_registry::WlRegistry, e: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, .. } = e {
            if interface == ZwpTabletManagerV2::interface().name && r.manager.is_none() {
                r.manager = Some(reg.bind(name, 1, qh, ()));
            } else if interface == wl_seat::WlSeat::interface().name {
                r.seats.push(reg.bind(name, 1, qh, ()));
            }
        }
    }
}

impl Dispatch<ZwpTabletSeatV2, ()> for Reader {
    fn event(_: &mut Self, _: &ZwpTabletSeatV2, _: zwp_tablet_seat_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    event_created_child!(Reader, ZwpTabletSeatV2, [
        zwp_tablet_seat_v2::EVT_TABLET_ADDED_OPCODE => (ZwpTabletV2, ()),
        zwp_tablet_seat_v2::EVT_TOOL_ADDED_OPCODE => (ZwpTabletToolV2, ()),
        zwp_tablet_seat_v2::EVT_PAD_ADDED_OPCODE => (ZwpTabletPadV2, ()),
    ]);
}

impl Dispatch<ZwpTabletToolV2, ()> for Reader {
    fn event(r: &mut Self, tool: &ZwpTabletToolV2, e: zwp_tablet_tool_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        use zwp_tablet_tool_v2::Event as E;
        let id = tool.id();
        let number = id.protocol_id();
        if matches!(e, E::Removed) {
            if let Some((true, frame)) = r.ends.remove(&id) {
                r.pass(PenFrame { gone: true, ..frame });
            }
            return;
        }
        let (is_over, frame) = r.ends.entry(id).or_default();
        frame.end = number;
        match e {
            E::ProximityIn { surface, .. } => {
                frame.window = surface.id().as_ptr() as usize;
                *is_over = r.host.has(frame.window);
            }
            E::ProximityOut if *is_over => {
                frame.gone = true;
                say(|said| *said = Said::default());
            }
            E::Motion { x, y } => frame.at = Some((x as f32, y as f32)),
            E::Pressure { pressure } => frame.pressure = Some(pressure as f32 / MOST),
            E::Tilt { tilt_x, tilt_y } if *is_over => say(|said| said.tilt = Some((tilt_x as f32, tilt_y as f32))),
            E::Rotation { degrees } if *is_over => say(|said| said.barrel.turn = Some((degrees as f32).rem_euclid(360.0) / 360.0)),
            E::Slider { position } if *is_over => {
                say(|said| said.barrel.wheel = Some(((position as f32 + MOST) / (2.0 * MOST)).clamp(0.0, 1.0)));
            }
            E::Down { .. } => frame.touches = Some(true),
            E::Up => frame.touches = Some(false),
            E::Button { button, state, .. } => {
                let button = match button {
                    LOWER => Button::Lower,
                    UPPER => Button::Upper,
                    _ => return,
                };
                frame.buttons.push((button, state == WEnum::Value(ButtonState::Pressed)));
            }
            E::Frame { .. } => {
                let next = PenFrame { window: frame.window, ..PenFrame::default() };
                let whole = std::mem::replace(frame, next);
                let was_over = *is_over;
                *is_over &= !whole.gone;
                if was_over {
                    r.pass(whole);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwpTabletPadV2, ()> for Reader {
    fn event(_: &mut Self, _: &ZwpTabletPadV2, _: zwp_tablet_pad_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    event_created_child!(Reader, ZwpTabletPadV2, [
        zwp_tablet_pad_v2::EVT_GROUP_OPCODE => (ZwpTabletPadGroupV2, ()),
    ]);
}

impl Dispatch<ZwpTabletPadGroupV2, ()> for Reader {
    fn event(_: &mut Self, _: &ZwpTabletPadGroupV2, _: zwp_tablet_pad_group_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    event_created_child!(Reader, ZwpTabletPadGroupV2, [
        zwp_tablet_pad_group_v2::EVT_RING_OPCODE => (ZwpTabletPadRingV2, ()),
        zwp_tablet_pad_group_v2::EVT_STRIP_OPCODE => (ZwpTabletPadStripV2, ()),
        zwp_tablet_pad_group_v2::EVT_DIAL_OPCODE => (ZwpTabletPadDialV2, ()),
    ]);
}

/// What Kiln does not use: the buttons and rings of the tablet itself do nothing yet.
macro_rules! ignore {
    ($($t:ty),*) => {$(
        impl Dispatch<$t, ()> for Reader {
            fn event(_: &mut Self, _: &$t, _: <$t as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
ignore!(WlCallback, ZwpTabletManagerV2, wl_seat::WlSeat, ZwpTabletV2, ZwpTabletPadRingV2, ZwpTabletPadStripV2, ZwpTabletPadDialV2);
