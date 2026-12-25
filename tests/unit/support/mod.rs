pub(crate) mod bar;
#[cfg(windows)]
pub(crate) mod crash;
pub(crate) mod gpu;
pub(crate) mod rig;
pub(crate) mod shots;

/// Held by a test that draws whole frames of the app next to other tests. Asks such as `modules::request_tab` are global,
/// so another test's app would take them. (The tests of `tools/test.sh window` run one per process and need no turn.)
pub fn whole_app_turn() -> std::sync::MutexGuard<'static, ()> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
