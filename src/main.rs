//! `aql` command line: check, build and run.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Command};

use aql::diagnostics::{escape, Diagnostic};
use aql::driver::{self, Built};
use aql::interrupt;
use aql::ir::Program;
use aql::json;
use aql::source::SourceFile;

const USAGE: &str = "\
الاستخدام:
  aql check FILE.aql                فحص الملف دون الحاجة إلى مترجم C
  aql build FILE.aql [-o OUTPUT]    إنشاء ملف تنفيذي
  aql run FILE.aql                  إنشاء البرنامج وتشغيله
  aql tools                         عرض مترجم C الذي سيُستخدم
  aql lsp                           خادم اللغة، تشغّله المحررات

الخيارات:
  --json         عرض نتيجة الفحص بصيغة JSON (مع check)
  -o OUTPUT      اسم الملف التنفيذي (مع build)
  --emit-c       عرض شيفرة C الناتجة دون بناء (مع build)
  --verbose      عرض التفاصيل التقنية (مع build و run)
  --help         عرض هذه المساعدة
  --version      عرض رقم الإصدار
";

/// More errors than this are only counted, unless `--json` asks for all.
const MAX_SHOWN: usize = 50;

const FAILURE: i32 = 1;
const USAGE_ERROR: i32 = 2;
/// The usual status for a command stopped with Ctrl+C.
const INTERRUPTED: i32 = 130;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Check,
    Build,
    Run,
}

struct Options {
    action: Action,
    source: PathBuf,
    output: Option<PathBuf>,
    emit_c: bool,
    json: bool,
    verbose: bool,
}

fn main() {
    // `real_main` returns first, so temporary directories are cleaned up
    // before the process exits with the program's own status.
    interrupt::install();
    interrupt::end_programs_with_this_one();
    let status = real_main(env::args_os().skip(1).collect());
    process::exit(status);
}

fn real_main(arguments: Vec<OsString>) -> i32 {
    match arguments.first().and_then(|first| first.to_str()) {
        Some("--help" | "-h") => return print(USAGE),
        Some("--version" | "-V") => {
            return print(&format!("aql {}\n", env!("CARGO_PKG_VERSION")));
        }
        Some(command @ ("tools" | "lsp")) if arguments.len() == 1 => {
            return if command == "tools" { tools() } else { serve() };
        }
        _ => {}
    }
    match parse_options(arguments) {
        Ok(options) => execute(&options),
        Err(message) => {
            report(&format!("خطأ في الأمر\n{message}\n\n{USAGE}"));
            USAGE_ERROR
        }
    }
}

fn tools() -> i32 {
    match driver::find_compiler() {
        Ok(path) => print(&format!(
            "مترجم C: {}\n",
            escape(&path.display().to_string())
        )),
        Err(diagnostic) => {
            report(&diagnostic.render(&SourceFile::new("", Vec::new())));
            FAILURE
        }
    }
}

fn serve() -> i32 {
    let input = io::BufReader::new(io::stdin());
    aql::server::serve(input, &mut io::stdout()).unwrap_or(FAILURE)
}

fn parse_options(arguments: Vec<OsString>) -> Result<Options, String> {
    let mut arguments = arguments.into_iter();
    let Some(command) = arguments.next() else {
        return Err("لم تحدد الأمر المطلوب.".to_string());
    };
    let action = match command.to_str() {
        Some("check") => Action::Check,
        Some("build") => Action::Build,
        Some("run") => Action::Run,
        _ => return Err(format!("الأمر «{}» غير معروف.", shown(&command))),
    };
    let mut source = None;
    let mut output = None;
    let mut emit_c = false;
    let mut json = false;
    let mut verbose = false;
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("-o") if action == Action::Build => {
                // `./-name` still works for a file name that begins with a dash.
                let value = arguments
                    .next()
                    .filter(|value| !value.is_empty() && !shown(value).starts_with('-'))
                    .ok_or("الخيار -o يحتاج إلى اسم ملف بعده.")?;
                if output.replace(value).is_some() {
                    return Err("استخدم الخيار -o مرة واحدة فقط.".to_string());
                }
            }
            Some("--emit-c") if action == Action::Build => emit_c = true,
            Some("--json") if action == Action::Check => json = true,
            Some("--verbose") if action != Action::Check => verbose = true,
            Some(option) if option.starts_with('-') => {
                return Err(format!("الخيار «{}» غير متاح مع هذا الأمر.", escape(option)));
            }
            _ if source.is_none() => source = Some(PathBuf::from(argument)),
            _ => return Err("حدد ملفًا واحدًا فقط.".to_string()),
        }
    }
    let source = source.ok_or("لم تحدد ملف البرنامج.")?;
    if !is_source_name(&source) {
        return Err("يجب أن ينتهي اسم ملف البرنامج بالامتداد .aql".to_string());
    }
    if emit_c && output.is_some() {
        return Err("الخيار --emit-c يعرض الشيفرة ولا يحفظها، فلا يُستخدم مع -o.".to_string());
    }
    if output.as_ref().is_some_and(names_a_folder) {
        return Err("الخيار -o يحتاج إلى اسم ملف، وليس مجلدًا.".to_string());
    }
    let output = output.map(PathBuf::from);
    if output.as_deref().is_some_and(is_source_name) {
        return Err("لا يمكن أن يكون الناتج ملفًا بامتداد aql، لحماية ملفات البرامج.".to_string());
    }
    Ok(Options {
        action,
        source,
        output,
        emit_c,
        json,
        verbose,
    })
}

fn execute(options: &Options) -> i32 {
    let name = options.source.display().to_string();
    let (source, checked) = match fs::read(&options.source) {
        Ok(bytes) => {
            let source = SourceFile::new(name, bytes);
            let checked = aql::check(&source);
            (source, checked)
        }
        Err(error) => {
            let unread = unreadable(&name, &error);
            (SourceFile::new(name, Vec::new()), Err(vec![unread]))
        }
    };
    if options.json {
        let diagnostics = checked.err().unwrap_or_default();
        let printed = print(&json::render(&diagnostics, &source));
        return if diagnostics.is_empty() {
            printed
        } else {
            FAILURE
        };
    }
    let program = match checked {
        Ok(program) => program,
        Err(diagnostics) => return fail(&diagnostics, &source, options),
    };
    if options.action == Action::Check {
        return 0;
    }
    if options.emit_c {
        return print(&aql::cgen::emit(&program, &source));
    }
    let result = compile(&program, &source, options.verbose);
    // Checked before reporting, saving or running anything.
    if interrupt::requested() {
        return INTERRUPTED;
    }
    match result {
        Ok(built) if options.action == Action::Run => run(&built, options.verbose),
        Ok(built) => install(&built, options),
        Err(diagnostic) => fail(&[diagnostic], &source, options),
    }
}

/// Shows why a check or build failed. An older executable is never touched.
fn fail(diagnostics: &[Diagnostic], source: &SourceFile, options: &Options) -> i32 {
    let shown: Vec<String> = diagnostics
        .iter()
        .take(MAX_SHOWN)
        .map(|diagnostic| diagnostic.render(source))
        .collect();
    report(&shown.join("\n"));
    if diagnostics.len() > MAX_SHOWN {
        report(&format!(
            "\nعدد الأخطاء الأخرى التي لم تُعرض: {}\n",
            diagnostics.len() - MAX_SHOWN
        ));
    }
    note_old_output(options);
    FAILURE
}

fn unreadable(name: &str, error: &io::Error) -> Diagnostic {
    let reason = match error.kind() {
        io::ErrorKind::NotFound => "الملف غير موجود.".to_string(),
        _ => format!("السبب التقني: {error}"),
    };
    Diagnostic::global("T1006", format!("تعذرت قراءة «{}». {reason}", escape(name)))
}

fn compile(program: &Program, source: &SourceFile, verbose: bool) -> Result<Built, Diagnostic> {
    let result = driver::build(&aql::cgen::emit(program, source));
    if verbose {
        report(match &result {
            Ok(built) => &built.log,
            Err(error) => &error.log,
        });
    }
    result.map_err(|error| *error.diagnostic)
}

/// Runs only the executable that was just built, never one from an earlier build.
fn run(built: &Built, verbose: bool) -> i32 {
    match interrupt::run(&mut Command::new(built.executable())) {
        Ok(status) => status.code().unwrap_or_else(|| {
            if interrupt::requested() {
                INTERRUPTED
            } else {
                FAILURE
            }
        }),
        Err(error) => {
            report("خطأ [T1004]\nنجح البناء، لكن تعذر تشغيل البرنامج الناتج.\n");
            if verbose {
                report(&format!("{error}\n"));
            }
            FAILURE
        }
    }
}

fn install(built: &Built, options: &Options) -> i32 {
    let output = output_path(options);
    let shown = escape(&output.display().to_string());
    match built.install(&output) {
        Ok(()) => {
            report(&format!("تم إنشاء الملف التنفيذي: {shown}\n"));
            0
        }
        Err(error) => {
            report(&format!(
                "خطأ [T1005]\nتعذر حفظ الملف التنفيذي «{shown}». تأكد من وجود المجلد ومن أن البرنامج القديم لا يعمل الآن.\n"
            ));
            if options.verbose {
                report(&format!("{error}\n"));
            }
            note_old_output(options);
            FAILURE
        }
    }
}

fn output_path(options: &Options) -> PathBuf {
    let mut path = match &options.output {
        Some(output) => output.clone(),
        None => options.source.with_extension(""),
    };
    let runnable = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
    if cfg!(windows) && (options.output.is_none() || !runnable) {
        path.as_mut_os_string().push(".exe");
    }
    path
}

/// After a failed build an older executable stays in place, so say it is old.
fn note_old_output(options: &Options) {
    if options.action == Action::Build && !options.emit_c {
        let output = output_path(options);
        if output.is_file() {
            report(&format!(
                "تنبيه: الملف «{}» من بناء سابق ولم يتغير.\n",
                escape(&output.display().to_string())
            ));
        }
    }
}

fn is_source_name(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("aql"))
}

/// True for `folder/`, `.` and `..`, which leave no file name to create.
fn names_a_folder(output: &OsString) -> bool {
    let text = output.to_string_lossy();
    let last = text.rsplit(std::path::is_separator).next();
    matches!(last, Some("" | "." | ".."))
}

fn shown(text: &OsString) -> String {
    escape(&text.to_string_lossy())
}

/// Writes requested output to stdout.
fn print(text: &str) -> i32 {
    let mut stdout = io::stdout();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => 0,
        Err(_) => FAILURE,
    }
}

/// Writes messages for people to stderr. Nothing useful can be done if it fails.
fn report(text: &str) {
    let _ = io::stderr().write_all(text.as_bytes());
}
