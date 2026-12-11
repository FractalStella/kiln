//! Graphics tablet pens on Wayland. winit 0.30 (under eframe) does not read the tablet protocol, and compositors
//! such as Hyprland send no pointer click for the pen tip, so without this a pen can neither draw nor (on some
//! compositors) move Kiln's cursor. A thread reads `zwp_tablet_v2` on Kiln's own Wayland connection and hands
//! each pen frame to `Shell::raw_input_hook`, which turns it into the same egui events a mouse and a Windows pen
//! give: pointer moves and clicks, and `Touch` events carrying the pressure (read by `modules::pen_force`).

/// One `frame` of a pen's events, in surface coordinates (logical pixels).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PenFrame {
    pub pos: Option<(f32, f32)>,
    /// 0 to 1.
    pub pressure: Option<f32>,
    /// The tip touched (`Some(true)`) or left (`Some(false)`) the tablet.
    pub tip: Option<bool>,
    pub buttons: Vec<(egui::PointerButton, bool)>,
    /// The pen left Kiln's window (or the tablet's range).
    pub gone: bool,
}

/// What the pen did in earlier frames, needed to place clicks and pressure.
#[derive(Clone, Debug, Default)]
pub struct PenState {
    pos: Option<egui::Pos2>,
    force: Option<f32>,
    down: bool,
    /// Stylus buttons held now, released if the pen leaves while holding them.
    held: Vec<egui::PointerButton>,
}

/// egui's touch device id for the pen, so its pressure never mixes with a touch screen's fingers.
const PEN_DEVICE: egui::TouchDeviceId = egui::TouchDeviceId(0x7e4_7ab1e7);

/// The egui events for one pen frame. `zoom` is egui's zoom factor: surface pixels divided by it give points.
pub fn pen_events(st: &mut PenState, f: &PenFrame, zoom: f32, modifiers: egui::Modifiers) -> Vec<egui::Event> {
    let mut out = vec![];
    if let Some(p) = f.pressure {
        st.force = Some(p.clamp(0.0, 1.0));
    }
    if let Some((x, y)) = f.pos {
        st.pos = Some(egui::pos2(x, y) / zoom.max(f32::EPSILON));
    }
    let Some(pos) = st.pos else {
        return out;
    };
    let click = |button, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers };
    let tip_down = f.tip == Some(true) && !st.down;
    if tip_down {
        st.down = true;
    }
    // Pressure only, as a Move touch: egui tracks a touch from its Start, so the pen is never a finger (no long-press
    // context menu, no pinch); `modules::pen_force` takes the force of a Move as is. egui still notes a touch device
    // from then on (drag-to-scroll, as with a Windows pen: broken.md).
    // It comes before the move, as egui-winit orders a Windows pen, so each stroke segment gets its own pressure.
    if st.down && (tip_down || f.pos.is_some() || f.pressure.is_some()) {
        out.push(egui::Event::Touch { device_id: PEN_DEVICE, id: egui::TouchId(0), phase: egui::TouchPhase::Move, pos, force: st.force });
    }
    if f.pos.is_some() {
        out.push(egui::Event::PointerMoved(pos));
    }
    if tip_down {
        out.push(click(egui::PointerButton::Primary, true));
    }
    if f.tip == Some(false) && st.down {
        st.down = false;
        out.push(click(egui::PointerButton::Primary, false));
    }
    for &(b, pressed) in &f.buttons {
        st.held.retain(|&h| h != b);
        if pressed {
            st.held.push(b);
        }
        out.push(click(b, pressed));
    }
    if f.gone {
        if st.down {
            out.push(click(egui::PointerButton::Primary, false));
        }
        out.extend(st.held.iter().map(|&b| click(b, false)));
        out.push(egui::Event::PointerGone);
        *st = PenState::default();
    }
    out
}

/// The stylus button (Linux input code) to the egui button it acts as, as the Linux desktops map them by default:
/// lower button middle click (pans the canvas), upper button right click.
pub fn stylus_button(code: u32) -> Option<egui::PointerButton> {
    const BTN_STYLUS: u32 = 0x14b;
    const BTN_STYLUS2: u32 = 0x14c;
    match code {
        BTN_STYLUS => Some(egui::PointerButton::Middle),
        BTN_STYLUS2 => Some(egui::PointerButton::Secondary),
        _ => None,
    }
}

/// Pen frames from the reader thread; empty when Kiln is not a Wayland window or there is no tablet protocol.
pub struct Tablet {
    frames: std::sync::mpsc::Receiver<PenFrame>,
    state: PenState,
    #[cfg(target_os = "linux")]
    reader: Option<wl::Stop>,
}

impl Drop for Tablet {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(r) = self.reader.take() {
            r.stop();
        }
    }
}

impl Tablet {
    /// Adds this frame's pen events to egui's input.
    pub fn feed(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if raw.viewport_id != egui::ViewportId::ROOT {
            return;
        }
        let zoom = ctx.zoom_factor();
        let newest = raw.events.iter().rev().find_map(|e| if let egui::Event::ModifiersChanged(m) = e { Some(*m) } else { None });
        let modifiers = newest.unwrap_or_else(|| ctx.input(|i| i.modifiers));
        while let Ok(f) = self.frames.try_recv() {
            let evs = pen_events(&mut self.state, &f, zoom, modifiers);
            raw.events.extend(evs);
        }
    }
}

#[cfg(target_os = "linux")]
pub fn start(cc: &eframe::CreationContext<'_>) -> Option<Tablet> {
    wl::start(cc)
}

#[cfg(not(target_os = "linux"))]
pub fn start(_cc: &eframe::CreationContext<'_>) -> Option<Tablet> {
    None
}

#[cfg(target_os = "linux")]
mod wl {
    use super::{PenFrame, Tablet, stylus_button};
    use eframe::wgpu::rwh::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Receiver, Sender};
    use wayland_backend::client::{Backend, ObjectId};
    use wayland_client::protocol::{wl_callback::WlCallback, wl_registry, wl_seat, wl_surface::WlSurface};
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

    /// Pressure arrives as 0..=65535.
    const PRESSURE_MAX: f32 = 65535.0;

    pub struct Reader {
        /// Kiln's main window; pens over other Kiln windows (presenter view, popped-out tabs) are left alone.
        window: ObjectId,
        manager: Option<ZwpTabletManagerV2>,
        seat: Option<wl_seat::WlSeat>,
        /// Inside Kiln's main window since `proximity_in`.
        inside: bool,
        frame: PenFrame,
        out: Sender<PenFrame>,
        ctx: egui::Context,
    }

    pub fn start(cc: &eframe::CreationContext<'_>) -> Option<Tablet> {
        let RawDisplayHandle::Wayland(d) = cc.display_handle().ok()?.as_raw() else {
            return None;
        };
        let RawWindowHandle::Wayland(w) = cc.window_handle().ok()?.as_raw() else {
            return None;
        };
        // Safety (no other way: winit offers no tablet events, and they only reach the connection that owns the
        // window): both pointers come from winit's live window and display. The `Tablet` lives in the app, which
        // eframe drops before winit closes the display, and its Drop stops this thread first. libwayland lets a
        // second event queue read the same connection from another thread.
        let (conn, window) = unsafe {
            let backend = Backend::from_foreign_display(d.display.as_ptr().cast());
            let window = ObjectId::from_ptr(WlSurface::interface(), w.surface.as_ptr().cast()).ok()?;
            (Connection::from_backend(backend), window)
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let (alive, ended) = std::sync::mpsc::channel::<()>();
        let stop = Arc::new(AtomicBool::new(false));
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        let mut r =
            Reader { window, manager: None, seat: None, inside: false, frame: PenFrame::default(), out: tx, ctx: cc.egui_ctx.clone() };
        let quit = stop.clone();
        let waker = conn.clone();
        std::thread::Builder::new()
            .name("tablet".into())
            .spawn(move || {
                let _alive = alive;
                let qh = queue.handle();
                conn.display().get_registry(&qh, ());
                if queue.roundtrip(&mut r).is_err() {
                    return;
                }
                let (Some(m), Some(s)) = (&r.manager, &r.seat) else {
                    return;
                };
                m.get_tablet_seat(s, &qh, ());
                while !quit.load(Ordering::Relaxed) && queue.blocking_dispatch(&mut r).is_ok() {}
            })
            .ok()?;
        let reader = Stop { conn: waker, qh, stop, ended };
        Some(Tablet { frames: rx, state: Default::default(), reader: Some(reader) })
    }

    /// Stops the reader thread: sets the flag, then wakes it with a server round trip (`sync`).
    pub struct Stop {
        conn: Connection,
        qh: QueueHandle<Reader>,
        stop: Arc<AtomicBool>,
        ended: Receiver<()>,
    }

    /// How long quitting waits for the reader thread; the compositor answers a `sync` at once.
    const STOP_WAIT: std::time::Duration = std::time::Duration::from_millis(500);

    impl Stop {
        pub fn stop(self) {
            self.stop.store(true, Ordering::Relaxed);
            self.conn.display().sync(&self.qh, ());
            let _ = self.conn.flush();
            // On a timeout (compositor not answering) quitting goes on; the thread may then read a closed display.
            let _ = self.ended.recv_timeout(STOP_WAIT);
        }
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for Reader {
        fn event(r: &mut Self, reg: &wl_registry::WlRegistry, e: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
            if let wl_registry::Event::Global { name, interface, .. } = e {
                if interface == ZwpTabletManagerV2::interface().name && r.manager.is_none() {
                    r.manager = Some(reg.bind(name, 1, qh, ()));
                } else if interface == wl_seat::WlSeat::interface().name && r.seat.is_none() {
                    r.seat = Some(reg.bind(name, 1, qh, ()));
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
        fn event(r: &mut Self, _: &ZwpTabletToolV2, e: zwp_tablet_tool_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
            use zwp_tablet_tool_v2::Event as E;
            match e {
                E::ProximityIn { surface, .. } => r.inside = surface.id() == r.window,
                E::ProximityOut => {
                    if r.inside {
                        r.frame.gone = true;
                    }
                    r.inside = false;
                }
                E::Motion { x, y } => r.frame.pos = Some((x as f32, y as f32)),
                E::Pressure { pressure } => r.frame.pressure = Some(pressure as f32 / PRESSURE_MAX),
                E::Down { .. } => r.frame.tip = Some(true),
                E::Up => r.frame.tip = Some(false),
                E::Button { button, state, .. } => {
                    if let Some(b) = stylus_button(button) {
                        r.frame.buttons.push((b, state == WEnum::Value(ButtonState::Pressed)));
                    }
                }
                E::Frame { .. } => {
                    let f = std::mem::take(&mut r.frame);
                    if (r.inside || f.gone) && r.out.send(f).is_ok() {
                        r.ctx.request_repaint_of(egui::ViewportId::ROOT);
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

    /// Objects whose events Kiln does not use (the pad's buttons and rings are not mapped yet).
    macro_rules! ignore {
        ($($t:ty),*) => {$(
            impl Dispatch<$t, ()> for Reader {
                fn event(_: &mut Self, _: &$t, _: <$t as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
            }
        )*};
    }
    ignore!(WlCallback, ZwpTabletManagerV2, wl_seat::WlSeat, ZwpTabletV2, ZwpTabletPadRingV2, ZwpTabletPadStripV2, ZwpTabletPadDialV2);
}

#[cfg(test)]
#[path = "../../tests/unit/platform/tablet/tests.rs"]
mod tests;
