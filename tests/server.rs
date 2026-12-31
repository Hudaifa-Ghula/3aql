//! `aql lsp`, driven with the messages an editor sends.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Stdio};

use aql::json::{parse, string, Value};
use common::*;

const URI: &str = "file:///d%3A/%D9%85%D8%AC%D9%84%D8%AF/main.aql";

struct Editor {
    server: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    last: u32,
}

impl Editor {
    fn new() -> Self {
        let mut server = aql(["lsp"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        Editor {
            input: server.stdin.take().unwrap(),
            output: BufReader::new(server.stdout.take().unwrap()),
            server,
            last: 0,
        }
    }

    fn ready() -> Self {
        let mut editor = Editor::new();
        editor.request("initialize", r#"{"capabilities":{}}"#);
        editor.notify("initialized", "{}");
        editor
    }

    fn send(&mut self, content: &str) {
        let length = content.len();
        write!(self.input, "Content-Length: {length}\r\n\r\n{content}").unwrap();
        self.input.flush().unwrap();
    }

    fn notify(&mut self, method: &str, parameters: &str) {
        self.send(&format!(
            r#"{{"jsonrpc":"2.0","method":"{method}","params":{parameters}}}"#
        ));
    }

    fn receive(&mut self) -> Value {
        let mut header = String::new();
        self.output.read_line(&mut header).unwrap();
        let length = header.trim().strip_prefix("Content-Length: ").unwrap();
        let mut content = vec![0; length.parse::<usize>().unwrap() + 2];
        self.output.read_exact(&mut content).unwrap();
        parse(std::str::from_utf8(&content[2..]).unwrap()).unwrap()
    }

    /// Returns the whole answer.
    fn request(&mut self, method: &str, parameters: &str) -> Value {
        self.last += 1;
        let id = self.last;
        self.send(&format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{parameters}}}"#
        ));
        loop {
            let answer = self.receive();
            if answer.get("id").is_some() {
                assert_eq!(answer.get("id").unwrap().as_index(), Some(id as usize));
                return answer;
            }
        }
    }

    fn open(&mut self, text: &str) {
        self.notify(
            "textDocument/didOpen",
            &format!(
                r#"{{"textDocument":{{"uri":"{URI}","languageId":"aql","version":1,"text":{}}}}}"#,
                string(text)
            ),
        );
    }

    fn change(&mut self, version: u32, text: &str) {
        self.notify(
            "textDocument/didChange",
            &format!(
                r#"{{"textDocument":{{"uri":"{URI}","version":{version}}},"contentChanges":[{{"text":{}}}]}}"#,
                string(text)
            ),
        );
    }

    /// Diagnostics of the next report, as "code line:start-end".
    fn reported(&mut self) -> (Option<usize>, Vec<String>) {
        let message = self.receive();
        assert_eq!(
            field(&message, "method").as_str(),
            Some("textDocument/publishDiagnostics")
        );
        let parameters = field(&message, "params");
        assert_eq!(field(parameters, "uri").as_str(), Some(URI));
        let items = field(parameters, "diagnostics").as_array().unwrap();
        let shown = items.iter().map(|item| {
            let (start, end) = (path(item, "range.start"), path(item, "range.end"));
            assert_eq!(field(start, "line"), field(end, "line"));
            format!(
                "{} {}:{}-{}",
                field(item, "code").as_str().unwrap(),
                field(start, "line").render(),
                field(start, "character").render(),
                field(end, "character").render()
            )
        });
        let version = parameters.get("version").and_then(Value::as_index);
        (version, shown.collect())
    }

    /// Names offered where `|` is.
    fn completions(&mut self, text: &str) -> Vec<String> {
        let at = text.find('|').unwrap();
        let line = text[..at].matches('\n').count();
        let start = text[..at].rfind('\n').map_or(0, |start| start + 1);
        let column = text[start..at].encode_utf16().count();
        self.open(&text.replacen('|', "", 1));
        let answer = self.request(
            "textDocument/completion",
            &format!(
                r#"{{"textDocument":{{"uri":"{URI}"}},"position":{{"line":{line},"character":{column}}}}}"#
            ),
        );
        let items = field(&answer, "result").as_array().unwrap();
        let label = |item| field(item, "label").as_str().unwrap().to_string();
        items.iter().map(label).collect()
    }
}

#[track_caller]
fn field<'a>(value: &'a Value, name: &str) -> &'a Value {
    let found = value.get(name);
    found.unwrap_or_else(|| panic!("{name}: {}", value.render()))
}

#[track_caller]
fn path<'a>(value: &'a Value, names: &str) -> &'a Value {
    names.split('.').fold(value, field)
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

#[test]
fn starts_and_stops_as_the_protocol_says() {
    let mut editor = Editor::new();
    let early = editor.request("textDocument/completion", "{}");
    assert_eq!(path(&early, "error.code").render(), "-32002");
    let answer = editor.request("initialize", r#"{"capabilities":{}}"#);
    let capabilities = path(&answer, "result.capabilities");
    assert_eq!(
        field(capabilities, "positionEncoding").as_str(),
        Some("utf-16")
    );
    let unknown = editor.request("textDocument/rename", "{}");
    assert_eq!(path(&unknown, "error.code").render(), "-32601");
    editor.notify("$/unknown", "{}");
    editor.send("{not json");
    assert_eq!(path(&editor.receive(), "error.code").render(), "-32700");
    assert_eq!(
        field(&editor.request("shutdown", "null"), "result"),
        &Value::Null
    );
    editor.notify("exit", "null");
    assert_eq!(editor.server.wait().unwrap().code(), Some(0));

    // Closing the connection also ends the server, as a failure.
    let mut editor = Editor::ready();
    let mut other = aql(["lsp"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    assert_eq!(other.wait().unwrap().code(), Some(1));
    editor.notify("exit", "null");
    assert_eq!(editor.server.wait().unwrap().code(), Some(1));
}

/// The example of the display protocol. The editor and the command line name
/// the same place, although they count columns differently after the emoji.
#[test]
fn reports_what_the_command_line_reports() {
    let wrong = "متغير student = 12\nاطبع(\"الدرجة (١٢)، score = {student}\")\n\
                 اطبع(\"🧪 النتيجة\"، studnet)\n";
    let mut editor = Editor::ready();
    editor.open(wrong);
    assert_eq!(
        editor.reported(),
        (Some(1), vec!["E2001 2:19-26".to_string()])
    );
    let folder = Folder::new();
    let main = folder.file("main.aql", wrong);
    let output = aql_on("check", &main).output().unwrap();
    assert!(assert_output(&output, 1, "").contains("السطر 3، العمود 19"));

    // Unsaved text is what counts.
    editor.change(2, &wrong.replace("studnet", "student"));
    assert_eq!(editor.reported(), (Some(2), vec![]));
    editor.change(3, "اطبع(\"س\r\nاطبع(1 / )");
    let expected = vec!["E4004 0:5-7".to_string(), "E3001 1:9-10".to_string()];
    assert_eq!(editor.reported(), (Some(3), expected));
    editor.notify(
        "textDocument/didClose",
        &format!(r#"{{"textDocument":{{"uri":"{URI}"}}}}"#),
    );
    assert_eq!(editor.reported(), (None, vec![]));
}

#[test]
fn offers_safe_edits() {
    let mut editor = Editor::ready();
    editor.open("أذا صحيح\nانهاء اذا\n");
    let answer = editor.request(
        "textDocument/codeAction",
        &format!(
            r#"{{"textDocument":{{"uri":"{URI}"}},"range":{{"start":{{"line":0,"character":1}},"end":{{"line":0,"character":1}}}},"context":{{"diagnostics":[]}}}}"#
        ),
    );
    let actions = field(&answer, "result").as_array().unwrap();
    assert_eq!(actions.len(), 1, "{}", answer.render());
    let edit = &path(&actions[0], "edit.changes")
        .get(URI)
        .unwrap()
        .as_array()
        .unwrap()[0];
    assert_eq!(field(edit, "newText").as_str(), Some("اذا"));
    assert_eq!(path(edit, "range.end.character").as_index(), Some(3));
}

#[test]
fn completes_names_in_reach() {
    let mut editor = Editor::ready();
    let program = |at: &str| {
        "متغير خارجي = 1
دالة جمع(أول: عدد، ثاني: عدد)
  متغير داخلي = أول
  @1
انهاء دالة
كرر عداد من 1 الى 3
  متغير محلي = \"س\"
  اذا صحيح
    متغير أعمق = 1
  والا
    @2
  انهاء اذا
  @3
انهاء كرر
@4
ثابت متأخر = 2
"
        .replace(at, "|")
        .replace("@1", "")
        .replace("@2", "")
        .replace("@3", "")
        .replace("@4", "")
    };
    let names = [
        "خارجي",
        "جمع",
        "أول",
        "ثاني",
        "داخلي",
        "عداد",
        "محلي",
        "أعمق",
        "متأخر",
    ];
    for (at, expected) in [
        ("@1", vec!["داخلي", "أول", "ثاني", "جمع"]),
        ("@2", vec!["محلي", "عداد", "خارجي", "جمع"]),
        ("@3", vec!["محلي", "عداد", "خارجي", "جمع"]),
        ("@4", vec!["خارجي", "جمع"]),
    ] {
        let offered = editor.completions(&program(at));
        let own: Vec<_> = offered
            .iter()
            .filter(|name| names.contains(&name.as_str()))
            .collect();
        assert_eq!(own, expected, "{at}");
        assert!(offered.contains(&"انهاء".to_string()) && offered.contains(&"طول".to_string()));
    }
}

/// Completion works while the program has errors, and stays quiet where no
/// name or keyword belongs.
#[test]
fn completes_unfinished_lines() {
    let mut editor = Editor::ready();
    let start = "متغير 🧪 = ;\nمتغير درجة = 5\nكرر 3 مرات\n";
    for (line, offered) in [
        ("اطبع(در|", true),
        ("اطبع(\"🧪 {در|", true),
        ("اطبع(\"🧪 {در|}\")", true),
        ("اطبع('\"'، در|", true),
        ("اطبع(\"در|", false),
        ("اطبع(\"{{در|", false),
        ("اطبع(\"\\\"در|", false),
        ("اطبع(1) # در|", false),
        ("متغير در|", false),
    ] {
        let names = editor.completions(&format!("{start}{line}"));
        assert_eq!(
            names.contains(&"درجة".to_string()),
            offered,
            "{line}: {names:?}"
        );
        assert_eq!(names.is_empty(), !offered, "{line}: {names:?}");
    }
    for line in [
        "متغير س: ع|",
        "دالة ف(س: |",
        "دالة ف() -> |",
        "متغير س: قائمة<|",
    ] {
        let names = editor.completions(&format!("{start}{line}"));
        assert_eq!(
            names,
            ["عدد", "عشري", "منطقي", "نص", "حرف", "قائمة"],
            "{line}"
        );
    }
    // The name on the line itself is offered only after it exists.
    assert!(!editor.completions("متغير س = |").contains(&"س".to_string()));
}

/// In a class only its own words fit, and its accessors see `القيمة`.
#[test]
fn completes_classes() {
    let mut editor = Editor::ready();
    let class = "متغير خارجي = 1
صنف حساب
  @1
  رصيد: @2
    قراءة
      ناتج @3
    انهاء قراءة
    @4
    تعديل(جديد)
      @5
    انهاء تعديل
  انهاء خاصية
انهاء صنف
متغير س = @6";
    let own = [
        "خاص",
        "ثابت",
        "خاصية",
        "صنف",
        "قراءة",
        "تعديل",
        "القيمة",
        "جديد",
        "خارجي",
        "حساب",
        "نص",
        "اطبع",
    ];
    for (at, expected) in [
        ("@1", vec!["خاص", "ثابت", "صنف"]),
        ("@2", vec!["حساب", "نص"]),
        (
            "@3",
            vec!["قراءة", "القيمة", "حساب", "نص", "اطبع", "ثابت", "صنف"],
        ),
        ("@4", vec!["قراءة", "تعديل", "خاصية"]),
        (
            "@5",
            vec![
                "تعديل",
                "القيمة",
                "جديد",
                "حساب",
                "نص",
                "اطبع",
                "ثابت",
                "صنف",
            ],
        ),
        ("@6", vec!["خارجي", "حساب", "نص", "اطبع", "ثابت", "صنف"]),
    ] {
        let text = class.replace(at, "|").replace("رصيد: @2", "رصيد: عدد");
        let text = ["@1", "@3", "@4", "@5", "@6"]
            .iter()
            .fold(text, |text, mark| text.replace(mark, ""));
        let mut offered = editor.completions(&text);
        offered.retain(|name| own.contains(&name.as_str()));
        let mut expected = expected;
        offered.sort();
        expected.sort();
        assert_eq!(offered, expected, "{at}");
    }
    // The first accessor of a property, and not of one that has them.
    for (start, expected) in [
        ("س: عدد\n", true),
        ("س: عدد\nص: نص\n\n", true),
        ("", false),
        ("س: عدد\nقراءة\nناتج 1\nانهاء قراءة\nانهاء خاصية\n", false),
    ] {
        for line in ["قر|", "|"] {
            let offered = editor.completions(&format!("صنف حساب\n{start}{line}\nانهاء صنف"));
            for word in ["قراءة", "تعديل"] {
                assert_eq!(
                    offered.contains(&word.to_string()),
                    expected,
                    "{start}{line}"
                );
            }
        }
    }
    // Unfinished classes too.
    let offered = editor.completions("صنف حساب\n  |");
    assert!(offered.contains(&"خاص".to_string()), "{offered:?}");
    assert!(editor.completions("صنف |").is_empty());
}

/// What the commands of the extension ask for.
#[test]
fn answers_the_extension() {
    let mut editor = Editor::ready();
    editor.open("صنف أ\nاسم: نص\nانهاء صنف\nمتغير س = أ(\"🧪\")\nاطبع(\"🧪\"، س)\n");
    let at = |version: u32, line: u32, from: u32, to: u32| {
        format!(
            r#""textDocument":{{"uri":"{URI}","version":{version}}},"range":{{"start":{{"line":{line},"character":{from}}},"end":{{"line":{line},"character":{to}}}}}"#
        )
    };
    let answer = editor.request("aql/members", &format!("{{{}}}", at(1, 4, 11, 12)));
    let property = &path(&answer, "result.properties").as_array().unwrap()[0];
    assert_eq!(field(property, "text").as_str(), Some("اسم.س"));
    assert_eq!(field(property, "type").as_str(), Some("نص"));
    assert_eq!(
        path(&answer, "result.range.start.character").as_index(),
        Some(11)
    );

    let answer = editor.request(
        "aql/classParts",
        &format!(r#"{{{},"wanted":[0]}}"#, at(1, 1, 0, 0)),
    );
    let missing = path(&answer, "result.missing").as_array().unwrap();
    let kinds: Vec<_> = missing
        .iter()
        .map(|part| field(part, "kind").as_str())
        .collect();
    assert_eq!(kinds, [Some("getter"), Some("setter"), Some("object")]);
    let edit = &path(&answer, "result.edits").as_array().unwrap()[0];
    assert_eq!(path(edit, "range.start.line").as_index(), Some(1));
    assert_eq!(
        field(edit, "newText").as_str(),
        Some("\n    قراءة\n        ناتج القيمة\n    انهاء قراءة\nانهاء خاصية")
    );

    // The text that the user saw is no longer there.
    for method in ["aql/members", "aql/classParts"] {
        let answer = editor.request(method, &format!("{{{}}}", at(7, 4, 11, 12)));
        assert!(path(&answer, "result.problem")
            .as_str()
            .unwrap()
            .contains("تغيّر"));
    }
    let position =
        format!(r#"{{"textDocument":{{"uri":"{URI}"}},"position":{{"line":4,"character":11}}}}"#);
    let answer = editor.request("textDocument/hover", &position);
    assert_eq!(
        path(&answer, "result.contents.value").as_str(),
        Some("\u{2067}متغير س: أ\u{2069}")
    );
    assert_eq!(
        path(&answer, "result.range.end.character").as_index(),
        Some(12)
    );
}

/// Every position in a program, also outside it, gets an answer.
#[test]
fn survives_any_position() {
    let mut editor = Editor::ready();
    editor.open("متغير 🧪س = \"{\r\nدالة ف(\n\n\"\n");
    for line in 0..7 {
        for character in 0..16 {
            editor.request(
                "textDocument/completion",
                &format!(
                    r#"{{"textDocument":{{"uri":"{URI}"}},"position":{{"line":{line},"character":{character}}}}}"#
                ),
            );
        }
    }
}

#[test]
fn reads_and_writes_json() {
    let text = r#" { "a" : [ 1 , -2.5e1 , true , null , "\u0633\ud83e\uddea\n\/" ] , "b" : { } } "#;
    let value = parse(text).unwrap();
    assert_eq!(
        value.render(),
        "{\"a\":[1,-25,true,null,\"س🧪\\u000a/\"],\"b\":{}}"
    );
    assert_eq!(parse(&value.render()), Some(value));
    assert_eq!(
        parse(r#""\ud83ex""#),
        Some(Value::String("\u{FFFD}x".into()))
    );
    for bad in [
        "", "{", "[1,]", "{\"a\"}", "\"a", "\"\\u12", "1 2", "nul", "'a'", "\"\\x\"",
    ] {
        assert_eq!(parse(bad), None, "{bad}");
    }
    assert_eq!(parse(&"[".repeat(100_000)), None);
}
