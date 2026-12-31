//! Syntax tree for the MVP grammar in docs/grammar.md.

use crate::lexer::Keyword;
use crate::source::Span;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Program {
    pub statements: Vec<Statement>,
    /// The inside of every block, for editors.
    pub blocks: Vec<Block>,
}

/// From the end of the line that opens a block, to the word that closes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub span: Span,
    /// The word that opened it.
    pub keyword: Keyword,
}

impl Block {
    /// True when names outside the block cannot be used in it.
    pub fn is_closed(&self) -> bool {
        matches!(
            self.keyword,
            Keyword::Function | Keyword::Class | Keyword::Getter | Keyword::Setter
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    pub kind: StatementKind,
    pub span: Span,
    /// The opening keyword or name, where a problem with the whole statement
    /// is reported.
    pub head: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatementKind {
    Declare {
        constant: bool,
        name: Name,
        /// `متغير درجة؟ = ...`
        nullable: bool,
        annotation: Option<Type>,
        value: Expr,
    },
    Assign {
        target: Expr,
        /// Where `+=` is, or `None` for `=`.
        operator: Option<Span>,
        value: Expr,
    },
    /// Always a call.
    Expression(Expr),
    If {
        branches: Vec<Branch>,
        otherwise: Option<Vec<Statement>>,
    },
    While {
        condition: Expr,
        body: Vec<Statement>,
    },
    RepeatTimes {
        count: Expr,
        body: Vec<Statement>,
    },
    RepeatRange {
        variable: Name,
        from: Expr,
        to: Expr,
        step: Option<Expr>,
        body: Vec<Statement>,
    },
    ForEach {
        variable: Name,
        list: Expr,
        body: Vec<Statement>,
    },
    Function {
        name: Name,
        parameters: Vec<Parameter>,
        result: Option<Type>,
        body: Vec<Statement>,
    },
    Class {
        name: Name,
        properties: Vec<Property>,
    },
    Return(Option<Expr>),
    /// A statement, or the opening line of a block, that could not be parsed.
    /// `body` keeps what was inside the block.
    Error {
        body: Vec<Statement>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    pub condition: Expr,
    pub body: Vec<Statement>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    pub by_reference: bool,
    pub name: Name,
    pub annotation: Type,
    pub default: Option<Expr>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    pub private: bool,
    pub constant: bool,
    pub name: Name,
    pub annotation: Type,
    pub getter: Option<Accessor>,
    pub setter: Option<Accessor>,
}

/// The `قراءة` or `تعديل` that a property defines for itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accessor {
    /// `القيمة`, at the word that opens the accessor.
    pub stored: Name,
    /// The new value that `تعديل` receives.
    pub parameter: Option<Name>,
    pub body: Vec<Statement>,
}

impl Accessor {
    /// True for `ناتج القيمة`, or `القيمة = ` and the new value: what happens
    /// without an accessor.
    pub fn is_default(&self) -> bool {
        let is = |value: &Expr, name: &Name| matches!(&value.kind, ExprKind::Name(text) if *text == name.text);
        match (&self.body[..], &self.parameter) {
            (
                [Statement {
                    kind: StatementKind::Return(Some(value)),
                    ..
                }],
                None,
            ) => is(value, &self.stored),
            (
                [Statement {
                    kind:
                        StatementKind::Assign {
                            target,
                            operator: None,
                            value,
                        },
                    ..
                }],
                Some(new),
            ) => is(target, &self.stored) && is(value, new) && new.text != self.stored.text,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type {
    pub name: Name,
    /// The `T` of `قائمة<T>`.
    pub element: Option<Box<Type>>,
    pub nullable: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
    /// Levels of the tree from here down. The parser limits it, so later
    /// passes can use recursion safely.
    pub height: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprKind {
    /// ASCII digits, whichever digit set the source used.
    Integer(String),
    Decimal(String),
    Boolean(bool),
    Nothing,
    Text(Vec<TextPart>),
    List(Vec<Expr>),
    Name(String),
    Unary {
        operator: UnaryOperator,
        operand: Box<Expr>,
    },
    Binary {
        operator: BinaryOperator,
        operator_span: Span,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `value والا fallback`
    Fallback {
        value: Box<Expr>,
        fallback: Box<Expr>,
    },
    Call {
        function: Name,
        arguments: Vec<Argument>,
    },
    Index {
        list: Box<Expr>,
        index: Box<Expr>,
    },
    /// `name.object`
    Property {
        name: Name,
        object: Box<Expr>,
    },
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextPart {
    Literal(String),
    Value(Expr),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Argument {
    pub name: Option<Name>,
    pub by_reference: bool,
    pub value: Expr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    Negate,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    Or,
    And,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

/// One step of `walk`.
pub enum Node<'a> {
    Statement(&'a Statement),
    Expr(&'a Expr),
}

/// Visits every statement and expression, parents before children.
pub fn walk<'a>(statements: &'a [Statement], visit: &mut dyn FnMut(Node<'a>)) {
    for statement in statements {
        visit(Node::Statement(statement));
        match &statement.kind {
            StatementKind::Declare { value, .. } => walk_expr(value, visit),
            StatementKind::Assign { target, value, .. } => {
                walk_expr(target, visit);
                walk_expr(value, visit);
            }
            StatementKind::Expression(value) => walk_expr(value, visit),
            StatementKind::If {
                branches,
                otherwise,
            } => {
                for branch in branches {
                    walk_expr(&branch.condition, visit);
                    walk(&branch.body, visit);
                }
                walk(otherwise.as_deref().unwrap_or(&[]), visit);
            }
            StatementKind::While { condition, body } => {
                walk_expr(condition, visit);
                walk(body, visit);
            }
            StatementKind::RepeatTimes { count, body } => {
                walk_expr(count, visit);
                walk(body, visit);
            }
            StatementKind::RepeatRange {
                from,
                to,
                step,
                body,
                ..
            } => {
                walk_expr(from, visit);
                walk_expr(to, visit);
                step.iter().for_each(|step| walk_expr(step, visit));
                walk(body, visit);
            }
            StatementKind::ForEach { list, body, .. } => {
                walk_expr(list, visit);
                walk(body, visit);
            }
            StatementKind::Function { body, .. } | StatementKind::Error { body } => {
                walk(body, visit)
            }
            StatementKind::Class { properties, .. } => {
                for property in properties {
                    for accessor in property.getter.iter().chain(&property.setter) {
                        walk(&accessor.body, visit);
                    }
                }
            }
            StatementKind::Return(value) => value.iter().for_each(|value| walk_expr(value, visit)),
        }
    }
}

pub fn walk_expr<'a>(expr: &'a Expr, visit: &mut dyn FnMut(Node<'a>)) {
    visit(Node::Expr(expr));
    match &expr.kind {
        ExprKind::Text(parts) => {
            for part in parts {
                if let TextPart::Value(value) = part {
                    walk_expr(value, visit);
                }
            }
        }
        ExprKind::List(items) => items.iter().for_each(|item| walk_expr(item, visit)),
        ExprKind::Unary { operand, .. } => walk_expr(operand, visit),
        ExprKind::Property { object, .. } => walk_expr(object, visit),
        ExprKind::Binary { left, right, .. } => {
            walk_expr(left, visit);
            walk_expr(right, visit);
        }
        ExprKind::Fallback { value, fallback } => {
            walk_expr(value, visit);
            walk_expr(fallback, visit);
        }
        ExprKind::Call { arguments, .. } => {
            for argument in arguments {
                walk_expr(&argument.value, visit);
            }
        }
        ExprKind::Index { list, index } => {
            walk_expr(list, visit);
            walk_expr(index, visit);
        }
        ExprKind::Integer(_)
        | ExprKind::Decimal(_)
        | ExprKind::Boolean(_)
        | ExprKind::Nothing
        | ExprKind::Name(_)
        | ExprKind::Error => {}
    }
}
