//! Drops on Kiln's Wayland windows, through the core `wl_data_device` that winit 0.30 never binds.

use super::{Got, Msg, Sent};
use std::collections::HashMap;
use std::io::Read;
use std::os::fd::AsFd;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use wayland_backend::client::ObjectId;
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::{
    wl_callback::WlCallback, wl_data_device, wl_data_device::WlDataDevice, wl_data_offer, wl_data_offer::WlDataOffer, wl_registry, wl_seat,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};

/// The kinds Kiln takes, best first: a file list (or a browser's link), picture bytes, then links in other wrappings.
const KINDS: [&str; 10] = [
    "text/uri-list",
    "image/png",
    "image/jpeg",
    "image/webp",
    "image/gif",
    "image/bmp",
    "text/x-moz-url",
    "text/html",
    "text/plain;charset=utf-8",
    "text/plain",
];

/// The most a drop may carry; more is refused rather than cut off.
const MAX_BYTES: u64 = 64 << 20;
/// How long a drop's source gets to hand its data over.
const READ_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
/// How often that wait looks at the stop flag, well inside `wayland::STOP_WAIT`.
const READ_TICK: std::time::Duration = std::time::Duration::from_millis(100);

pub struct Reader {
    conn: Connection,
    manager: Option<WlDataDeviceManager>,
    seat: Option<wl_seat::WlSeat>,
    /// Kinds each live offer carries, as announced before `enter`.
    offers: HashMap<ObjectId, Vec<String>>,
    /// The window something is dragged over now, and what is offered there.
    over: Option<(egui::ViewportId, WlDataOffer)>,
    out: Sender<Sent>,
    ctx: egui::Context,
    /// Set when Kiln quits: a drop still being read is then dropped without touching the closing display.
    quit: Arc<AtomicBool>,
}

pub fn start(cc: &eframe::CreationContext<'_>, out: Sender<Sent>) -> Option<crate::platform::wayland::Stop<Reader>> {
    let conn = crate::platform::wayland::connect(cc)?;
    let queue = conn.new_event_queue();
    let display = conn.display();
    let r = Reader {
        conn: conn.clone(),
        manager: None,
        seat: None,
        offers: HashMap::new(),
        over: None,
        out,
        ctx: cc.egui_ctx.clone(),
        quit: Arc::default(),
    };
    crate::platform::wayland::spawn("drops", conn, queue, r, move |queue, r, quit| {
        r.quit = quit;
        let qh = queue.handle();
        display.get_registry(&qh, ());
        if queue.roundtrip(r).is_err() {
            return false;
        }
        let (Some(m), Some(s)) = (&r.manager, &r.seat) else {
            return false;
        };
        m.get_data_device(s, &qh, ());
        true
    })
}

impl Reader {
    fn send(&self, window: egui::ViewportId, m: Msg) {
        if self.out.send((window, m)).is_ok() {
            self.ctx.request_repaint_of(window);
        }
    }

    fn forget(&mut self, offer: WlDataOffer) {
        self.offers.remove(&offer.id());
        offer.destroy();
    }
}

/// The offer's data as `kind`, read to its end (the source writes it into a pipe and closes it); `None` past
/// `MAX_BYTES`.
fn read(conn: &Connection, offer: &WlDataOffer, kind: &str) -> Option<Vec<u8>> {
    let (from, to) = std::io::pipe().ok()?;
    offer.receive(kind.to_string(), to.as_fd());
    drop(to);
    conn.flush().ok()?;
    let mut out = vec![];
    from.take(MAX_BYTES + 1).read_to_end(&mut out).ok()?;
    (out.len() as u64 <= MAX_BYTES).then_some(out)
}

/// What the drop carries: local files from a file list, else picture bytes, else a link to fetch.
fn take(conn: &Connection, offer: &WlDataOffer, kinds: &[String]) -> Option<Got> {
    let has = |k: &str| kinds.iter().any(|x| x.eq_ignore_ascii_case(k));
    let mut link = None;
    if has("text/uri-list") {
        let text = String::from_utf8_lossy(&read(conn, offer, "text/uri-list")?).into_owned();
        let files = super::uri_files(&text);
        if !files.is_empty() {
            return Some(Got::Files(files));
        }
        link = Some(text);
    }
    if let Some(kind) = KINDS.iter().find(|k| k.starts_with("image/") && has(k)) {
        let bytes = read(conn, offer, kind)?;
        let name = link.as_deref().map(|l| l.lines().next().unwrap_or("").to_string()).unwrap_or_default();
        let name = name.rsplit('/').next().unwrap_or("").split(['?', '#']).next().unwrap_or("").to_string();
        return Some(Got::Data { bytes, name });
    }
    if let Some(l) = link {
        return Some(Got::Text(l));
    }
    if has("text/x-moz-url") {
        let text = super::utf16(&read(conn, offer, "text/x-moz-url")?);
        return Some(Got::Text(text.lines().next().unwrap_or("").to_string()));
    }
    let kind = ["text/html", "text/plain;charset=utf-8", "text/plain"].into_iter().find(|k| has(k))?;
    Some(Got::Text(String::from_utf8_lossy(&read(conn, offer, kind)?).into_owned()))
}

impl Dispatch<wl_registry::WlRegistry, ()> for Reader {
    fn event(r: &mut Self, reg: &wl_registry::WlRegistry, e: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = e {
            if interface == WlDataDeviceManager::interface().name && r.manager.is_none() {
                r.manager = Some(reg.bind(name, version.min(3), qh, ()));
            } else if interface == wl_seat::WlSeat::interface().name && r.seat.is_none() {
                r.seat = Some(reg.bind(name, 1, qh, ()));
            }
        }
    }
}

impl Dispatch<WlDataDevice, ()> for Reader {
    fn event(r: &mut Self, _: &WlDataDevice, e: wl_data_device::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        use wl_data_device::Event as E;
        match e {
            E::DataOffer { id } => {
                r.offers.insert(id.id(), vec![]);
            }
            E::Enter { serial, surface, id, .. } => {
                let Some(offer) = id else { return };
                let kinds = r.offers.get(&offer.id()).cloned().unwrap_or_default();
                let kind = KINDS.iter().find(|k| kinds.iter().any(|x| x.eq_ignore_ascii_case(k)));
                let window = eframe::window_surfaces::viewport_of(surface.id().as_ptr() as usize);
                match kind.zip(window) {
                    Some((k, window)) => {
                        offer.accept(serial, Some(k.to_string()));
                        if offer.version() >= 3 {
                            offer.set_actions(DndAction::Copy, DndAction::Copy);
                        }
                        r.over = Some((window, offer));
                        r.send(window, Msg::Hover(true));
                    }
                    None => {
                        offer.accept(serial, None);
                        r.forget(offer);
                    }
                }
            }
            E::Leave => {
                if let Some((window, o)) = r.over.take() {
                    r.forget(o);
                    r.send(window, Msg::Hover(false));
                }
            }
            E::Drop => {
                let Some((window, o)) = r.over.take() else { return };
                let kinds = r.offers.get(&o.id()).cloned().unwrap_or_default();
                // Read on a helper thread, so a source that never closes its pipe can't freeze drops; the offer is
                // finished and destroyed here, on the queue's thread, and never once Kiln is quitting.
                let (tx, rx) = std::sync::mpsc::channel();
                let (conn, offer) = (r.conn.clone(), o.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(take(&conn, &offer, &kinds));
                });
                let start = std::time::Instant::now();
                let got = loop {
                    match rx.recv_timeout(READ_TICK) {
                        Ok(g) => break g,
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) if start.elapsed() < READ_WAIT => {
                            if r.quit.load(Ordering::Relaxed) {
                                return;
                            }
                        }
                        Err(_) => break None,
                    }
                };
                if o.version() >= 3 {
                    o.finish();
                }
                r.forget(o);
                r.send(window, Msg::Hover(false));
                let failed = "Kiln could not read what was dropped (too big, or the program it came from stopped answering)";
                r.send(window, got.map_or_else(|| Msg::Failed(failed.into()), Msg::Got));
            }
            // The clipboard's offers: Kiln's clipboard reads them elsewhere.
            E::Selection { id: Some(o) } => r.forget(o),
            _ => {}
        }
    }
    event_created_child!(Reader, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ()),
    ]);
}

impl Dispatch<WlDataOffer, ()> for Reader {
    fn event(r: &mut Self, offer: &WlDataOffer, e: wl_data_offer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_data_offer::Event::Offer { mime_type } = e
            && let Some(kinds) = r.offers.get_mut(&offer.id())
        {
            kinds.push(mime_type);
        }
    }
}

/// Objects whose events drops do not use.
macro_rules! ignore {
    ($($t:ty),*) => {$(
        impl Dispatch<$t, ()> for Reader {
            fn event(_: &mut Self, _: &$t, _: <$t as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
ignore!(WlCallback, WlDataDeviceManager, wl_seat::WlSeat);
