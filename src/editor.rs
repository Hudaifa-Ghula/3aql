//! What an editor asks about a program that may be unfinished.

use std::collections::HashSet;

use crate::ast::{walk, Expr, ExprKind, Name, Node, Parameter, Program, Property, StatementKind};
use crate::check;
use crate::check::place::{Found, Meaning, Place, Step};
use crate::lexer::{self, continues_identifier, Keyword, Token, TokenKind};
use crate::parser;
use crate::source::{SourceFile, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Keyword,
    Type,
    Variable,
    Constant,
    Function,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    /// The type of a variable, where it matters for the choice.
    pub ty: Option<String>,
}

/// The words that can be completed at an offset, nearest names first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completions {
    /// The word being written, which a choice replaces.
    pub word: Span,
    pub symbols: Vec<Symbol>,
}

pub fn completions(text: &str, program: &Program, offset: usize) -> Completions {
    let line_start = line_start(text, offset);
    let word = word_at(text, offset);
    let start = word.start;
    let mut symbols = Vec::new();
    match context(&text[line_start..start]) {
        Context::None => {}
        Context::Type => {
            symbols = names(program, offset, word);
            symbols.retain(|symbol| symbol.kind == SymbolKind::Type);
            symbols.extend(types());
        }
        Context::Code if text[line_start..start].trim_end().ends_with('.') => {
            symbols = owners(text, line_start, word);
        }
        Context::Code => {
            let words = class_words(program, offset);
            symbols = words.iter().map(|word| keyword(word)).collect();
            if words.len() > 1 {
                return Completions { word, symbols };
            }
            symbols.extend(names(program, offset, word));
            symbols.extend(check::BUILT_IN.iter().map(|name| Symbol {
                name: name.to_string(),
                kind: SymbolKind::Function,
                ty: None,
            }));
            symbols.extend(Keyword::spellings().map(keyword));
        }
    }
    Completions { word, symbols }
}

fn line_start(text: &str, offset: usize) -> usize {
    text[..offset].rfind(['\n', '\r']).map_or(0, |at| at + 1)
}

/// The word around an offset, or an empty span there.
fn word_at(text: &str, offset: usize) -> Span {
    let letters = text[..offset].chars().rev();
    let before = letters.take_while(|c| continues_identifier(*c));
    let start = offset - before.map(char::len_utf8).sum::<usize>();
    let after = &text[offset..];
    let end = after.find(|c| !continues_identifier(c));
    Span::new(start, offset + end.unwrap_or(after.len()))
}

/// The variables that fit after the dot before `word`.
fn owners(text: &str, line_start: usize, word: Span) -> Vec<Symbol> {
    let line = &text[line_start..word.start];
    let Some((before, path)) = path_before(line) else {
        return Vec::new();
    };
    let line_end = text[word.end..].find(['\n', '\r']);
    let line_end = line_end.map_or(text.len(), |end| word.end + end);
    let (indexes, mut after) = indexes_after(text, Span::new(word.end, line_end));
    // Another path can follow already, as in `اسم.|.الطالب`.
    let mut owner = None;
    if text[after..line_end].starts_with('.') {
        let tokens = tokens(text, Span::new(after + 1, line_end));
        let Some(path) = parser::parse_path(&tokens, SourceFile::new("", vec![]).lines()) else {
            return Vec::new();
        };
        after = path.span.end;
        owner = Some(path);
    }
    let after = text[after..line_end].trim_start_matches([' ', '\t']);
    let assigned = before.trim().is_empty()
        && (after.starts_with("+=") || after.starts_with('=') && !after.starts_with("=="));
    // A name in place of the missing one, so that the line can be understood.
    let source = SourceFile::new(
        "",
        [&text[..word.start], "_", &text[word.end..]]
            .concat()
            .into_bytes(),
    );
    let program = crate::parse(&source).program;
    if in_default(&program, before, word.start) {
        return Vec::new();
    }
    let mut place = Place::new(&program, word.start);
    let owners = match owner {
        Some(owner) => place.between(&path, indexes, &owner, assigned),
        None => place.owners(&path, indexes, assigned),
    };
    owners.into_iter().map(variable).collect()
}

/// True in a value that a parameter has by default, which uses no variables.
/// `line` is what comes before it on its line, for a function that is not
/// finished.
fn in_default(program: &Program, line: &str, offset: usize) -> bool {
    let inside = |parameter: &Parameter| {
        let default = parameter.default.as_ref();
        default.is_some_and(|value| value.span.start <= offset && offset <= value.span.end)
    };
    let first = line.split_whitespace().next();
    first.and_then(Keyword::from_word) == Some(Keyword::Function)
        || program.statements.iter().any(|statement| {
            matches!(&statement.kind, StatementKind::Function { parameters, .. }
                if parameters.iter().any(inside))
        })
}

fn variable(found: Found) -> Symbol {
    Symbol {
        name: found.name,
        kind: if found.constant {
            SymbolKind::Constant
        } else {
            SymbolKind::Variable
        },
        ty: Some(found.ty),
    }
}

/// The names of `أ.ب[0].` at the end of a line that stops after a dot, and what
/// comes before them.
fn path_before(line: &str) -> Option<(&str, Vec<Step>)> {
    let mut rest = line.trim_end();
    let mut path = Vec::new();
    while let Some(before) = rest.strip_suffix('.') {
        rest = before.trim_end();
        let mut indexes = 0;
        while rest.ends_with(']') {
            let mut depth = 0;
            let open = rest.char_indices().rev().find(|(_, c)| {
                depth += match c {
                    ']' => 1,
                    '[' => -1,
                    _ => 0,
                };
                depth == 0
            });
            rest = rest[..open?.0].trim_end();
            indexes += 1;
        }
        let name = word_at(rest, rest.len());
        let name = &rest[name.start..];
        if !name.starts_with(lexer::starts_identifier) || Keyword::from_word(name).is_some() {
            return None;
        }
        rest = rest[..rest.len() - name.len()].trim_end();
        path.push(Step {
            name: name.to_string(),
            indexes,
        });
    }
    path.reverse();
    Some((rest, path))
}

/// The number of indexes that a part of the text begins with, and the place
/// after them and the blanks around them.
fn indexes_after(text: &str, part: Span) -> (usize, usize) {
    let mut depth = 0;
    let mut indexes = 0;
    for (at, c) in text[part.start..part.end].char_indices() {
        match c {
            '[' => depth += 1,
            ']' if depth > 0 => {
                depth -= 1;
                indexes += usize::from(depth == 0);
            }
            _ if depth > 0 || matches!(c, ' ' | '\t') => {}
            _ => return (indexes, part.start + at),
        }
    }
    (indexes, part.end)
}

/// The object that the editor asked about, and the properties that can be
/// written before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Members {
    pub object: Span,
    /// The object as it is written after the dot.
    pub written: String,
    pub properties: Vec<Found>,
}

/// The properties of the selected object. When nothing is selected, the object
/// begins with the word at the cursor. An error says why there are none.
pub fn members(text: &str, program: &Program, selected: Span) -> Result<Members, String> {
    let choose = || Err("حدد كائنًا أولًا، مثل: الطالب أو مقرر.الطالب".to_string());
    let part = &text[selected.start..selected.end];
    let start = selected.start + (part.len() - part.trim_start().len());
    let mut object = Span::new(start, start.max(selected.start + part.trim_end().len()));
    if part.trim().is_empty() {
        let word = word_at(text, selected.start);
        match path_at(text, word) {
            Some(path) => object = path.span,
            None => return choose(),
        }
    }
    // Comments around the object are not part of it.
    let selected = tokens(text, object);
    let mut written = (selected.iter())
        .filter(|token| !matches!(token.kind, TokenKind::Newline | TokenKind::End));
    if let Some(first) = written.next() {
        let last = written.next_back().unwrap_or(first);
        object = Span::new(first.span.start, last.span.end);
    }
    let line = line_start(text, object.start);
    if !matches!(context(&text[line..object.start]), Context::Code) {
        return choose();
    }
    let letter = |c: Option<char>| c.is_some_and(continues_identifier);
    let (before, inside, after) = (
        &text[..object.start],
        &text[object.start..object.end],
        &text[object.end..],
    );
    let cuts_word = letter(before.chars().next_back()) && letter(inside.chars().next())
        || letter(inside.chars().next_back()) && letter(after.chars().next());
    if cuts_word {
        return Err("حدد الاسم كاملًا.".to_string());
    }
    // `س` is not the object in `س.ص` and `س(1)`, nor in `س: نص`.
    match after.trim_start_matches([' ', '\t']).chars().next() {
        Some('.') => return Err("حدد المسار إلى آخره، مثل: مقرر.الطالب".to_string()),
        Some('(' | ':') => return choose(),
        _ => {}
    }
    if names_something(program, object) {
        return choose();
    }
    let Some(value) =
        parser::parse_value(&tokens(text, object), SourceFile::new("", vec![]).lines())
    else {
        return choose();
    };
    let properties = Place::new(program, object.start).members(&value)?;
    let is_final = matches!(
        value.kind,
        ExprKind::Name(_)
            | ExprKind::Call { .. }
            | ExprKind::Property { .. }
            | ExprKind::Index { .. }
    );
    let written = if is_final || in_brackets(&tokens(text, object)) {
        inside.to_string()
    } else {
        format!("({inside})")
    };
    Ok(Members {
        object,
        written,
        properties,
    })
}

/// True if the first bracket closes at the last token, before the `End`.
fn in_brackets(tokens: &[Token]) -> bool {
    let mut depth = 0;
    let closed = tokens.iter().position(|token| {
        match token.kind {
            TokenKind::LeftParen | TokenKind::LeftBracket => depth += 1,
            TokenKind::RightParen | TokenKind::RightBracket => depth -= 1,
            _ => {}
        }
        depth == 0
    });
    closed.is_some_and(|closed| closed > 0 && closed + 2 == tokens.len())
}

/// The tokens of a part of the text, with their places in the whole.
fn tokens(text: &str, part: Span) -> Vec<Token> {
    // Blanks take the place of what comes before it.
    let blank = " ".repeat(part.start);
    lexer::lex(&(blank + &text[part.start..part.end])).0
}

/// The path, call or name that begins with a word.
fn path_at(text: &str, word: Span) -> Option<Expr> {
    if word.start == word.end {
        return None;
    }
    let rest = &text[word.start..];
    let line = rest.find(['\n', '\r']).unwrap_or(rest.len());
    let tokens = tokens(text, Span::new(word.start, word.start + line));
    parser::parse_path(&tokens, SourceFile::new("", vec![]).lines())
}

/// True where a name is given to something and is not a value.
fn names_something(program: &Program, at: Span) -> bool {
    let mut found = false;
    let mut check = |name: &Name| found |= name.span == at;
    walk(&program.statements, &mut |node| match node {
        Node::Statement(statement) => match &statement.kind {
            StatementKind::Declare { name, .. } => check(name),
            StatementKind::RepeatRange { variable, .. }
            | StatementKind::ForEach { variable, .. } => check(variable),
            StatementKind::Class { properties, .. } => {
                let accessors = properties.iter().flat_map(|property| &property.setter);
                accessors
                    .flat_map(|setter| &setter.parameter)
                    .for_each(&mut check);
            }
            _ => {}
        },
        Node::Expr(expr) => {
            if let ExprKind::Call { arguments, .. } = &expr.kind {
                let names = arguments.iter().flat_map(|argument| &argument.name);
                names.for_each(&mut check);
            }
        }
    });
    found
}

/// What to say about the name at an offset, with the place of the name.
pub fn hover(text: &str, program: &Program, offset: usize) -> Option<(Span, String)> {
    let word = word_at(text, offset);
    let line = line_start(text, word.start);
    let name = Name {
        text: text[word.start..word.end].to_string(),
        span: word,
    };
    if !name.text.starts_with(lexer::starts_identifier) || Keyword::from_word(&name.text).is_some()
    {
        return None;
    }
    let code = matches!(context(&text[line..word.start]), Context::Code);
    let path = if code { path_at(text, word) } else { None };
    let path = path.filter(|path| path.span.start == word.start);
    // The name of an argument is not a variable.
    let path = path.filter(|_| !names_something(program, word));
    let title = |found: &Found| format!("{}: {}", found.name, found.ty);
    let kind = |found: &Found, kind: &str| {
        if found.constant {
            format!("{kind} ثابتة")
        } else {
            kind.to_string()
        }
    };
    let text = match Place::new(program, word.start).meaning(&name, path.as_ref())? {
        Meaning::Variable(found) => {
            let kind = if found.constant {
                "ثابت"
            } else {
                "متغير"
            };
            format!("{kind} {}", title(&found))
        }
        Meaning::Property(found, class) => {
            format!(
                "{}\n{} في الصنف «{class}»",
                title(&found),
                kind(&found, "خاصية")
            )
        }
        Meaning::Stored(found, class) => format!(
            "القيمة: {}\nالقيمة المخزنة للخاصية «{}» في الصنف «{class}»",
            found.ty, found.name
        ),
    };
    Some((word, text))
}

fn keyword(name: &str) -> Symbol {
    Symbol {
        name: name.to_string(),
        kind: SymbolKind::Keyword,
        ty: None,
    }
}

/// The words that have a meaning only in this part of a class. Between the
/// properties nothing else can be written, and in an accessor its own word
/// closes it.
fn class_words(program: &Program, offset: usize) -> &'static [&'static str] {
    let blocks = program.blocks.iter();
    let innermost = blocks
        .filter(|block| block.span.start <= offset && offset <= block.span.end)
        .min_by_key(|block| block.span.end - block.span.start);
    match innermost.map(|block| block.keyword) {
        Some(Keyword::Class) if after_plain_property(program, offset) => {
            &["خاص", "عام", "ثابت", "قراءة", "تعديل", "انهاء", "صنف"]
        }
        Some(Keyword::Class) => &["خاص", "عام", "ثابت", "انهاء", "صنف"],
        Some(Keyword::Property) => &["قراءة", "تعديل", "انهاء", "خاصية"],
        Some(Keyword::Getter) => &["قراءة"],
        Some(Keyword::Setter) => &["تعديل"],
        _ => &[],
    }
}

/// True after a property that has no accessor, where its first can begin.
fn after_plain_property(program: &Program, offset: usize) -> bool {
    let classes = program.statements.iter().map(|class| match &class.kind {
        StatementKind::Class { properties, .. } => &properties[..],
        _ => &[],
    });
    classes
        .flatten()
        .filter(|property| property.annotation.span.end < offset)
        .max_by_key(|property| property.name.span.start)
        .is_some_and(|last| last.getter.is_none() && last.setter.is_none())
}

fn types() -> impl Iterator<Item = Symbol> {
    check::TYPES.iter().map(|name| Symbol {
        name: name.to_string(),
        kind: SymbolKind::Type,
        ty: None,
    })
}

enum Context {
    Code,
    /// After `:`, `<` in a type, or `->`.
    Type,
    /// In a comment or the words of a text, or where a new name is written.
    None,
}

/// What belongs after the beginning of a line. The lexer cannot answer this,
/// because the line is usually unfinished.
fn context(before: &str) -> Context {
    let mut quote = None;
    let mut inside_value = false;
    let mut characters = before.char_indices().peekable();
    let mut code_start = 0;
    while let Some((at, c)) = characters.next() {
        match (quote, c) {
            (None, '#') => return Context::None,
            (None, '"' | '\'') => {
                quote = Some(c);
                code_start = at;
            }
            (None, _) => {}
            (Some(open), _) if inside_value => {
                if c == '}' || c == open {
                    inside_value = false;
                    if c == open {
                        quote = None;
                    }
                }
            }
            (Some(open), _) if c == open => {
                quote = None;
                code_start = at + 1;
            }
            (Some(_), '\\') => {
                characters.next();
            }
            (Some(_), '{') => {
                if characters.next_if(|(_, next)| *next == '{').is_none() {
                    inside_value = true;
                    code_start = at + 1;
                }
            }
            (Some(_), _) => {}
        }
    }
    if quote.is_some() && !inside_value {
        return Context::None;
    }
    let code = before[code_start..].trim_end();
    if inside_value {
        // A text inside `{ }` is not read further: a quote there is rare.
        let quotes = code.chars().filter(|c| matches!(c, '"' | '\'')).count();
        return if quotes % 2 == 1 {
            Context::None
        } else {
            Context::Code
        };
    }
    let last_word = code.rsplit(|c: char| !continues_identifier(c)).next();
    let names_next = ["متغير", "ثابت", "دالة", "صنف", "لكل"];
    if last_word.is_some_and(|word| names_next.contains(&word)) {
        return Context::None;
    }
    let is_list = |code: &str| code.trim_end().ends_with("قائمة");
    if code.ends_with(':') || code.ends_with("->") || code.strip_suffix('<').is_some_and(is_list) {
        return Context::Type;
    }
    Context::Code
}

struct Declared {
    symbol: Symbol,
    /// Where the name is written.
    at: Span,
    /// Where it can be used.
    from: usize,
    to: usize,
}

/// Functions, classes, and the variables that a statement at `offset` can
/// use. `word` is being written there and is not offered to itself.
fn names(program: &Program, offset: usize, word: Span) -> Vec<Symbol> {
    // The block that a name is written in ends its life.
    let block_end = |at: usize| {
        let blocks = program.blocks.iter().map(|block| block.span);
        blocks
            .filter(|block| block.start <= at && at < block.end)
            .min_by_key(|block| block.end - block.start)
            .map_or(usize::MAX, |block| block.end)
    };
    // A name in the first line of a block belongs to the block after it.
    let next_block = |at: usize| {
        let blocks = program.blocks.iter().map(|block| block.span);
        blocks
            .filter(|block| block.start >= at)
            .min_by_key(|block| block.start)
            .map_or((usize::MAX, 0), |block| (block.start, block.end))
    };
    let mut declared = Vec::new();
    walk(&program.statements, &mut |node| {
        let Node::Statement(statement) = node else {
            return;
        };
        let mut add = |name: &Name, kind, (from, to)| {
            declared.push(Declared {
                symbol: Symbol {
                    name: name.text.clone(),
                    kind,
                    ty: None,
                },
                at: name.span,
                from,
                to,
            });
        };
        match &statement.kind {
            StatementKind::Declare { constant, name, .. } => {
                let kind = if *constant {
                    SymbolKind::Constant
                } else {
                    SymbolKind::Variable
                };
                let to = block_end(name.span.start);
                add(name, kind, (statement.span.end, to));
            }
            StatementKind::RepeatRange { variable, .. }
            | StatementKind::ForEach { variable, .. } => {
                add(
                    variable,
                    SymbolKind::Constant,
                    next_block(variable.span.end),
                );
            }
            StatementKind::Function {
                name, parameters, ..
            } => {
                add(name, SymbolKind::Function, (0, usize::MAX));
                for parameter in parameters {
                    let scope = next_block(parameter.name.span.end);
                    add(&parameter.name, SymbolKind::Variable, scope);
                }
            }
            StatementKind::Class { name, properties } => {
                add(name, SymbolKind::Type, (0, usize::MAX));
                for property in properties {
                    let Property { getter, setter, .. } = property;
                    for accessor in getter.iter().chain(setter) {
                        let scope = next_block(accessor.stored.span.end);
                        add(&accessor.stored, SymbolKind::Variable, scope);
                        if let Some(parameter) = &accessor.parameter {
                            add(parameter, SymbolKind::Variable, scope);
                        }
                    }
                }
            }
            _ => {}
        }
    });
    // A function sees its own variables, not those outside it.
    let mut functions = program.blocks.iter().filter(|block| block.is_closed());
    let function = functions
        .find(|block| block.span.start <= offset && offset <= block.span.end)
        .map_or(0, |block| block.span.start);
    let is_global =
        |name: &Declared| matches!(name.symbol.kind, SymbolKind::Function | SymbolKind::Type);
    declared.retain(|name| {
        name.from <= offset
            && offset <= name.to
            && (is_global(name) || name.from >= function)
            && name.at != word
    });
    declared.sort_by_key(|name| std::cmp::Reverse(name.from));
    // The nearest of two variables with one name hides the other. A function
    // can share its name with a variable.
    let mut seen = HashSet::new();
    declared.retain(|name| seen.insert((name.symbol.name.clone(), is_global(name))));
    declared.into_iter().map(|name| name.symbol).collect()
}
