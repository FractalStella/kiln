use std::io::Write;
use std::sync::atomic::{AtomicU32, Ordering};
use windows_sys::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, HMODULE};
use windows_sys::Win32::System::Diagnostics::Debug::{AddVectoredExceptionHandler, EXCEPTION_POINTERS};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW,
};

static REPORTS: AtomicU32 = AtomicU32::new(0);

/// Windows CI dies now and then with STATUS_ACCESS_VIOLATION during the GPU tests and libtest says nothing about where
/// (docs/status/broken.md). This prints the thread (libtest names each test's thread after the test; other threads show "?"), the DLL that faulted and a
/// backtrace for the first few access violations. Vectored handlers also see violations that the faulting code catches
/// itself (FXC does), so a report is "first chance" and is not always the crash.
pub(crate) fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    // Safety: the handler only reads the record Windows passes it and returns "keep searching", so normal handling goes on.
    ONCE.call_once(|| unsafe {
        AddVectoredExceptionHandler(1, Some(report));
    });
}

unsafe extern "system" fn report(info: *mut EXCEPTION_POINTERS) -> i32 {
    // Safety: Windows passes a valid record for the duration of the call.
    let rec = unsafe { &*(*info).ExceptionRecord };
    if rec.ExceptionCode != EXCEPTION_ACCESS_VIOLATION || REPORTS.fetch_add(1, Ordering::Relaxed) >= 8 {
        return 0;
    }
    let at = rec.ExceptionAddress as usize;
    let (kind, target) = match (rec.NumberParameters >= 2, rec.ExceptionInformation[0]) {
        (false, _) => ("touching", 0),
        (true, 0) => ("reading", rec.ExceptionInformation[1]),
        (true, 1) => ("writing", rec.ExceptionInformation[1]),
        (true, 8) => ("running", rec.ExceptionInformation[1]),
        (true, _) => ("touching", rec.ExceptionInformation[1]),
    };
    let thread = std::thread::current();
    let mut err = std::io::stderr().lock();
    // Little above the backtrace allocates (only thread::current() on a thread Rust did not start, such as WARP's), so
    // the first line gets out even if a fault inside the heap holds its lock.
    let _ = write!(
        err,
        "\n=== access violation (first chance) in thread {:?}: {kind} {target:#x} at {at:#x} in ",
        thread.name().unwrap_or("?")
    );
    write_module(&mut err, at);
    let _ = writeln!(err, " ===");
    let _ = writeln!(err, "{}", std::backtrace::Backtrace::force_capture());
    0
}

fn write_module(err: &mut impl Write, at: usize) {
    let mut module: HMODULE = std::ptr::null_mut();
    let mut name = [0u16; 260];
    // Safety: FROM_ADDRESS reads the address as a pointer into a loaded module, UNCHANGED_REFCOUNT takes no reference, and
    // GetModuleFileNameW writes at most name.len() characters.
    let n = unsafe {
        if GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            at as *const u16,
            &mut module,
        ) == 0
        {
            let _ = write!(err, "no module");
            return;
        }
        GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) as usize
    };
    for c in char::decode_utf16(name[..n.min(name.len())].iter().copied()) {
        let _ = write!(err, "{}", c.unwrap_or('?'));
    }
    let _ = write!(err, " +{:#x}", at - module as usize);
}
