//! Name resolution and type checking: turns a syntax tree into `ir::Program`.

mod classes;
mod expressions;
mod functions;
mod names;
pub mod place;

pub use functions::BUILT_IN;

pub const TYPES: [&str; 6] = ["عدد", "عشري", "منطقي", "نص", "حرف", "قائمة"];

use std::collections::{HashMap, HashSet};

use crate::ast::{self, Node, StatementKind as Syntax};
use crate::diagnostics::{excerpt, Diagnostic};
use crate::ir::{
    Arithmetic, Expr, ExprKind, Local, Program, Statement, StatementKind, Step, Type, Variable,
};
use crate::parser::STORED;
use crate::source::Span;
use classes::Class;
use functions::Signature;
use names::{closest, suggest};

/// `end` is the offset of the end of the file, for an empty program.
pub fn check(program: &ast::Program, end: usize) -> Result<Program, Vec<Diagnostic>> {
    if program.statements.is_empty() {
        return Err(vec![Diagnostic::error(
            "E3005",
            Span::new(end, end),
            "لا توجد أي تعليمة في الملف.",
        )
        .with_hint("مثال صحيح: اطبع(\"مرحبا بالعالم\")")]);
    }
    let mut checker = Checker {
        budget: names::COMPARISONS,
        ..Checker::default()
    };
    checker.functions(&program.statements);
    checker.enter_function(None);
    let (statements, _) = checker.statements(&program.statements);
    checker.program.statements = statements;
    if checker.diagnostics.is_empty() {
        Ok(checker.program)
    } else {
        Err(checker.diagnostics)
    }
}

#[derive(Default)]
struct Checker<'a> {
    program: Program,
    /// Names declared so far in the current function, innermost block last.
    scopes: Vec<HashMap<&'a str, Declared>>,
    /// Nullable variables known to hold a value at this point.
    present: HashSet<Variable>,
    /// Variables that may have changed, oldest first.
    changed: Vec<Variable>,
    /// Conversions and inputs that no `والا` handles so far.
    fallible: usize,
    /// First definition of each function.
    function_names: HashMap<&'a str, usize>,
    signatures: Vec<Signature<'a>>,
    /// First definition of each class.
    class_names: HashMap<&'a str, usize>,
    classes: Vec<Class<'a>>,
    /// True once the properties of all classes have their types.
    classes_known: bool,
    /// Names declared at the top level, which functions cannot see.
    outside: HashMap<&'a str, Span>,
    /// The function being checked, or `None` at the top level.
    function: Option<usize>,
    budget: usize,
    diagnostics: Vec<Diagnostic>,
    /// The place an editor asks about, and what is known there.
    watched: Option<place::Watch<'a>>,
}

#[derive(Clone, Copy)]
struct Declared {
    variable: Variable,
    role: Role,
    span: Span,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Variable,
    Constant,
    /// The variable of a `كرر` loop.
    Counter,
    /// The variable of a `لكل` loop.
    Item,
    /// `القيمة` in `قراءة`.
    Stored,
}

/// What a value must fit, for messages.
enum Target<'n> {
    Variable(&'n str),
    Argument(&'n str),
    Result(&'n str),
    Property(&'n str),
    Element,
    Fallback,
}

/// Variables proved present when a condition is true, and when it is false.
#[derive(Default)]
struct Facts {
    when_true: Vec<Variable>,
    when_false: Vec<Variable>,
}

impl<'a> Checker<'a> {
    fn report(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }

    // Statements

    /// Checks a list of statements in the current scope. The flag is true when
    /// the end of the list can never be reached.
    fn statements(&mut self, statements: &'a [ast::Statement]) -> (Vec<Statement>, bool) {
        let mut checked = Vec::new();
        let mut returns = false;
        for statement in statements {
            self.watch_statement(statement.span);
            // Also when its value is wrong, which has an error of its own.
            returns |= matches!(statement.kind, Syntax::Return(_));
            if let Some((kind, ends)) = self.statement(statement) {
                returns |= ends;
                checked.push(Statement {
                    kind,
                    span: statement.span,
                });
            }
        }
        (checked, returns)
    }

    /// Checks the body of a block in a scope of its own.
    fn block(&mut self, statements: &'a [ast::Statement]) -> (Vec<Statement>, bool) {
        self.scopes.push(HashMap::new());
        let checked = self.statements(statements);
        self.scopes.pop();
        checked
    }

    fn statement(&mut self, statement: &'a ast::Statement) -> Option<(StatementKind, bool)> {
        let kind = match &statement.kind {
            Syntax::Declare {
                constant,
                name,
                nullable,
                annotation,
                value,
            } => self.declare(*constant, name, *nullable, annotation.as_ref(), value)?,
            Syntax::Assign {
                target,
                operator,
                value,
            } => self.assign(target, *operator, value)?,
            Syntax::Expression(call) => self.call_statement(call)?,
            Syntax::If {
                branches,
                otherwise,
            } => return Some(self.condition_statement(branches, otherwise.as_deref())),
            Syntax::While { condition, body } => {
                self.forget_changed_in(body, Some(condition));
                let (condition, facts) = self.boolean(condition);
                let after = self.present.clone();
                self.present.extend(facts.when_true);
                let (body, _) = self.block(body);
                // Changes in the body were already forgotten before the loop.
                self.present = after;
                self.present.extend(facts.when_false);
                let forever = condition.kind == ExprKind::Boolean(true);
                return Some((StatementKind::While(condition, body), forever));
            }
            Syntax::RepeatTimes { count, body } => {
                let count = self.integer_value(count, "عدد مرات التكرار");
                let (body, _) = self.loop_body(body);
                StatementKind::Times(count, body)
            }
            Syntax::RepeatRange {
                variable,
                from,
                to,
                step,
                body,
            } => {
                let from = self.integer_value(from, "بداية التكرار");
                let to = self.integer_value(to, "نهاية التكرار");
                let step = step
                    .as_ref()
                    .map(|step| self.integer_value(step, "خطوة التكرار"));
                self.scopes.push(HashMap::new());
                let counter = self.new_variable(Type::Integer);
                self.name_variable(variable, counter, Role::Counter);
                let (body, _) = self.loop_body(body);
                self.scopes.pop();
                StatementKind::Range {
                    variable: counter,
                    from,
                    to,
                    step,
                    body,
                }
            }
            Syntax::Return(value) => {
                return self
                    .return_statement(statement.head, value.as_ref())
                    .map(|value| (StatementKind::Return(value), true))
            }
            Syntax::ForEach {
                variable,
                list,
                body,
            } => {
                let list = self.expression(list);
                let list = self.present_value(list);
                let element = match &list.ty {
                    Type::List(element) => (**element).clone(),
                    Type::Unknown => Type::Unknown,
                    other => {
                        self.report(Diagnostic::error(
                            "E1001",
                            list.span,
                            format!("تمر «لكل» على قائمة، لكن هذا من النوع «{}».", other.name()),
                        ));
                        Type::Unknown
                    }
                };
                self.scopes.push(HashMap::new());
                let item = self.new_variable(element);
                self.name_variable(variable, item, Role::Item);
                let (body, _) = self.loop_body(body);
                self.scopes.pop();
                StatementKind::ForEach {
                    variable: item,
                    list,
                    body,
                }
            }
            // Functions and classes were checked first.
            Syntax::Function { .. } | Syntax::Class { .. } => return None,
            // Only an editor asks about a program with errors.
            Syntax::Error { body } => {
                self.block(body);
                return None;
            }
        };
        Some((kind, false))
    }

    fn declare(
        &mut self,
        constant: bool,
        name: &'a ast::Name,
        nullable: bool,
        annotation: Option<&ast::Type>,
        value: &ast::Expr,
    ) -> Option<StatementKind> {
        // The value is checked first: the new name does not exist inside it.
        let (value, ty) = if let Some(annotation) = annotation {
            let ty = self.resolve_type(annotation);
            let value = self.expression_as(value, Some(&ty));
            (self.fit(value, &ty, Target::Variable(&name.text)), ty)
        } else if nullable {
            let handled = self.fallible;
            let value = self.expression(value);
            let fails = self.fallible > handled;
            self.fallible = handled;
            let value = self.typed_value(value, &name.text);
            let ty = value.ty.clone().nullable();
            let value = if fails {
                Expr {
                    span: value.span,
                    ty: ty.clone(),
                    kind: ExprKind::AbsentOnFailure(Box::new(value)),
                }
            } else {
                self.fit(value, &ty, Target::Variable(&name.text))
            };
            (value, ty)
        } else {
            let value = self.expression(value);
            let value = self.typed_value(value, &name.text);
            let ty = value.ty.clone();
            (value, ty)
        };
        let variable = self.new_variable(ty);
        let role = if constant {
            Role::Constant
        } else {
            Role::Variable
        };
        if !self.name_variable(name, variable, role) {
            return None;
        }
        self.note_value(variable, &value);
        Some(StatementKind::Declare(variable, value))
    }

    fn new_variable(&mut self, ty: Type) -> Variable {
        self.program.variables.push(Local {
            ty,
            by_reference: false,
            guarded: false,
            changes: false,
        });
        Variable(self.program.variables.len() - 1)
    }

    /// Adds a name to the current scope, unless the scope already has it.
    fn name_variable(&mut self, name: &'a ast::Name, variable: Variable, role: Role) -> bool {
        self.watch_name(name.span, variable, role);
        if name.text == STORED && self.scopes[0].contains_key(STORED) && self.in_accessor() {
            self.report(
                Diagnostic::error(
                    "E6005",
                    name.span,
                    "«القيمة» هنا هي القيمة المخزنة للخاصية، فلا تُستخدم اسمًا جديدًا.",
                )
                .with_hint("اختر اسمًا آخر."),
            );
            return false;
        }
        let Some(scope) = self.scopes.last_mut() else {
            return false;
        };
        if let Some(earlier) = scope.get(name.text.as_str()).copied() {
            // Which of the two is meant is not known from here on.
            if self.program.variables[earlier.variable.0].ty
                != self.program.variables[variable.0].ty
            {
                self.program.variables[earlier.variable.0].ty = Type::Unknown;
            }
            self.report(
                Diagnostic::error(
                    "E2002",
                    name.span,
                    format!("الاسم «{}» معرّف من قبل.", excerpt(&name.text)),
                )
                .with_hint("لتغيير قيمته اكتب الاسم ثم «=» دون «متغير»، أو اختر اسمًا آخر.")
                .with_related(earlier.span, "التعريف الأول"),
            );
            return false;
        }
        scope.insert(
            &name.text,
            Declared {
                variable,
                role,
                span: name.span,
            },
        );
        true
    }

    fn assign(
        &mut self,
        target: &ast::Expr,
        operator: Option<Span>,
        value: &ast::Expr,
    ) -> Option<StatementKind> {
        let ast::ExprKind::Name(text) = &target.kind else {
            return self.assign_inside(target, operator, value);
        };
        let declared = self.lookup(text, target.span);
        // As in `س = س + ص`, the old value is read first.
        let current = declared.map(|declared| self.read(declared.variable, target.span));
        let mut value = self.expression(value);
        let (declared, current) = (declared?, current?);
        if !self.can_change(declared, text, target.span) {
            return None;
        }
        if let Some(operator) = operator {
            let span = target.span.to(value.span);
            value = self.arithmetic(Arithmetic::Add, current, value, operator, span);
        }
        let ty = self.program.variables[declared.variable.0].ty.clone();
        let value = self.fit(value, &ty, Target::Variable(text));
        self.change(declared.variable);
        self.note_value(declared.variable, &value);
        Some(StatementKind::Assign(declared.variable, value))
    }

    /// `ق[أ][ب] = value` or `أ.ب.س = value`. The indexes are evaluated first,
    /// then the value, and then the indexes are checked.
    fn assign_inside(
        &mut self,
        target: &ast::Expr,
        operator: Option<Span>,
        value: &ast::Expr,
    ) -> Option<StatementKind> {
        let mut root = target;
        let mut written = Vec::new();
        loop {
            if let Some(error) = self.reversed(root) {
                self.report(error);
                self.expression(value);
                return None;
            }
            root = match &root.kind {
                ast::ExprKind::Index { list, .. } => {
                    written.push(root);
                    list
                }
                ast::ExprKind::Property { object, .. } => {
                    written.push(root);
                    object
                }
                _ => break,
            };
        }
        let ast::ExprKind::Name(name) = &root.kind else {
            return None;
        };
        let declared = self.lookup(name, root.span);
        let mut element = match declared {
            Some(declared) => self.read(declared.variable, root.span),
            None => functions::unknown(root.span),
        };
        let mut path = Vec::new();
        let mut setter = None;
        let mut allowed = true;
        let steps = written.len();
        for (position, step) in written.into_iter().rev().enumerate() {
            let index = match &step.kind {
                ast::ExprKind::Property { name, .. } => {
                    let last = position + 1 == steps;
                    if let Some(found) = self.find_property(name, &element) {
                        allowed &= self.can_change_property(found, name, last);
                        setter = self.classes[found.class].properties[found.index].setter;
                        path.push(Step::Property(found.index));
                        element = self.property_value(element, found, step.span);
                    } else {
                        element = functions::unknown(step.span);
                    }
                    continue;
                }
                ast::ExprKind::Index { index, .. } => index,
                _ => continue,
            };
            setter = None;
            let index = self.integer_value(index, "رقم العنصر");
            let stored = self.new_variable(Type::Integer);
            let again = Expr {
                kind: ExprKind::Variable(stored),
                ty: index.ty.clone(),
                span: index.span,
            };
            path.push(Step::Index(stored, index));
            element = self.index(element, again, step.span);
        }
        let mut value = self.expression(value);
        let declared = declared?;
        if !self.can_change(declared, name, root.span) || !allowed {
            return None;
        }
        // The indexes or the value may have made the list absent.
        let list = self.read(declared.variable, root.span);
        if element.ty != Type::Unknown && matches!(list.ty, Type::Nullable(_)) {
            self.report(
                Diagnostic::error(
                    "E1005",
                    root.span,
                    "قد تصبح هذه القيمة غائبة قبل تغيير ما فيها.",
                )
                .with_hint("استدعِ الدالة التي تأخذها بـ«مرجع» في سطر سابق، ثم افحصها."),
            );
            return None;
        }
        let ty = element.ty.clone();
        if let Some(operator) = operator {
            let span = target.span.to(value.span);
            value = self.arithmetic(Arithmetic::Add, element, value, operator, span);
        }
        let into = match &target.kind {
            ast::ExprKind::Property { name, .. } => Target::Property(&name.text),
            _ => Target::Element,
        };
        let value = self.fit(value, &ty, into);
        self.program.variables[declared.variable.0].changes = true;
        Some(StatementKind::AssignInside {
            variable: declared.variable,
            path,
            setter,
            value,
        })
    }

    fn can_change(&mut self, declared: Declared, name: &str, at: Span) -> bool {
        let (message, hint, related) = match declared.role {
            Role::Variable => return true,
            Role::Constant => (
                "لأنه ثابت",
                "إذا كانت القيمة ستتغير فعرّفه بكلمة «متغير».",
                "تعريف الثابت",
            ),
            Role::Counter => (
                "لأن «كرر» هي التي تغيّر قيمته",
                "انسخ قيمته إلى متغير آخر إذا أردت تغييرها.",
                "بداية التكرار",
            ),
            Role::Item => (
                "لأنه نسخة يأخذها «لكل» من القائمة",
                "لتغيير القائمة نفسها اكتب رقم العنصر، مثل: القائمة[0] = 5",
                "بداية التكرار",
            ),
            Role::Stored => (
                "داخل «قراءة»",
                "تغيير القيمة المخزنة يكون داخل «تعديل» فقط.",
                "بداية «قراءة»",
            ),
        };
        self.report(
            Diagnostic::error(
                "E2003",
                at,
                format!("لا يمكن تغيير «{}» {message}.", excerpt(name)),
            )
            .with_hint(hint)
            .with_related(declared.span, related),
        );
        false
    }

    fn condition_statement(
        &mut self,
        branches: &'a [ast::Branch],
        otherwise: Option<&'a [ast::Statement]>,
    ) -> (StatementKind, bool) {
        let mut checked = Vec::new();
        // What is known at each way out of the statement.
        let mut exits: Vec<HashSet<Variable>> = Vec::new();
        for branch in branches {
            let (condition, facts) = self.boolean(&branch.condition);
            let next = self.present.clone();
            self.present.extend(facts.when_true);
            let (body, returns) = self.block(&branch.body);
            let exit = std::mem::replace(&mut self.present, next);
            if !returns {
                exits.push(exit);
            }
            self.present.extend(facts.when_false);
            checked.push((condition, body));
        }
        let (otherwise, returns) = self.block(otherwise.unwrap_or(&[]));
        if !returns {
            exits.push(std::mem::take(&mut self.present));
        }
        let ends = exits.is_empty();
        let mut exits = exits.into_iter();
        self.present = exits.next().unwrap_or_default();
        for exit in exits {
            self.present.retain(|variable| exit.contains(variable));
        }
        let kind = StatementKind::If {
            branches: checked,
            otherwise,
        };
        (kind, ends)
    }

    fn loop_body(&mut self, body: &'a [ast::Statement]) -> (Vec<Statement>, bool) {
        self.forget_changed_in(body, None);
        let before = self.present.clone();
        let checked = self.block(body);
        self.present = before;
        checked
    }

    /// A loop runs again after its own changes, so what it changes is not known
    /// at its beginning.
    fn forget_changed_in(&mut self, body: &'a [ast::Statement], condition: Option<&'a ast::Expr>) {
        if self.present.is_empty() {
            return;
        }
        let mut names = HashSet::new();
        let mut collect = |node: Node<'a>| match node {
            Node::Statement(statement) => {
                if let Syntax::Assign { target, .. } = &statement.kind {
                    if let ast::ExprKind::Name(name) = &target.kind {
                        names.insert(name.as_str());
                    }
                }
            }
            Node::Expr(expr) => {
                if let ast::ExprKind::Call { arguments, .. } = &expr.kind {
                    for argument in arguments.iter().filter(|argument| argument.by_reference) {
                        if let ast::ExprKind::Name(name) = &argument.value.kind {
                            names.insert(name.as_str());
                        }
                    }
                }
            }
        };
        ast::walk(body, &mut collect);
        if let Some(condition) = condition {
            ast::walk_expr(condition, &mut collect);
        }
        for name in names {
            if let Some(declared) = self.find(name) {
                self.present.remove(&declared.variable);
            }
        }
    }

    /// Records that a variable may have a new value.
    fn change(&mut self, variable: Variable) {
        self.program.variables[variable.0].changes = true;
        self.present.remove(&variable);
        self.changed.push(variable);
    }

    /// Records whether the value just stored in a nullable variable is present.
    fn note_value(&mut self, variable: Variable, value: &Expr) {
        if matches!(value.kind, ExprKind::Wrap(_)) {
            self.present.insert(variable);
        }
    }

    // Names and types

    fn find(&self, name: &str) -> Option<Declared> {
        let mut scopes = self.scopes.iter().rev();
        scopes.find_map(|scope| scope.get(name)).copied()
    }

    fn lookup(&mut self, name: &str, span: Span) -> Option<Declared> {
        if let Some(declared) = self.find(name) {
            return Some(declared);
        }
        if self.class_names.contains_key(name) {
            self.report(
                Diagnostic::error(
                    "E5001",
                    span,
                    format!("«{}» صنف، وليس قيمة.", excerpt(name)),
                )
                .with_hint("لإنشاء كائن منه اكتب بعده قوسين فيهما قيم خصائصه."),
            );
            return None;
        }
        if self.function_names.contains_key(name) || functions::is_built_in(name) {
            self.report(
                Diagnostic::error(
                    "E5001",
                    span,
                    format!("«{}» دالة، وليست قيمة.", excerpt(name)),
                )
                .with_hint("لاستدعائها اكتب بعدها قوسين فيهما المدخلات."),
            );
            return None;
        }
        let error = Diagnostic::error(
            "E2001",
            span,
            format!("الاسم «{}» غير معروف.", excerpt(name)),
        );
        if self.function.is_some() {
            if let Some(outside) = self.outside.get(name).copied() {
                self.report(
                    Diagnostic::error(
                        "E2001",
                        span,
                        format!("«{}» معرّف خارج الدالة، فلا تراه من داخلها.", excerpt(name)),
                    )
                    .with_hint("أضفه إلى مدخلات الدالة ومرره عند استدعائها.")
                    .with_related(outside, "التعريف خارج الدالة"),
                );
                return None;
            }
        }
        let known = self.scopes.iter().flat_map(|scope| scope.keys().copied());
        let similar = closest(name, known, &mut self.budget);
        self.report(match similar {
            Some(similar) => suggest(error, span, similar),
            None => error.with_hint("عرّفه قبل استخدامه، مثل: متغير الاسم = 0"),
        });
        None
    }

    fn resolve_type(&mut self, annotation: &ast::Type) -> Type {
        let name = annotation.name.text.as_str();
        if name == "قائمة" {
            let Some(element) = &annotation.element else {
                self.report(
                    Diagnostic::error("E1004", annotation.span, "نوع عناصر القائمة غير مكتوب.")
                        .with_hint("اكتبه بين «<» و«>»، مثل: قائمة<عدد>"),
                );
                return Type::Unknown;
            };
            let element = self.resolve_type(element);
            if element == Type::Unknown {
                return Type::Unknown;
            }
            let list = Type::List(Box::new(element));
            self.use_type(&list);
            return if annotation.nullable {
                list.nullable()
            } else {
                list
            };
        }
        let ty = match name {
            "عدد" => Type::Integer,
            "عشري" => Type::Decimal,
            "منطقي" => Type::Boolean,
            "نص" => Type::Text,
            "حرف" => Type::Character,
            _ if self.class_names.contains_key(name) => self.class_type(self.class_names[name]),
            _ => {
                let error = Diagnostic::error(
                    "E1004",
                    annotation.name.span,
                    format!("النوع «{}» غير معروف.", excerpt(name)),
                );
                let known = TYPES.into_iter().chain(self.class_names.keys().copied());
                let similar = closest(name, known, &mut self.budget);
                self.report(match similar {
                    Some(similar) => suggest(error, annotation.name.span, similar),
                    None => error.with_hint(
                        "الأنواع المتاحة: عدد، عشري، منطقي، نص، حرف، قائمة<...>، أو اسم صنف تعرّفه.",
                    ),
                });
                return Type::Unknown;
            }
        };
        if annotation.element.is_some() {
            self.report(Diagnostic::error(
                "E1004",
                annotation.span,
                format!("النوع «{name}» لا يحتوي على نوع آخر بين «<» و«>»."),
            ));
            return Type::Unknown;
        }
        if annotation.nullable {
            ty.nullable()
        } else {
            ty
        }
    }

    /// Notes that the program uses a list type or class, and those inside it.
    fn use_type(&mut self, ty: &Type) {
        match ty {
            // Types are ordered by what they contain, which is not known yet.
            _ if !self.classes_known => {}
            Type::Nullable(inner) => self.use_type(inner),
            Type::List(element) if !self.program.types.contains(ty) => {
                self.use_type(element);
                self.program.types.push(ty.clone());
            }
            Type::Class(class, _) if !self.classes[*class].used => {
                self.classes[*class].used = true;
                for index in 0..self.classes[*class].properties.len() {
                    let ty = self.classes[*class].properties[index].ty.clone();
                    self.use_type(&ty);
                }
                self.program.types.push(ty.clone());
            }
            _ => {}
        }
    }

    /// Reports a value that does not give a type to the variable that holds it.
    fn typed_value(&mut self, value: Expr, name: &str) -> Expr {
        if value.ty.is_complete() {
            return value;
        }
        let name = excerpt(name);
        self.report(if value.ty == Type::Nothing {
            Diagnostic::error("E1005", value.span, "لا يُعرف نوع المتغير من «لاشيء» وحدها.")
                .with_hint(format!("اكتب النوع، مثل: {name}: عدد؟ = لاشيء"))
        } else {
            untyped_list(value.span).with_hint(format!("اكتب النوع، مثل: {name}: قائمة<عدد> = []"))
        });
        functions::unknown(value.span)
    }

    /// Makes a value fit a type, adding the conversions that lose nothing.
    fn fit(&mut self, value: Expr, ty: &Type, target: Target) -> Expr {
        if value.ty == *ty || value.ty == Type::Unknown || *ty == Type::Unknown {
            return value;
        }
        if matches!(&value.kind, ExprKind::Wrap(inner) if fits(inner, ty)) {
            // An element that became `؟` because of the elements around it.
            if let ExprKind::Wrap(inner) = value.kind {
                return self.fit(*inner, ty, target);
            }
            return value;
        }
        if matches!(ty, Type::List(_))
            && matches!(value.kind, ExprKind::Handle { .. })
            && fits(&value, ty)
        {
            // Both sides are written lists.
            if let ExprKind::Handle { value, fallback } = value.kind {
                return Expr {
                    span: value.span.to(fallback.span),
                    ty: ty.clone(),
                    kind: ExprKind::Handle {
                        value: Box::new(self.fit(*value, ty, Target::Fallback)),
                        fallback: Box::new(self.fit(*fallback, ty, Target::Fallback)),
                    },
                };
            }
            return value;
        }
        let span = value.span;
        // The type of a written list can still be adjusted, element by element.
        let value = match (value, ty) {
            (
                Expr {
                    kind: ExprKind::List(items),
                    ty: Type::List(from),
                    ..
                },
                Type::List(element),
            ) if !from.is_complete() || items.iter().all(|item| fits(item, element)) => {
                let items = items.into_iter();
                let items = items.map(|item| self.fit(item, element, Target::Element));
                let items = items.collect();
                self.use_type(ty);
                return Expr {
                    kind: ExprKind::List(items),
                    ty: ty.clone(),
                    span,
                };
            }
            (value, _) => value,
        };
        let convert = |kind: ExprKind| Expr {
            kind,
            ty: ty.clone(),
            span,
        };
        match (&value.ty, ty) {
            (Type::Nothing, Type::Nullable(_)) => return convert(ExprKind::Absent),
            // An element whose type came from the elements around it.
            (_, Type::Nullable(_)) if matches!(value.kind, ExprKind::Absent) => {
                return convert(ExprKind::Absent)
            }
            (Type::Nullable(_) | Type::Nothing, _) if !matches!(ty, Type::Nullable(_)) => {
                self.report(may_be_absent(&value));
                return value;
            }
            (Type::Integer, Type::Decimal) => return convert(ExprKind::Widen(Box::new(value))),
            (Type::Text, Type::Character) => {
                if let Some(character) = single_character(&value) {
                    return convert(ExprKind::Character(character));
                }
            }
            (Type::Integer | Type::Decimal | Type::Text, Type::Choice) => {
                return convert(ExprKind::Choose(Box::new(value)))
            }
            (from, Type::Nullable(inner)) if !matches!(from, Type::Nullable(_)) => {
                let value = self.fit(value, inner, target);
                return convert(ExprKind::Wrap(Box::new(value)));
            }
            _ => {}
        }
        let what = match target {
            Target::Variable(name) => format!("نوع «{}» هو", excerpt(name)),
            Target::Argument(name) => format!("نوع المدخل «{}» هو", excerpt(name)),
            Target::Result(name) => format!("نوع ناتج الدالة «{}» هو", excerpt(name)),
            Target::Property(name) => format!("نوع الخاصية «{}» هو", excerpt(name)),
            Target::Element => "نوع عناصر القائمة هو".to_string(),
            Target::Fallback => "نوع القيمة قبل «والا» هو".to_string(),
        };
        let error = Diagnostic::error(
            "E1002",
            span,
            format!(
                "{what} «{}»، لكن هذه القيمة من النوع «{}».",
                ty.name(),
                value.ty.name()
            ),
        );
        let hint = match (&value.ty, ty.present()) {
            (Type::Decimal, Type::Integer) => {
                "لا يتحول العشري إلى عدد صحيح تلقائيًا. استخدم النوع «عشري»، أو احذف الكسر بـ«عدد( )»."
            }
            (Type::Text, Type::Character) if matches!(value.kind, ExprKind::Text(_)) => {
                "اكتب حرفًا واحدًا فقط بين علامتي الاقتباس. الحركة تُحسب حرفًا مستقلًا."
            }
            (Type::Text, Type::Character) => "للتحويل اكتب: حرف( ... ) والا \"-\"",
            (Type::Text | Type::Choice, Type::Integer) => "للتحويل اكتب: عدد( ... ) والا 0",
            (Type::Text | Type::Choice, Type::Decimal) => "للتحويل اكتب: عشري( ... ) والا 0",
            (Type::Integer | Type::Decimal | Type::Boolean | Type::Character, Type::Text) => {
                "للتحويل إلى نص اكتب: نص( ... )"
            }
            _ => {
                self.report(error);
                return value;
            }
        };
        self.report(error.with_hint(hint));
        value
    }
}

/// The character in a text that is written with exactly one. Such a text can
/// be used as a `حرف`.
fn single_character(value: &Expr) -> Option<char> {
    let ExprKind::Text(text) = &value.kind else {
        return None;
    };
    let mut characters = text.chars();
    characters.next().filter(|_| characters.next().is_none())
}

/// True when `Checker::fit` accepts the value.
fn fits(value: &Expr, to: &Type) -> bool {
    match (&value.kind, &value.ty, to) {
        (ExprKind::List(items), _, Type::List(element)) => {
            items.iter().all(|item| fits(item, element))
        }
        (ExprKind::Handle { value, fallback }, _, Type::List(_)) => {
            fits(value, to) && fits(fallback, to)
        }
        (ExprKind::Wrap(inner), _, _) => value.ty == *to || fits(inner, to),
        (ExprKind::Absent, _, Type::Nullable(_)) => true,
        (_, Type::Integer, Type::Decimal) => true,
        (_, Type::Text, Type::Character) => single_character(value).is_some(),
        (_, Type::Nothing, Type::Nullable(_)) => true,
        (_, Type::Nullable(_), _) => value.ty == *to,
        (_, _, Type::Nullable(inner)) => fits(value, inner),
        _ => value.ty == *to,
    }
}

fn untyped_list(span: Span) -> Diagnostic {
    Diagnostic::error("E1005", span, "لا يُعرف نوع عناصر هذه القائمة.")
}

fn may_be_absent(value: &Expr) -> Diagnostic {
    if value.ty == Type::Nothing {
        return Diagnostic::error("E1005", value.span, "«لاشيء» ليست قيمة يمكن استخدامها هنا.")
            .with_hint("تُستخدم «لاشيء» مع الأنواع التي تنتهي بـ«؟» فقط.");
    }
    let hint = if matches!(value.kind, ExprKind::Variable(_)) {
        "افحصها أولًا، مثل: اذا س != لاشيء، أو أضف قيمة بديلة: س والا 0"
    } else {
        // Only a variable stays the same after it is checked.
        "ضعها في متغير وافحصه، مثل: اذا س != لاشيء، أو أضف قيمة بديلة: س والا 0"
    };
    Diagnostic::error(
        "E1005",
        value.span,
        format!("هذه القيمة من النوع «{}» وقد تكون غائبة.", value.ty.name()),
    )
    .with_hint(hint)
}
