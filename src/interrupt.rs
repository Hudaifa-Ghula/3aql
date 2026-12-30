//! Keeps `aql` alive through Ctrl+C long enough to delete its build folder.
//!
//! The C compiler or the running program shares the console, receives the same
//! event and stops by itself. Only Windows is handled so far; elsewhere an
//! interrupted build can leave its temporary folder behind.

use std::sync::atomic::{AtomicBool, Ordering};

static REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn requested() -> bool {
    REQUESTED.load(Ordering::SeqCst)
}

#[cfg(windows)]
pub fn install() {
    const CTRL_C: u32 = 0;
    const CTRL_BREAK: u32 = 1;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
    }

    unsafe extern "system" fn handler(event: u32) -> i32 {
        let handled = matches!(event, CTRL_C | CTRL_BREAK);
        if handled {
            REQUESTED.store(true, Ordering::SeqCst);
        }
        i32::from(handled)
    }

    // SAFETY: the signature matches the Windows API, and the handler only
    // touches an atomic. On failure Ctrl+C keeps its default behavior.
    unsafe {
        SetConsoleCtrlHandler(Some(handler), 1);
    }
}

#[cfg(not(windows))]
pub fn install() {}

/// Ends the programs that `aql` starts when `aql` itself ends, also when
/// something kills it. An endless program would go on unseen otherwise.
#[cfg(windows)]
pub fn end_programs_with_this_one() {
    use std::ffi::c_void;

    const EXTENDED_LIMITS: i32 = 9;
    const KILL_ON_JOB_CLOSE: u32 = 0x2000;

    /// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION`. Only the flags are used.
    #[repr(C)]
    #[derive(Default)]
    struct Limits {
        times: [i64; 2],
        flags: u32,
        working_set: [usize; 2],
        active_processes: u32,
        affinity: usize,
        priority_and_scheduling: [u32; 2],
        io_counters: [u64; 6],
        memory: [usize; 4],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(security: *const c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(
            job: *mut c_void,
            class: i32,
            information: *const c_void,
            length: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
    }

    let limits = Limits {
        flags: KILL_ON_JOB_CLOSE,
        ..Limits::default()
    };
    // SAFETY: the signatures and the structure match the Windows API. The
    // handle stays open on purpose: Windows closes it when `aql` ends, and
    // that is what ends the others. On failure nothing changes.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let size = std::mem::size_of::<Limits>() as u32;
        let limited =
            SetInformationJobObject(job, EXTENDED_LIMITS, (&raw const limits).cast(), size);
        if limited != 0 {
            AssignProcessToJobObject(job, GetCurrentProcess());
        }
    }
}

#[cfg(not(windows))]
pub fn end_programs_with_this_one() {}
