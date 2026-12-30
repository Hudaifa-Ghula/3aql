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
