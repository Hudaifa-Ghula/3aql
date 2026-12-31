//! Checked, typed program. Every name is resolved, every conversion is
//! explicit and every operation knows the type it works on.

use std::rc::Rc;

use crate::source::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Integer,
    Decimal,
    Boolean,
    Text,
    Character,
    /// What `ادخل_تلقائيا` returns: an integer, a decimal or a text.
    Choice,
    /// `قائمة<T>`
    List(Box<Type>),
    /// An object of `Program::classes`, by index, with the name of the class.
    Class(usize, Rc<str>),
    /// `T؟`. Never nested directly in another `Nullable`.
    Nullable(Box<Type>),
    /// The type of `لاشيء` before it meets a nullable type.
    Nothing,
    /// The element type of `[]` before it meets another list.
    Undecided,
    /// The type of something already reported. It matches everything, so one
    /// mistake is not reported again wherever its result is used.
    Unknown,
}

impl Type {
    /// The name used in source code and messages.
    pub fn name(&self) -> String {
        match self {
            Type::Integer => "عدد",
            Type::Decimal => "عشري",
            Type::Boolean => "منطقي",
            Type::Text => "نص",
            Type::Character => "حرف",
            Type::Choice => "قيمة تلقائية",
            Type::Nullable(inner) => return format!("{}؟", inner.name()),
            Type::List(element) => return format!("قائمة<{}>", element.name()),
            Type::Class(_, name) => return name.to_string(),
            Type::Nothing => "لاشيء",
            Type::Undecided => "غير محدد",
            Type::Unknown => "غير معروف",
        }
        .to_string()
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Type::Integer | Type::Decimal)
    }

    /// The same type, able to be absent.
    pub fn nullable(self) -> Type {
        match self {
            Type::Nullable(_) | Type::Unknown => self,
            other => Type::Nullable(Box::new(other)),
        }
    }

    /// The type without `؟`.
    pub fn present(&self) -> &Type {
        match self {
            Type::Nullable(inner) => inner,
            other => other,
        }
    }

    /// False for `لاشيء` and `[]`, and lists of them, whose type is not known
    /// from the value alone.
    pub fn is_complete(&self) -> bool {
        match self {
            Type::Nothing | Type::Undecided => false,
            Type::List(inner) | Type::Nullable(inner) => inner.is_complete(),
            _ => true,
        }
    }

    /// True when values share memory that must be counted.
    pub fn is_managed(&self) -> bool {
        match self {
            Type::Text | Type::Choice | Type::List(_) | Type::Class(..) => true,
            Type::Nullable(inner) => inner.is_managed(),
            _ => false,
        }
    }
}

/// Index into `Program::variables`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Variable(pub usize);

#[derive(Debug, Clone, PartialEq)]
pub struct Local {
    pub ty: Type,
    /// A `مرجع` parameter: it stands for a variable of the caller.
    pub by_reference: bool,
    /// `القيمة` in `تعديل`: it may have no value yet while an object is made.
    pub guarded: bool,
    /// True when it can change after its first value.
    pub changes: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    /// The variables of all functions and of the top level.
    pub variables: Vec<Local>,
    pub functions: Vec<Function>,
    pub classes: Vec<Class>,
    /// Every list type and class in use, after the types inside it.
    pub types: Vec<Type>,
    pub statements: Vec<Statement>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Class {
    pub properties: Vec<Property>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Property {
    pub name: String,
    pub ty: Type,
    /// The function that stores a value, instead of storing it directly. Its
    /// parameters are the stored value and the new one.
    pub setter: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: Span,
    /// Makes an object of this class from one parameter for each property. It
    /// has no body of its own.
    pub constructs: Option<usize>,
    pub parameters: Vec<Variable>,
    /// `None` when the function gives no value.
    pub result: Option<Type>,
    pub body: Vec<Statement>,
    /// True when it calls functions of the program, and so may recurse.
    pub calls: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Statement {
    pub kind: StatementKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StatementKind {
    Declare(Variable, Expr),
    Assign(Variable, Expr),
    /// Changes one element or property inside `variable`. The path begins at
    /// the variable.
    AssignInside {
        variable: Variable,
        path: Vec<Step>,
        /// Stores the value in the property at the end of the path.
        setter: Option<usize>,
        value: Expr,
    },
    /// Writes the values with spaces between them, then a line end if asked.
    Output {
        values: Vec<Expr>,
        line: bool,
    },
    /// Runs a call and drops its value, if it has one.
    Evaluate(Expr),
    If {
        branches: Vec<(Expr, Vec<Statement>)>,
        otherwise: Vec<Statement>,
    },
    While(Expr, Vec<Statement>),
    Times(Expr, Vec<Statement>),
    Range {
        variable: Variable,
        from: Expr,
        to: Expr,
        step: Option<Expr>,
        body: Vec<Statement>,
    },
    /// Goes over the list as it was at the beginning.
    ForEach {
        variable: Variable,
        list: Expr,
        body: Vec<Statement>,
    },
    Return(Option<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// The index is stored in the variable first, because the new value may
    /// read the old element.
    Index(Variable, Expr),
    Property(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Integer(i64),
    Decimal(f64),
    Boolean(bool),
    Text(String),
    Character(char),
    Variable(Variable),
    List(Vec<Expr>),
    /// An index outside the list is reported at the index.
    Index(Box<Expr>, Box<Expr>),
    /// The stored value of a property, by its index in the class.
    Property(Box<Expr>, usize),
    /// Integer to decimal.
    Widen(Box<Expr>),
    /// `T` to `T؟`.
    Wrap(Box<Expr>),
    /// `T؟` to `T`, where the checker proved that the value is present.
    Unwrap(Box<Expr>),
    /// `لاشيء` with a known type.
    Absent,
    IsAbsent(Box<Expr>),
    /// An integer, decimal or text to `Choice`.
    Choose(Box<Expr>),
    Negate(Box<Expr>),
    Not(Box<Expr>),
    /// Both operands have the type of the result, except that `Divide` always
    /// works on decimals. A failure is reported at the operator's span.
    Arithmetic(Arithmetic, Span, Box<Expr>, Box<Expr>),
    /// Both operands have the same type.
    Compare(Comparison, Box<Expr>, Box<Expr>),
    /// The right side is evaluated only when it decides the result.
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    /// The parts of a text with values inside it.
    Join(Vec<Expr>),
    /// Any printable value to the text `اطبع` shows for it.
    ToText(Box<Expr>),
    /// Characters in a text, or elements in a list.
    Length(Box<Expr>),
    /// Can fail: a text or a choice to the type of the expression, or a
    /// decimal to an integer.
    Convert(Box<Expr>),
    /// Can fail: reads one line as the type of the expression.
    Input(Option<Box<Expr>>),
    /// Gives `value`, or `fallback` when a conversion or input inside `value`
    /// fails, or when `value` is absent.
    Handle {
        value: Box<Expr>,
        fallback: Box<Expr>,
    },
    /// Gives `value`, or absence when a conversion or input inside it fails.
    AbsentOnFailure(Box<Expr>),
    /// Arguments are in the order of evaluation.
    Call {
        function: usize,
        arguments: Vec<Argument>,
    },
    /// Only in programs that failed the check.
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Argument {
    /// Index of the parameter it is for.
    pub parameter: usize,
    pub value: ArgumentValue,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArgumentValue {
    Value(Expr),
    Reference(Variable),
}

impl Expr {
    /// Adds the variables that calls inside this value receive as `مرجع`.
    /// Nothing else can change a variable while a value is evaluated, because
    /// functions see only their parameters.
    pub fn changed_variables(&self, changed: &mut Vec<Variable>) {
        match &self.kind {
            ExprKind::Integer(_)
            | ExprKind::Decimal(_)
            | ExprKind::Boolean(_)
            | ExprKind::Text(_)
            | ExprKind::Character(_)
            | ExprKind::Variable(_)
            | ExprKind::Absent
            | ExprKind::Error => {}
            ExprKind::Property(value, _)
            | ExprKind::Widen(value)
            | ExprKind::Wrap(value)
            | ExprKind::Unwrap(value)
            | ExprKind::IsAbsent(value)
            | ExprKind::Choose(value)
            | ExprKind::Negate(value)
            | ExprKind::Not(value)
            | ExprKind::ToText(value)
            | ExprKind::Length(value)
            | ExprKind::Convert(value)
            | ExprKind::AbsentOnFailure(value) => value.changed_variables(changed),
            ExprKind::Arithmetic(_, _, left, right)
            | ExprKind::Compare(_, left, right)
            | ExprKind::Index(left, right)
            | ExprKind::And(left, right)
            | ExprKind::Or(left, right)
            | ExprKind::Handle {
                value: left,
                fallback: right,
            } => {
                left.changed_variables(changed);
                right.changed_variables(changed);
            }
            ExprKind::Join(parts) | ExprKind::List(parts) => {
                for part in parts {
                    part.changed_variables(changed);
                }
            }
            ExprKind::Input(prompt) => {
                if let Some(prompt) = prompt {
                    prompt.changed_variables(changed);
                }
            }
            ExprKind::Call { arguments, .. } => {
                for argument in arguments {
                    match &argument.value {
                        ArgumentValue::Value(value) => value.changed_variables(changed),
                        ArgumentValue::Reference(variable) => changed.push(*variable),
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arithmetic {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}
