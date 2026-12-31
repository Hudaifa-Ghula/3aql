//! Tokens of the MVP grammar, with exact byte spans.

use crate::diagnostics::{excerpt, is_bidi_control, Diagnostic};
use crate::identifier_tables;
use crate::source::{Span, BOM};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    Let,
    Constant,
    If,
    Else,
    End,
    While,
    Repeat,
    Times,
    From,
    To,
    Step,
    For,
    In,
    Function,
    Class,
    Return,
    Reference,
    And,
    Or,
    Not,
    True,
    False,
    Nothing,
    /// These three are ordinary names outside classes. The lexer never gives
    /// them; the parser does.
    Property,
    Getter,
    Setter,
}

use Keyword::*;

/// The taught spelling of each keyword.
const KEYWORDS: &[(&str, Keyword)] = &[
    ("متغير", Let),
    ("ثابت", Constant),
    ("اذا", If),
    ("والا", Else),
    ("انهاء", End),
    ("طالما", While),
    ("كرر", Repeat),
    ("مرات", Times),
    ("من", From),
    ("الى", To),
    ("بخطوة", Step),
    ("لكل", For),
    ("في", In),
    ("دالة", Function),
    ("صنف", Class),
    ("ناتج", Return),
    ("مرجع", Reference),
    ("و", And),
    ("او", Or),
    ("ليس", Not),
    ("صحيح", True),
    ("خطأ", False),
    ("لاشيء", Nothing),
];

/// Words that only have a meaning inside a class.
const CLASS_WORDS: &[(&str, Keyword)] =
    &[("خاصية", Property), ("قراءة", Getter), ("تعديل", Setter)];

/// The only accepted alternative spellings.
const ALIASES: &[(&str, Keyword)] = &[
    ("إذا", If),
    ("وإلا", Else),
    ("ولا", Else),
    ("إنهاء", End),
    ("أو", Or),
    ("إلى", To),
];

impl Keyword {
    /// Matches a whole word exactly.
    pub fn from_word(word: &str) -> Option<Keyword> {
        KEYWORDS
            .iter()
            .chain(ALIASES)
            .find(|(spelling, _)| *spelling == word)
            .map(|(_, keyword)| *keyword)
    }

    /// Matches a word that shapes a class.
    pub fn from_class_word(word: &str) -> Option<Keyword> {
        CLASS_WORDS
            .iter()
            .find(|(spelling, _)| *spelling == word)
            .map(|(_, keyword)| *keyword)
    }

    pub fn spelling(self) -> &'static str {
        KEYWORDS
            .iter()
            .chain(CLASS_WORDS)
            .find(|(_, keyword)| *keyword == self)
            .map_or("", |(spelling, _)| spelling)
    }

    /// The taught spelling of every keyword.
    pub fn spellings() -> impl Iterator<Item = &'static str> {
        KEYWORDS.iter().map(|(spelling, _)| *spelling)
    }

    /// The keyword a word was probably meant to be, such as `أذا` for `اذا`.
    /// Used for hints only; it never changes how a program is read.
    pub fn resembling(word: &str) -> Option<Keyword> {
        KEYWORDS
            .iter()
            .find(|(spelling, _)| same_letters(spelling, word))
            .map(|(_, keyword)| *keyword)
    }
}

/// Compares two words while ignoring hamza seats and final yeh spelling.
pub fn same_letters(first: &str, second: &str) -> bool {
    let plain = |c| match c {
        'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
        'ى' => 'ي',
        c => c,
    };
    first.chars().map(plain).eq(second.chars().map(plain))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Keyword(Keyword),
    Identifier(String),
    /// ASCII digits, whichever digit set the source used.
    Integer(String),
    Decimal(String),
    Text(Vec<TextSegment>),
    /// `'س'`
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    Comma,
    Dot,
    Colon,
    Arrow,
    Question,
    Assign,
    AddAssign,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Newline,
    End,
    /// Unreadable text. Its line already has a diagnostic.
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextSegment {
    /// Decoded characters.
    Literal(String),
    /// Tokens between `{` and `}`, closed by an `End` token at the `}`.
    Value(Vec<Token>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

const SYMBOLS: &[(&str, TokenKind)] = &[
    // Longer symbols come before their prefixes.
    ("->", TokenKind::Arrow),
    ("+=", TokenKind::AddAssign),
    ("==", TokenKind::Equal),
    ("!=", TokenKind::NotEqual),
    ("<=", TokenKind::LessEqual),
    (">=", TokenKind::GreaterEqual),
    ("(", TokenKind::LeftParen),
    (")", TokenKind::RightParen),
    ("[", TokenKind::LeftBracket),
    ("]", TokenKind::RightBracket),
    (",", TokenKind::Comma),
    ("،", TokenKind::Comma),
    (".", TokenKind::Dot),
    (":", TokenKind::Colon),
    ("?", TokenKind::Question),
    ("؟", TokenKind::Question),
    ("=", TokenKind::Assign),
    ("<", TokenKind::Less),
    (">", TokenKind::Greater),
    ("+", TokenKind::Plus),
    ("-", TokenKind::Minus),
    ("*", TokenKind::Star),
    ("/", TokenKind::Slash),
    ("%", TokenKind::Percent),
];

/// Lexes the whole file. Text that cannot be read becomes an `Error` token and
/// lexing goes on after it, but each line reports only its first error. The
/// token list always ends with `End`.
pub fn lex(text: &str) -> (Vec<Token>, Vec<Diagnostic>) {
    let mut lexer = Lexer {
        text,
        offset: if text.starts_with(BOM) {
            BOM.len_utf8()
        } else {
            0
        },
    };
    let mut tokens = Vec::new();
    let mut errors = Vec::new();
    let mut quiet_until = 0;
    loop {
        lexer.skip_blanks();
        if lexer.peek() == Some('#') {
            lexer.offset = lexer.line_end();
        }
        let start = lexer.offset;
        let token = lexer.next_token().unwrap_or_else(|error| {
            if start >= quiet_until {
                errors.push(error);
                quiet_until = lexer.line_end().max(start + 1);
            }
            Token {
                kind: TokenKind::Error,
                span: Span::new(start, lexer.offset),
            }
        });
        let done = token.kind == TokenKind::End;
        tokens.push(token);
        if done {
            return (tokens, errors);
        }
    }
}

struct Lexer<'a> {
    text: &'a str,
    offset: usize,
}

impl<'a> Lexer<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.offset..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn skip_blanks(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t')) {
            self.offset += 1;
        }
    }

    /// Offset of the end of the current line, before its LF or CRLF.
    fn line_end(&self) -> usize {
        match self.rest().find('\n') {
            Some(0) => self.offset,
            Some(index) => {
                let end = self.offset + index;
                if self.text[..end].ends_with('\r') {
                    end - 1
                } else {
                    end
                }
            }
            None => self.text.len(),
        }
    }

    fn token(&mut self, kind: TokenKind, length: usize) -> Token {
        let start = self.offset;
        self.offset += length;
        Token {
            kind,
            span: Span::new(start, self.offset),
        }
    }

    /// The next token. The caller has skipped blanks and comments. An error
    /// leaves the offset after the text it covers.
    fn next_token(&mut self) -> Result<Token, Diagnostic> {
        let rest = self.rest();
        let Some(c) = self.peek() else {
            return Ok(self.token(TokenKind::End, 0));
        };
        if c == '\n' {
            return Ok(self.token(TokenKind::Newline, 1));
        }
        if rest.starts_with("\r\n") {
            return Ok(self.token(TokenKind::Newline, 2));
        }
        if c == '"' || c == '\'' {
            return self.string(c);
        }
        if digit(c).is_some() {
            return self.number();
        }
        if starts_identifier(c) {
            let word = &rest[..identifier_length(rest)];
            let kind = match Keyword::from_word(word) {
                Some(keyword) => TokenKind::Keyword(keyword),
                None => TokenKind::Identifier(word.to_string()),
            };
            return Ok(self.token(kind, word.len()));
        }
        for (symbol, kind) in SYMBOLS {
            if rest.starts_with(symbol) {
                return Ok(self.token(kind.clone(), symbol.len()));
            }
        }
        let span = self.token(TokenKind::Error, c.len_utf8()).span;
        Err(unexpected_character(c, span))
    }

    fn digits(&mut self) -> String {
        let mut digits = String::new();
        while let Some(c) = self.peek() {
            let Some(digit) = digit(c) else { break };
            digits.push(digit);
            self.offset += c.len_utf8();
        }
        digits
    }

    fn number(&mut self) -> Result<Token, Diagnostic> {
        let start = self.offset;
        let mut value = self.digits();
        let mut decimal = false;
        let mut after_point = self.rest().strip_prefix('.').unwrap_or("").chars();
        if after_point.next().and_then(digit).is_some() {
            decimal = true;
            self.offset += 1;
            value.push('.');
            value.push_str(&self.digits());
        }
        // `5abc` and `1_000` would otherwise split into two confusing tokens.
        let attached = identifier_length(self.rest());
        if attached > 0 {
            self.offset += attached;
            let span = Span::new(start, self.offset);
            return Err(Diagnostic::error(
                "E4007",
                span,
                format!(
                    "العدد «{}» غير صالح، لأن حروفًا التصقت بالأرقام.",
                    excerpt(&self.text[span.start..span.end])
                ),
            )
            .with_hint("افصل بينهما بمسافة، أو ابدأ الاسم بحرف."));
        }
        Ok(Token {
            kind: if decimal {
                TokenKind::Decimal(value)
            } else {
                TokenKind::Integer(value)
            },
            span: Span::new(start, self.offset),
        })
    }

    /// A text between two `"` or two `'`. Both mean the same.
    fn string(&mut self, quote: char) -> Result<Token, Diagnostic> {
        let start = self.offset;
        let end = self.line_end();
        let mut segments = Vec::new();
        let mut literal = String::new();
        // The first problem is held back: a missing closing quote explains more.
        let mut problem: Option<Diagnostic> = None;
        // No `}` comes between here and this offset.
        let mut no_brace_until = 0;
        self.offset += 1;
        while self.offset < end {
            let at = self.offset;
            let rest = &self.text[at..end];
            let Some(c) = rest.chars().next() else { break };
            self.offset += c.len_utf8();
            match c {
                _ if c == quote => {
                    if let Some(problem) = problem {
                        return Err(problem);
                    }
                    if !literal.is_empty() || segments.is_empty() {
                        segments.push(TextSegment::Literal(literal));
                    }
                    return Ok(Token {
                        kind: TokenKind::Text(segments),
                        span: Span::new(start, self.offset),
                    });
                }
                '\\' => {
                    let Some(escaped) = rest[1..].chars().next() else {
                        break;
                    };
                    self.offset += escaped.len_utf8();
                    match escaped {
                        '"' | '\'' | '\\' => literal.push(escaped),
                        'n' => literal.push('\n'),
                        _ => {
                            let span = Span::new(at, self.offset);
                            problem.get_or_insert_with(|| unknown_escape(escaped, span));
                        }
                    }
                }
                '{' | '}' if rest[1..].starts_with(c) => {
                    literal.push(c);
                    self.offset += 1;
                }
                '{' => {
                    let close = if at < no_brace_until {
                        None
                    } else {
                        let stop = rest.find(['}', quote]).unwrap_or(rest.len());
                        no_brace_until = at + stop;
                        rest[stop..].starts_with('}').then_some(stop)
                    };
                    let Some(close) = close else {
                        problem.get_or_insert_with(|| {
                            stray_brace(c, at).with_hint(
                                "أغلق القوس «}» قبل نهاية النص. وإذا احتجت نصًا بين القوسين فاكتبه بعلامة الاقتباس الأخرى. ولكتابة القوس نفسه استخدم «{{».",
                            )
                        });
                        continue;
                    };
                    if !literal.is_empty() {
                        segments.push(TextSegment::Literal(std::mem::take(&mut literal)));
                    }
                    self.offset = at + close + 1;
                    match value_tokens(self.text, at + 1, at + close) {
                        Ok(tokens) => segments.push(TextSegment::Value(tokens)),
                        Err(error) => {
                            problem.get_or_insert(error);
                        }
                    }
                }
                '}' => {
                    problem.get_or_insert_with(|| {
                        stray_brace(c, at).with_hint("لكتابة القوس نفسه داخل النص استخدم «}}».")
                    });
                }
                c => literal.push(c),
            }
        }
        self.offset = end;
        Err(Diagnostic::error(
            "E4004",
            Span::new(start, end),
            "بدأ النص بعلامة اقتباس، لكنه لم يُغلق قبل نهاية السطر.",
        )
        .with_hint(format!("أضف علامة الاقتباس {quote} في نهاية النص.")))
    }
}

/// Lexes the code between `{` and `}` inside a string.
fn value_tokens(text: &str, start: usize, end: usize) -> Result<Vec<Token>, Diagnostic> {
    let mut lexer = Lexer {
        text: &text[..end],
        offset: start,
    };
    let mut tokens = Vec::new();
    loop {
        lexer.skip_blanks();
        let mut token = lexer.next_token()?;
        let done = token.kind == TokenKind::End;
        if done {
            // The end of this list is the closing brace itself.
            token.span.end += 1;
        }
        tokens.push(token);
        if done {
            return Ok(tokens);
        }
    }
}

/// Reads both documented digit sets as ASCII.
fn digit(c: char) -> Option<char> {
    match c {
        '0'..='9' => Some(c),
        '٠'..='٩' => char::from_digit(c as u32 - '٠' as u32, 10),
        _ => None,
    }
}

fn in_table(table: &[(u32, u32)], c: char) -> bool {
    let code = c as u32;
    let index = table.partition_point(|(_, last)| *last < code);
    table.get(index).is_some_and(|(first, _)| *first <= code)
}

pub fn starts_identifier(c: char) -> bool {
    in_table(identifier_tables::START, c)
}

/// Length in bytes of the identifier characters at the start of `text`.
fn identifier_length(text: &str) -> usize {
    text.find(|c| !continues_identifier(c))
        .unwrap_or(text.len())
}

pub fn continues_identifier(c: char) -> bool {
    in_table(identifier_tables::CONTINUE, c)
}

fn unknown_escape(escaped: char, span: Span) -> Diagnostic {
    Diagnostic::error(
        "E4005",
        span,
        format!(
            "تسلسل الهروب «\\{}» غير معروف.",
            excerpt(&escaped.to_string())
        ),
    )
    .with_hint("التسلسلات المتاحة: \\\"  \\'  \\\\  \\n")
}

fn stray_brace(brace: char, at: usize) -> Diagnostic {
    Diagnostic::error(
        "E4006",
        Span::new(at, at + 1),
        format!("القوس المعقوف «{brace}» داخل النص ليس له قوس يقابله."),
    )
}

fn unexpected_character(c: char, span: Span) -> Diagnostic {
    let shown = excerpt(&c.to_string());
    if is_bidi_control(c) {
        return Diagnostic::error(
            "E4002",
            span,
            format!("يوجد محرف خفي للتحكم في اتجاه الكتابة ({shown}) خارج النص."),
        )
        .with_hint("احذف هذا المحرف الخفي ثم أعد المحاولة.")
        .with_replacement(span, "");
    }
    let error = Diagnostic::error(
        "E4001",
        span,
        format!("الرمز «{shown}» غير معروف أو غير مدعوم في هذا الإصدار."),
    );
    match c {
        '٫' => error
            .with_hint("اكتب الفاصلة العشرية نقطة، مثل 2.5 أو ٢.٥.")
            .with_replacement(span, "."),
        '“' | '”' | '«' | '»' => {
            error.with_hint("اكتب النص بين علامتي اقتباس مستقيمتين، مثل \"مرحبا\".")
        }
        '!' => error.with_hint("للنفي استخدم «ليس»، ولعدم المساواة استخدم «!=»."),
        _ => error,
    }
}
