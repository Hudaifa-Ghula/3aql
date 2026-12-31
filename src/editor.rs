//! What an editor asks about a program that may be unfinished.

use std::collections::HashSet;

use crate::ast::{walk, Name, Node, Program, Property, StatementKind};
use crate::check;
use crate::lexer::{continues_identifier, Keyword};
use crate::source::Span;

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
}

/// The words that can be completed at an offset, nearest names first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completions {
    /// The word being written, which a choice replaces.
    pub word: Span,
    pub symbols: Vec<Symbol>,
}

pub fn completions(text: &str, program: &Program, offset: usize) -> Completions {
    let line_start = text[..offset].rfind(['\n', '\r']).map_or(0, |at| at + 1);
    let before = &text[line_start..offset];
    let is_word = continues_identifier;
    let start = before
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_word(*c))
        .last()
        .map_or(offset, |(at, _)| line_start + at);
    let after = &text[offset..];
    let end = offset + after.find(|c| !is_word(c)).unwrap_or(after.len());
    let word = Span::new(start, end);
    let mut symbols = Vec::new();
    match context(&text[line_start..start]) {
        Context::None => {}
        Context::Type => {
            symbols = names(program, offset, word);
            symbols.retain(|symbol| symbol.kind == SymbolKind::Type);
            symbols.extend(types());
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
            }));
            symbols.extend(Keyword::spellings().map(keyword));
        }
    }
    Completions { word, symbols }
}

fn keyword(name: &str) -> Symbol {
    Symbol {
        name: name.to_string(),
        kind: SymbolKind::Keyword,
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
