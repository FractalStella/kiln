//! Graphics tablet pens on Wayland. winit 0.30 (under eframe) does not read the tablet protocol, and compositors
//! such as Hyprland send no pointer click for the pen tip, so without this a pen can neither draw nor (on some
//! compositors) move Kiln's cursor. A thread reads `zwp_tablet_v2` on Kiln's own Wayland connection and hands
//! each pen frame to `app::shell::window_input`, which turns it into the same egui events a mouse and a Windows pen
//! give: pointer moves and clicks, and `Touch` events carrying the pressure (read by `modules::pen_force`).
//!
//! Pen tilt (QA-0145) has no egui event at all, on any platform, so it is kept here as the pen's latest lean
//! (`tilt`): the Wayland reader sets it, and on Windows Kiln's window reads it from each pen message (`watch`).
//! On X11, a thread on Kiln's own X connection reads the tilt valuators of XInput 2 raw motion while the pen is
//! over Kiln's window (`x11`).
//! It is the newest reading, not one per stroke point: a pen's lean changes slowly next to how often Paint draws.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// The pen's lean, packed: tilt X and Y in degrees as two f32 halves; `NO_TILT` when no pen reports one.
static TILT: AtomicU64 = AtomicU64::new(NO_TILT);
const NO_TILT: u64 = u64::MAX;

/// How the pen leans, as the stroke engine reads it (`gfx::brush::engine::Pt`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lean {
    /// 0 upright to 1 lying flat on the tablet.
    pub tilt: f32,
    /// Which way the pen leans, in radians on screen (0 towards the right, clockwise as y grows downwards).
    pub az: f32,
}

/// The lean from the tilt angles the platforms report: X towards the right and Y towards the user, in degrees
/// from upright (-90 to 90). Upright has no direction, so its `az` is 0.
pub fn lean(x_deg: f32, y_deg: f32) -> Lean {
    let (tx, ty) = (x_deg.clamp(-89.9, 89.9).to_radians().tan(), y_deg.clamp(-89.9, 89.9).to_radians().tan());
    let slope = tx.hypot(ty);
    let az = if slope < 1e-4 { 0.0 } else { ty.atan2(tx) };
    Lean { tilt: (slope.atan() / std::f32::consts::FRAC_PI_2).clamp(0.0, 1.0), az }
}

/// A pen reported its tilt, in degrees.
pub fn set_tilt(x_deg: f32, y_deg: f32) {
    TILT.store(((x_deg.to_bits() as u64) << 32) | y_deg.to_bits() as u64, Ordering::Relaxed);
}

/// The pen left, or reports no tilt.
pub fn clear_tilt() {
    TILT.store(NO_TILT, Ordering::Relaxed);
}

/// The pen's latest lean; None for a mouse, or a pen that reports no tilt.
pub fn tilt() -> Option<Lean> {
    let v = TILT.load(Ordering::Relaxed);
    (v != NO_TILT).then(|| lean(f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32)))
}

/// The pen's barrel rotation in degrees and its tangential pressure (the airbrush wheel or slider, 0 to 1), as f32
/// bits; `NO_READING` (a NaN) when the pen reports none.
static ROTATION: AtomicU32 = AtomicU32::new(NO_READING);
static TANGENTIAL: AtomicU32 = AtomicU32::new(NO_READING);
const NO_READING: u32 = 0x7fc0_0000;

/// What the pen reports besides its lean, as the stroke engine reads it (`gfx::brush::engine::Pt`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Barrel {
    /// A turn of the pen about its own axis, 0 to 1; None when the pen reports none.
    pub rot: Option<f32>,
    /// The airbrush wheel or slider, 0 to 1; None when the pen has none.
    pub tang: Option<f32>,
}

/// A pen reported the turn of its barrel, in degrees.
pub fn set_rotation(deg: f32) {
    ROTATION.store(deg.to_bits(), Ordering::Relaxed);
}

/// A pen reported its wheel or slider, 0 to 1.
pub fn set_tangential(v: f32) {
    TANGENTIAL.store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

/// The pen left, or reports neither.
pub fn clear_barrel() {
    ROTATION.store(NO_READING, Ordering::Relaxed);
    TANGENTIAL.store(NO_READING, Ordering::Relaxed);
}

/// The pen's latest rotation and wheel.
pub fn barrel() -> Barrel {
    let read = |a: &AtomicU32| Some(f32::from_bits(a.load(Ordering::Relaxed))).filter(|v| !v.is_nan());
    Barrel { rot: read(&ROTATION).map(|d| d.rem_euclid(360.0) / 360.0), tang: read(&TANGENTIAL) }
}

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
    /// Which tool (a pen's tip or its eraser end, one per tablet) sent it: each keeps its own state.
    pub tool: u32,
    /// The Kiln window the pen is over (the main window unless it was popped out).
    pub viewport: egui::ViewportId,
    /// When it came in, for the developer overlay.
    pub at: Option<std::time::Instant>,
}

/// The pen points fed to Kiln's windows since the overlay last asked, and the oldest one's wait in milliseconds.
static FED: std::sync::Mutex<(u32, f32)> = std::sync::Mutex::new((0, 0.0));
pub fn take_fed() -> (u32, f32) {
    std::mem::take(&mut *FED.lock().unwrap_or_else(|e| e.into_inner()))
}
/// Whether Kiln reads the pen's points itself, so `take_fed` counts them: only on Wayland.
pub fn counts_points() -> bool {
    COUNTS.load(Ordering::Relaxed)
}
static COUNTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn note_fed(frames: &[PenFrame]) {
    let wait = |f: &PenFrame| f.at.map_or(0.0, |t| t.elapsed().as_secs_f32() * 1000.0);
    let mut fed = FED.lock().unwrap_or_else(|e| e.into_inner());
    *fed = (fed.0 + frames.len() as u32, frames.iter().map(wait).fold(fed.1, f32::max));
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

/// One pen touch of the current pass: what a `Touch` event carried before `absorb` took it away from egui.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PenTouch {
    pub phase: egui::TouchPhase,
    pub force: Option<f32>,
    pub pos: egui::Pos2,
    /// How many of the pass's other events came before it, so `merged` puts it back in order.
    pub at: usize,
}

// Of one thread, the one that draws: a test's pen is not in the way of the tests after it.
thread_local! {
    static TOUCHES: std::cell::RefCell<Vec<(egui::ViewportId, PenTouch)>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// Touch devices that gave a force, so every event of theirs (a lift carries none) is a pen's.
static PEN_DEVICES: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());

/// Takes the pen's `Touch` events out of this pass's input and keeps them for `touches`. egui notes a touch
/// device for the rest of the session, which makes lists drag-scroll and labels refuse drag-select, so a pen's
/// pressure must never reach it as a touch. Fingers (devices that never gave a force) pass through.
pub fn absorb(raw: &mut egui::RawInput) {
    let (mut mine, mut kept) = (vec![], 0);
    let mut devices = PEN_DEVICES.lock().unwrap_or_else(|e| e.into_inner());
    raw.events.retain(|e| {
        let egui::Event::Touch { device_id, phase, pos, force, .. } = e else {
            kept += 1;
            return true;
        };
        if *device_id == PEN_DEVICE || force.is_some() && !devices.contains(&device_id.0) {
            if *device_id != PEN_DEVICE {
                devices.push(device_id.0);
            }
        } else if !devices.contains(&device_id.0) {
            kept += 1;
            return true;
        }
        // Windows' winit gives no force for a pressure of 0, which many a pen reports as it lands. Left out, the brushes
        // took the pen for a mouse and pressed fully: a stray dot (QA-0291).
        let force = force.or((*phase == egui::TouchPhase::Start).then_some(0.0));
        mine.push(PenTouch { phase: *phase, force, pos: *pos, at: kept });
        false
    });
    // Each viewport's pass replaces only its own touches.
    TOUCHES.with_borrow_mut(|all| {
        all.retain(|(v, _)| *v != raw.viewport_id);
        all.extend(mine.into_iter().map(|t| (raw.viewport_id, t)));
    });
}

/// `events` (egui's events of this pass) with the pen's touches put back where they came in, for the code that reads
/// pen pressure from `Touch` events (`modules::pen_force`). Never feed the result to egui.
pub fn merged(viewport: egui::ViewportId, events: &[egui::Event]) -> Vec<egui::Event> {
    let touches: Vec<PenTouch> = TOUCHES.with_borrow(|all| all.iter().filter(|(v, _)| *v == viewport).map(|(_, t)| *t).collect());
    let touch =
        |t: &PenTouch| egui::Event::Touch { device_id: PEN_DEVICE, id: egui::TouchId(0), phase: t.phase, pos: t.pos, force: t.force };
    let mut out = Vec::with_capacity(events.len() + touches.len());
    let mut next = touches.iter().peekable();
    for (k, e) in events.iter().enumerate() {
        while let Some(t) = next.next_if(|t| t.at <= k) {
            out.push(touch(t));
        }
        out.push(e.clone());
    }
    out.extend(next.map(touch));
    out
}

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
        // The next stroke starts light until its own reading comes, not with this one's last press (QA-0291). A pen
        // that reports no pressure keeps none.
        st.force = st.force.map(|_| 0.0);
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
        // The tool still is one that reports pressure when it comes back: its next landing starts light too.
        *st = PenState { force: st.force.map(|_| 0.0), ..Default::default() };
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
    state: std::collections::HashMap<u32, PenState>,
    pending: std::collections::HashMap<egui::ViewportId, Vec<PenFrame>>,
    #[cfg(target_os = "linux")]
    reader: Option<crate::platform::wayland::Stop<wl::Reader>>,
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
    /// Adds this pass's pen events to egui's input: those of the window (viewport) whose input it is.
    /// True when a pen frame was added: the pen is in use even while it hovers and sends no pressure.
    pub fn feed(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) -> bool {
        while let Ok(f) = self.frames.try_recv() {
            let queue = self.pending.entry(f.viewport).or_default();
            if queue.len() < MAX_PENDING {
                queue.push(f);
            }
        }
        let frames = self.pending.remove(&raw.viewport_id);
        // A window closed meanwhile must not find old strokes when it opens again.
        self.pending.retain(|window, _| raw.viewports.contains_key(window));
        let Some(frames) = frames else {
            return false;
        };
        note_fed(&frames);
        let zoom = ctx.zoom_factor();
        // By its id: this can run before egui makes the window the current one.
        let newest = raw.events.iter().rev().find_map(|e| if let egui::Event::ModifiersChanged(m) = e { Some(*m) } else { None });
        let modifiers = newest.unwrap_or_else(|| ctx.input_for(raw.viewport_id, |i| i.modifiers));
        for f in frames {
            let evs = pen_events(self.state.entry(f.tool).or_default(), &f, zoom, modifiers);
            raw.events.extend(evs);
        }
        true
    }
}

/// Frames waiting for a window that is not drawing (hidden) are dropped past this many.
const MAX_PENDING: usize = 512;

/// Set while the screen being drawn hides the pointer (Paint draws its own brush cursor).
#[cfg(windows)]
static POINTER_HIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Tells Kiln's windows whether the pointer is hidden, at the end of each window's frame; only the window the
/// pointer is in has a say. winit's own hiding leaves it showing on Windows, above all under a pen (its pointer
/// messages never count as "the mouse is in the window"), so `on_pen` hides it too. Elsewhere winit is enough.
pub fn hide_pointer(ctx: &eframe::egui::Context) {
    #[cfg(windows)]
    if ctx.input(|i| i.pointer.has_pointer()) {
        POINTER_HIDDEN.store(ctx.output(|o| o.cursor_icon == eframe::egui::CursorIcon::None), Ordering::Relaxed);
    }
    #[cfg(not(windows))]
    let _ = ctx;
}

/// Kiln's main window, whose window class its popped-out windows share.
#[cfg(windows)]
static MAIN_WINDOW: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Windows: popped-out windows get the same subclass as the main one. eframe hands out no handle for them, so
/// they are found among this thread's windows by class. Elsewhere nothing.
pub fn watch_popped() {
    #[cfg(windows)]
    // SAFETY: the callback only reads a window's class and subclasses this thread's own windows.
    unsafe {
        use windows_sys::Win32::System::Threading::GetCurrentThreadId;
        use windows_sys::Win32::UI::WindowsAndMessaging::EnumThreadWindows;
        EnumThreadWindows(GetCurrentThreadId(), Some(watch_like_main), 0);
    }
}

#[cfg(windows)]
unsafe extern "system" fn watch_like_main(
    hwnd: windows_sys::Win32::Foundation::HWND,
    _: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::core::BOOL {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW;
    let class = |w| {
        let mut name = [0u16; 64];
        // SAFETY: the call writes at most `name.len()` units.
        unsafe { GetClassNameW(w, name.as_mut_ptr(), name.len() as i32) };
        name
    };
    if class(hwnd) == class(MAIN_WINDOW.load(Ordering::Relaxed) as _) {
        // SAFETY: a live window of this thread; subclassing it twice with the same id changes nothing.
        unsafe { windows_sys::Win32::UI::Shell::SetWindowSubclass(hwnd, Some(on_pen), PEN_SUBCLASS, 0) };
    }
    1
}

/// Windows: Kiln's window reads the tilt of each pen message (winit reads only the pressure). Elsewhere nothing.
#[cfg(not(windows))]
pub fn watch<W>(_window: &W) {}

#[cfg(windows)]
pub fn watch(window: &impl eframe::wgpu::rwh::HasWindowHandle) {
    use eframe::wgpu::rwh::RawWindowHandle;
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    MAIN_WINDOW.store(h.hwnd.get() as usize, Ordering::Relaxed);
    // SAFETY: the handle is Kiln's own live window, and `on_pen` only calls Win32 functions.
    unsafe {
        windows_sys::Win32::UI::Shell::SetWindowSubclass(h.hwnd.get() as _, Some(on_pen), PEN_SUBCLASS, 0);
    }
}

#[cfg(windows)]
const PEN_SUBCLASS: usize = 0x4b50454e;

#[cfg(windows)]
unsafe extern "system" fn on_pen(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
    _id: usize,
    _data: usize,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::Input::Pointer::{GetPointerPenInfo, POINTER_PEN_INFO};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HTCLIENT, PEN_MASK_ROTATION, PEN_MASK_TILT_X, PEN_MASK_TILT_Y, SetCursor, WM_MOUSEMOVE, WM_POINTERDOWN, WM_POINTERLEAVE,
        WM_POINTERUPDATE, WM_SETCURSOR,
    };
    // From Win32_UI_Controls, not worth turning that feature on for one number.
    const WM_MOUSELEAVE: u32 = 0x02a3;
    let hidden = POINTER_HIDDEN.load(Ordering::Relaxed);
    // The low word of lparam is the hit test: the title bar and the borders keep their pointer.
    if hidden && msg == WM_SETCURSOR && (lparam & 0xffff) as u32 == HTCLIENT {
        // SAFETY: a null cursor means none; nothing is borrowed.
        unsafe { SetCursor(std::ptr::null_mut()) };
        return 1;
    }
    // The pointer is leaving this window: the next one must not inherit the hiding, and may never call
    // `hide_pointer` itself (a torn-off dock, the game view).
    if msg == WM_POINTERLEAVE || msg == WM_MOUSELEAVE {
        POINTER_HIDDEN.store(false, Ordering::Relaxed);
    }
    match msg {
        WM_POINTERDOWN | WM_POINTERUPDATE => {
            // The pointer id is the low word of wparam (GET_POINTERID_WPARAM). Not a pen: the call fails.
            let id = (wparam & 0xffff) as u32;
            let mut info = POINTER_PEN_INFO::default();
            // SAFETY: the call only fills in `info`, which lives for the call.
            if unsafe { GetPointerPenInfo(id, &mut info) } != 0 {
                if info.penMask & (PEN_MASK_TILT_X | PEN_MASK_TILT_Y) != 0 {
                    set_tilt(info.tiltX as f32, info.tiltY as f32);
                } else {
                    clear_tilt();
                }
                // Windows has no tangential pressure: only the turn of the barrel (0 to 359°).
                if info.penMask & PEN_MASK_ROTATION != 0 {
                    set_rotation(info.rotation as f32);
                } else {
                    clear_barrel();
                }
            }
        }
        WM_POINTERLEAVE => {
            clear_tilt();
            clear_barrel();
        }
        _ => {}
    }
    // SAFETY: passes the message on unchanged to the window's own procedure (winit still reads the pressure).
    let result = unsafe { windows_sys::Win32::UI::Shell::DefSubclassProc(hwnd, msg, wparam, lparam) };
    // A pen does not always bring a WM_SETCURSOR, so its moves hide the pointer themselves.
    if hidden && (msg == WM_POINTERDOWN || msg == WM_POINTERUPDATE || msg == WM_MOUSEMOVE) {
        // SAFETY: as above.
        unsafe { SetCursor(std::ptr::null_mut()) };
    }
    result
}

#[cfg(target_os = "linux")]
pub fn start(cc: &eframe::CreationContext<'_>) -> Option<Tablet> {
    x11::start(cc);
    wl::start(cc)
}

#[cfg(not(target_os = "linux"))]
pub fn start(_cc: &eframe::CreationContext<'_>) -> Option<Tablet> {
    None
}

/// The tilt valuator's value in degrees. Drivers give ranges such as -64..63 (libinput, wacom); a range wider than
/// 90 is not in degrees, so it is scaled onto ±64°, the pens' usual reach.
pub fn x11_degrees(value: f64, min: f64, max: f64) -> f32 {
    let reach = min.abs().max(max.abs());
    if reach <= 0.0 {
        return 0.0;
    }
    let deg = if reach <= 90.0 { value } else { value / reach * 64.0 };
    deg.clamp(-90.0, 90.0) as f32
}

#[cfg(target_os = "linux")]
mod x11 {
    use eframe::wgpu::rwh::{HasWindowHandle, RawWindowHandle};
    use std::collections::HashMap;
    use x11rb::connection::Connection;
    use x11rb::protocol::Event;
    use x11rb::protocol::xinput::{self, ConnectionExt as _, DeviceClassData, EventMask, XIEventMask};
    use x11rb::protocol::xproto::{Atom, ConnectionExt as _};

    /// A tablet's valuators as (axis number, min, max): tilt X, tilt Y, the wheel and the rotation.
    type Axes = [Option<(u16, f64, f64)>; 4];

    fn fp(v: xinput::Fp3232) -> f64 {
        v.integral as f64 + v.frac as f64 / 4_294_967_296.0
    }

    /// Starts the reader when Kiln's window is an X11 one. It needs no stop: the thread ends with Kiln, and the
    /// connection is its own (not winit's), so nothing is shared at exit.
    pub fn start(cc: &eframe::CreationContext<'_>) {
        let window = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Xlib(w)) => w.window as u32,
            Ok(RawWindowHandle::Xcb(w)) => w.window.get(),
            _ => return,
        };
        let _ = std::thread::Builder::new().name("tablet-x11".into()).spawn(move || {
            let _ = read(window);
        });
    }

    fn read(window: u32) -> Result<(), Box<dyn std::error::Error>> {
        let (conn, _) = x11rb::connect(None)?;
        conn.xinput_xi_query_version(2, 2)?.reply()?;
        let atom = |name: &[u8]| -> Result<Atom, Box<dyn std::error::Error>> { Ok(conn.intern_atom(false, name)?.reply()?.atom) };
        let names = [atom(b"Abs Tilt X")?, atom(b"Abs Tilt Y")?, atom(b"Abs Wheel")?, atom(b"Abs Rz")?];
        // Device 1 is "all master devices": the pointer a pen drives. Raw motion is read on the root window because
        // while the tip is down winit's connection holds the pointer grab, and only raw events still reach other
        // clients then (XInput 2.1 and later). Enter and leave on Kiln's window say whether the pen is over Kiln.
        let root = conn.setup().roots.first().ok_or("no screen")?.root;
        let raw = EventMask { deviceid: 1, mask: vec![XIEventMask::RAW_MOTION | XIEventMask::DEVICE_CHANGED] };
        conn.xinput_xi_select_events(root, &[raw])?;
        let over = EventMask { deviceid: 1, mask: vec![XIEventMask::ENTER | XIEventMask::LEAVE] };
        conn.xinput_xi_select_events(window, &[over])?;
        conn.flush()?;
        let mut tablets: HashMap<u16, Axes> = HashMap::new();
        let mut inside = false;
        loop {
            match conn.wait_for_event()? {
                Event::XinputRawMotion(e) if inside => {
                    let axes = match tablets.get(&e.sourceid) {
                        Some(a) => *a,
                        None => {
                            let a = axes(&conn, e.sourceid, names).unwrap_or_default();
                            tablets.insert(e.sourceid, a);
                            a
                        }
                    };
                    let mut got: [Option<f64>; 4] = [None; 4];
                    // The values come in the order of the valuator mask's set bits.
                    let mut values = e.axisvalues.iter();
                    for n in 0..(e.valuator_mask.len() * 32) as u16 {
                        if e.valuator_mask[n as usize / 32] & (1 << (n % 32)) == 0 {
                            continue;
                        }
                        let Some(&v) = values.next() else { break };
                        for (i, axis) in axes.iter().enumerate() {
                            if axis.is_some_and(|a| a.0 == n) {
                                got[i] = Some(fp(v));
                            }
                        }
                    }
                    let degrees = |i: usize| match (got[i], axes[i]) {
                        (Some(v), Some(a)) => Some(super::x11_degrees(v, a.1, a.2)),
                        _ => None,
                    };
                    let unit = |i: usize| match (got[i], axes[i]) {
                        (Some(v), Some(a)) if a.2 > a.1 => Some(((v - a.1) / (a.2 - a.1)).clamp(0.0, 1.0) as f32),
                        _ => None,
                    };
                    if axes[0].is_none() || axes[1].is_none() {
                        super::clear_tilt();
                    } else if got[0].is_some() || got[1].is_some() {
                        // A motion carries only the valuators that changed: keep the other half of the last reading.
                        let last = last_degrees();
                        super::set_tilt(degrees(0).unwrap_or(last.0), degrees(1).unwrap_or(last.1));
                    }
                    if let Some(w) = unit(2) {
                        super::set_tangential(w);
                    }
                    // The rotation axis spans a whole turn.
                    if let Some(r) = unit(3) {
                        super::set_rotation(r * 360.0);
                    }
                }
                Event::XinputEnter(_) => inside = true,
                Event::XinputLeave(_) => {
                    inside = false;
                    super::clear_tilt();
                    super::clear_barrel();
                }
                Event::XinputDeviceChanged(e) => {
                    tablets.remove(&e.sourceid);
                }
                _ => {}
            }
        }
    }

    /// The tilt angles last stored, or upright.
    fn last_degrees() -> (f32, f32) {
        let v = super::TILT.load(super::Ordering::Relaxed);
        if v == super::NO_TILT { (0.0, 0.0) } else { (f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32)) }
    }

    fn axes(conn: &impl Connection, device: u16, names: [Atom; 4]) -> Option<Axes> {
        let reply = conn.xinput_xi_query_device(device).ok()?.reply().ok()?;
        let mut found: Axes = [None; 4];
        for class in reply.infos.iter().flat_map(|i| &i.classes) {
            if let DeviceClassData::Valuator(v) = &class.data {
                if let Some(i) = names.iter().position(|a| *a == v.label) {
                    found[i] = Some((v.number, fp(v.min), fp(v.max)));
                }
            }
        }
        Some(found)
    }
}

#[cfg(target_os = "linux")]
mod wl {
    use super::{PenFrame, Tablet, stylus_button};
    use std::collections::HashMap;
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

    /// Pressure arrives as 0..=65535.
    const PRESSURE_MAX: f32 = 65535.0;

    pub struct Reader {
        manager: Option<ZwpTabletManagerV2>,
        seats: Vec<wl_seat::WlSeat>,
        /// Per tool (a tip and an eraser end, or two tablets, can be in range together): the Kiln window it is over since
        /// `proximity_in` (None over another program's window), and its frame so far.
        tools: HashMap<ObjectId, (Option<egui::ViewportId>, PenFrame)>,
        out: Sender<PenFrame>,
        ctx: egui::Context,
    }

    pub fn start(cc: &eframe::CreationContext<'_>) -> Option<Tablet> {
        let conn = crate::platform::wayland::connect(cc)?;
        let (tx, rx) = std::sync::mpsc::channel();
        let queue = conn.new_event_queue();
        let r = Reader { manager: None, seats: vec![], tools: HashMap::new(), out: tx, ctx: cc.egui_ctx.clone() };
        let display = conn.display();
        let reader = crate::platform::wayland::spawn("tablet", conn, queue, r, move |queue, r, _| {
            let qh = queue.handle();
            display.get_registry(&qh, ());
            if queue.roundtrip(r).is_err() {
                return false;
            }
            let Some(m) = &r.manager else {
                return false;
            };
            if r.seats.is_empty() {
                return false;
            }
            for s in &r.seats {
                m.get_tablet_seat(s, &qh, ());
            }
            true
        })?;
        super::COUNTS.store(true, super::Ordering::Relaxed);
        Some(Tablet { frames: rx, state: Default::default(), pending: Default::default(), reader: Some(reader) })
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
                if let Some((Some(viewport), mut f)) = r.tools.remove(&id) {
                    f.gone = true;
                    f.tool = number;
                    f.viewport = viewport;
                    if r.out.send(f).is_ok() {
                        r.ctx.request_repaint_of(viewport);
                    }
                }
                return;
            }
            let slot = r.tools.entry(id).or_default();
            match e {
                E::ProximityIn { surface, .. } => slot.0 = eframe::window_surfaces::viewport_of(surface.id().as_ptr() as usize),
                E::ProximityOut => {
                    if slot.0.is_some() {
                        slot.1.gone = true;
                        super::clear_tilt();
                        super::clear_barrel();
                        slot.1.viewport = slot.0.unwrap_or_default();
                    }
                    slot.0 = None;
                }
                E::Motion { x, y } => slot.1.pos = Some((x as f32, y as f32)),
                E::Pressure { pressure } => slot.1.pressure = Some(pressure as f32 / PRESSURE_MAX),
                E::Tilt { tilt_x, tilt_y } if slot.0.is_some() => super::set_tilt(tilt_x as f32, tilt_y as f32),
                E::Rotation { degrees } if slot.0.is_some() => super::set_rotation(degrees as f32),
                // The slider runs -65535 to 65535; the wheel of an airbrush pen is its tangential pressure.
                E::Slider { position } if slot.0.is_some() => super::set_tangential((position as f32 + 65535.0) / 131070.0),
                E::Down { .. } => slot.1.tip = Some(true),
                E::Up => slot.1.tip = Some(false),
                E::Button { button, state, .. } => {
                    if let Some(b) = stylus_button(button) {
                        slot.1.buttons.push((b, state == WEnum::Value(ButtonState::Pressed)));
                    }
                }
                E::Frame { .. } => {
                    let mut f = std::mem::take(&mut slot.1);
                    f.tool = number;
                    f.at = Some(std::time::Instant::now());
                    if let Some(v) = slot.0 {
                        f.viewport = v;
                    }
                    let viewport = f.viewport;
                    if (slot.0.is_some() || f.gone) && r.out.send(f).is_ok() {
                        r.ctx.request_repaint_of(viewport);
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
