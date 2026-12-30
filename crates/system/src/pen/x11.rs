//! How a pen leans on X11, through XInput 2. Its place and its pressure reach the interface by themselves.
use super::{Said, say};
use std::collections::HashMap;
use std::error::Error;
use std::sync::Arc;
use std::thread;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{ConnectionExt as _, DeviceClassData, EventMask, Fp3232, RawMotionEvent, XIEventMask};
use x11rb::protocol::xproto::{Atom, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;

/// The number that means every pointer on the screen, whatever moves it.
const POINTERS: u16 = 1;
/// How far most pens lean, in degrees.
const REACH: f64 = 64.0;

/// Something that a pen measures: its number, and the least and the most it says.
type Axis = (u16, f64, f64);
/// Those of one tablet: the lean to the right and towards the user, the wheel, and the turn.
type Axes = [Option<Axis>; 4];

/// Listens on a connection of its own, on a thread that ends with Kiln.
pub struct Reader {
    connection: Arc<RustConnection>,
}

impl Reader {
    /// Begins to read. None without X11, or with one that is too old.
    pub fn start() -> Option<Reader> {
        let (connection, screen) = x11rb::connect(None).ok()?;
        let connection = Arc::new(connection);
        let names = prepare(&connection, screen).ok()?;
        let reads = connection.clone();
        // It ends when the connection breaks.
        thread::Builder::new().name("pens".into()).spawn(move || read(&reads, names)).ok()?;
        Some(Reader { connection })
    }

    /// Hears when the pen comes over this window and leaves it.
    pub fn watch(&self, window: usize) {
        let Ok(window) = u32::try_from(window) else { return };
        let over = EventMask { deviceid: POINTERS, mask: vec![XIEventMask::ENTER | XIEventMask::LEAVE] };
        // A window that closed meanwhile gives an answer that `read` passes over.
        let _ = self.connection.xinput_xi_select_events(window, &[over]).map(|asked| asked.ignore_error());
        let _ = self.connection.flush();
    }
}

/// Asks for the moves of all pointers, and gives the names of what a pen measures.
fn prepare(connection: &RustConnection, screen: usize) -> Result<[Atom; 4], Box<dyn Error>> {
    connection.xinput_xi_query_version(2, 2)?.reply()?;
    let name = |name: &str| -> Result<Atom, Box<dyn Error>> { Ok(connection.intern_atom(false, name.as_bytes())?.reply()?.atom) };
    let names = [name("Abs Tilt X")?, name("Abs Tilt Y")?, name("Abs Wheel")?, name("Abs Rz")?];
    // The raw moves on the whole screen: while the pen touches, the interface holds the pointer, and only these still come.
    let screen = connection.setup().roots.get(screen).ok_or("no screen")?.root;
    let moves = EventMask { deviceid: POINTERS, mask: vec![XIEventMask::RAW_MOTION | XIEventMask::DEVICE_CHANGED] };
    connection.xinput_xi_select_events(screen, &[moves])?.check()?;
    Ok(names)
}

/// Reads until the connection breaks.
fn read(connection: &RustConnection, names: [Atom; 4]) {
    let mut tablets: HashMap<u16, Axes> = HashMap::new();
    let mut is_over = false;
    while let Ok(event) = connection.wait_for_event() {
        match event {
            Event::XinputRawMotion(moved) if is_over => {
                let axes = tablets.entry(moved.sourceid).or_insert_with(|| axes_of(connection, moved.sourceid, names).unwrap_or_default());
                let values = values_of(&moved, axes);
                say(|said| hear(said, axes, values));
            }
            Event::XinputEnter(_) => is_over = true,
            Event::XinputLeave(_) => {
                is_over = false;
                say(|said| *said = Said::default());
            }
            // Another pen, or the other end of it.
            Event::XinputDeviceChanged(changed) => {
                tablets.remove(&changed.sourceid);
            }
            _ => {}
        }
    }
}

/// What this device measures.
fn axes_of(connection: &RustConnection, device: u16, names: [Atom; 4]) -> Option<Axes> {
    let answer = connection.xinput_xi_query_device(device).ok()?.reply().ok()?;
    let mut axes = Axes::default();
    for class in answer.infos.iter().flat_map(|info| &info.classes) {
        if let DeviceClassData::Valuator(axis) = &class.data
            && let Some(at) = names.iter().position(|name| *name == axis.label)
        {
            axes[at] = Some((axis.number, number(axis.min), number(axis.max)));
        }
    }
    Some(axes)
}

/// What a move says about each axis. It has only those that changed: a bit for each, and the values in the same order.
fn values_of(moved: &RawMotionEvent, axes: &Axes) -> [Option<f64>; 4] {
    let mut values = [None; 4];
    let is_in = |axis: &u16| moved.valuator_mask[usize::from(axis / 32)] & (1 << (axis % 32)) != 0;
    let all = u16::try_from(moved.valuator_mask.len() * 32).unwrap_or(u16::MAX);
    for (axis, value) in (0..all).filter(is_in).zip(&moved.axisvalues) {
        if let Some(at) = axes.iter().position(|known| known.is_some_and(|(number, ..)| number == axis)) {
            values[at] = Some(number(*value));
        }
    }
    values
}

/// Keeps what a move says. What it leaves out stays as it was.
fn hear(said: &mut Said, axes: &Axes, values: [Option<f64>; 4]) {
    let read =
        |at: usize, turn: fn(f64, f64, f64) -> f32| axes[at].zip(values[at]).map(|((_, least, most), value)| turn(value, least, most));
    if axes[0].is_none() || axes[1].is_none() {
        said.tilt = None;
    } else {
        let (x, y) = (read(0, degrees), read(1, degrees));
        if x.is_some() || y.is_some() {
            let last = said.tilt.unwrap_or_default();
            said.tilt = Some((x.unwrap_or(last.0), y.unwrap_or(last.1)));
        }
    }
    said.barrel.wheel = read(2, part).or(said.barrel.wheel);
    said.barrel.turn = read(3, part).or(said.barrel.turn);
}

/// A lean in degrees. Most drivers say degrees; one that goes past 90 says something else, up to the reach of the pen.
fn degrees(value: f64, least: f64, most: f64) -> f32 {
    let furthest = least.abs().max(most.abs());
    let degrees = if furthest <= 90.0 { value } else { value / furthest * REACH };
    degrees.clamp(-90.0, 90.0) as f32
}

/// How far a value is between the least and the most, from 0 to 1.
fn part(value: f64, least: f64, most: f64) -> f32 {
    if most > least { ((value - least) / (most - least)).clamp(0.0, 1.0) as f32 } else { 0.0 }
}

/// A number as X11 sends it.
fn number(value: Fp3232) -> f64 {
    f64::from(value.integral) + f64::from(value.frac) / 4_294_967_296.0
}
