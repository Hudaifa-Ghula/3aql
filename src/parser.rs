//! Recursive-descent parser for docs/grammar.md, with recovery at statement
//! boundaries.

use crate::ast::*;
use crate::diagnostics::{excerpt, Diagnostic};
use crate::lexer::{same_letters, Keyword, TextSegment, Token, TokenKind};
use crate::source::{LineIndex, Span};

/// Deepest nesting of brackets, prefix operators and blocks. The limits keep
/// hostile input from exhausting the stack here and in later passes.
const MAX_NESTING: usize = 64;
/// Tallest expression tree, and most `والا اذا` branches in one condition.
const MAX_HEIGHT: usize = 256;
/// The name of the stored value inside an accessor.
pub const STORED: &str = "القيمة";

pub fn parse(tokens: &[Token], lines: &LineIndex) -> (Program, Vec<Diagnostic>) {
    let mut parser = Parser::new(tokens, lines, 0);
    let mut statements = Vec::new();
    while parser.block(&mut statements) != BlockEnd::File {}
    let program = Program {
        statements,
        blocks: parser.bodies,
    };
    (program, parser.diagnostics)
}

/// Reads some tokens that are one value and nothing else.
pub fn parse_value(tokens: &[Token], lines: &LineIndex) -> Option<Expr> {
    let mut parser = Parser::new(tokens, lines, 0);
    let value = parser.expression().ok()?;
    let whole = parser.at(&TokenKind::End) && parser.diagnostics.is_empty();
    whole.then_some(value)
}

/// Reads the path, call or name that some tokens begin with.
pub fn parse_path(tokens: &[Token], lines: &LineIndex) -> Option<Expr> {
    Parser::new(tokens, lines, 0).postfix().ok()
}

/// Proof that the problem is already in the diagnostics.
#[derive(Debug)]
struct Reported;

type Parse<T> = Result<T, Reported>;

struct Parser<'a> {
    /// Always ends with `End`, which is never consumed.
    tokens: &'a [Token],
    index: usize,
    /// Index just after the last consumed token.
    consumed: usize,
    /// Indexes of the open brackets of the current statement. Newlines are
    /// skipped inside.
    brackets: Vec<usize>,
    /// For each opening bracket, the index of the bracket that closes it.
    closers: Vec<Option<usize>>,
    /// Open blocks, outermost first.
    blocks: Vec<OpenBlock>,
    /// The inside of the blocks that are complete.
    bodies: Vec<Block>,
    /// Where the word that ends the current block begins.
    body_end: usize,
    nesting: usize,
    /// `قائمة<T>=` is read as `>` and `=`: the `=` half is still waiting.
    pending_assign: bool,
    /// True for the code between `{` and `}` in a string.
    inside_text: bool,
    /// Index of the last misspelled keyword that was reported.
    misspelled: Option<usize>,
    /// Set when the nesting limit stops the parse.
    aborted: bool,
    lines: &'a LineIndex,
    diagnostics: Vec<Diagnostic>,
}

#[derive(Clone, Copy)]
struct OpenBlock {
    keyword: Keyword,
    span: Span,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BlockEnd {
    /// Its own closer, or a problem that ends the block.
    Closed,
    /// `والا` of the block's own condition, not yet consumed.
    Else,
    File,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token], lines: &'a LineIndex, nesting: usize) -> Self {
        Parser {
            tokens,
            index: 0,
            consumed: 0,
            brackets: Vec::new(),
            closers: matching_brackets(tokens),
            blocks: Vec::new(),
            bodies: Vec::new(),
            body_end: 0,
            nesting,
            pending_assign: false,
            inside_text: false,
            misspelled: None,
            aborted: false,
            lines,
            diagnostics: Vec::new(),
        }
    }

    // Tokens

    fn peek(&mut self) -> &'a Token {
        if !self.brackets.is_empty() {
            while self.tokens[self.index].kind == TokenKind::Newline {
                self.index += 1;
            }
        }
        &self.tokens[self.index]
    }

    fn advance(&mut self) -> &'a Token {
        let token = self.peek();
        if token.kind != TokenKind::End {
            self.index += 1;
            self.consumed = self.index;
        }
        token
    }

    /// The token after the next one.
    fn second(&mut self) -> &'a TokenKind {
        self.peek();
        let mut next = (self.index + 1).min(self.tokens.len() - 1);
        while !self.brackets.is_empty() && self.tokens[next].kind == TokenKind::Newline {
            next += 1;
        }
        &self.tokens[next].kind
    }

    fn at(&mut self, kind: &TokenKind) -> bool {
        self.peek().kind == *kind
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        let found = self.at(kind);
        if found {
            self.advance();
        }
        found
    }

    fn eat_keyword(&mut self, keyword: Keyword) -> bool {
        self.eat(&TokenKind::Keyword(keyword))
    }

    fn expect_keyword(&mut self, keyword: Keyword) -> Parse<()> {
        if self.eat_keyword(keyword) {
            return Ok(());
        }
        Err(self.unexpected_keyword(keyword))
    }

    fn open(&mut self, kind: &TokenKind, expected: &str) -> Parse<Span> {
        if !self.at(kind) {
            return Err(self.unexpected(expected));
        }
        let span = self.advance().span;
        self.brackets.push(self.index - 1);
        Ok(span)
    }

    fn close(&mut self, kind: &TokenKind, expected: &str) -> Parse<Span> {
        if !self.at(kind) {
            return Err(self.unexpected(expected));
        }
        let span = self.advance().span;
        self.brackets.pop();
        Ok(span)
    }

    fn eat_assign(&mut self) -> bool {
        std::mem::take(&mut self.pending_assign) || self.eat(&TokenKind::Assign)
    }

    fn expect_assign(&mut self) -> Parse<()> {
        if self.eat_assign() {
            return Ok(());
        }
        Err(self.unexpected("«=» ثم القيمة"))
    }

    fn expect_line_end(&mut self) -> Parse<()> {
        if !self.pending_assign && matches!(self.peek().kind, TokenKind::Newline | TokenKind::End) {
            return Ok(());
        }
        Err(self.unexpected("نهاية السطر"))
    }

    fn name(&mut self, expected: &str) -> Parse<Name> {
        let token = self.peek();
        if let TokenKind::Identifier(text) = &token.kind {
            self.advance();
            return Ok(Name {
                text: text.clone(),
                span: token.span,
            });
        }
        // A keyword that begins the next line is not a badly chosen name.
        let next_line = self.index > self.consumed;
        if matches!(token.kind, TokenKind::Keyword(_)) && !next_line {
            let word = describe(token);
            return Err(self.report(
                Diagnostic::error(
                    "E3001",
                    token.span,
                    format!("المتوقع هنا {expected}، لكن {word} كلمة محجوزة في اللغة."),
                )
                .with_hint("اختر اسمًا آخر."),
            ));
        }
        Err(self.unexpected(expected))
    }

    // Diagnostics

    fn report(&mut self, diagnostic: Diagnostic) -> Reported {
        if !self.aborted {
            self.diagnostics.push(diagnostic);
        }
        Reported
    }

    /// Reports the next token, or the bracket left open before it.
    fn unexpected(&mut self, expected: &str) -> Reported {
        if std::mem::take(&mut self.pending_assign) {
            let token = &self.tokens[self.index - 1];
            let span = Span::new(token.span.end - 1, token.span.end);
            return self.report(Diagnostic::error(
                "E3001",
                span,
                format!("المتوقع هنا {expected}، لكن الموجود «=»."),
            ));
        }
        let token = self.peek();
        if token.kind == TokenKind::Error {
            // The lexer has already explained this line.
            return Reported;
        }
        if let Some(open) = self.brackets.last().copied() {
            let line_ended = token.kind == TokenKind::End || self.index > self.consumed;
            if line_ended && self.closers[open].is_none() {
                let open = &self.tokens[open];
                let (bracket, closer) = match open.kind {
                    TokenKind::LeftBracket => ("[", "]"),
                    _ => ("(", ")"),
                };
                return self.report(
                    Diagnostic::error(
                        "E3003",
                        open.span,
                        format!("فُتح القوس «{bracket}» هنا ولم يُغلق."),
                    )
                    .with_hint(format!("أضف القوس «{closer}» في مكانه المناسب.")),
                );
            }
        }
        let found = if self.inside_text && token.kind == TokenKind::End {
            "«}»".to_string()
        } else {
            describe(token)
        };
        self.report(Diagnostic::error(
            "E3001",
            token.span,
            format!("المتوقع هنا {expected}، لكن الموجود {found}."),
        ))
    }

    fn unexpected_keyword(&mut self, keyword: Keyword) -> Reported {
        let spelling = keyword.spelling();
        let token = self.peek();
        if let TokenKind::Identifier(word) = &token.kind {
            if same_letters(word, spelling) {
                return self.report(misspelled(word, keyword, token.span));
            }
        }
        self.unexpected(&format!("«{spelling}»"))
    }

    /// Stops the whole parse, because continuing could exhaust the stack.
    fn too_complex(&mut self, span: Span) -> Reported {
        let reported = self.report(
            Diagnostic::error(
                "E3007",
                span,
                "التداخل أو طول السلسلة هنا يتجاوز الحد الذي يدعمه المترجم.",
            )
            .with_hint("قسّم هذا الجزء إلى خطوات أصغر."),
        );
        self.aborted = true;
        self.index = self.tokens.len() - 1;
        self.consumed = self.index;
        reported
    }

    fn nested<T>(&mut self, parse: impl FnOnce(&mut Self) -> Parse<T>) -> Parse<T> {
        if self.nesting >= MAX_NESTING {
            let span = self.peek().span;
            return Err(self.too_complex(span));
        }
        self.nesting += 1;
        let result = parse(self);
        self.nesting -= 1;
        result
    }

    // Recovery

    /// Skips the rest of a failed statement. When it stopped inside brackets
    /// that are closed on a later line, those lines are skipped too.
    fn recover(&mut self) {
        let outermost = self.brackets.first().copied();
        self.brackets.clear();
        self.pending_assign = false;
        self.index = self.consumed;
        if let Some(closer) = outermost.and_then(|open| self.closers[open]) {
            self.index = self.index.max(closer);
        }
        loop {
            match self.tokens[self.index].kind {
                TokenKind::End | TokenKind::Newline => return,
                _ => {}
            }
            // An opening bracket in the skipped part hides its lines as well.
            self.index = self.closers[self.index].unwrap_or(self.index) + 1;
        }
    }

    /// Turns a failed part of a block's opening line into an error node, so
    /// the block itself is still understood.
    fn header<T>(&mut self, parse: impl FnOnce(&mut Self) -> Parse<T>) -> Option<T> {
        let result = parse(self).and_then(|value| self.expect_line_end().map(|()| value));
        if result.is_err() {
            self.recover();
        }
        result.ok()
    }

    // Blocks

    /// Parses statements up to the end of the innermost open block.
    fn block(&mut self, statements: &mut Vec<Statement>) -> BlockEnd {
        loop {
            while self.eat(&TokenKind::Newline) {}
            if self.at(&TokenKind::Error) {
                // Unreadable text before a block keyword must not hide it.
                while self.eat(&TokenKind::Error) {}
                if !matches!(self.line_keyword(), Some(keyword) if shapes_blocks(keyword)) {
                    self.recover();
                    continue;
                }
            }
            let token = self.peek();
            self.body_end = token.span.start;
            let keyword = self.line_keyword();
            match keyword {
                None if token.kind == TokenKind::End => {
                    self.unclosed();
                    return BlockEnd::File;
                }
                Some(Keyword::End) => {
                    if self.closer() {
                        return BlockEnd::Closed;
                    }
                }
                Some(Keyword::Else) => {
                    match self.blocks.last().copied() {
                        Some(block) if block.keyword == Keyword::If => return BlockEnd::Else,
                        Some(block) if self.is_open(Keyword::If) => {
                            self.mismatched(block, token.span, "والا");
                            return BlockEnd::Closed;
                        }
                        _ => {}
                    }
                    self.advance();
                    self.report(Diagnostic::error(
                        "E3001",
                        token.span,
                        "كلمة «والا» في أول السطر تحتاج إلى شرط «اذا» مفتوح قبلها.",
                    ));
                    self.recover();
                }
                _ => {
                    if let Some(statement) = self.statement(keyword) {
                        statements.push(statement);
                    }
                }
            }
        }
    }

    /// Reports the innermost block when the file ends inside it.
    fn unclosed(&mut self) {
        if let Some(block) = self.blocks.last().copied() {
            let closer = closer(block.keyword);
            self.report(
                Diagnostic::error(
                    "E3008",
                    block.span,
                    format!("{}، لكن الملف انتهى قبل إغلاقه.", self.opened(block)),
                )
                .with_hint(format!("أضف «{closer}» في مكانه المناسب.")),
            );
        }
    }

    /// The keyword that begins this line. A misspelled one, such as `أذا س`,
    /// is reported once and then read as intended.
    fn line_keyword(&mut self) -> Option<Keyword> {
        let token = self.peek();
        let word = match &token.kind {
            TokenKind::Keyword(keyword) => return Some(*keyword),
            TokenKind::Identifier(word) => word,
            _ => return None,
        };
        // These follow an ordinary name at the beginning of a statement.
        if matches!(
            self.second(),
            TokenKind::LeftParen
                | TokenKind::LeftBracket
                | TokenKind::Assign
                | TokenKind::AddAssign
                | TokenKind::Dot
        ) {
            return None;
        }
        let keyword = Keyword::resembling(word).filter(|keyword| begins_line(*keyword))?;
        if self.misspelled != Some(self.index) {
            self.misspelled = Some(self.index);
            self.report(misspelled(word, keyword, token.span));
        }
        Some(keyword)
    }

    fn is_open(&self, keyword: Keyword) -> bool {
        self.blocks.iter().any(|block| block.keyword == keyword)
    }

    /// `بدأ الشرط «اذا» في السطر 2`
    fn opened(&self, block: OpenBlock) -> String {
        let begun = match block.keyword {
            Keyword::If => "بدأ الشرط",
            Keyword::Function | Keyword::Class => "بدأ تعريف",
            Keyword::Property => "بدأ تفصيل",
            Keyword::Getter | Keyword::Setter => "بدأ الجزء",
            _ => "بدأ التكرار",
        };
        format!(
            "{begun} «{}» في السطر {}",
            block.keyword.spelling(),
            self.lines.line(block.span.start)
        )
    }

    fn mismatched(&mut self, block: OpenBlock, span: Span, written: &str) {
        let closer = closer(block.keyword);
        let message = format!("{}، لكنك كتبت «{written}».", self.opened(block));
        self.report(
            Diagnostic::error("E3002", span, message)
                .with_hint(format!("أغلقه بكتابة «{closer}» أولًا."))
                .with_related(block.span, "بداية الجزء المفتوح"),
        );
    }

    /// Handles a line that begins with `انهاء`. Returns true when it ends the
    /// innermost block.
    fn closer(&mut self) -> bool {
        let end = self.peek().span;
        let opener = match self.second() {
            TokenKind::Keyword(keyword) if is_block(*keyword) => Some(*keyword),
            TokenKind::Identifier(word) if self.is_open(Keyword::Class) => {
                Keyword::from_class_word(word)
            }
            _ => None,
        };
        let Some(block) = self.blocks.last().copied() else {
            self.advance();
            self.report(Diagnostic::error(
                "E3002",
                end,
                "كلمة «انهاء» هنا لا تقابل أي جزء مفتوح.",
            ));
            self.recover();
            return false;
        };
        let Some(opener) = opener else {
            // `انهاء` alone or with an unknown word closes the innermost block.
            let closer = closer(block.keyword);
            self.advance();
            if self.peek().kind != TokenKind::Error {
                let error = Diagnostic::error(
                    "E3002",
                    end,
                    format!("{}، ويجب أن تذكر كلمة الإغلاق ما تغلقه.", self.opened(block)),
                )
                .with_hint(format!("اكتب «{closer}»."))
                .with_related(block.span, "بداية الجزء المفتوح");
                let alone = matches!(self.peek().kind, TokenKind::Newline | TokenKind::End);
                self.report(if alone {
                    error.with_replacement(end, closer)
                } else {
                    error
                });
            }
            self.recover();
            return true;
        };
        if opener != block.keyword {
            let span = end.to(self.tokens[self.index + 1].span);
            let written = format!("انهاء {}", opener.spelling());
            self.mismatched(block, span, &written);
            if self.is_open(opener) {
                // The outer block it closes is still waiting for this line.
                return true;
            }
        }
        self.advance();
        self.advance();
        if self.expect_line_end().is_err() {
            self.recover();
        }
        true
    }

    /// Parses the lines of a block after its opening line.
    fn body(&mut self, keyword: Keyword, span: Span) -> (Vec<Statement>, BlockEnd) {
        let mut statements = Vec::new();
        let end = self.inside(keyword, span, |parser| parser.block(&mut statements));
        (statements, end.unwrap_or(BlockEnd::File))
    }

    /// Runs `parse` for the lines of a block after its opening line. Gives
    /// nothing when blocks are nested too deeply.
    fn inside<T>(
        &mut self,
        keyword: Keyword,
        span: Span,
        parse: impl FnOnce(&mut Self) -> T,
    ) -> Option<T> {
        self.blocks.push(OpenBlock { keyword, span });
        let start = match self.index.checked_sub(1) {
            Some(previous) => self.tokens[previous].span.end,
            None => 0,
        };
        self.body_end = self.tokens.last().map_or(start, |end| end.span.end);
        let result = self.nested(|parser| Ok(parse(parser)));
        self.bodies.push(Block {
            span: Span::new(start, self.body_end.max(start)),
            keyword,
        });
        self.blocks.pop();
        result.ok()
    }

    // Statements

    /// Parses one statement, reporting and skipping it when it is invalid.
    /// `keyword` is the keyword that begins it, if any.
    fn statement(&mut self, keyword: Option<Keyword>) -> Option<Statement> {
        let first = self.peek();
        let kind = match keyword {
            Some(keyword) if is_block(keyword) => {
                self.advance();
                self.block_statement(keyword, first.span)
            }
            _ => match self.simple_statement(keyword) {
                Ok(kind) => kind,
                Err(Reported) => {
                    self.recover();
                    if self.aborted {
                        return None;
                    }
                    StatementKind::Error { body: Vec::new() }
                }
            },
        };
        let last = self.consumed.max(1) - 1;
        let head = match &kind {
            StatementKind::Assign { target, .. } => target.span,
            StatementKind::Expression(Expr {
                kind: ExprKind::Call { function, .. },
                ..
            }) => function.span,
            _ => first.span,
        };
        Some(Statement {
            kind,
            span: first.span.to(self.tokens[last].span),
            head,
        })
    }

    fn simple_statement(&mut self, keyword: Option<Keyword>) -> Parse<StatementKind> {
        let kind = match keyword {
            Some(Keyword::Let | Keyword::Constant) => {
                self.advance();
                self.declaration(keyword == Some(Keyword::Constant))?
            }
            Some(Keyword::Return) => {
                self.advance();
                let bare = matches!(self.peek().kind, TokenKind::Newline | TokenKind::End);
                StatementKind::Return(if bare { None } else { Some(self.expression()?) })
            }
            _ => self.assignment_or_call()?,
        };
        self.expect_line_end()?;
        Ok(kind)
    }

    fn declaration(&mut self, constant: bool) -> Parse<StatementKind> {
        let name = self.name("اسم")?;
        let nullable = self.eat(&TokenKind::Question);
        let annotation = if !nullable && self.eat(&TokenKind::Colon) {
            Some(self.type_name()?)
        } else {
            None
        };
        self.expect_assign()?;
        Ok(StatementKind::Declare {
            constant,
            name,
            nullable,
            annotation,
            value: self.expression()?,
        })
    }

    fn assignment_or_call(&mut self) -> Parse<StatementKind> {
        let first = self.peek();
        let TokenKind::Identifier(word) = &first.kind else {
            return Err(self.unexpected("بداية تعليمة"));
        };
        let target = self.unary()?;
        let token = self.peek();
        let operator = (token.kind == TokenKind::AddAssign).then_some(token.span);
        if operator.is_some() || token.kind == TokenKind::Assign {
            if !is_target(&target) {
                return Err(self.report(Diagnostic::error(
                    "E3001",
                    target.span,
                    "لا يمكن وضع قيمة هنا. الإسناد يكون لاسم أو لخاصية أو لعنصر في قائمة.",
                )));
            }
            self.advance();
            return Ok(StatementKind::Assign {
                target,
                operator,
                value: self.expression()?,
            });
        }
        if matches!(target.kind, ExprKind::Call { .. }) {
            return Ok(StatementKind::Expression(target));
        }
        let is_name = matches!(target.kind, ExprKind::Name(_));
        let text_follows = matches!(self.peek().kind, TokenKind::Text(_));
        let expected = if is_name { "«(» أو «=»" } else { "«=»" };
        let reported = self.unexpected(expected);
        if is_name && text_follows {
            if let Some(last) = self.diagnostics.last_mut() {
                last.hint = Some(format!("ضع النص بين قوسين: {}(\"...\")", excerpt(word)));
            }
        }
        Err(reported)
    }

    fn block_statement(&mut self, keyword: Keyword, span: Span) -> StatementKind {
        match keyword {
            Keyword::If => return self.condition(span),
            Keyword::Class => return self.class(span),
            Keyword::Function if !self.blocks.is_empty() => {
                self.report(
                    Diagnostic::error("E3001", span, "لا يمكن تعريف دالة داخل جزء آخر من البرنامج.")
                        .with_hint("انقل تعريف الدالة إلى خارج الشروط والتكرارات والدوال الأخرى."),
                );
            }
            _ => {}
        }
        let header = self.header(|parser| parser.block_header(keyword));
        let (body, _) = self.body(keyword, span);
        match header {
            None => StatementKind::Error { body },
            Some(Header::While(condition)) => StatementKind::While { condition, body },
            Some(Header::Times(count)) => StatementKind::RepeatTimes { count, body },
            Some(Header::Range(variable, from, to, step)) => StatementKind::RepeatRange {
                variable,
                from,
                to,
                step,
                body,
            },
            Some(Header::Each(variable, list)) => StatementKind::ForEach {
                variable,
                list,
                body,
            },
            Some(Header::Function(name, parameters, result)) => StatementKind::Function {
                name,
                parameters,
                result,
                body,
            },
        }
    }

    fn block_header(&mut self, keyword: Keyword) -> Parse<Header> {
        match keyword {
            Keyword::While => Ok(Header::While(self.expression()?)),
            Keyword::For => {
                let variable = self.name("اسم العنصر")?;
                self.expect_keyword(Keyword::In)?;
                Ok(Header::Each(variable, self.expression()?))
            }
            Keyword::Repeat => {
                let ranged = matches!(self.peek().kind, TokenKind::Identifier(_))
                    && *self.second() == TokenKind::Keyword(Keyword::From);
                if !ranged {
                    let count = self.expression()?;
                    self.expect_keyword(Keyword::Times)?;
                    return Ok(Header::Times(count));
                }
                let variable = self.name("اسم العداد")?;
                self.advance();
                let from = self.expression()?;
                self.expect_keyword(Keyword::To)?;
                let to = self.expression()?;
                let step = if self.eat_keyword(Keyword::Step) {
                    Some(self.expression()?)
                } else {
                    None
                };
                Ok(Header::Range(variable, from, to, step))
            }
            _ => self.function_header(),
        }
    }

    fn function_header(&mut self) -> Parse<Header> {
        let name = self.name("اسم الدالة")?;
        self.open(&TokenKind::LeftParen, "القوس «(» بعد اسم الدالة")?;
        let mut parameters = Vec::new();
        if !self.at(&TokenKind::RightParen) {
            loop {
                let by_reference = self.eat_keyword(Keyword::Reference);
                let name = self.name("اسم المدخل")?;
                if !self.eat(&TokenKind::Colon) {
                    return Err(self.unexpected("«:» ثم نوع المدخل"));
                }
                let annotation = self.type_name()?;
                let default = if self.eat_assign() {
                    Some(self.expression()?)
                } else {
                    None
                };
                parameters.push(Parameter {
                    by_reference,
                    name,
                    annotation,
                    default,
                });
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.close(&TokenKind::RightParen, "فاصلة أو القوس «)»")?;
        let result = if self.eat(&TokenKind::Arrow) {
            Some(self.type_name()?)
        } else {
            None
        };
        Ok(Header::Function(name, parameters, result))
    }

    // Classes

    fn class(&mut self, span: Span) -> StatementKind {
        if !self.blocks.is_empty() {
            self.report(
                Diagnostic::error("E3001", span, "لا يمكن تعريف صنف داخل جزء آخر من البرنامج.")
                    .with_hint(
                        "انقل تعريف الصنف إلى خارج الشروط والتكرارات والدوال والأصناف الأخرى.",
                    ),
            );
        }
        let name = self.header(|parser| parser.name("اسم الصنف"));
        let mut properties = Vec::new();
        self.inside(Keyword::Class, span, |parser| {
            parser.properties(&mut properties)
        });
        match name {
            Some(name) => StatementKind::Class { name, properties },
            None => StatementKind::Error { body: Vec::new() },
        }
    }

    /// Skips to the next line with something on it. The flag is true when the
    /// innermost block ends there.
    fn next_line(&mut self) -> bool {
        while self.eat(&TokenKind::Newline) {}
        self.body_end = self.peek().span.start;
        match self.peek().kind {
            TokenKind::End => {
                self.unclosed();
                true
            }
            TokenKind::Keyword(Keyword::End) => {
                let word = match self.second() {
                    TokenKind::Identifier(word) => Keyword::from_class_word(word),
                    _ => None,
                };
                let in_class =
                    matches!(self.blocks.last(), Some(block) if block.keyword == Keyword::Class);
                let Some(word) = word.filter(|_| in_class) else {
                    return self.closer();
                };
                let span = self.advance().span.to(self.advance().span);
                let message = format!("«{}» هنا لا تقابل أي جزء مفتوح.", closer(word));
                let error = Diagnostic::error("E3002", span, message);
                self.report(
                    error.with_hint(
                        "احذفها. الخاصية التي ليس فيها «قراءة» أو «تعديل» سطر واحد فقط.",
                    ),
                );
                self.recover();
                false
            }
            _ => false,
        }
    }

    fn properties(&mut self, properties: &mut Vec<Property>) {
        while !self.next_line() {
            let token = self.peek();
            // A closer that was reported leaves the end of its line.
            if token.kind == TokenKind::Newline {
                continue;
            }
            if let TokenKind::Keyword(keyword) = token.kind {
                if is_block(keyword) {
                    // Reports functions and classes, and skips what they hold.
                    if !matches!(keyword, Keyword::Function | Keyword::Class) {
                        self.only_properties(token.span);
                    }
                    self.statement(Some(keyword));
                    continue;
                }
            }
            match self.property() {
                Ok(property) => properties.push(property),
                Err(Reported) => self.recover(),
            }
        }
    }

    fn only_properties(&mut self, span: Span) -> Reported {
        self.report(
            Diagnostic::error("E3001", span, "داخل الصنف تُكتب الخصائص فقط.")
                .with_hint("اكتب اسم الخاصية ثم نوعها، مثل: اسم: نص"),
        )
    }

    fn property(&mut self) -> Parse<Property> {
        // `عام: عدد` is a property with that name.
        let mut private = false;
        if let TokenKind::Identifier(word) = &self.peek().kind {
            if matches!(word.as_str(), "خاص" | "عام") && *self.second() != TokenKind::Colon {
                private = word == "خاص";
                self.advance();
            }
        }
        let constant = self.eat_keyword(Keyword::Constant);
        let token = self.peek();
        let is_property = matches!(token.kind, TokenKind::Identifier(_));
        if token.kind == TokenKind::Keyword(Keyword::Let)
            || is_property && !matches!(self.second(), TokenKind::Colon | TokenKind::Newline)
        {
            return Err(self.only_properties(token.span));
        }
        let name = self.name("اسم الخاصية")?;
        if !self.eat(&TokenKind::Colon) {
            return Err(self.unexpected("«:» ثم نوع الخاصية"));
        }
        let annotation = self.type_name()?;
        if self.pending_assign || self.at(&TokenKind::Assign) {
            let span = self.peek().span;
            return Err(self.report(
                Diagnostic::error("E3001", span, "ليس للخاصية قيمة في تعريف الصنف.")
                    .with_hint("تُعطى القيم عند إنشاء الكائن، مثل: طالب(\"علي\")"),
            ));
        }
        self.expect_line_end()?;
        let mut property = Property {
            private,
            constant,
            name,
            annotation,
            getter: None,
            setter: None,
        };
        while self.eat(&TokenKind::Newline) {}
        if self.accessor_word().is_some() {
            let span = property.name.span;
            self.inside(Keyword::Property, span, |parser| {
                parser.accessors(&mut property)
            });
        }
        Ok(property)
    }

    /// `قراءة` or `تعديل` at the beginning of an accessor. With `:` after it,
    /// it is the name of a property.
    fn accessor_word(&mut self) -> Option<Keyword> {
        let TokenKind::Identifier(word) = &self.peek().kind else {
            return None;
        };
        Keyword::from_class_word(word)
            .filter(|word| *word != Keyword::Property && *self.second() != TokenKind::Colon)
    }

    fn accessors(&mut self, property: &mut Property) {
        while !self.next_line() {
            let token = self.peek();
            if token.kind == TokenKind::Newline {
                continue;
            }
            let Some(keyword) = self.accessor_word() else {
                // The next property begins before this one is closed.
                if let Some(block) = self.blocks.last().copied() {
                    let closer = closer(block.keyword);
                    let message = format!("{}، ولم يُغلق قبل هذا السطر.", self.opened(block));
                    self.report(
                        Diagnostic::error("E3002", token.span, message)
                            .with_hint(format!("أغلقه بكتابة «{closer}» أولًا."))
                            .with_related(block.span, "بداية الجزء المفتوح"),
                    );
                }
                return;
            };
            self.advance();
            let setter = keyword == Keyword::Setter;
            let parameter = self.header(|parser| {
                if !setter {
                    return Ok(None);
                }
                parser.open(&TokenKind::LeftParen, "القوس «(» ثم اسم القيمة الجديدة")?;
                let name = parser.name("اسم القيمة الجديدة")?;
                parser.close(&TokenKind::RightParen, "القوس «)»")?;
                Ok(Some(name))
            });
            let (body, _) = self.body(keyword, token.span);
            let place = if setter {
                &mut property.setter
            } else {
                &mut property.getter
            };
            if let Some(first) = place {
                let first = first.stored.span;
                let message = format!("«{}» مكتوبة مرتين لهذه الخاصية.", keyword.spelling());
                self.report(
                    Diagnostic::error("E2002", token.span, message)
                        .with_related(first, "التعريف الأول"),
                );
            } else if let Some(parameter) = parameter {
                *place = Some(Accessor {
                    stored: Name {
                        text: STORED.to_string(),
                        span: token.span,
                    },
                    parameter,
                    body,
                });
            }
        }
    }

    fn condition(&mut self, span: Span) -> StatementKind {
        let mut branches = Vec::new();
        let mut otherwise: Option<Vec<Statement>> = None;
        let mut opener = span;
        let mut condition = self.branch_condition();
        loop {
            let (body, end) = self.body(Keyword::If, opener);
            match condition.take() {
                Some(condition) => branches.push(Branch { condition, body }),
                // A second `والا` was already reported; keep what it holds.
                None => otherwise.get_or_insert_with(Vec::new).extend(body),
            }
            if end != BlockEnd::Else {
                break;
            }
            let word = self.advance().span;
            if otherwise.is_some() {
                self.report(
                    Diagnostic::error(
                        "E3001",
                        word,
                        "لا يمكن أن يأتي جزء آخر بعد «والا» الأخيرة في الشرط نفسه.",
                    )
                    .with_related(opener, "الجزء «والا» السابق"),
                );
                self.recover();
                continue;
            }
            if branches.len() > MAX_HEIGHT {
                self.too_complex(word);
                break;
            }
            opener = word;
            if self.eat_keyword(Keyword::If) {
                condition = self.branch_condition();
            } else {
                otherwise = Some(Vec::new());
                self.header(|_| Ok(()));
            }
        }
        StatementKind::If {
            branches,
            otherwise,
        }
    }

    fn branch_condition(&mut self) -> Option<Expr> {
        let at = self.peek().span;
        let condition = self.header(Self::expression);
        Some(condition.unwrap_or(Expr {
            kind: ExprKind::Error,
            span: at,
            height: 1,
        }))
    }

    // Types

    fn type_name(&mut self) -> Parse<Type> {
        let name = self.name("اسم نوع مثل «عدد» أو «نص»")?;
        let mut span = name.span;
        let element = if self.eat(&TokenKind::Less) {
            let element = self.nested(Self::type_name)?;
            if self.pending_assign {
                return Err(self.unexpected("«>»"));
            }
            self.pending_assign = self.at(&TokenKind::GreaterEqual);
            if !self.pending_assign && !self.at(&TokenKind::Greater) {
                return Err(self.unexpected("«>»"));
            }
            let close = self.advance().span;
            span.end = close.start + 1;
            Some(Box::new(element))
        } else {
            None
        };
        let nullable = !self.pending_assign && self.at(&TokenKind::Question);
        if nullable {
            span = span.to(self.advance().span);
        }
        Ok(Type {
            name,
            element,
            nullable,
            span,
        })
    }

    // Expressions, from the weakest operator to the strongest

    /// Builds a node whose tallest child has the height `below`.
    fn node(&mut self, kind: ExprKind, span: Span, below: usize) -> Parse<Expr> {
        let height = below + 1;
        if height > MAX_HEIGHT {
            return Err(self.too_complex(span));
        }
        Ok(Expr { kind, span, height })
    }

    fn expression(&mut self) -> Parse<Expr> {
        let value = self.binary(1)?;
        if !self.at(&TokenKind::Keyword(Keyword::Else)) || begins_else(self.tokens, self.index) {
            return Ok(value);
        }
        self.advance();
        let fallback = self.nested(Self::expression)?;
        let span = value.span.to(fallback.span);
        let below = value.height.max(fallback.height);
        let kind = ExprKind::Fallback {
            value: Box::new(value),
            fallback: Box::new(fallback),
        };
        self.node(kind, span, below)
    }

    fn binary(&mut self, minimum: u8) -> Parse<Expr> {
        let mut left = self.unary()?;
        let mut previous = 0;
        loop {
            let token = self.peek();
            let Some((operator, strength)) = binary_operator(&token.kind) else {
                return Ok(left);
            };
            if strength < minimum {
                return Ok(left);
            }
            if strength == previous && matches!(strength, EQUALITY | ORDER) {
                self.report(
                    Diagnostic::error("E3006", token.span, "لا يمكن وصل مقارنتين في سلسلة واحدة.")
                        .with_hint("اربط المقارنتين بكلمة «و»، مثل: 1 < س و س < 5"),
                );
            }
            previous = strength;
            self.advance();
            let right = self.binary(strength + 1)?;
            let span = left.span.to(right.span);
            let below = left.height.max(right.height);
            let kind = ExprKind::Binary {
                operator,
                operator_span: token.span,
                left: Box::new(left),
                right: Box::new(right),
            };
            left = self.node(kind, span, below)?;
        }
    }

    fn unary(&mut self) -> Parse<Expr> {
        let token = self.peek();
        let operator = match token.kind {
            TokenKind::Minus => UnaryOperator::Negate,
            TokenKind::Keyword(Keyword::Not) => UnaryOperator::Not,
            _ => return self.postfix(),
        };
        self.advance();
        let operand = self.nested(Self::unary)?;
        let span = token.span.to(operand.span);
        let below = operand.height;
        let kind = ExprKind::Unary {
            operator,
            operand: Box::new(operand),
        };
        self.node(kind, span, below)
    }

    /// A value with the properties and indexes that are read from it. In
    /// `أ.ب.ج` the value is `ج`, and an index belongs to the name before it.
    fn postfix(&mut self) -> Parse<Expr> {
        let mut path = Vec::new();
        loop {
            let first = self.peek();
            let mut value = self.named_or_primary()?;
            let mut indexes = Vec::new();
            while self.at(&TokenKind::LeftBracket) {
                self.open(&TokenKind::LeftBracket, "«[»")?;
                let index = self.nested(Self::expression)?;
                let close = self.close(&TokenKind::RightBracket, "القوس «]»")?;
                indexes.push((index, close));
            }
            let dot = self.peek().span;
            if self.eat(&TokenKind::Dot) {
                if matches!(value.kind, ExprKind::Integer(_) | ExprKind::Decimal(_)) {
                    let error = Diagnostic::error("E3001", dot, "بعد نقطة العدد العشري يأتي رقم.");
                    return Err(self.report(error.with_hint("اكتب مثلًا: 5.0")));
                }
                let ExprKind::Name(text) = value.kind else {
                    let span = value.span;
                    let error = Diagnostic::error("E3001", span, "المتوقع قبل النقطة اسم خاصية.");
                    return Err(
                        self.report(error.with_hint("تُكتب الخاصية أولًا ثم صاحبها، مثل: اسم.الطالب"))
                    );
                };
                let name = Name {
                    text,
                    span: value.span,
                };
                path.push((name, indexes));
                if path.len() > MAX_HEIGHT {
                    return Err(self.too_complex(first.span));
                }
                continue;
            }
            value = self.indexed(value, indexes)?;
            for (name, indexes) in path.into_iter().rev() {
                let span = name.span.to(value.span);
                let below = value.height;
                let kind = ExprKind::Property {
                    name,
                    object: Box::new(value),
                };
                value = self.node(kind, span, below)?;
                value = self.indexed(value, indexes)?;
            }
            return Ok(value);
        }
    }

    fn indexed(&mut self, mut value: Expr, indexes: Vec<(Expr, Span)>) -> Parse<Expr> {
        for (index, close) in indexes {
            // The object of a property is written after the index.
            let span = Span::new(value.span.start, value.span.end.max(close.end));
            let below = value.height.max(index.height);
            let kind = ExprKind::Index {
                list: Box::new(value),
                index: Box::new(index),
            };
            value = self.node(kind, span, below)?;
        }
        Ok(value)
    }

    fn named_or_primary(&mut self) -> Parse<Expr> {
        let first = self.peek();
        if let TokenKind::Identifier(word) = &first.kind {
            self.advance();
            let function = Name {
                text: word.clone(),
                span: first.span,
            };
            if self.at(&TokenKind::LeftParen) {
                self.nested(|parser| parser.call(function))
            } else {
                Ok(name_value(function))
            }
        } else {
            self.primary()
        }
    }

    fn call(&mut self, function: Name) -> Parse<Expr> {
        self.open(&TokenKind::LeftParen, "القوس «(»")?;
        let mut arguments = Vec::new();
        if !self.at(&TokenKind::RightParen) {
            loop {
                arguments.push(self.argument()?);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
        }
        let close = self.close(&TokenKind::RightParen, "فاصلة أو القوس «)»")?;
        let span = function.span.to(close);
        let heights = arguments.iter().map(|argument| argument.value.height);
        let below = heights.max().unwrap_or(0);
        let kind = ExprKind::Call {
            function,
            arguments,
        };
        self.node(kind, span, below)
    }

    fn argument(&mut self) -> Parse<Argument> {
        let named = matches!(self.peek().kind, TokenKind::Identifier(_))
            && *self.second() == TokenKind::Assign;
        let name = if named {
            let name = self.name("اسم المدخل")?;
            self.advance();
            Some(name)
        } else {
            None
        };
        let by_reference = self.eat_keyword(Keyword::Reference);
        let value = if by_reference {
            let name = self.name("اسم متغير بعد «مرجع»")?;
            let token = self.peek();
            let inside = match token.kind {
                TokenKind::Dot => "خاصية",
                TokenKind::LeftBracket => "عنصرًا في قائمة",
                _ => "",
            };
            if !inside.is_empty() {
                let error = Diagnostic::error(
                    "E3001",
                    token.span,
                    format!("«مرجع» تأخذ متغيرًا كاملًا، لا {inside}."),
                );
                return Err(self.report(error.with_hint(
                    "انسخ القيمة إلى متغير، ومرره بـ«مرجع»، ثم ضع المتغير في مكان القيمة.",
                )));
            }
            name_value(name)
        } else {
            self.expression()?
        };
        Ok(Argument {
            name,
            by_reference,
            value,
        })
    }

    /// Everything except names and calls, which `postfix` reads.
    fn primary(&mut self) -> Parse<Expr> {
        let token = self.peek();
        let (kind, below) = match &token.kind {
            TokenKind::Integer(digits) => (ExprKind::Integer(digits.clone()), 0),
            TokenKind::Decimal(digits) => (ExprKind::Decimal(digits.clone()), 0),
            TokenKind::Keyword(Keyword::True) => (ExprKind::Boolean(true), 0),
            TokenKind::Keyword(Keyword::False) => (ExprKind::Boolean(false), 0),
            TokenKind::Keyword(Keyword::Nothing) => (ExprKind::Nothing, 0),
            TokenKind::Text(segments) => {
                let parts = self.text(segments)?;
                let heights = parts.iter().map(|part| match part {
                    TextPart::Literal(_) => 0,
                    TextPart::Value(value) => value.height,
                });
                let below = heights.max().unwrap_or(0);
                (ExprKind::Text(parts), below)
            }
            TokenKind::LeftParen => {
                self.open(&TokenKind::LeftParen, "«(»")?;
                let inner = self.nested(Self::expression)?;
                let close = self.close(&TokenKind::RightParen, "القوس «)»")?;
                return Ok(Expr {
                    span: token.span.to(close),
                    ..inner
                });
            }
            TokenKind::LeftBracket => {
                self.open(&TokenKind::LeftBracket, "«[»")?;
                let mut items = Vec::new();
                if !self.at(&TokenKind::RightBracket) {
                    loop {
                        items.push(self.nested(Self::expression)?);
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                let close = self.close(&TokenKind::RightBracket, "فاصلة أو القوس «]»")?;
                let below = items.iter().map(|item| item.height).max().unwrap_or(0);
                return self.node(ExprKind::List(items), token.span.to(close), below);
            }
            _ => return Err(self.unexpected("قيمة")),
        };
        self.advance();
        self.node(kind, token.span, below)
    }

    /// Parses the `{...}` parts of a string with their own token lists.
    fn text(&mut self, segments: &'a [TextSegment]) -> Parse<Vec<TextPart>> {
        let mut parts = Vec::new();
        for segment in segments {
            parts.push(match segment {
                TextSegment::Literal(text) => TextPart::Literal(text.clone()),
                TextSegment::Value(tokens) => {
                    let mut inner = Parser::new(tokens, self.lines, self.nesting);
                    inner.inside_text = true;
                    let value = inner.nested(|inner| {
                        let value = inner.expression()?;
                        if inner.at(&TokenKind::End) {
                            return Ok(value);
                        }
                        Err(inner.unexpected("القوس «}»"))
                    });
                    self.diagnostics.append(&mut inner.diagnostics);
                    if inner.aborted {
                        let end = self.tokens[self.tokens.len() - 1].span;
                        return Err(self.abort_at(end));
                    }
                    TextPart::Value(value?)
                }
            });
        }
        Ok(parts)
    }

    /// Stops after an inner parser has already reported the limit.
    fn abort_at(&mut self, span: Span) -> Reported {
        self.aborted = true;
        self.too_complex(span)
    }
}

enum Header {
    While(Expr),
    Times(Expr),
    Range(Name, Expr, Expr, Option<Expr>),
    Each(Name, Expr),
    Function(Name, Vec<Parameter>, Option<Type>),
}

fn is_block(keyword: Keyword) -> bool {
    use Keyword::*;
    matches!(keyword, If | While | Repeat | For | Function | Class)
}

/// Keywords that open, divide or close a block.
fn shapes_blocks(keyword: Keyword) -> bool {
    is_block(keyword) || matches!(keyword, Keyword::Else | Keyword::End)
}

/// Keywords that can only appear at the beginning of a line, except `والا`.
fn begins_line(keyword: Keyword) -> bool {
    use Keyword::*;
    shapes_blocks(keyword) || matches!(keyword, Let | Constant | Return)
}

/// True when the `والا` at `index` divides a condition: it begins its line and
/// is followed by `اذا` or nothing. Elsewhere it gives a fallback value.
fn begins_else(tokens: &[Token], index: usize) -> bool {
    let first = index == 0 || tokens[index - 1].kind == TokenKind::Newline;
    first
        && matches!(
            tokens[index + 1].kind,
            TokenKind::Keyword(Keyword::If) | TokenKind::Newline | TokenKind::End
        )
}

/// Pairs brackets across lines. A line that begins with a statement keyword
/// cannot be inside brackets, so brackets still open there are never closed.
fn matching_brackets(tokens: &[Token]) -> Vec<Option<usize>> {
    let mut closers = vec![None; tokens.len()];
    let mut open = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        match token.kind {
            TokenKind::LeftParen | TokenKind::LeftBracket => open.push(index),
            TokenKind::RightParen | TokenKind::RightBracket => {
                if let Some(opener) = open.pop() {
                    closers[opener] = Some(index);
                }
            }
            TokenKind::Keyword(Keyword::Else) if !begins_else(tokens, index) => {}
            TokenKind::Keyword(keyword)
                if begins_line(keyword)
                    && index > 0
                    && tokens[index - 1].kind == TokenKind::Newline =>
            {
                open.clear();
            }
            _ => {}
        }
    }
    closers
}

/// A name, or a property or element of something that has a name.
fn is_target(target: &Expr) -> bool {
    match &target.kind {
        ExprKind::Name(_) => true,
        ExprKind::Index { list, .. } => is_target(list),
        ExprKind::Property { object, .. } => is_target(object),
        _ => false,
    }
}

fn name_value(name: Name) -> Expr {
    Expr {
        kind: ExprKind::Name(name.text),
        span: name.span,
        height: 1,
    }
}

fn closer(keyword: Keyword) -> String {
    format!("{} {}", Keyword::End.spelling(), keyword.spelling())
}

const EQUALITY: u8 = 3;
const ORDER: u8 = 4;

fn binary_operator(kind: &TokenKind) -> Option<(BinaryOperator, u8)> {
    use BinaryOperator::*;
    Some(match kind {
        TokenKind::Keyword(Keyword::Or) => (Or, 1),
        TokenKind::Keyword(Keyword::And) => (And, 2),
        TokenKind::Equal => (Equal, EQUALITY),
        TokenKind::NotEqual => (NotEqual, EQUALITY),
        TokenKind::Less => (Less, ORDER),
        TokenKind::LessEqual => (LessEqual, ORDER),
        TokenKind::Greater => (Greater, ORDER),
        TokenKind::GreaterEqual => (GreaterEqual, ORDER),
        TokenKind::Plus => (Add, 5),
        TokenKind::Minus => (Subtract, 5),
        TokenKind::Star => (Multiply, 6),
        TokenKind::Slash => (Divide, 6),
        TokenKind::Percent => (Remainder, 6),
        _ => return None,
    })
}

fn misspelled(word: &str, keyword: Keyword, span: Span) -> Diagnostic {
    let spelling = keyword.spelling();
    Diagnostic::error(
        "E3001",
        span,
        format!("كلمة «{}» ليست من كلمات اللغة.", excerpt(word)),
    )
    .with_hint(format!("هل تقصد «{spelling}»؟"))
    .with_replacement(span, spelling)
}

fn describe(token: &Token) -> String {
    let symbol = match &token.kind {
        TokenKind::Keyword(keyword) => keyword.spelling(),
        TokenKind::Identifier(name) => return format!("«{}»", excerpt(name)),
        TokenKind::Integer(digits) | TokenKind::Decimal(digits) => {
            return format!("العدد {}", excerpt(digits))
        }
        TokenKind::Text(_) => return "نص".to_string(),
        TokenKind::Newline => return "نهاية السطر".to_string(),
        TokenKind::End => return "نهاية الملف".to_string(),
        TokenKind::Error => return "رمز غير معروف".to_string(),
        TokenKind::LeftParen => "(",
        TokenKind::RightParen => ")",
        TokenKind::LeftBracket => "[",
        TokenKind::RightBracket => "]",
        TokenKind::Comma => return "فاصلة".to_string(),
        TokenKind::Dot => ".",
        TokenKind::Colon => ":",
        TokenKind::Arrow => "->",
        TokenKind::Question => return "علامة استفهام".to_string(),
        TokenKind::Assign => "=",
        TokenKind::AddAssign => "+=",
        TokenKind::Equal => "==",
        TokenKind::NotEqual => "!=",
        TokenKind::Less => "<",
        TokenKind::LessEqual => "<=",
        TokenKind::Greater => ">",
        TokenKind::GreaterEqual => ">=",
        TokenKind::Plus => "+",
        TokenKind::Minus => "-",
        TokenKind::Star => "*",
        TokenKind::Slash => "/",
        TokenKind::Percent => "%",
    };
    format!("«{symbol}»")
}
