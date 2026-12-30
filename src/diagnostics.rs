//! Structured diagnostics and the plain-text Arabic renderer.

use crate::source::{SourceFile, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
}

/// Another place that explains the problem, such as an opening bracket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Related {
    pub span: Span,
    pub message: String,
}

/// A safe edit: put `text` in place of `span`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    pub span: Span,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    /// Absent for problems with no source location, such as a missing toolchain.
    pub span: Option<Span>,
    pub message: String,
    pub related: Option<Box<Related>>,
    pub hint: Option<String>,
    pub replacement: Option<Box<Replacement>>,
}

impl Diagnostic {
    pub fn error(code: &'static str, span: Span, message: impl Into<String>) -> Self {
        Diagnostic {
            span: Some(span),
            ..Diagnostic::global(code, message)
        }
    }

    pub fn global(code: &'static str, message: impl Into<String>) -> Self {
        Diagnostic {
            code,
            severity: Severity::Error,
            span: None,
            message: message.into(),
            related: None,
            hint: None,
            replacement: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn with_related(mut self, span: Span, message: impl Into<String>) -> Self {
        self.related = Some(Box::new(Related {
            span,
            message: message.into(),
        }));
        self
    }

    pub fn with_replacement(mut self, span: Span, text: impl Into<String>) -> Self {
        self.replacement = Some(Box::new(Replacement {
            span,
            text: text.into(),
        }));
        self
    }

    pub fn render(&self, source: &SourceFile) -> String {
        let label = match self.severity {
            Severity::Error => "خطأ",
        };
        let mut out = format!("{label} [{}]", self.code);
        if let Some(span) = self.span {
            let position = source.position(span.start);
            out.push_str(&format!(
                " في {}، السطر {}، العمود {}",
                escape(&source.name),
                position.line,
                position.column
            ));
        }
        out.push('\n');
        out.push_str(&self.message);
        out.push('\n');
        if let Some(hint) = &self.hint {
            out.push_str(hint);
            out.push('\n');
        }
        out
    }
}

/// Characters that silently reorder surrounding text.
pub fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

pub fn is_invisible(c: char) -> bool {
    c.is_control()
        || is_bidi_control(c)
        || matches!(c, '\u{00AD}' | '\u{200B}'..='\u{200D}' | '\u{2028}' | '\u{2029}' | '\u{2060}'..='\u{2064}' | '\u{FEFF}')
}

/// Makes user text safe to show: invisible characters become `U+XXXX`.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if is_invisible(c) {
            out.push_str(&format!("U+{:04X}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

/// Escaped source excerpt, shortened so one long token cannot flood the terminal.
pub fn excerpt(text: &str) -> String {
    const LIMIT: usize = 40;
    let mut out = escape(&text.chars().take(LIMIT).collect::<String>());
    if text.chars().nth(LIMIT).is_some() {
        out.push('…');
    }
    out
}
