//! Drops on Kiln's main Wayland window, through the core `wl_data_device` that winit 0.30 never binds.

use super::{Got, Msg};
use std::collections::HashMap;
use std::io::Read;
use std::os::fd::AsFd;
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

/// The most a drop may carry.
const MAX_BYTES: u64 = 64 << 20;

pub struct Reader {
    window: ObjectId,
    conn: Connection,
    manager: Option<WlDataDeviceManager>,
    seat: Option<wl_seat::WlSeat>,
    /// Kinds each live offer carries, as announced before `enter`.
    offers: HashMap<ObjectId, Vec<String>>,
    /// The offer over Kiln's window now.
    over: Option<WlDataOffer>,
    out: Sender<Msg>,
    ctx: egui::Context,
}

pub fn start(cc: &eframe::CreationContext<'_>, out: Sender<Msg>) -> Option<crate::platform::wayland::Stop<Reader>> {
    let (conn, window) = crate::platform::wayland::connect(cc)?;
    let queue = conn.new_event_queue();
    let display = conn.display();
    let r =
        Reader { window, conn: conn.clone(), manager: None, seat: None, offers: HashMap::new(), over: None, out, ctx: cc.egui_ctx.clone() };
    crate::platform::wayland::spawn("drops", conn, queue, r, move |queue, r| {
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
    fn send(&self, m: Msg) {
        if self.out.send(m).is_ok() {
            self.ctx.request_repaint_of(egui::ViewportId::ROOT);
        }
    }

    /// The offer's data as `kind`, read to its end (the source writes it into a pipe and closes it).
    fn read(&self, offer: &WlDataOffer, kind: &str) -> Option<Vec<u8>> {
        let (mut from, to) = std::io::pipe().ok()?;
        offer.receive(kind.to_string(), to.as_fd());
        drop(to);
        self.conn.flush().ok()?;
        let mut out = vec![];
        (&mut from).take(MAX_BYTES).read_to_end(&mut out).ok()?;
        Some(out)
    }

    /// What the drop carries: local files from a file list, else picture bytes, else a link to fetch.
    fn take(&self, offer: &WlDataOffer, kinds: &[String]) -> Option<Got> {
        let has = |k: &str| kinds.iter().any(|x| x.eq_ignore_ascii_case(k));
        let mut link = None;
        if has("text/uri-list") {
            let text = String::from_utf8_lossy(&self.read(offer, "text/uri-list")?).into_owned();
            let files = super::uri_files(&text);
            if !files.is_empty() {
                return Some(Got::Files(files));
            }
            link = Some(text);
        }
        if let Some(kind) = KINDS.iter().find(|k| k.starts_with("image/") && has(k)) {
            let bytes = self.read(offer, kind)?;
            let name = link.as_deref().map(|l| l.lines().next().unwrap_or("").to_string()).unwrap_or_default();
            let name = name.rsplit('/').next().unwrap_or("").split(['?', '#']).next().unwrap_or("").to_string();
            return Some(Got::Data { bytes, name });
        }
        if let Some(l) = link {
            return Some(Got::Text(l));
        }
        if has("text/x-moz-url") {
            let text = super::utf16(&self.read(offer, "text/x-moz-url")?);
            return Some(Got::Text(text.lines().next().unwrap_or("").to_string()));
        }
        let kind = ["text/html", "text/plain;charset=utf-8", "text/plain"].into_iter().find(|k| has(k))?;
        Some(Got::Text(String::from_utf8_lossy(&self.read(offer, kind)?).into_owned()))
    }

    fn forget(&mut self, offer: WlDataOffer) {
        self.offers.remove(&offer.id());
        offer.destroy();
    }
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
                match kind.filter(|_| surface.id() == r.window) {
                    Some(k) => {
                        offer.accept(serial, Some(k.to_string()));
                        if offer.version() >= 3 {
                            offer.set_actions(DndAction::Copy, DndAction::Copy);
                        }
                        r.over = Some(offer);
                        r.send(Msg::Hover(true));
                    }
                    None => {
                        offer.accept(serial, None);
                        r.forget(offer);
                    }
                }
            }
            E::Leave => {
                if let Some(o) = r.over.take() {
                    r.forget(o);
                    r.send(Msg::Hover(false));
                }
            }
            E::Drop => {
                let Some(o) = r.over.take() else { return };
                let kinds = r.offers.get(&o.id()).cloned().unwrap_or_default();
                let got = r.take(&o, &kinds);
                if o.version() >= 3 {
                    o.finish();
                }
                r.forget(o);
                r.send(Msg::Hover(false));
                match got {
                    Some(g) => r.send(Msg::Got(g)),
                    None => r.send(Msg::Failed("Kiln could not read what was dropped".into())),
                }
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
