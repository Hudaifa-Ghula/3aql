//! Helpers for tests that run the real `aql` command and the real C compiler.

#![allow(dead_code)] // Each test file uses some of these.

use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder with spaces and Arabic in its path, deleted at the end of the test.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("aql test {}-{id}/مجلد عربي فيه مسافات", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    pub fn file(&self, name: &str, contents: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, contents).unwrap();
        path
    }

    pub fn exe(&self, stem: &str) -> PathBuf {
        self.0
            .join(format!("{stem}{}", std::env::consts::EXE_SUFFIX))
    }

    pub fn entries(&self) -> usize {
        fs::read_dir(&self.0).unwrap().count()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0.parent().unwrap());
    }
}

pub fn aql<S: AsRef<OsStr>>(arguments: impl IntoIterator<Item = S>) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_aql"));
    command.args(arguments);
    command
}

/// `aql ACTION FILE`
pub fn aql_on(action: &str, file: &Path) -> Command {
    aql([OsStr::new(action), file.as_os_str()])
}

pub fn without_compiler(command: &mut Command) -> &mut Command {
    command.env("PATH", "").env_remove("AQL_CC")
}

#[track_caller]
pub fn assert_output(output: &Output, status: i32, stdout: &str) -> String {
    let stderr = String::from_utf8(output.stderr.clone()).expect("stderr is UTF-8");
    assert_eq!(output.status.code(), Some(status), "stderr: {stderr}");
    assert_eq!(output.stdout, stdout.as_bytes(), "stderr: {stderr}");
    stderr
}

/// Runs a command with these bytes as its whole input.
pub fn with_input(command: &mut Command, input: &[u8]) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The program may stop before it reads everything.
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

/// Runs `aql run` on a program and checks its exit status and output. Returns
/// what it wrote to stderr.
#[track_caller]
pub fn runs(program: &str, input: &str, status: i32, stdout: &str) -> String {
    let folder = Folder::new();
    let main = folder.file("main.aql", program);
    let output = with_input(&mut aql_on("run", &main), input.as_bytes());
    assert_output(&output, status, stdout)
}

/// Compiles emitted C with strict warnings and one more option, in a folder of
/// its own, and returns the program.
pub fn compile_c(folder: &Folder, source: &[u8], option: &str) -> PathBuf {
    let work = folder.0.join(option);
    fs::create_dir(&work).unwrap();
    fs::write(work.join("p.c"), source).unwrap();
    let compiler = std::env::var("AQL_CC").unwrap_or_else(|_| "gcc".into());
    let output = Command::new(compiler)
        .args(["-std=c11", "-Wall", "-Wextra", "-Wpedantic", "-Werror"])
        // Clang compiles the kept preprocessed file, and warns of its markers.
        .args(["-Wno-unused-function", "-Wno-gnu-line-marker"])
        .args(["-save-temps=cwd", option])
        .args(["-DAQL_COUNT_MEMORY", "-o", "p.exe", "p.c", "-lm"])
        // Set by hand for a compiler that has them; see README.md.
        .args(
            std::env::var_os("AQL_TEST_SANITIZE")
                .map(|_| ["-fsanitize=address,undefined", "-fno-sanitize-recover=all"])
                .into_iter()
                .flatten(),
        )
        .current_dir(&work)
        .output()
        .unwrap();
    assert_output(&output, 0, "");
    work.join("p.exe")
}

/// Everything is freed, and the result is the same without optimization.
#[track_caller]
pub fn is_released(program: &str, input: &str, expected: &str) {
    let folder = Folder::new();
    let main = folder.file("main.aql", program);
    let output = aql_on("build", &main).arg("--emit-c").output().unwrap();
    let source = output.stdout;
    assert_output(&aql_on("check", &main).output().unwrap(), 0, "");
    std::thread::scope(|scope| {
        for option in ["-O0", "-O2"] {
            let (folder, source) = (&folder, &source);
            scope.spawn(move || {
                let program = compile_c(folder, source, option);
                let output = with_input(&mut Command::new(program), input.as_bytes());
                assert_output(&output, 0, expected);
            });
        }
    });
}
