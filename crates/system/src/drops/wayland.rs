//! Drops on Wayland, through `wl_data_device`.
use super::{Drag, Dropped, MOST, files_in, name_in, utf16};
use crate::wayland::{Reading, connect, read as listen};
use crate::window::{Host, Screen};
use std::collections::HashMap;
use std::io::Read;
use std::os::fd::AsFd;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};
use wayland_backend::client::ObjectId;
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::{
    wl_callback::{self, WlCallback},
    wl_data_device,
    wl_data_device::WlDataDevice,
    wl_data_offer,
    wl_data_offer::WlDataOffer,
    wl_registry, wl_seat,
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

/// How long a drop's source gets to hand its data over.
const READ_WAIT: Duration = Duration::from_secs(10);
/// How often that wait looks at whether Kiln closes, well inside `wayland::STOP_WAIT`.
const READ_TICK: Duration = Duration::from_millis(100);

/// How long egui's clipboard gets to set itself up for a new window. It does so on a thread of its own, in a few
/// milliseconds. Shorter than `wayland::STOP_WAIT`.
const SETTLES: Duration = Duration::from_millis(300);

/// What is known of the drags.
pub struct Reader {
    connection: Connection,
    manager: Option<WlDataDeviceManager>,
    seat: Option<wl_seat::WlSeat>,
    /// What hears the drags.
    device: Option<WlDataDevice>,
    /// The kinds that each open offer has. They come before it is over a window.
    offers: HashMap<ObjectId, Vec<String>>,
    /// The window that something is over now, and what is offered.
    over: Option<(usize, WlDataOffer)>,
    to: Sender<(usize, Drag)>,
    host: Arc<dyn Host>,
    /// Kiln closes: nothing may use the connection any more.
    closes: Arc<AtomicBool>,
}

/// Begins to read the drops. None when Kiln is not on Wayland. Call it (`Reading::call`) when a window opened.
pub fn start(screen: Screen, to: Sender<(usize, Drag)>, host: Arc<dyn Host>) -> Option<Reading<Reader>> {
    let connection = connect(screen)?;
    let display = connection.display();
    let reader = Reader {
        connection: connection.clone(),
        manager: None,
        seat: None,
        device: None,
        offers: HashMap::new(),
        over: None,
        to,
        host,
        closes: Arc::default(),
    };
    listen("drops", connection, reader, move |queue, reader, closes| {
        reader.closes = closes;
        let handle = queue.handle();
        display.get_registry(&handle, ());
        if queue.roundtrip(reader).is_err() {
            return false;
        }
        reader.listen_again(&handle);
        reader.device.is_some()
    })
}

impl Reader {
    /// Passes on what happens over a window, and draws it.
    fn tell(&self, window: usize, drag: Drag) {
        if self.to.send((window, drag)).is_ok() {
            self.host.draw(window);
        }
    }

    /// Makes a new `wl_data_device` in place of the last one.
    fn listen_again(&mut self, handle: &QueueHandle<Self>) {
        let (Some(manager), Some(seat)) = (&self.manager, &self.seat) else { return };
        let old = self.device.replace(manager.get_data_device(seat, handle, ()));
        // The last one hears no more of what is over a window now.
        if let Some((window, offer)) = self.over.take() {
            self.forget(offer);
            self.tell(window, Drag::Gone);
        }
        // Older desktops cannot let go of it.
        if let Some(old) = old.filter(|old| old.version() >= 2) {
            old.release();
        }
    }

    fn forget(&mut self, offer: WlDataOffer) {
        self.offers.remove(&offer.id());
        offer.destroy();
    }
}

/// The offer's data as `kind`, read to its end (the source writes it into a pipe and closes it); `None` past
/// `MOST`.
fn read(conn: &Connection, offer: &WlDataOffer, kind: &str, closes: &AtomicBool) -> Option<Vec<u8>> {
    // The connection is gone soon.
    if closes.load(Ordering::Relaxed) {
        return None;
    }
    let (from, to) = std::io::pipe().ok()?;
    offer.receive(kind.to_string(), to.as_fd());
    drop(to);
    conn.flush().ok()?;
    let mut out = vec![];
    from.take(MOST as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() <= MOST).then_some(out)
}

/// What the drop carries: local files from a file list, else picture bytes, else a link to fetch.
fn take(conn: &Connection, offer: &WlDataOffer, kinds: &[String], closes: &AtomicBool) -> Option<Dropped> {
    let has = |k: &str| kinds.iter().any(|x| x.eq_ignore_ascii_case(k));
    let mut link = None;
    if has("text/uri-list") {
        let text = String::from_utf8_lossy(&read(conn, offer, "text/uri-list", closes)?).into_owned();
        let files = files_in(&text);
        if !files.is_empty() {
            return Some(Dropped::Files(files));
        }
        link = Some(text);
    }
    if let Some(kind) = KINDS.iter().find(|k| k.starts_with("image/") && has(k)) {
        let bytes = read(conn, offer, kind, closes)?;
        return Some(Dropped::Picture { bytes, name: link.as_deref().map(name_in).unwrap_or_default() });
    }
    if let Some(l) = link {
        return Some(Dropped::Text(l));
    }
    if has("text/x-moz-url") {
        let text = utf16(&read(conn, offer, "text/x-moz-url", closes)?);
        return Some(Dropped::Text(text.lines().next().unwrap_or("").to_string()));
    }
    let kind = ["text/html", "text/plain;charset=utf-8", "text/plain"].into_iter().find(|k| has(k))?;
    Some(Dropped::Text(String::from_utf8_lossy(&read(conn, offer, kind, closes)?).into_owned()))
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

/// A window opened. Many desktops tell only the newest `wl_data_device` of a program of a drag, and egui's clipboard makes
/// one for every window. So Kiln makes its own again after it.
impl Dispatch<WlCallback, ()> for Reader {
    fn event(r: &mut Self, _: &WlCallback, _: wl_callback::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        let since = Instant::now();
        while since.elapsed() < SETTLES {
            if r.closes.load(Ordering::Relaxed) {
                return;
            }
            thread::sleep(READ_TICK);
        }
        r.listen_again(qh);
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
                let window = Some(surface.id().as_ptr() as usize).filter(|window| r.host.has(*window));
                match kind.zip(window) {
                    Some((k, window)) => {
                        offer.accept(serial, Some(k.to_string()));
                        if offer.version() >= 3 {
                            offer.set_actions(DndAction::Copy, DndAction::Copy);
                        }
                        r.over = Some((window, offer));
                        r.tell(window, Drag::Over);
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
                    r.tell(window, Drag::Gone);
                }
            }
            E::Drop => {
                let Some((window, o)) = r.over.take() else { return };
                let kinds = r.offers.get(&o.id()).cloned().unwrap_or_default();
                // Read on a helper thread, so a source that never closes its pipe can't freeze drops; the offer is
                // finished and destroyed here, on the queue's thread, and never once Kiln closes.
                let (tx, rx) = channel();
                let (conn, offer, closes) = (r.connection.clone(), o.clone(), r.closes.clone());
                thread::spawn(move || {
                    let _ = tx.send(take(&conn, &offer, &kinds, &closes));
                });
                let start = Instant::now();
                let got = loop {
                    match rx.recv_timeout(READ_TICK) {
                        Ok(g) => break g,
                        Err(RecvTimeoutError::Timeout) if start.elapsed() < READ_WAIT => {
                            if r.closes.load(Ordering::Relaxed) {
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
                r.tell(window, Drag::Gone);
                r.tell(window, got.map_or(Drag::Unreadable, Drag::Dropped));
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
ignore!(WlDataDeviceManager, wl_seat::WlSeat);
