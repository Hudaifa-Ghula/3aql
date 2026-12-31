//! Shared 3aql frontend and code generator.
//!
//! The CLI and the language server use the same entry points, so they report
//! the same errors. Only `server` writes to an output it is given.

pub mod ast;
pub mod cgen;
pub mod check;
pub mod class_parts;
pub mod diagnostics;
pub mod driver;
pub mod editor;
mod identifier_tables;
pub mod interrupt;
pub mod ir;
pub mod json;
pub mod lexer;
mod parser;
pub mod server;
pub mod source;

use diagnostics::Diagnostic;
use source::SourceFile;

/// A syntax tree with every syntax problem found, in source order. After an
/// error the tree is partial and marks the damage with `Error` nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub program: ast::Program,
    pub diagnostics: Vec<Diagnostic>,
}

/// Lexes and parses the whole MVP grammar, recovering after each error.
pub fn parse(source: &SourceFile) -> Parsed {
    let text = match source.text() {
        Ok(text) => text,
        Err(error) => {
            return Parsed {
                program: ast::Program::default(),
                diagnostics: vec![error],
            }
        }
    };
    let (tokens, mut diagnostics) = lexer::lex(text);
    let (program, syntax) = parser::parse(&tokens, source.lines());
    diagnostics.extend(syntax);
    diagnostics.sort_by_key(|diagnostic| diagnostic.span.map(|span| span.start));
    Parsed {
        program,
        diagnostics,
    }
}

/// Checks a source file without needing a C toolchain.
pub fn check(source: &SourceFile) -> Result<ir::Program, Vec<Diagnostic>> {
    let parsed = parse(source);
    if parsed.diagnostics.is_empty() {
        check::check(&parsed.program, source.len()).map_err(|mut errors| {
            errors.sort_by_key(|error| error.span.map(|span| span.start));
            errors
        })
    } else {
        Err(parsed.diagnostics)
    }
}
