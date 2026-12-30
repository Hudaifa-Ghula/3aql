//! JSON: the output of `aql check --json`, described in docs/diagnostics.md,
//! and the messages of the language server.

use std::fmt::Write;

use crate::diagnostics::{is_invisible, Diagnostic, Severity};
use crate::source::{SourceFile, Span};

/// One JSON array on one line, empty when there are no diagnostics.
pub fn render(diagnostics: &[Diagnostic], source: &SourceFile) -> String {
    let items: Vec<String> = diagnostics
        .iter()
        .map(|diagnostic| object(diagnostic, source))
        .collect();
    format!("[{}]\n", items.join(","))
}

fn object(diagnostic: &Diagnostic, source: &SourceFile) -> String {
    let severity = match diagnostic.severity {
        Severity::Error => "error",
    };
    let related = diagnostic.related.as_ref().map(|related| {
        format!(
            "{{\"message\":{},\"range\":{}}}",
            string(&related.message),
            range(related.span, source)
        )
    });
    let replacement = diagnostic.replacement.as_ref().map(|replacement| {
        format!(
            "{{\"range\":{},\"text\":{}}}",
            range(replacement.span, source),
            string(&replacement.text)
        )
    });
    format!(
        "{{\"code\":{},\"severity\":{},\"file\":{},\"range\":{},\"message\":{},\"related\":{},\"hint\":{},\"replacement\":{}}}",
        string(diagnostic.code),
        string(severity),
        string(&source.name),
        or_null(diagnostic.span.map(|span| range(span, source))),
        string(&diagnostic.message),
        or_null(related),
        or_null(diagnostic.hint.as_deref().map(string)),
        or_null(replacement),
    )
}

fn or_null(value: Option<String>) -> String {
    value.unwrap_or_else(|| "null".to_string())
}

fn range(span: Span, source: &SourceFile) -> String {
    let point = |offset| {
        let position = source.position(offset);
        format!(
            "{{\"offset\":{offset},\"line\":{},\"column\":{}}}",
            position.line, position.column
        )
    };
    format!(
        "{{\"start\":{},\"end\":{}}}",
        point(span.start),
        point(span.end)
    )
}

/// Invisible characters are escaped so they cannot reorder a displayed log.
pub fn string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if is_invisible(c) => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Boolean(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    pub fn get(&self, name: &str) -> Option<&Value> {
        match self {
            Value::Object(fields) => fields
                .iter()
                .find(|(field, _)| field == name)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }

    /// A whole number that is not negative.
    pub fn as_index(&self) -> Option<usize> {
        match self {
            Value::Number(value)
                if *value >= 0.0 && value.fract() == 0.0 && *value <= u32::MAX.into() =>
            {
                Some(*value as usize)
            }
            _ => None,
        }
    }

    pub fn render(&self) -> String {
        match self {
            Value::Null => "null".to_string(),
            Value::Boolean(value) => value.to_string(),
            Value::Number(value) => value.to_string(),
            Value::String(text) => string(text),
            Value::Array(items) => {
                let items: Vec<String> = items.iter().map(Value::render).collect();
                format!("[{}]", items.join(","))
            }
            Value::Object(fields) => {
                let fields = fields.iter();
                let fields: Vec<String> = fields
                    .map(|(name, value)| format!("{}:{}", string(name), value.render()))
                    .collect();
                format!("{{{}}}", fields.join(","))
            }
        }
    }
}

/// Deeper values are refused, so reading one cannot use up the stack.
const MAX_DEPTH: usize = 128;

/// Reads one JSON value, or `None` when the text is anything else.
pub fn parse(text: &str) -> Option<Value> {
    let mut reader = Reader { text, offset: 0 };
    let value = reader.value(0)?;
    reader.skip_blanks();
    (reader.offset == text.len()).then_some(value)
}

struct Reader<'a> {
    text: &'a str,
    offset: usize,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.offset..]
    }

    fn skip_blanks(&mut self) {
        let rest = self.rest();
        let blanks = rest.len() - rest.trim_start_matches([' ', '\t', '\n', '\r']).len();
        self.offset += blanks;
    }

    fn eat(&mut self, expected: &str) -> bool {
        self.skip_blanks();
        let found = self.rest().starts_with(expected);
        if found {
            self.offset += expected.len();
        }
        found
    }

    fn value(&mut self, depth: usize) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.skip_blanks();
        Some(match self.rest().bytes().next()? {
            b'"' => Value::String(self.string()?),
            b'[' => {
                self.offset += 1;
                let mut items = Vec::new();
                if !self.eat("]") {
                    loop {
                        items.push(self.value(depth + 1)?);
                        if self.eat("]") {
                            break;
                        }
                        self.eat(",").then_some(())?;
                    }
                }
                Value::Array(items)
            }
            b'{' => {
                self.offset += 1;
                let mut fields = Vec::new();
                if !self.eat("}") {
                    loop {
                        self.skip_blanks();
                        let name = self.string()?;
                        self.eat(":").then_some(())?;
                        fields.push((name, self.value(depth + 1)?));
                        if self.eat("}") {
                            break;
                        }
                        self.eat(",").then_some(())?;
                    }
                }
                Value::Object(fields)
            }
            b'-' | b'0'..=b'9' => {
                let rest = self.rest();
                let number = |c: char| c.is_ascii_digit() || "+-.eE".contains(c);
                let length = rest.find(|c| !number(c)).unwrap_or(rest.len());
                let value: f64 = rest[..length].parse().ok()?;
                self.offset += length;
                Value::Number(value)
            }
            _ if self.eat("true") => Value::Boolean(true),
            _ if self.eat("false") => Value::Boolean(false),
            _ if self.eat("null") => Value::Null,
            _ => return None,
        })
    }

    fn string(&mut self) -> Option<String> {
        self.eat("\"").then_some(())?;
        let mut out = String::new();
        loop {
            let rest = self.rest();
            let plain = rest.find(['"', '\\'])?;
            let after = rest[plain..].chars().next()?;
            out.push_str(&rest[..plain]);
            self.offset += plain + 1;
            if after == '"' {
                return Some(out);
            }
            let escaped = self.rest().chars().next()?;
            self.offset += escaped.len_utf8();
            out.push(match escaped {
                '"' | '\\' | '/' => escaped,
                'b' => '\u{8}',
                'f' => '\u{c}',
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'u' => self.unicode_escape()?,
                _ => return None,
            });
        }
    }

    /// Half of a pair alone becomes U+FFFD, which has the same length in
    /// UTF-16, so positions after it stay right.
    fn unicode_escape(&mut self) -> Option<char> {
        let first = self.unit()?;
        if (0xD800..0xDC00).contains(&first) && self.rest().starts_with("\\u") {
            let before = self.offset;
            self.offset += 2;
            let second = self.unit()?;
            if (0xDC00..0xE000).contains(&second) {
                let scalar = 0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00);
                return char::from_u32(scalar);
            }
            self.offset = before;
        }
        Some(char::from_u32(first).unwrap_or(char::REPLACEMENT_CHARACTER))
    }

    fn unit(&mut self) -> Option<u32> {
        let digits = self.rest().get(..4)?;
        let digits = digits
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
            .then_some(digits)?;
        let unit = u32::from_str_radix(digits, 16).ok()?;
        self.offset += 4;
        Some(unit)
    }
}
