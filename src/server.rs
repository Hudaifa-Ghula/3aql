//! Language server over stdin and stdout, for `aql lsp`.
//!
//! It keeps the text of each open file as the editor has it, saved or not, and
//! reports what `aql check` would report. It never builds or runs a program.

use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use crate::class_parts::{self, Kind};
use crate::diagnostics::Diagnostic;
use crate::editor::{self, SymbolKind};
use crate::json::{self, string, Value};
use crate::source::{SourceFile, Span};

const PARSE_ERROR: i32 = -32700;
const INVALID_REQUEST: i32 = -32600;
const METHOD_NOT_FOUND: i32 = -32601;
const INVALID_PARAMS: i32 = -32602;
const NOT_INITIALIZED: i32 = -32002;

/// A longer message is not a program that someone is editing.
const MAX_MESSAGE: usize = 64 * 1024 * 1024;

struct Document {
    /// As the editor sent it, to return with the diagnostics.
    version: Option<String>,
    source: SourceFile,
    diagnostics: Vec<Diagnostic>,
    /// The text changed after the last check.
    changed: bool,
}

#[derive(PartialEq, Eq)]
enum State {
    New,
    Ready,
    ShutDown,
}

struct Server<'a> {
    out: &'a mut dyn Write,
    state: State,
    documents: BTreeMap<String, Document>,
}

/// Serves one editor until it says `exit` or closes stdin. Returns the exit
/// status that the protocol asks for.
pub fn serve(input: impl BufRead + Send + 'static, out: &mut dyn Write) -> io::Result<i32> {
    let (sender, messages) = mpsc::channel();
    // Read on its own thread, so that newer text can replace waiting work.
    thread::spawn(move || {
        let mut input = input;
        while let Ok(Some(message)) = read_message(&mut input) {
            if sender.send(message).is_err() {
                break;
            }
        }
    });
    let mut server = Server {
        out,
        state: State::New,
        documents: BTreeMap::new(),
    };
    server.run(&messages)
}

/// The next message, or `None` at the end of the input.
fn read_message(input: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let invalid = |text: &str| io::Error::new(io::ErrorKind::InvalidData, text.to_string());
    let mut length = None;
    loop {
        let mut line = Vec::new();
        // No header line is long.
        if io::Read::take(&mut *input, 8192).read_until(b'\n', &mut line)? == 0 {
            return Ok(None);
        }
        let line = String::from_utf8_lossy(&line);
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<usize>().ok();
            }
        }
    }
    let length = length
        .filter(|length| *length <= MAX_MESSAGE)
        .ok_or_else(|| invalid("Content-Length"))?;
    let mut message = vec![0; length];
    input.read_exact(&mut message)?;
    Ok(Some(message))
}

impl Server<'_> {
    fn run(&mut self, messages: &Receiver<Vec<u8>>) -> io::Result<i32> {
        loop {
            // Check the changed files only once nothing else is waiting.
            let message = match messages.try_recv() {
                Ok(message) => message,
                Err(_) => {
                    self.check_changed()?;
                    match messages.recv() {
                        Ok(message) => message,
                        // The editor went away without `exit`.
                        Err(_) => return Ok(1),
                    }
                }
            };
            let text = String::from_utf8_lossy(&message);
            let Some(message) = json::parse(&text) else {
                self.fail("null", PARSE_ERROR, "Invalid JSON")?;
                continue;
            };
            let Some(method) = message.get("method").and_then(Value::as_str) else {
                // An answer to a request; this server sends none.
                continue;
            };
            if method == "exit" {
                return Ok(i32::from(self.state != State::ShutDown));
            }
            let parameters = message.get("params").unwrap_or(&Value::Null);
            match message.get("id").map(Value::render) {
                Some(id) => self.request(&id, method, parameters)?,
                None if self.state == State::Ready => self.notification(method, parameters)?,
                None => {}
            }
        }
    }

    fn send(&mut self, content: &str) -> io::Result<()> {
        write!(
            self.out,
            "Content-Length: {}\r\n\r\n{content}",
            content.len()
        )?;
        self.out.flush()
    }

    fn answer(&mut self, id: &str, result: &str) -> io::Result<()> {
        self.send(&format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}"
        ))
    }

    fn fail(&mut self, id: &str, code: i32, message: &str) -> io::Result<()> {
        self.send(&format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":{code},\"message\":{}}}}}",
            string(message)
        ))
    }

    fn request(&mut self, id: &str, method: &str, parameters: &Value) -> io::Result<()> {
        match (&self.state, method) {
            (State::New, "initialize") => {
                self.state = State::Ready;
                // Positions count UTF-16 units, which every editor supports.
                self.answer(
                    id,
                    &format!(
                        "{{\"capabilities\":{{\"positionEncoding\":\"utf-16\",\
                         \"textDocumentSync\":{{\"openClose\":true,\"change\":1}},\
                         \"completionProvider\":{{\"triggerCharacters\":[\".\"]}},\
                         \"hoverProvider\":true,\
                         \"codeActionProvider\":{{\"codeActionKinds\":[\"quickfix\"]}}}},\
                         \"serverInfo\":{{\"name\":\"aql\",\"version\":{}}}}}",
                        string(env!("CARGO_PKG_VERSION"))
                    ),
                )
            }
            (State::New, _) => self.fail(id, NOT_INITIALIZED, "Not initialized"),
            (State::ShutDown, _) | (_, "initialize") => {
                self.fail(id, INVALID_REQUEST, "Not allowed now")
            }
            (State::Ready, "shutdown") => {
                self.state = State::ShutDown;
                self.answer(id, "null")
            }
            (State::Ready, "textDocument/completion") => match self.completion(parameters) {
                Some(items) => self.answer(id, &items),
                None => self.fail(id, INVALID_PARAMS, "Unknown document or position"),
            },
            (State::Ready, "textDocument/hover") => match self.hover(parameters) {
                Some(shown) => self.answer(id, &shown),
                None => self.fail(id, INVALID_PARAMS, "Unknown document or position"),
            },
            // These two are for the commands of the extension.
            (State::Ready, "aql/members") => match self.members(parameters) {
                Some(members) => self.answer(id, &members),
                None => self.fail(id, INVALID_PARAMS, "Unknown document or range"),
            },
            (State::Ready, "aql/classParts") => match self.class_parts(parameters) {
                Some(parts) => self.answer(id, &parts),
                None => self.fail(id, INVALID_PARAMS, "Unknown document or range"),
            },
            (State::Ready, "textDocument/codeAction") => {
                self.check_changed()?;
                match self.fixes(parameters) {
                    Some(actions) => self.answer(id, &actions),
                    None => self.fail(id, INVALID_PARAMS, "Unknown document or range"),
                }
            }
            (State::Ready, _) => self.fail(id, METHOD_NOT_FOUND, "Unknown method"),
        }
    }

    fn notification(&mut self, method: &str, parameters: &Value) -> io::Result<()> {
        let document = parameters.get("textDocument");
        let field = |name| document.and_then(|document| document.get(name));
        let Some(uri) = field("uri").and_then(Value::as_str) else {
            return Ok(());
        };
        let text = match method {
            "textDocument/didOpen" => field("text"),
            // The server asks for the whole text, in the last change.
            "textDocument/didChange" => parameters
                .get("contentChanges")
                .and_then(Value::as_array)
                .and_then(|changes| changes.last())
                .and_then(|change| change.get("text")),
            "textDocument/didClose" => {
                self.documents.remove(uri);
                return self.publish(uri, None, "[]");
            }
            _ => None,
        };
        if let Some(text) = text.and_then(Value::as_str) {
            self.documents.insert(
                uri.to_string(),
                Document {
                    version: field("version").map(Value::render),
                    source: SourceFile::new(uri, text.as_bytes().to_vec()),
                    diagnostics: Vec::new(),
                    changed: true,
                },
            );
        }
        Ok(())
    }

    fn check_changed(&mut self) -> io::Result<()> {
        let mut results = Vec::new();
        for (uri, document) in &mut self.documents {
            if std::mem::take(&mut document.changed) {
                document.diagnostics = crate::check(&document.source).err().unwrap_or_default();
                let items: Vec<String> = document
                    .diagnostics
                    .iter()
                    .map(|diagnostic| shown(diagnostic, uri, &document.source))
                    .collect();
                results.push((
                    uri.clone(),
                    document.version.clone(),
                    format!("[{}]", items.join(",")),
                ));
            }
        }
        for (uri, version, items) in results {
            self.publish(&uri, version.as_deref(), &items)?;
        }
        Ok(())
    }

    fn publish(&mut self, uri: &str, version: Option<&str>, items: &str) -> io::Result<()> {
        let version = version.map_or(String::new(), |version| format!("\"version\":{version},"));
        self.send(&format!(
            "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/publishDiagnostics\",\
             \"params\":{{\"uri\":{},{version}\"diagnostics\":{items}}}}}",
            string(uri)
        ))
    }

    fn document(&self, parameters: &Value) -> Option<(&str, &Document)> {
        let uri = parameters.get("textDocument")?.get("uri")?.as_str()?;
        let (uri, document) = self.documents.get_key_value(uri)?;
        Some((uri, document))
    }

    fn completion(&self, parameters: &Value) -> Option<String> {
        let (_, document) = self.document(parameters)?;
        let source = &document.source;
        let offset = offset(parameters.get("position")?, source)?;
        let program = crate::parse(source).program;
        let found = editor::completions(source.text().ok()?, &program, offset);
        let edited = range(found.word, source);
        let items: Vec<String> = found
            .symbols
            .iter()
            .enumerate()
            .map(|(order, symbol)| {
                let (kind, detail) = match symbol.kind {
                    SymbolKind::Function => (3, "دالة"),
                    SymbolKind::Variable => (6, "متغير"),
                    SymbolKind::Type => (7, "نوع"),
                    SymbolKind::Keyword => (14, "كلمة محجوزة"),
                    SymbolKind::Constant => (21, "ثابت"),
                };
                let name = string(&symbol.name);
                let detail = match &symbol.ty {
                    Some(ty) => format!("{detail}: {ty}"),
                    None => detail.to_string(),
                };
                format!(
                    "{{\"label\":{name},\"kind\":{kind},\"detail\":{},\"sortText\":\"{order:05}\",\
                     \"textEdit\":{{\"range\":{edited},\"newText\":{name}}}}}",
                    string(&detail)
                )
            })
            .collect();
        Some(format!("[{}]", items.join(",")))
    }

    fn hover(&self, parameters: &Value) -> Option<String> {
        let (_, document) = self.document(parameters)?;
        let source = &document.source;
        let offset = offset(parameters.get("position")?, source)?;
        let program = crate::parse(source).program;
        let Some((span, text)) = editor::hover(source.text().ok()?, &program, offset) else {
            return Some("null".to_string());
        };
        Some(format!(
            "{{\"contents\":{{\"kind\":\"plaintext\",\"value\":{}}},\"range\":{}}}",
            string(&from_the_right(&text)),
            range(span, source)
        ))
    }

    /// The document and range of a command, or what to tell the user when the
    /// text is no longer the one they saw.
    fn selection(&self, parameters: &Value) -> Option<Result<(&SourceFile, Span), String>> {
        let (_, document) = self.document(parameters)?;
        let version = parameters.get("textDocument")?.get("version");
        if version.is_some_and(|version| Some(version.render()) != document.version) {
            return Some(Err("تغيّر الملف. أعد المحاولة.".to_string()));
        }
        let source = &document.source;
        let wanted = parameters.get("range")?;
        let start = offset(wanted.get("start")?, source)?;
        let end = offset(wanted.get("end")?, source)?;
        Some(Ok((source, Span::new(start, end.max(start)))))
    }

    /// The properties that can be written before the selected object.
    fn members(&self, parameters: &Value) -> Option<String> {
        let found = self.selection(parameters)?.and_then(|(source, selected)| {
            let text = source.text().map_err(|error| error.message)?;
            let program = crate::parse(source).program;
            let members = editor::members(text, &program, selected)?;
            let properties = members.properties.iter().map(|property| {
                format!(
                    "{{\"name\":{},\"type\":{},\"text\":{}}}",
                    string(&property.name),
                    string(&property.ty),
                    string(&format!("{}.{}", property.name, members.written))
                )
            });
            let properties: Vec<String> = properties.collect();
            Ok(format!(
                "{{\"range\":{},\"properties\":[{}]}}",
                range(members.object, source),
                properties.join(",")
            ))
        });
        Some(found.unwrap_or_else(problem))
    }

    /// The parts that can be added to the selected class, and the edits that add
    /// those in `wanted`.
    fn class_parts(&self, parameters: &Value) -> Option<String> {
        let wanted = parameters.get("wanted").and_then(Value::as_array);
        let wanted: Vec<usize> = (wanted.unwrap_or(&[]).iter())
            .filter_map(Value::as_index)
            .collect();
        let found = self.selection(parameters)?.and_then(|(source, selected)| {
            let text = source.text().map_err(|error| error.message)?;
            let parsed = crate::parse(source);
            let parts = class_parts::missing(text, &parsed, selected)?;
            let edits = class_parts::insertions(text, &parsed, selected, &wanted)?;
            let missing = parts.missing.iter().map(|part| {
                let kind = match part.kind {
                    Kind::Getter => "getter",
                    Kind::Setter => "setter",
                    Kind::Object => "object",
                };
                format!(
                    "{{\"kind\":\"{kind}\",\"name\":{},\"selected\":{}}}",
                    string(&part.name),
                    part.selected
                )
            });
            let missing: Vec<String> = missing.collect();
            let edits = edits.iter().map(|(at, text)| {
                let place = range(Span::new(*at, *at), source);
                format!("{{\"range\":{place},\"newText\":{}}}", string(text))
            });
            let edits: Vec<String> = edits.collect();
            Ok(format!(
                "{{\"class\":{},\"missing\":[{}],\"edits\":[{}]}}",
                string(&parts.class),
                missing.join(","),
                edits.join(",")
            ))
        });
        Some(found.unwrap_or_else(problem))
    }

    /// The safe edits of the diagnostics in a range.
    fn fixes(&self, parameters: &Value) -> Option<String> {
        let (uri, document) = self.document(parameters)?;
        let source = &document.source;
        let wanted = parameters.get("range")?;
        let start = offset(wanted.get("start")?, source)?;
        let end = offset(wanted.get("end")?, source)?;
        let mut actions = Vec::new();
        for diagnostic in &document.diagnostics {
            let (Some(span), Some(replacement)) = (diagnostic.span, &diagnostic.replacement) else {
                continue;
            };
            if span.end < start || end < span.start {
                continue;
            }
            let title = if replacement.text.is_empty() {
                "احذف المحرف الخفي".to_string()
            } else {
                format!("اكتب «{}»", replacement.text)
            };
            actions.push(format!(
                "{{\"title\":{},\"kind\":\"quickfix\",\"isPreferred\":true,\"diagnostics\":[{}],\
                 \"edit\":{{\"changes\":{{{}:[{{\"range\":{},\"newText\":{}}}]}}}}}}",
                string(&title),
                shown(diagnostic, uri, source),
                string(uri),
                range(replacement.span, source),
                string(&replacement.text)
            ));
        }
        Some(format!("[{}]", actions.join(",")))
    }
}

/// What to tell the user when a command cannot go on.
fn problem(message: String) -> String {
    format!("{{\"problem\":{}}}", string(&message))
}

/// Editors lay their boxes and lists out from left to right, which turns a
/// sentence around at every Latin name and moves its last sign to the front.
/// The marks make each line read from the right, wherever it is shown.
fn from_the_right(text: &str) -> String {
    let lines: Vec<_> = text
        .lines()
        .map(|line| format!("\u{2067}{line}\u{2069}"))
        .collect();
    lines.join("\n")
}

fn shown(diagnostic: &Diagnostic, uri: &str, source: &SourceFile) -> String {
    let mut message = diagnostic.message.clone();
    if let Some(hint) = &diagnostic.hint {
        message.push('\n');
        message.push_str(hint);
    }
    let related = diagnostic
        .related
        .as_ref()
        .map_or(String::new(), |related| {
            format!(
            ",\"relatedInformation\":[{{\"location\":{{\"uri\":{},\"range\":{}}},\"message\":{}}}]",
            string(uri),
            range(related.span, source),
            string(&from_the_right(&related.message))
        )
        });
    format!(
        "{{\"range\":{},\"severity\":1,\"code\":{},\"source\":\"aql\",\"message\":{}{related}}}",
        range(diagnostic.span.unwrap_or(Span::new(0, 0)), source),
        string(diagnostic.code),
        string(&from_the_right(&message))
    )
}

fn range(span: Span, source: &SourceFile) -> String {
    let point = |offset| {
        let position = source.position_utf16(offset);
        format!(
            "{{\"line\":{},\"character\":{}}}",
            position.line, position.column
        )
    };
    format!(
        "{{\"start\":{},\"end\":{}}}",
        point(span.start),
        point(span.end)
    )
}

fn offset(position: &Value, source: &SourceFile) -> Option<usize> {
    let line = position.get("line")?.as_index()?;
    let character = position.get("character")?.as_index()?;
    source.offset_utf16(line, character)
}
