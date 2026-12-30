//! Function definitions, calls and results.

use std::collections::{HashMap, HashSet};

use super::{closest, suggest, Checker, Role, Target};
use crate::ast::{self, Node, StatementKind as Syntax};
use crate::diagnostics::{excerpt, Diagnostic};
use crate::ir::{Argument, ArgumentValue, Expr, ExprKind, Function, StatementKind, Type, Variable};
use crate::source::Span;

pub const PRINT: &str = "اطبع";
pub const WRITE: &str = "اكتب";
pub const INPUT: &str = "ادخل";
pub const INPUT_CHOICE: &str = "ادخل_تلقائيا";
pub const LENGTH: &str = "طول";

/// The functions of the language, including one conversion for each type.
pub const BUILT_IN: [&str; 10] = [
    PRINT,
    WRITE,
    INPUT,
    INPUT_CHOICE,
    LENGTH,
    "عدد",
    "عشري",
    "منطقي",
    "نص",
    "حرف",
];

const MAX_PARAMETERS: usize = 64;

pub fn is_built_in(name: &str) -> bool {
    BUILT_IN.contains(&name)
}

pub struct Signature<'a> {
    name: &'a ast::Name,
    body: &'a [ast::Statement],
    parameters: Vec<Parameter<'a>>,
    result: ResultType,
}

#[derive(Clone)]
struct Parameter<'a> {
    name: &'a ast::Name,
    ty: Type,
    by_reference: bool,
    default: Option<Expr>,
}

#[derive(Clone, PartialEq)]
enum ResultType {
    /// Written in the source.
    Written(Type),
    /// Taken from the first `ناتج` of the body, once that is checked.
    Inferred(Type),
    NotYetKnown,
    /// The function gives no value.
    None,
}

impl<'a> Checker<'a> {
    /// Checks every function definition in the file.
    pub(super) fn functions(&mut self, statements: &'a [ast::Statement]) {
        for statement in statements {
            match &statement.kind {
                Syntax::Function {
                    name,
                    parameters,
                    result,
                    body,
                } => self.signature(name, parameters, result.as_ref(), body),
                Syntax::Declare { name, .. } => {
                    self.outside.entry(&name.text).or_insert(name.span);
                }
                _ => {}
            }
        }
        let called: Vec<Vec<usize>> = (self.signatures.iter())
            .map(|signature| self.called_by(signature.body))
            .collect();
        self.program.functions = (self.signatures.iter().zip(&called))
            .map(|(signature, called)| Function {
                name: signature.name.span,
                parameters: Vec::new(),
                result: None,
                body: Vec::new(),
                calls: !called.is_empty(),
            })
            .collect();
        for function in self.callees_first(&called) {
            self.function_body(function);
        }
    }

    fn signature(
        &mut self,
        name: &'a ast::Name,
        parameters: &'a [ast::Parameter],
        result: Option<&ast::Type>,
        body: &'a [ast::Statement],
    ) {
        if is_built_in(&name.text) {
            self.report(
                Diagnostic::error(
                    "E2002",
                    name.span,
                    format!("«{}» دالة من اللغة نفسها.", name.text),
                )
                .with_hint("اختر اسمًا آخر لدالتك."),
            );
        } else if let Some(first) = self.function_names.get(name.text.as_str()) {
            let first = self.signatures[*first].name.span;
            self.report(
                Diagnostic::error(
                    "E2002",
                    name.span,
                    format!("الدالة «{}» معرّفة من قبل.", excerpt(&name.text)),
                )
                .with_hint("اختر اسمًا آخر لإحدى الدالتين.")
                .with_related(first, "التعريف الأول"),
            );
        } else {
            self.function_names
                .insert(&name.text, self.signatures.len());
        }
        if let Some(extra) = parameters.get(MAX_PARAMETERS) {
            self.report(Diagnostic::error(
                "E5008",
                extra.name.span,
                format!("للدالة {MAX_PARAMETERS} مدخلًا على الأكثر."),
            ));
        }
        let mut checked: Vec<Parameter> = Vec::new();
        for parameter in parameters.iter().take(MAX_PARAMETERS) {
            let ty = self.resolve_type(&parameter.annotation);
            let default = parameter
                .default
                .as_ref()
                .map(|default| self.default_value(parameter, default, &ty));
            if parameter.default.is_none() && checked.last().is_some_and(|p| p.default.is_some()) {
                self.report(
                    Diagnostic::error(
                        "E5008",
                        parameter.name.span,
                        "المدخل الذي ليس له قيمة افتراضية يأتي قبل المدخلات التي لها قيم افتراضية.",
                    )
                    .with_hint("انقله إلى الأمام، أو أعطه قيمة افتراضية."),
                );
            }
            checked.push(Parameter {
                name: &parameter.name,
                ty,
                by_reference: parameter.by_reference,
                default,
            });
        }
        let mut gives_value = false;
        ast::walk(body, &mut |node| {
            if let Node::Statement(ast::Statement {
                kind: Syntax::Return(Some(_)),
                ..
            }) = node
            {
                gives_value = true;
            }
        });
        let result = match result {
            Some(annotation) => ResultType::Written(self.resolve_type(annotation)),
            None if gives_value => ResultType::NotYetKnown,
            None => ResultType::None,
        };
        self.signatures.push(Signature {
            name,
            body,
            parameters: checked,
            result,
        });
    }

    /// A default value is copied into each call, so it cannot depend on
    /// anything that varies.
    fn default_value(&mut self, parameter: &ast::Parameter, value: &ast::Expr, ty: &Type) -> Expr {
        let mut problem = parameter.by_reference.then_some((
            value.span,
            "المدخل «مرجع» يحتاج إلى متغير من مكان الاستدعاء، فلا قيمة افتراضية له.",
        ));
        ast::walk_expr(value, &mut |node| {
            if let Node::Expr(expr) = node {
                if matches!(
                    expr.kind,
                    ast::ExprKind::Name(_) | ast::ExprKind::Call { .. }
                ) {
                    problem.get_or_insert((
                        expr.span,
                        "القيمة الافتراضية تُكتب مباشرة، دون أسماء متغيرات أو دوال.",
                    ));
                }
            }
        });
        if let Some((span, message)) = problem {
            self.report(Diagnostic::error("E5008", span, message));
            return unknown(value.span);
        }
        let value = self.expression(value);
        self.fit(value, ty, Target::Argument(&parameter.name.text))
    }

    /// The functions of this file that some statements call.
    fn called_by(&self, statements: &[ast::Statement]) -> Vec<usize> {
        let mut called = Vec::new();
        let mut seen = HashSet::new();
        ast::walk(statements, &mut |node| {
            if let Node::Expr(ast::Expr {
                kind: ast::ExprKind::Call { function, .. },
                ..
            }) = node
            {
                if let Some(index) = self.function_names.get(function.text.as_str()) {
                    if seen.insert(*index) {
                        called.push(*index);
                    }
                }
            }
        });
        called
    }

    /// Orders functions so that each one comes after those it calls, except
    /// where they call each other in a circle.
    fn callees_first(&self, called: &[Vec<usize>]) -> Vec<usize> {
        let mut order = Vec::new();
        let mut visited = vec![false; called.len()];
        for start in 0..called.len() {
            if visited[start] {
                continue;
            }
            visited[start] = true;
            let mut path = vec![(start, 0)];
            while let Some((function, next)) = path.last_mut() {
                match called[*function].get(*next) {
                    Some(callee) => {
                        *next += 1;
                        if !visited[*callee] {
                            visited[*callee] = true;
                            path.push((*callee, 0));
                        }
                    }
                    None => {
                        order.push(*function);
                        path.pop();
                    }
                }
            }
        }
        order
    }

    pub(super) fn enter_function(&mut self, function: Option<usize>) {
        self.function = function;
        self.scopes = vec![HashMap::new()];
        self.present.clear();
        self.changed.clear();
        self.fallible = 0;
    }

    fn function_body(&mut self, index: usize) {
        self.enter_function(Some(index));
        let name = self.signatures[index].name;
        for parameter in self.signatures[index].parameters.clone() {
            let variable = self.new_variable(parameter.ty);
            self.program.variables[variable.0].by_reference = parameter.by_reference;
            self.name_variable(parameter.name, variable, Role::Variable);
            self.program.functions[index].parameters.push(variable);
        }
        let (body, returns) = self.statements(self.signatures[index].body);
        let result = match &self.signatures[index].result {
            ResultType::Written(ty) | ResultType::Inferred(ty) => Some(ty.clone()),
            ResultType::None => None,
            // Every `ناتج` had an error of its own.
            ResultType::NotYetKnown => {
                self.signatures[index].result = ResultType::Inferred(Type::Unknown);
                Some(Type::Unknown)
            }
        };
        if result.is_some() && !returns {
            self.report(
                Diagnostic::error(
                    "E5006",
                    name.span,
                    format!(
                        "قد تنتهي الدالة «{}» دون أن تصل إلى «ناتج».",
                        excerpt(&name.text)
                    ),
                )
                .with_hint("أضف «ناتج» مع قيمة في كل طريق، مثل آخر سطر في الدالة."),
            );
        }
        let function = &mut self.program.functions[index];
        function.body = body;
        function.result = result;
    }

    /// `None` when the statement is wrong, `Some(None)` for a bare `ناتج`.
    pub(super) fn return_statement(
        &mut self,
        at: Span,
        value: Option<&ast::Expr>,
    ) -> Option<Option<Expr>> {
        let Some(index) = self.function else {
            self.report(
                Diagnostic::error("E3009", at, "الأمر «ناتج» يُستخدم داخل دالة فقط.")
                    .with_hint("لعرض قيمة على الشاشة استخدم «اطبع»."),
            );
            return None;
        };
        let name = &self.signatures[index].name.text;
        let expected = match &self.signatures[index].result {
            ResultType::Written(ty) | ResultType::Inferred(ty) => Some(ty.clone()),
            ResultType::NotYetKnown | ResultType::None => None,
        };
        let Some(value) = value else {
            if self.signatures[index].result == ResultType::None {
                return Some(None);
            }
            self.report(
                Diagnostic::error(
                    "E5006",
                    at,
                    format!(
                        "الدالة «{}» تعطي قيمة، لكن «ناتج» هنا بلا قيمة.",
                        excerpt(name)
                    ),
                )
                .with_hint("اكتب القيمة بعد «ناتج»."),
            );
            return None;
        };
        let value = self.expression(value);
        let Some(expected) = expected else {
            if !value.ty.is_complete() {
                self.report(
                    Diagnostic::error(
                        "E1005",
                        value.span,
                        "لا يُعرف نوع الناتج من هذه القيمة وحدها.",
                    )
                    .with_hint("اكتب نوع الناتج بعد مدخلات الدالة، مثل: -> عدد؟ أو -> قائمة<عدد>"),
                );
                return None;
            }
            self.signatures[index].result = ResultType::Inferred(value.ty.clone());
            return Some(Some(value));
        };
        Some(Some(self.fit(value, &expected, Target::Result(name))))
    }

    /// A call that stands alone on a line.
    pub(super) fn call_statement(&mut self, call: &ast::Expr) -> Option<StatementKind> {
        let ast::ExprKind::Call {
            function,
            arguments,
        } = &call.kind
        else {
            return None;
        };
        let line = function.text == PRINT;
        if line || function.text == WRITE {
            let mut values = Vec::new();
            for argument in arguments {
                if self.is_plain(argument) {
                    values.push(self.output_value(&argument.value));
                }
            }
            if !line && arguments.is_empty() {
                self.wrong_count(function, "قيمة واحدة على الأقل");
            }
            return Some(StatementKind::Output { values, line });
        }
        let (value, _) = self.call(call.span, function, arguments, None);
        Some(StatementKind::Evaluate(value))
    }

    /// Checks a call. The flag is true when it gives a value.
    pub(super) fn call(
        &mut self,
        span: Span,
        function: &ast::Name,
        arguments: &[ast::Argument],
        wanted: Option<&Type>,
    ) -> (Expr, bool) {
        let name = function.text.as_str();
        if let Some(index) = self.function_names.get(name).copied() {
            let arguments = self.arguments(function, index, arguments);
            let ty = match &self.signatures[index].result {
                ResultType::Written(ty) | ResultType::Inferred(ty) => Some(ty.clone()),
                ResultType::NotYetKnown => Some(Type::Unknown),
                ResultType::None => None,
            };
            let gives_value = ty.is_some();
            let call = Expr {
                kind: ExprKind::Call {
                    function: index,
                    arguments,
                },
                ty: ty.unwrap_or(Type::Unknown),
                span,
            };
            return (call, gives_value);
        }
        if name == PRINT || name == WRITE {
            return (unknown(span), false);
        }
        if is_built_in(name) {
            return (self.built_in(span, function, arguments, wanted), true);
        }
        // Mistakes inside the arguments are still worth reporting.
        for argument in arguments {
            self.expression(&argument.value);
        }
        if let Some(declared) = self.find(name) {
            self.report(
                Diagnostic::error(
                    "E5001",
                    function.span,
                    format!("«{}» متغير وليس دالة، فلا يمكن استدعاؤه.", excerpt(name)),
                )
                .with_related(declared.span, "تعريف المتغير"),
            );
            return (unknown(span), true);
        }
        let error = Diagnostic::error(
            "E2001",
            function.span,
            format!("لا توجد دالة اسمها «{}».", excerpt(name)),
        );
        let known = self.function_names.keys().copied().chain(BUILT_IN);
        let error = match closest(name, known, &mut self.budget) {
            Some(similar) => suggest(error, function.span, similar),
            None => error,
        };
        self.report(error);
        (unknown(span), true)
    }

    /// Reports a function whose result type is needed before it is known.
    pub(super) fn require_result(&mut self, name: &ast::Name) {
        let Some(index) = self.function_names.get(name.text.as_str()).copied() else {
            return;
        };
        let signature = &mut self.signatures[index];
        if signature.result != ResultType::NotYetKnown {
            return;
        }
        signature.result = ResultType::Written(Type::Unknown);
        let defined = signature.name.span;
        self.report(
            Diagnostic::error(
                "E5007",
                defined,
                format!(
                    "الدالة «{}» تستدعي نفسها، فيجب كتابة نوع ناتجها.",
                    excerpt(&name.text)
                ),
            )
            .with_hint("اكتب النوع بعد المدخلات، مثل: -> عدد")
            .with_related(name.span, "الاستدعاء الذي يحتاج إلى النوع"),
        );
    }

    fn arguments(
        &mut self,
        function: &ast::Name,
        index: usize,
        arguments: &[ast::Argument],
    ) -> Vec<Argument> {
        let parameters = self.signatures[index].parameters.clone();
        let mut given: Vec<Option<Span>> = vec![None; parameters.len()];
        let mut references: Vec<Variable> = Vec::new();
        let mut checked = Vec::new();
        let mut named = false;
        for (position, argument) in arguments.iter().enumerate() {
            let found = match &argument.name {
                Some(name) => {
                    named = true;
                    let found = (parameters.iter()).position(|p| p.name.text == name.text);
                    if found.is_none() {
                        let error = Diagnostic::error(
                            "E5003",
                            name.span,
                            format!(
                                "ليس للدالة «{}» مدخل اسمه «{}».",
                                excerpt(&function.text),
                                excerpt(&name.text)
                            ),
                        );
                        let known = parameters.iter().map(|p| p.name.text.as_str());
                        let similar = closest(&name.text, known, &mut self.budget);
                        self.report(match similar {
                            Some(similar) => suggest(error, name.span, similar),
                            None => error,
                        });
                    }
                    found
                }
                None if named => {
                    self.report(
                        Diagnostic::error(
                            "E5003",
                            argument.value.span,
                            "لا يأتي مدخل بلا اسم بعد مدخل له اسم.",
                        )
                        .with_hint("اكتب اسم المدخل قبله، مثل: الاسم = القيمة"),
                    );
                    None
                }
                None if position >= parameters.len() => {
                    if position == parameters.len() {
                        self.report(Diagnostic::error(
                            "E5003",
                            argument.value.span,
                            format!(
                                "مدخلات الدالة «{}» عددها {}، وهذا مدخل زائد.",
                                excerpt(&function.text),
                                parameters.len()
                            ),
                        ));
                    }
                    None
                }
                None => Some(position),
            };
            let Some(found) = found else {
                if !argument.by_reference {
                    self.expression(&argument.value);
                }
                // The missing-argument error would only repeat the problem.
                given.iter_mut().for_each(|given| {
                    given.get_or_insert(argument.value.span);
                });
                continue;
            };
            let parameter = &parameters[found];
            if let Some(first) = given[found] {
                self.report(
                    Diagnostic::error(
                        "E5004",
                        argument
                            .name
                            .as_ref()
                            .map_or(argument.value.span, |n| n.span),
                        format!("المدخل «{}» مكرر.", excerpt(&parameter.name.text)),
                    )
                    .with_related(first, "القيمة الأولى"),
                );
                self.expression(&argument.value);
                continue;
            }
            given[found] = Some(argument.value.span);
            let value = if parameter.by_reference {
                match self.reference(argument, parameter, &mut references) {
                    Some(variable) => ArgumentValue::Reference(variable),
                    None => continue,
                }
            } else {
                if argument.by_reference {
                    self.report(
                        Diagnostic::error(
                            "E5005",
                            argument.value.span,
                            format!(
                                "المدخل «{}» ليس مرجعًا في تعريف الدالة.",
                                excerpt(&parameter.name.text)
                            ),
                        )
                        .with_hint("احذف «مرجع» هنا، أو أضفها في تعريف الدالة.")
                        .with_related(parameter.name.span, "تعريف المدخل"),
                    );
                    continue;
                }
                let value = self.expression(&argument.value);
                let target = Target::Argument(&parameter.name.text);
                ArgumentValue::Value(self.fit(value, &parameter.ty, target))
            };
            checked.push(Argument {
                parameter: found,
                value,
            });
        }
        for variable in references {
            self.change(variable);
        }
        for (found, parameter) in parameters.iter().enumerate() {
            if given[found].is_some() {
                continue;
            }
            match &parameter.default {
                Some(default) => checked.push(Argument {
                    parameter: found,
                    value: ArgumentValue::Value(default.clone()),
                }),
                None => {
                    self.report(
                        Diagnostic::error(
                            "E5002",
                            function.span,
                            format!(
                                "ينقص المدخل «{}» عند استدعاء «{}».",
                                excerpt(&parameter.name.text),
                                excerpt(&function.text)
                            ),
                        )
                        .with_related(parameter.name.span, "تعريف المدخل"),
                    );
                    break;
                }
            }
        }
        checked
    }

    fn reference(
        &mut self,
        argument: &ast::Argument,
        parameter: &Parameter,
        earlier: &mut Vec<Variable>,
    ) -> Option<Variable> {
        let at = argument.value.span;
        let problem = |message: String| Diagnostic::error("E5005", at, message);
        let ast::ExprKind::Name(name) = &argument.value.kind else {
            self.expression(&argument.value);
            self.report(
                problem(format!(
                    "المدخل «{}» مرجع، فيحتاج إلى متغير لا إلى قيمة.",
                    excerpt(&parameter.name.text)
                ))
                .with_related(parameter.name.span, "تعريف المدخل"),
            );
            return None;
        };
        let declared = self.lookup(name, at)?;
        if !argument.by_reference {
            self.report(
                problem(format!(
                    "الدالة قد تغيّر «{}»، فاكتب «مرجع» قبله.",
                    excerpt(name)
                ))
                .with_hint(format!("اكتب: مرجع {}", excerpt(name)))
                .with_replacement(at, format!("مرجع {name}"))
                .with_related(parameter.name.span, "تعريف المدخل"),
            );
            return None;
        }
        if !self.can_change(declared, name, at) {
            return None;
        }
        let ty = &self.program.variables[declared.variable.0].ty;
        if *ty != parameter.ty && *ty != Type::Unknown && parameter.ty != Type::Unknown {
            let error = problem(format!(
                "المرجع يحتاج إلى متغير من النوع «{}» تمامًا، لكن «{}» من النوع «{}».",
                parameter.ty.name(),
                excerpt(name),
                ty.name()
            ));
            self.report(error.with_related(declared.span, "تعريف المتغير"));
            return None;
        }
        if earlier.contains(&declared.variable) {
            self.report(problem(format!(
                "لا يمكن تمرير «{}» مرجعًا مرتين في استدعاء واحد.",
                excerpt(name)
            )));
            return None;
        }
        earlier.push(declared.variable);
        Some(declared.variable)
    }

    /// Reports arguments that a built-in function cannot take.
    pub(super) fn is_plain(&mut self, argument: &ast::Argument) -> bool {
        if let Some(name) = &argument.name {
            self.report(Diagnostic::error(
                "E5003",
                name.span,
                "مدخلات دوال اللغة تُكتب دون أسماء.",
            ));
            return false;
        }
        if argument.by_reference {
            self.report(Diagnostic::error(
                "E5005",
                argument.value.span,
                "دوال اللغة لا تغيّر متغيراتك، فلا حاجة إلى «مرجع».",
            ));
            return false;
        }
        true
    }

    pub(super) fn wrong_count(&mut self, function: &ast::Name, expected: &str) {
        self.report(Diagnostic::error(
            "E5002",
            function.span,
            format!("تحتاج «{}» إلى {expected}.", function.text),
        ));
    }
}

pub(super) fn unknown(span: Span) -> Expr {
    Expr {
        kind: ExprKind::Error,
        ty: Type::Unknown,
        span,
    }
}
