//! Finds a C compiler and turns generated C into a native executable.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use crate::diagnostics::{escape, Diagnostic};

/// Overrides the compiler search with one exact program path.
pub const COMPILER_VARIABLE: &str = "AQL_CC";

#[cfg(windows)]
const CANDIDATES: [&str; 2] = ["gcc.exe", "clang.exe"];
#[cfg(not(windows))]
const CANDIDATES: [&str; 3] = ["cc", "gcc", "clang"];

const C_FILE: &str = "program.c";
#[cfg(windows)]
const EXE_FILE: &str = "program.exe";
#[cfg(not(windows))]
const EXE_FILE: &str = "program";

const DIR_PREFIX: &str = "aql-build-";

/// A private directory that is deleted when the value is dropped.
pub struct BuildDir {
    path: PathBuf,
}

impl BuildDir {
    fn create() -> io::Result<Self> {
        let root = env::temp_dir();
        remove_abandoned(&root);
        loop {
            let path = root.join(format!("{DIR_PREFIX}{}", unique_suffix()));
            match create_private_dir(&path) {
                Ok(()) => return Ok(BuildDir { path }),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }
}

/// Deletes what runs that were ended by force left behind. A program that is
/// still running keeps its folder: Windows refuses to delete its file.
fn remove_abandoned(root: &Path) {
    const AGE: Duration = Duration::from_secs(60 * 60);
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(DIR_PREFIX);
        let old = entry
            .metadata()
            .ok()
            .filter(fs::Metadata::is_dir)
            .and_then(|folder| folder.modified().ok())
            .and_then(|changed| changed.elapsed().ok())
            .is_some_and(|age| age > AGE);
        if ours && old {
            let program = entry.path().join(EXE_FILE);
            if !program.exists() || fs::remove_file(program).is_ok() {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

/// The build holds the user's program text, so other users are kept out. On
/// Windows the per-user temporary folder already does this.
fn create_private_dir(path: &Path) -> io::Result<()> {
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

impl Drop for BuildDir {
    fn drop(&mut self) {
        // Windows can hold a just-finished executable open for a moment.
        for _ in 0..20 {
            if fs::remove_dir_all(&self.path).is_ok() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}

fn unique_suffix() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos());
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("{}-{nanos}-{next}", process::id())
}

/// A freshly linked executable, still inside its private build directory.
pub struct Built {
    dir: BuildDir,
    /// Technical log for `--verbose`.
    pub log: String,
}

impl Built {
    pub fn executable(&self) -> PathBuf {
        self.dir.path.join(EXE_FILE)
    }

    /// Puts the executable at `output`, replacing an older one only at the end.
    pub fn install(&self, output: &Path) -> io::Result<()> {
        let mut staged = output.as_os_str().to_os_string();
        staged.push(format!(".{}.tmp", unique_suffix()));
        let staged = PathBuf::from(staged);
        let result = fs::copy(self.executable(), &staged).and_then(|_| fs::rename(&staged, output));
        if result.is_err() {
            let _ = fs::remove_file(&staged);
        }
        result
    }
}

pub struct BuildError {
    pub diagnostic: Box<Diagnostic>,
    pub log: String,
}

impl BuildError {
    fn new(diagnostic: Diagnostic, log: String) -> Self {
        BuildError {
            diagnostic: Box::new(diagnostic),
            log,
        }
    }
}

pub fn build(c_source: &str) -> Result<Built, BuildError> {
    let compiler = find_compiler().map_err(|error| BuildError::new(error, String::new()))?;
    let internal = |error: io::Error| {
        BuildError::new(
            Diagnostic::global("T1003", "تعذر تجهيز مجلد البناء المؤقت."),
            format!("{error}\n"),
        )
    };
    let dir = BuildDir::create().map_err(internal)?;
    fs::write(dir.path.join(C_FILE), c_source).map_err(internal)?;

    // The compiler runs inside the build directory and sees only short ASCII
    // names, because some Windows toolchains cannot open Arabic paths. Without
    // `-save-temps=cwd` GCC would hand its assembler an absolute path.
    let arguments = [
        "-std=c11",
        "-O2",
        // Otherwise a function that ends by calling itself becomes a loop, and
        // endless recursion hangs instead of reaching the stack check.
        "-fno-optimize-sibling-calls",
        "-save-temps=cwd",
        "-o",
        EXE_FILE,
        C_FILE,
        "-lm",
        // Windows gives a program 2 MB of stack, too little for deep recursion.
        #[cfg(windows)]
        "-Wl,--stack,67108864",
    ];
    let mut log = format!("{} {}\n", compiler.display(), arguments.join(" "));
    let output = Command::new(&compiler)
        .args(arguments)
        .current_dir(&dir.path)
        .env("PATH", path_with(&compiler))
        .env("TMPDIR", ".")
        .env("TMP", ".")
        .env("TEMP", ".")
        .stdin(Stdio::null())
        .output();
    let output = match output {
        Ok(output) => output,
        Err(error) => {
            log.push_str(&format!("{error}\n"));
            let message = format!(
                "تعذر تشغيل مترجم C «{}».",
                escape(&compiler.display().to_string())
            );
            return Err(BuildError::new(Diagnostic::global("T1001", message), log));
        }
    };
    log.push_str(&String::from_utf8_lossy(&output.stdout));
    log.push_str(&String::from_utf8_lossy(&output.stderr));
    let produced = fs::metadata(dir.path.join(EXE_FILE)).is_ok_and(|file| file.len() > 0);
    if !output.status.success() || !produced {
        log.push_str(&format!("{}\n", output.status));
        return Err(BuildError::new(
            Diagnostic::global("T1002", "فشل مترجم C في إنشاء الملف التنفيذي.")
                .with_hint("أعد الأمر مع الخيار --verbose لرؤية التفاصيل التقنية."),
            log,
        ));
    }
    Ok(Built { dir, log })
}

/// The C compiler that `build` uses.
pub fn find_compiler() -> Result<PathBuf, Diagnostic> {
    if let Some(chosen) = env::var_os(COMPILER_VARIABLE).filter(|value| !value.is_empty()) {
        // Absolute, because the compiler is started from another directory.
        return match std::path::absolute(&chosen) {
            Ok(path) if path.is_file() => Ok(path),
            _ => Err(Diagnostic::global(
                "T1001",
                format!(
                    "المتغير {COMPILER_VARIABLE} يشير إلى مترجم C غير موجود: «{}».",
                    escape(&chosen.to_string_lossy())
                ),
            )
            .with_hint("صحح المسار الكامل لبرنامج المترجم أو احذف المتغير.")),
        };
    }
    let path = env::var_os("PATH").unwrap_or_default();
    // Relative entries are skipped so a project folder cannot supply a compiler.
    let folders: Vec<PathBuf> = env::split_paths(&path)
        .filter(|p| p.is_absolute())
        .collect();
    CANDIDATES
        .iter()
        .flat_map(|name| folders.iter().map(move |folder| folder.join(name)))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| {
            Diagnostic::global("T1001", "لم يُعثر على مترجم C في هذا الجهاز.").with_hint(format!(
                "ثبّت GCC أو Clang وأضفه إلى PATH، أو ضع مساره الكامل في المتغير {COMPILER_VARIABLE}."
            ))
        })
}

/// The compiler's own folder goes first so it can load its helper programs.
fn path_with(compiler: &Path) -> OsString {
    let current = env::var_os("PATH").unwrap_or_default();
    let folders = compiler
        .parent()
        .map(Path::to_path_buf)
        .into_iter()
        .chain(env::split_paths(&current));
    env::join_paths(folders).unwrap_or(current)
}
