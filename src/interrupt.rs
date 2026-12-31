//! Keeps `aql` alive through Ctrl+C long enough to delete its build folder.
//!
//! The C compiler or the running program shares the console, receives the same
//! event and stops by itself. Outside Windows a signal can also be sent to `aql`
//! alone, which then passes it on.

use std::io;
use std::process::{Command, ExitStatus};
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

#[cfg(unix)]
mod signals {
    use std::sync::atomic::AtomicI32;

    pub const HANGUP: i32 = 1;
    pub const INTERRUPT: i32 = 2;
    pub const TERMINATE: i32 = 15;

    /// The program that is running, or 0.
    pub static PROGRAM: AtomicI32 = AtomicI32::new(0);

    extern "C" {
        pub fn signal(number: i32, handler: extern "C" fn(i32)) -> usize;
        pub fn kill(process: i32, number: i32) -> i32;
        #[cfg(target_os = "linux")]
        pub fn prctl(option: i32, ...) -> i32;
    }

    pub extern "C" fn handler(number: i32) {
        super::REQUESTED.store(true, super::Ordering::SeqCst);
        let program = PROGRAM.load(super::Ordering::SeqCst);
        if program > 0 {
            // SAFETY: `kill` may be called in a signal handler.
            unsafe { kill(program, number) };
        }
    }
}

#[cfg(unix)]
pub fn install() {
    for number in [signals::HANGUP, signals::INTERRUPT, signals::TERMINATE] {
        // SAFETY: the signature matches the C library, and the handler only
        // touches atomics and calls `kill`. Programs that `aql` starts get the
        // default behavior back.
        unsafe { signals::signal(number, signals::handler) };
    }
}

#[cfg(not(any(unix, windows)))]
pub fn install() {}

/// Runs a program to its end. An interrupt ends it, and not `aql` before it.
#[cfg(unix)]
pub fn run(command: &mut Command) -> io::Result<ExitStatus> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;

        const SIGNAL_WHEN_PARENT_ENDS: i32 = 1;
        const KILL: std::ffi::c_ulong = 9;
        // SAFETY: `prctl` with this option only sets a number in the new process.
        unsafe {
            command.pre_exec(|| {
                signals::prctl(SIGNAL_WHEN_PARENT_ENDS, KILL);
                Ok(())
            })
        };
    }
    let mut program = command.spawn()?;
    signals::PROGRAM.store(program.id() as i32, Ordering::SeqCst);
    if requested() {
        // The signal came before the program was known.
        program.kill()?;
    }
    let status = program.wait();
    signals::PROGRAM.store(0, Ordering::SeqCst);
    status
}

#[cfg(not(unix))]
pub fn run(command: &mut Command) -> io::Result<ExitStatus> {
    command.status()
}

/// Ends the programs that `aql` starts when `aql` itself ends, also when
/// something kills it. An endless program would go on unseen otherwise. On
/// Linux `run` does this.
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
