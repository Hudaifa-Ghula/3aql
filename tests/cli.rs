//! End-to-end tests of the command line: the real `aql` command, the real C compiler and the real
//! native programs. They fail, rather than skip, when no C compiler is found.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

mod common;
use common::*;

const GREETING: &str = "اطبع(\"مرحبا بالعالم\")";
const UNTERMINATED: &str = "اطبع(\"مرحبا بالعالم)";

#[test]
fn builds_and_runs_the_greeting() {
    let folder = Folder::new();
    let main = folder.file("main.aql", GREETING);

    let output = aql_on("run", &main).output().unwrap();
    assert_eq!(assert_output(&output, 0, "مرحبا بالعالم\n"), "");
    assert_eq!(folder.entries(), 1, "run leaves nothing behind");

    let output = aql_on("build", &main).output().unwrap();
    assert!(assert_output(&output, 0, "").contains("تم إنشاء"));
    assert_eq!(folder.entries(), 2, "only the executable is added");

    // Moved elsewhere and started with no toolchain on PATH.
    let elsewhere = Folder::new();
    let moved = elsewhere.exe("برنامجي الأول");
    fs::rename(folder.exe("main"), &moved).unwrap();
    let output = Command::new(&moved)
        .current_dir(std::env::temp_dir())
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(assert_output(&output, 0, "مرحبا بالعالم\n"), "");
}

/// Windows puts the temporary folder under the user name, which can be Arabic.
#[test]
fn builds_when_the_temporary_folder_is_arabic() {
    let folder = Folder::new();
    let main = folder.file("main.aql", GREETING);
    let temporary = Folder::new();
    let output = aql_on("run", &main)
        .env("TMP", &temporary.0)
        .env("TEMP", &temporary.0)
        .env("TMPDIR", &temporary.0)
        .output()
        .unwrap();
    assert_output(&output, 0, "مرحبا بالعالم\n");
    assert_eq!(temporary.entries(), 0, "the build folder is removed");
}

#[test]
fn prints_other_strings_exactly() {
    let folder = Folder::new();
    let long = "سطر طويل 🧪 ".repeat(20_000);
    for (index, (source, expected)) in [
        ("", ""),
        (
            r#"قال: \"نعم\"\nثم \\ ??/ %s %d"#,
            "قال: \"نعم\"\nثم \\ ??/ %s %d",
        ),
        ("الدرجة (١٢)، score = 12 🧪", "الدرجة (١٢)، score = 12 🧪"),
        ("a\0b", "a\0b"),
        (&long, &long),
    ]
    .into_iter()
    .enumerate()
    {
        let file = folder.file(&format!("{index}.aql"), format!("اطبع(\"{source}\")\r\n"));
        let output = aql_on("run", &file).output().unwrap();
        assert_output(&output, 0, &format!("{expected}\n"));
    }
}

#[test]
fn check_needs_no_compiler_and_creates_nothing() {
    let folder = Folder::new();
    let good = folder.file("برنامج.aql", GREETING);
    let bad = folder.file("bad.aql", UNTERMINATED);

    let output = without_compiler(&mut aql_on("check", &good))
        .output()
        .unwrap();
    assert_eq!(assert_output(&output, 0, ""), "");

    let output = without_compiler(&mut aql_on("check", &bad))
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    let stderr = assert_output(&output, 1, "");
    assert!(stderr.starts_with("خطأ [E4004] في "), "{stderr}");
    assert!(stderr.contains("السطر 1، العمود 6\n"), "{stderr}");
    assert_eq!(folder.entries(), 2);

    // Type errors are found before the C compiler is looked for.
    let mixed = folder.file("mixed.aql", "متغير س = 1\nس = \"أ\"");
    for action in ["build", "run"] {
        let output = without_compiler(&mut aql_on(action, &mixed))
            .output()
            .unwrap();
        let stderr = assert_output(&output, 1, "");
        assert!(stderr.starts_with("خطأ [E1002] في "), "{stderr}");
        assert!(!stderr.contains("T1001"), "{stderr}");
    }
}

#[test]
fn missing_compiler_is_reported() {
    let folder = Folder::new();
    let main = folder.file("main.aql", GREETING);
    for action in ["build", "run"] {
        let output = without_compiler(&mut aql_on(action, &main))
            .output()
            .unwrap();
        assert!(assert_output(&output, 1, "").starts_with("خطأ [T1001]"));

        let output = aql_on(action, &main)
            .env("AQL_CC", folder.0.join("لا يوجد"))
            .output()
            .unwrap();
        assert!(assert_output(&output, 1, "").contains("AQL_CC"));
    }
    assert_eq!(folder.entries(), 1);
}

#[test]
fn finds_the_compiler_on_path() {
    let folder = Folder::new();
    let main = folder.file("main.aql", GREETING);
    let mut command = aql_on("run", &main);
    if let Some(compiler) = std::env::var_os("AQL_CC") {
        let bin = Path::new(&compiler).parent().unwrap();
        command.env_remove("AQL_CC").env("PATH", bin);
    }
    assert_output(&command.output().unwrap(), 0, "مرحبا بالعالم\n");
}

#[test]
fn failing_compilers_are_reported() {
    let folder = Folder::new();
    let main = folder.file("main.aql", GREETING);

    // `aql` itself rejects the C flags, so it stands in for a failing compiler.
    let output = aql_on("run", &main)
        .arg("--verbose")
        .env("AQL_CC", env!("CARGO_BIN_EXE_aql"))
        .output()
        .unwrap();
    let stderr = assert_output(&output, 1, "");
    assert!(stderr.contains("خطأ [T1002]"), "{stderr}");
    assert!(
        stderr.contains("-std=c11"),
        "verbose shows the command: {stderr}"
    );

    // The greeting exits with zero and creates no file.
    let fake = folder.exe("fake");
    let output = aql_on("build", &main)
        .arg("-o")
        .arg(&fake)
        .output()
        .unwrap();
    assert_output(&output, 0, "");
    let output = aql_on("run", &main).env("AQL_CC", &fake).output().unwrap();
    assert!(assert_output(&output, 1, "").starts_with("خطأ [T1002]"));

    // A file that is not a program at all.
    let output = aql_on("run", &main).env("AQL_CC", &main).output().unwrap();
    assert!(assert_output(&output, 1, "").starts_with("خطأ [T1001]"));
}

#[test]
fn a_failed_rebuild_never_runs_the_old_program() {
    let folder = Folder::new();
    let main = folder.file("main.aql", "اطبع(\"قديم\")");
    assert_output(&aql_on("build", &main).output().unwrap(), 0, "");
    let old = fs::read(folder.exe("main")).unwrap();

    folder.file("main.aql", UNTERMINATED);
    for action in ["run", "build"] {
        let output = aql_on(action, &main).output().unwrap();
        let stderr = assert_output(&output, 1, "");
        assert!(stderr.contains("E4004"), "{stderr}");
        assert_eq!(stderr.contains("تنبيه"), action == "build", "{stderr}");
    }

    folder.file("main.aql", GREETING);
    for action in ["run", "build"] {
        let output = without_compiler(&mut aql_on(action, &main))
            .output()
            .unwrap();
        assert!(assert_output(&output, 1, "").contains("T1001"));
    }
    fs::remove_file(&main).unwrap();
    let output = aql_on("build", &main).output().unwrap();
    let stderr = assert_output(&output, 1, "");
    assert!(
        stderr.contains("T1006") && stderr.contains("تنبيه"),
        "{stderr}"
    );
    folder.file("main.aql", GREETING);
    assert_eq!(fs::read(folder.exe("main")).unwrap(), old);

    assert_output(&aql_on("build", &main).output().unwrap(), 0, "");
    let output = Command::new(folder.exe("main")).output().unwrap();
    assert_output(&output, 0, "مرحبا بالعالم\n");
}

#[test]
fn output_option_protects_sources_and_reports_bad_folders() {
    let folder = Folder::new();
    let main = folder.file("main.aql", GREETING);

    let output = aql_on("build", &main)
        .arg("-o")
        .arg(folder.0.join("ناتج"))
        .output()
        .unwrap();
    assert_output(&output, 0, "");
    assert!(folder.exe("ناتج").is_file());
    let versioned = folder.0.join("v1.0");
    let output = aql_on("build", &main)
        .arg("-o")
        .arg(versioned)
        .output()
        .unwrap();
    assert_output(&output, 0, "");
    assert!(folder.exe("v1.0").is_file());

    let output = aql_on("build", &main)
        .arg("-o")
        .arg(&main)
        .output()
        .unwrap();
    assert_output(&output, 2, "");
    assert_eq!(fs::read(&main).unwrap(), GREETING.as_bytes());

    let missing = folder.0.join("غائب").join("x.exe");
    let output = aql_on("build", &main)
        .arg("-o")
        .arg(missing)
        .output()
        .unwrap();
    assert!(assert_output(&output, 1, "").contains("T1005"));
    assert_eq!(folder.entries(), 3);
}

#[test]
fn emits_ascii_c_without_a_compiler() {
    let folder = Folder::new();
    let main = folder.file("main.aql", GREETING);
    let output = without_compiler(aql_on("build", &main).arg("--emit-c"))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stdout.is_ascii());
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains("int main(void)"));
    assert_eq!(folder.entries(), 1);
}

#[test]
fn check_json_prints_one_array() {
    let folder = Folder::new();
    let good = folder.file("main.aql", GREETING);
    let output = aql_on("check", &good).arg("--json").output().unwrap();
    assert_eq!(assert_output(&output, 0, "[]\n"), "");

    let bad = folder.file("bad.aql", "متغير = 1\n;\n");
    let missing = folder.0.join("missing.aql");
    for (path, codes) in [(bad, vec!["E3001", "E4001"]), (missing, vec!["T1006"])] {
        let output = aql_on("check", &path).arg("--json").output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stderr.is_empty());
        let json = String::from_utf8(output.stdout).unwrap();
        assert!(json.starts_with("[{") && json.ends_with("}]\n"), "{json}");
        assert_eq!(json.matches("\"code\"").count(), codes.len());
        for code in codes {
            assert!(json.contains(code), "{json}");
        }
    }
}

#[test]
fn long_error_lists_are_cut_for_people_only() {
    let folder = Folder::new();
    let main = folder.file("main.aql", ";\n".repeat(60));
    let output = aql_on("check", &main).output().unwrap();
    let stderr = assert_output(&output, 1, "");
    assert_eq!(stderr.matches("E4001").count(), 50);
    assert!(stderr.ends_with("لم تُعرض: 10\n"), "{stderr}");
    let output = aql_on("check", &main).arg("--json").output().unwrap();
    let json = String::from_utf8(output.stdout).unwrap();
    assert_eq!(json.matches("E4001").count(), 60);
}

#[test]
fn command_line_mistakes_exit_with_two() {
    let folder = Folder::new();
    let main = folder.file("main.aql", GREETING);
    let main = main.to_str().unwrap();
    for arguments in [
        vec![],
        vec!["شغل"],
        vec!["run"],
        vec!["run", main, main],
        vec!["run", main, "-o", "x"],
        vec!["run", main, "--json"],
        vec!["build", main, "-o", "--verbose"],
        vec!["build", main, "-o", "a", "-o", "b"],
        vec!["build", main, "-o"],
        vec!["build", "main.txt"],
        vec!["build", main, "-o", "folder/"],
        vec!["build", main, "-o", "."],
        vec!["build", main, "-o", "folder/.."],
        vec!["build", main, "--emit-c", "-o", "out.c"],
    ] {
        let output = aql(&arguments).output().unwrap();
        let stderr = assert_output(&output, 2, "");
        assert!(stderr.starts_with("خطأ في الأمر"), "{arguments:?}: {stderr}");
    }
    assert!(aql(["--help"]).output().unwrap().status.success());
    let output = aql(["run", "لا يوجد.aql"]).output().unwrap();
    assert!(assert_output(&output, 1, "").contains("الملف غير موجود"));
}

#[test]
fn a_program_that_cannot_write_fails() {
    let folder = Folder::new();
    let main = folder.file("main.aql", GREETING);
    assert_output(&aql_on("build", &main).output().unwrap(), 0, "");

    // A pipe whose reading end is already closed.
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let output = Command::new(folder.exe("main"))
        .stdout(Stdio::from(writer))
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
        .wait_with_output()
        .unwrap();
    assert!(!output.status.success());
    if cfg!(windows) {
        assert!(String::from_utf8(output.stderr)
            .unwrap()
            .contains("تعذرت كتابة"));
    }
}

/// Everything Phase 3 can compute, with the output it must give.
const CALCULATIONS: &[(&str, &str)] = &[
    // Strength and grouping.
    ("1 + 2 * 3 - 4 % 3", "6"),
    ("(1 + 2) * 3", "9"),
    ("10 - 4 - 3", "3"),
    ("-2 * -3", "6"),
    ("٥ + 5", "10"),
    // Division gives a decimal, and a remainder has the sign of the left side.
    ("7 / 2", "3.5"),
    ("6 / 2", "3.0"),
    ("7 % 3", "1"),
    ("-7 % 3", "-1"),
    ("7 % -3", "1"),
    ("-7.5 % 2", "-1.5"),
    ("-9223372036854775807 - 1", "-9223372036854775808"),
    ("-9223372036854775808 % -1", "0"),
    // Mixed numbers become decimals.
    ("1 + 0.5", "1.5"),
    ("2 * 1.5 == 3", "صحيح"),
    ("0.1 + 0.2", "0.30000000000000004"),
    ("0.00001", "1e-05"),
    ("0.0001", "0.0001"),
    ("1234567890123456.0", "1234567890123456.0"),
    ("100000000.0 * 100000000.0", "1e+16"),
    ("-0.0", "-0.0"),
    ("1 / 3", "0.3333333333333333"),
    // Just above a power of two.
    ("1 / 17592186044416", "5.684341886080802e-14"),
    // Comparisons and logic.
    ("3 >= 3 و 3 != 4", "صحيح"),
    ("ليس (1 < 2)", "خطأ"),
    ("صحيح او خطأ و خطأ", "صحيح"),
    ("\"أحمد\" == \"احمد\"", "خطأ"),
    ("\"أ\" != \"أب\"", "صحيح"),
    ("\"\" == \"\"", "صحيح"),
    // A skipped side is never evaluated.
    ("خطأ و 1 / 0 > 1", "خطأ"),
    ("صحيح او 1 % 0 == 1", "صحيح"),
    ("خطأ و (صحيح او 1 / 0 > 1)", "خطأ"),
    ("\"مرحبا\"", "مرحبا"),
];

fn calculations() -> (String, String) {
    let mut program = String::from(
        "متغير احمد = 1\nمتغير أحمد: عشري = 2\nثابت student_عمر = 3\n\
         احمد = احمد + 4\nاحمد += احمد * 2\nأحمد += احمد\n\
         اطبع(احمد)\nاطبع(أحمد)\nاطبع(student_عمر)\n",
    );
    let mut expected = String::from("15\n17.0\n3\n");
    for (expression, result) in CALCULATIONS {
        program += &format!("اطبع({expression})\n");
        expected += &format!("{result}\n");
    }
    (program, expected)
}

#[test]
fn calculates() {
    let folder = Folder::new();
    let (program, expected) = calculations();
    let main = folder.file("main.aql", program);
    let output = aql_on("run", &main).output().unwrap();
    assert_eq!(assert_output(&output, 0, &expected), "");
}

/// Gate 3: the result does not depend on optimization, on compiler built-ins
/// or on undefined behavior that a compiler could warn about.
#[test]
fn debug_and_optimized_builds_agree() {
    let folder = Folder::new();
    let (mut program, expected) = calculations();
    program += "احمد = 9223372036854775807\nاحمد += student_عمر\n";
    let main = folder.file("main.aql", program);
    let output = aql_on("build", &main).arg("--emit-c").output().unwrap();
    std::thread::scope(|scope| {
        for option in ["-O0", "-O2", "-O3", "-DAQL_PORTABLE"] {
            let (folder, source, expected) = (&folder, &output.stdout, &expected);
            scope.spawn(move || {
                let program = compile_c(folder, source, option);
                let output = Command::new(program).output().unwrap();
                let error = assert_output(&output, 1, expected);
                assert!(error.contains("R1001"), "{option}: {error}");
            });
        }
    });
}

/// Failures while running name the place, keep earlier output and exit with 1.
#[test]
fn runtime_errors_have_a_position() {
    let cases = [
        ("اطبع(م + 1)", "R1001", 8),
        ("اطبع(-م - 2)", "R1001", 9),
        ("اطبع(م * 2)", "R1001", 8),
        ("اطبع(-(-م - 1))", "R1001", 6),
        ("م += 1", "R1001", 3),
        ("اطبع(1 / (م - م))", "R1002", 8),
        ("اطبع(1 % (م - م))", "R1002", 8),
        ("اطبع(1.5 % 0)", "R1002", 10),
        ("اطبع(1 / 0.0)", "R1002", 8),
        ("اطبع(ك * ك)", "R1003", 8),
        ("اطبع(صحيح و 1 / 0 > 1)", "R1002", 15),
        // The left side fails first.
        ("اطبع(1 % 0 + م * 2)", "R1002", 8),
    ];
    std::thread::scope(|scope| {
        for chunk in cases.chunks(3) {
            scope.spawn(move || {
                for (statement, code, column) in chunk {
                    let folder = Folder::new();
                    let large = "1".to_string() + &"0".repeat(200) + ".0";
                    let main = folder.file(
                        "main.aql",
                        format!(
                            "متغير م = 9223372036854775807\nثابت ك = {large}\n\
                             اطبع(\"قبل\")\n{statement}\nاطبع(\"بعد\")"
                        ),
                    );
                    let output = aql_on("run", &main).output().unwrap();
                    let error = assert_output(&output, 1, "قبل\n");
                    let place = format!("السطر 4، العمود {column}\n");
                    assert!(
                        error.contains(code) && error.contains(&place),
                        "{statement}: {error}"
                    );
                }
            });
        }
    });
}

/// Sends Ctrl+Break while the C compiler is working.
#[cfg(windows)]
#[test]
fn an_interrupted_build_cleans_up() {
    use std::os::windows::process::CommandExt;
    use std::time::{Duration, Instant};

    #[link(name = "kernel32")]
    extern "system" {
        fn AllocConsole() -> i32;
        fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
    }
    const CTRL_BREAK: u32 = 1;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;

    let folder = Folder::new();
    let main = folder.file("main.aql", GREETING);
    let temporary = Folder::new();
    // SAFETY: plain Windows calls. AllocConsole just fails if one exists.
    unsafe { AllocConsole() };
    let mut child = aql_on("run", &main)
        .env("TMP", &temporary.0)
        .env("TEMP", &temporary.0)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .unwrap();
    let start = Instant::now();
    let compiling = || {
        let build = fs::read_dir(&temporary.0).unwrap().next();
        build.is_some_and(|build| build.unwrap().path().join("program.i").exists())
    };
    while !compiling() {
        if start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            panic!("the C compiler never started");
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    // SAFETY: the child leads its own group, so only that group is signalled.
    let sent = unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK, child.id()) };
    let output = child.wait_with_output().unwrap();
    assert_ne!(sent, 0);
    assert_eq!(assert_output(&output, 130, ""), "");
    assert_eq!(temporary.entries(), 0);
}

/// A run that is ended by force cannot delete its build folder.
#[test]
fn old_build_folders_are_removed() {
    let temporary = Folder::new();
    let folder = |name: &str, hours: u64| {
        let path = temporary.0.join(name);
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("program.c"), "").unwrap();
        let mut options = std::fs::OpenOptions::new();
        #[cfg(windows)]
        // Windows opens a folder only with FILE_FLAG_BACKUP_SEMANTICS.
        std::os::windows::fs::OpenOptionsExt::custom_flags(&mut options, 0x0200_0000).write(true);
        #[cfg(not(windows))]
        options.read(true);
        let changed = std::time::SystemTime::now() - std::time::Duration::from_secs(hours * 3600);
        options.open(&path).unwrap().set_modified(changed).unwrap();
        path
    };
    let old = folder("aql-build-1-2-3", 2);
    let recent = folder("aql-build-4-5-6", 0);
    let other = folder("somebody-else", 2);
    let sources = Folder::new();
    let output = aql_on("run", &sources.file("main.aql", "اطبع(1)"))
        .env("TMP", &temporary.0)
        .env("TEMP", &temporary.0)
        .env("TMPDIR", &temporary.0)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!old.exists());
    assert!(recent.exists() && other.exists());
}

/// For a program that passes the output on to a person.
#[test]
fn live_output_is_shown_while_the_program_works() {
    use std::io::Read;

    let folder = Folder::new();
    let source = "اطبع(\"بدأ\")\nطالما صحيح\nانهاء طالما\n";
    let file = folder.file("main.aql", source);
    assert!(aql_on("build", &file).output().unwrap().status.success());
    let mut running = Command::new(folder.exe("main"))
        .env("AQL_LIVE_OUTPUT", "1")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut output = running.stdout.take().unwrap();
    let (shown, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = vec![0; "بدأ\n".len()];
        output.read_exact(&mut line).unwrap();
        shown.send(line).unwrap();
    });
    let line = wait.recv_timeout(std::time::Duration::from_secs(10));
    running.kill().unwrap();
    running.wait().unwrap();
    assert_eq!(line.expect("nothing was shown"), "بدأ\n".as_bytes());
}

/// Sends a signal to `aql` alone, while it builds and while the program runs.
#[cfg(unix)]
#[test]
fn a_signal_ends_the_build_or_the_program() {
    use std::io::Read;

    let folder = Folder::new();
    let file = folder.file("main.aql", "طالما صحيح\n    اطبع(1)\nانهاء طالما\n");
    for (signal, running) in [
        ("-INT", false),
        ("-INT", true),
        ("-TERM", true),
        ("-HUP", true),
    ] {
        let temporary = Folder::new();
        let mut child = aql_on("run", &file)
            .env("TMPDIR", &temporary.0)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = child.stdout.take().unwrap();
        if running {
            output.read_exact(&mut [0; 100]).unwrap();
        } else {
            let start = std::time::Instant::now();
            while temporary.entries() == 0 {
                assert!(start.elapsed().as_secs() < 30, "the build never started");
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        let id = child.id().to_string();
        assert!(Command::new("kill")
            .args([signal, &id])
            .status()
            .unwrap()
            .success());
        // The end of the output shows that the program is gone too.
        std::io::copy(&mut output, &mut std::io::sink()).unwrap();
        assert_eq!(
            child.wait().unwrap().code(),
            Some(130),
            "{signal} {running}"
        );
        assert_eq!(temporary.entries(), 0);
    }
}

/// The output ends only when no program holds the other end of the pipe.
#[cfg(any(windows, target_os = "linux"))]
#[test]
fn a_program_ends_with_the_aql_that_started_it() {
    use std::io::Read;

    let folder = Folder::new();
    let file = folder.file("main.aql", "طالما صحيح\n    اطبع(1)\nانهاء طالما\n");
    let mut running = aql_on("run", &file).stdout(Stdio::piped()).spawn().unwrap();
    let mut output = running.stdout.take().unwrap();
    output.read_exact(&mut [0; 100]).unwrap();
    running.kill().unwrap();
    running.wait().unwrap();
    let (ended, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        std::io::copy(&mut output, &mut std::io::sink()).unwrap();
        ended.send(()).unwrap();
    });
    let result = wait.recv_timeout(std::time::Duration::from_secs(5));
    assert!(result.is_ok(), "the program is still running");
}

#[test]
fn shipped_examples_behave_as_documented() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let output = aql_on("run", &examples.join("greeting.aql"))
        .output()
        .unwrap();
    assert_output(&output, 0, "مرحبا بالعالم\n");
    let output = aql_on("run", &examples.join("calculation.aql"))
        .output()
        .unwrap();
    assert_output(&output, 0, "المتوسط:\n71.66666666666667\nهل نجح؟\nصحيح\n");
    // The acceptance program of the plan.
    let output = aql_on("run", &examples.join("grades.aql"))
        .output()
        .unwrap();
    assert_output(&output, 0, "12\n");
    let output = with_input(
        &mut aql_on("run", &examples.join("guess.aql")),
        "5\nمرحبا\n٩\n7\n".as_bytes(),
    );
    assert_output(
        &output,
        0,
        "خمّن رقمًا من 1 إلى 10: أكبر من ذلك\n\
         خمّن رقمًا من 1 إلى 10: اكتب رقمًا\n\
         خمّن رقمًا من 1 إلى 10: أصغر من ذلك\n\
         خمّن رقمًا من 1 إلى 10: أحسنت! عدد المحاولات: 4\n",
    );
    let output = aql_on("run", &examples.join("unterminated.aql"))
        .output()
        .unwrap();
    assert!(assert_output(&output, 1, "").contains("E4004"));
}
