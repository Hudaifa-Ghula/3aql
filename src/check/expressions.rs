//! Types of values and operators.

use super::functions::{unknown, INPUT, INPUT_CHOICE, LENGTH};
use super::{may_be_absent, untyped_list, Checker, Facts, Target};
use crate::ast::{self, BinaryOperator, ExprKind as Syntax, UnaryOperator};
use crate::diagnostics::{excerpt, Diagnostic};
use crate::ir::{Arithmetic, Comparison, Expr, ExprKind, Type, Variable};
use crate::source::Span;

impl Checker<'_> {
    pub(super) fn expression(&mut self, expr: &ast::Expr) -> Expr {
        self.expression_as(expr, None)
    }

    /// `wanted` is the written type of the variable that will hold the value.
    /// It only selects how `ادخل` reads its line.
    pub(super) fn expression_as(&mut self, expr: &ast::Expr, wanted: Option<&Type>) -> Expr {
        let span = expr.span;
        self.watch_value(span);
        let (kind, ty) = match &expr.kind {
            Syntax::Integer(digits) => return self.integer(digits, false, span),
            Syntax::Decimal(digits) => match digits.parse::<f64>() {
                Ok(value) if value.is_finite() => (ExprKind::Decimal(value), Type::Decimal),
                _ => {
                    self.report(too_large(span));
                    return unknown(span);
                }
            },
            Syntax::Boolean(value) => (ExprKind::Boolean(*value), Type::Boolean),
            Syntax::Nothing => (ExprKind::Absent, Type::Nothing),
            Syntax::Text(parts) => return self.text(parts, span),
            Syntax::Name(name) => {
                return match self.lookup(name, span) {
                    Some(declared) => self.read(declared.variable, span),
                    None => unknown(span),
                }
            }
            Syntax::Unary {
                operator: UnaryOperator::Negate,
                operand,
            } => return self.negate(operand, span),
            Syntax::Unary { .. } => return self.condition(expr).0,
            Syntax::Binary {
                operator,
                operator_span,
                left,
                right,
            } => {
                let operator = match operator {
                    BinaryOperator::Add => Arithmetic::Add,
                    BinaryOperator::Subtract => Arithmetic::Subtract,
                    BinaryOperator::Multiply => Arithmetic::Multiply,
                    BinaryOperator::Divide => Arithmetic::Divide,
                    BinaryOperator::Remainder => Arithmetic::Remainder,
                    _ => return self.condition(expr).0,
                };
                let left = self.expression(left);
                let right = self.expression(right);
                return self.arithmetic(operator, left, right, *operator_span, span);
            }
            Syntax::Fallback { value, fallback } => {
                return self.fallback(value, fallback, wanted, false, span)
            }
            Syntax::Call {
                function,
                arguments,
            } => {
                self.require_result(function);
                let (value, gives_value) = self.call(span, function, arguments, wanted);
                if !gives_value {
                    self.report(Diagnostic::error(
                        "E1001",
                        function.span,
                        format!(
                            "«{}» لا تعطي قيمة، فلا تُستخدم داخل عملية أو تعريف.",
                            excerpt(&function.text)
                        ),
                    ));
                    return unknown(span);
                }
                return value;
            }
            Syntax::List(items) => return self.list(items, span),
            Syntax::Index { list, index } => {
                if let Some(error) = self.reversed(expr) {
                    self.report(error);
                    return unknown(span);
                }
                let list = self.expression(list);
                let index = self.integer_value(index, "رقم العنصر");
                return self.index(list, index, span);
            }
            Syntax::Property { name, object } => {
                if let Some(error) = self.reversed(expr) {
                    self.report(error);
                    return unknown(span);
                }
                let object = self.expression(object);
                return match self.find_property(name, &object) {
                    Some(found) => self.property_value(object, found, span),
                    None => unknown(span),
                };
            }
            Syntax::Error => return unknown(span),
        };
        Expr { kind, ty, span }
    }

    /// Reads a variable, without `؟` where it is known to be present.
    pub(super) fn read(&mut self, variable: Variable, span: Span) -> Expr {
        let value = self.read_raw(variable, span);
        match &value.ty {
            Type::Nullable(inner) if self.present.contains(&variable) => Expr {
                ty: (**inner).clone(),
                kind: ExprKind::Unwrap(Box::new(value)),
                span,
            },
            _ => value,
        }
    }

    fn read_raw(&self, variable: Variable, span: Span) -> Expr {
        Expr {
            kind: ExprKind::Variable(variable),
            ty: self.program.variables[variable.0].ty.clone(),
            span,
        }
    }

    /// Like `expression`, but a variable that is known to be present keeps its
    /// `؟`, so checking it twice is not an error.
    fn possibly_absent(&mut self, expr: &ast::Expr, wanted: Option<&Type>) -> Expr {
        if let Syntax::Name(name) = &expr.kind {
            if let Some(declared) = self.find(name) {
                return self.read_raw(declared.variable, expr.span);
            }
        }
        self.expression_as(expr, wanted)
    }

    /// Reports a value that may be absent where a real value is needed.
    pub(super) fn present_value(&mut self, value: Expr) -> Expr {
        if matches!(value.ty, Type::Nullable(_) | Type::Nothing) {
            self.report(may_be_absent(&value));
            return unknown(value.span);
        }
        if !value.ty.is_complete() {
            self.report(
                untyped_list(value.span)
                    .with_hint("ضعها أولًا في متغير نوعه مكتوب، مثل: متغير س: قائمة<عدد> = []"),
            );
            return unknown(value.span);
        }
        value
    }

    /// All elements get one type: that of the first, made `عشري` or `؟` when a
    /// later element needs it.
    fn list(&mut self, items: &[ast::Expr], span: Span) -> Expr {
        let items: Vec<_> = items.iter().map(|item| self.expression(item)).collect();
        if items.iter().any(|item| item.ty == Type::Unknown) {
            return unknown(span);
        }
        let mut element = Type::Undecided;
        for (index, item) in items.iter().enumerate() {
            match common_type(&element, &item.ty) {
                Some(ty) => element = ty,
                // A written text with one character beside a `حرف`.
                None if super::fits(item, &element) => {}
                None => {
                    let before = &items[..index];
                    let accepts = |ty: &Type| before.iter().all(|earlier| super::fits(earlier, ty));
                    let optional = item.ty.clone().nullable();
                    if accepts(&item.ty) {
                        element = item.ty.clone();
                        continue;
                    } else if accepts(&optional) {
                        element = optional;
                        continue;
                    }
                    self.fit(item.clone(), &element, Target::Element);
                    return unknown(span);
                }
            }
        }
        let ty = Type::List(Box::new(element.clone()));
        let items = if element.is_complete() {
            self.use_type(&ty);
            let items = items.into_iter();
            items
                .map(|item| self.fit(item, &element, Target::Element))
                .collect()
        } else {
            items
        };
        Expr {
            kind: ExprKind::List(items),
            ty,
            span,
        }
    }

    /// `list[index]`, where `index` was already checked.
    pub(super) fn index(&mut self, list: Expr, index: Expr, span: Span) -> Expr {
        let list = self.present_value(list);
        let element = match &list.ty {
            Type::List(element) => (**element).clone(),
            Type::Unknown => return unknown(span),
            other => {
                let error = Diagnostic::error(
                    "E1001",
                    list.span,
                    format!(
                        "رقم العنصر «[ ]» يُستخدم مع القوائم، وليس مع النوع «{}».",
                        other.name()
                    ),
                );
                self.report(match other {
                    Type::Class(..) => error.with_hint(
                        "إذا كانت القائمة خاصية فاكتب الرقم بعد اسمها، مثل: درجات[0].الطالب",
                    ),
                    _ => error,
                });
                return unknown(span);
            }
        };
        if index.ty == Type::Unknown {
            return unknown(span);
        }
        Expr {
            kind: ExprKind::Index(Box::new(list), Box::new(index)),
            ty: element,
            span,
        }
    }

    /// A value for `اطبع`, `اكتب` or the inside of a text. Only here can the two
    /// sides of `والا` have different types.
    pub(super) fn output_value(&mut self, expr: &ast::Expr) -> Expr {
        let value = self.output_side(expr);
        let value = self.present_value(value);
        self.printable(value)
    }

    fn output_side(&mut self, expr: &ast::Expr) -> Expr {
        match &expr.kind {
            Syntax::Fallback { value, fallback } => {
                self.fallback(value, fallback, None, true, expr.span)
            }
            _ => self.expression(expr),
        }
    }

    fn text(&mut self, parts: &[ast::TextPart], span: Span) -> Expr {
        let kind = match parts {
            [ast::TextPart::Literal(text)] => ExprKind::Text(text.clone()),
            _ => ExprKind::Join(
                parts
                    .iter()
                    .map(|part| match part {
                        ast::TextPart::Literal(text) => Expr {
                            kind: ExprKind::Text(text.clone()),
                            ty: Type::Text,
                            span,
                        },
                        ast::TextPart::Value(value) => self.output_value(value),
                    })
                    .collect(),
            ),
        };
        Expr {
            kind,
            ty: Type::Text,
            span,
        }
    }

    fn integer(&mut self, digits: &str, negative: bool, span: Span) -> Expr {
        let sign = if negative { "-" } else { "" };
        match format!("{sign}{digits}").parse() {
            Ok(value) => Expr {
                kind: ExprKind::Integer(value),
                ty: Type::Integer,
                span,
            },
            Err(_) => {
                self.report(too_large(span).with_hint(
                    "مدى «عدد» من -9223372036854775808 إلى 9223372036854775807. للأكبر من ذلك استخدم «عشري» وأضف .0 إلى الرقم.",
                ));
                unknown(span)
            }
        }
    }

    fn negate(&mut self, operand: &ast::Expr, span: Span) -> Expr {
        // The smallest integer has no positive counterpart, so the sign and
        // the digits are read together.
        if let Syntax::Integer(digits) = &operand.kind {
            return self.integer(digits, true, span);
        }
        let operand = self.expression(operand);
        let operand = self.number(operand);
        if operand.ty == Type::Unknown {
            return unknown(span);
        }
        Expr {
            ty: operand.ty.clone(),
            kind: ExprKind::Negate(Box::new(operand)),
            span,
        }
    }

    /// Reports an operand of arithmetic that is not a number.
    fn number(&mut self, value: Expr) -> Expr {
        let value = self.present_value(value);
        if value.ty.is_number() || value.ty == Type::Unknown {
            return value;
        }
        let error = Diagnostic::error(
            "E1001",
            value.span,
            format!(
                "العمليات الحسابية تعمل مع الأرقام فقط، لكن هذا من النوع «{}».",
                value.ty.name()
            ),
        );
        self.report(match value.ty {
            Type::Text => error.with_hint(
                "لتحويل نص إلى رقم اكتب: عدد( ... ) والا 0، ولدمج النصوص اكتب: \"{الأول}{الثاني}\"",
            ),
            Type::Choice => error.with_hint(
                "حدد نوع الإدخال، مثل: متغير س: عدد = ادخل()، أو حوّل القيمة: عدد( ... ) والا 0",
            ),
            _ => error,
        });
        unknown(value.span)
    }

    /// `at` is the operator, `span` the whole operation.
    pub(super) fn arithmetic(
        &mut self,
        operator: Arithmetic,
        left: Expr,
        right: Expr,
        at: Span,
        span: Span,
    ) -> Expr {
        let left = self.number(left);
        // Two texts around one `+` are one mistake.
        if left.ty == Type::Unknown {
            return unknown(span);
        }
        let right = self.number(right);
        if right.ty == Type::Unknown {
            return unknown(span);
        }
        let (left, right) = if operator == Arithmetic::Divide {
            (widen(left), widen(right))
        } else {
            widen_pair(left, right)
        };
        Expr {
            ty: left.ty.clone(),
            kind: ExprKind::Arithmetic(operator, at, Box::new(left), Box::new(right)),
            span,
        }
    }

    // Conditions

    /// A value that must be true or false, such as the condition of `اذا`.
    pub(super) fn boolean(&mut self, expr: &ast::Expr) -> (Expr, Facts) {
        let (value, facts) = self.condition(expr);
        let value = self.present_value(value);
        if !matches!(value.ty, Type::Boolean | Type::Unknown) {
            let name = value.ty.name();
            self.report(
                Diagnostic::error(
                    "E1001",
                    value.span,
                    format!("الشرط يجب أن يكون من النوع «منطقي»، لكن هذا من النوع «{name}»."),
                )
                .with_hint("اكتب مقارنة كاملة، مثل: س > 0"),
            );
            return (unknown(value.span), facts);
        }
        (value, facts)
    }

    /// Checks an expression and finds which variables its result proves
    /// present.
    fn condition(&mut self, expr: &ast::Expr) -> (Expr, Facts) {
        let span = expr.span;
        match &expr.kind {
            Syntax::Unary {
                operator: UnaryOperator::Not,
                operand,
            } => {
                let (value, facts) = self.condition(operand);
                let value = self.present_value(value);
                if !matches!(value.ty, Type::Boolean | Type::Unknown) {
                    self.report(
                        Diagnostic::error(
                            "E1001",
                            value.span,
                            format!("العملية «ليس» لا تعمل مع النوع «{}».", value.ty.name()),
                        )
                        .with_hint("لنفي مقارنة كاملة ضعها بين قوسين، مثل: ليس (س == 5)"),
                    );
                }
                let facts = Facts {
                    when_true: facts.when_false,
                    when_false: facts.when_true,
                };
                (boolean(ExprKind::Not(Box::new(value)), span), facts)
            }
            Syntax::Binary {
                operator: operator @ (BinaryOperator::And | BinaryOperator::Or),
                left,
                right,
                ..
            } => self.logic(*operator == BinaryOperator::And, left, right, span),
            Syntax::Binary {
                operator,
                operator_span,
                left,
                right,
            } => match comparison(*operator) {
                Some(operator) => self.compare(operator, left, right, *operator_span, span),
                None => (self.expression(expr), Facts::default()),
            },
            _ => (self.expression(expr), Facts::default()),
        }
    }

    fn logic(
        &mut self,
        and: bool,
        left: &ast::Expr,
        right: &ast::Expr,
        span: Span,
    ) -> (Expr, Facts) {
        let symbol = if and { "و" } else { "او" };
        let (left, left_facts) = self.condition(left);
        let left = self.logic_side(left, symbol);
        // The right side runs only when the left one did not decide.
        let known = if and {
            &left_facts.when_true
        } else {
            &left_facts.when_false
        };
        let added: Vec<Variable> = (known.iter().copied())
            .filter(|variable| self.present.insert(*variable))
            .collect();
        let changes = self.changed.len();
        let (right, right_facts) = self.condition(right);
        let right = self.logic_side(right, symbol);
        for variable in added {
            self.present.remove(&variable);
        }
        let changed = &self.changed[changes..];
        let both = |left: &[Variable], right: Vec<Variable>| {
            let kept = left.iter().filter(|variable| !changed.contains(variable));
            kept.copied().chain(right).collect::<Vec<_>>()
        };
        let mut facts = Facts::default();
        let (left, right) = (Box::new(left), Box::new(right));
        let kind = if and {
            facts.when_true = both(&left_facts.when_true, right_facts.when_true);
            ExprKind::And(left, right)
        } else {
            facts.when_false = both(&left_facts.when_false, right_facts.when_false);
            ExprKind::Or(left, right)
        };
        (boolean(kind, span), facts)
    }

    fn logic_side(&mut self, side: Expr, symbol: &str) -> Expr {
        let side = self.present_value(side);
        if !matches!(side.ty, Type::Boolean | Type::Unknown) {
            self.report(
                Diagnostic::error(
                    "E1001",
                    side.span,
                    format!(
                        "طرفا «{symbol}» يجب أن يكونا من النوع «منطقي»، لكن هذا من النوع «{}».",
                        side.ty.name()
                    ),
                )
                .with_hint("اكتب مقارنة كاملة، مثل: س > 0"),
            );
        }
        side
    }

    fn compare(
        &mut self,
        operator: Comparison,
        left: &ast::Expr,
        right: &ast::Expr,
        at: Span,
        span: Span,
    ) -> (Expr, Facts) {
        let equality = matches!(operator, Comparison::Equal | Comparison::NotEqual);
        if equality && (left.kind == Syntax::Nothing || right.kind == Syntax::Nothing) {
            let value = if right.kind == Syntax::Nothing {
                left
            } else {
                right
            };
            return self.compare_nothing(operator == Comparison::Equal, value, span);
        }
        let left = self.expression(left);
        let left = self.present_value(left);
        let right = self.expression(right);
        let right = self.present_value(right);
        let (mut left, mut right) = widen_pair(left, right);
        // A written text with one character is compared as a `حرف`.
        if super::fits(&left, &right.ty) {
            left = self.fit(left, &right.ty.clone(), Target::Element);
        } else if super::fits(&right, &left.ty) {
            right = self.fit(right, &left.ty.clone(), Target::Element);
        }
        let known = left.ty != Type::Unknown && right.ty != Type::Unknown;
        if known && (left.ty == Type::Choice || right.ty == Type::Choice) {
            self.report(
                Diagnostic::error("E1001", at, "لا تُقارن القيمة التلقائية قبل تحديد نوعها.")
                    .with_hint("حوّلها أولًا، مثل: عدد( ... ) والا 0، أو نص( ... )"),
            );
        } else if known && matches!((&left.ty, &right.ty), (Type::List(_), Type::List(_))) {
            self.report(
                Diagnostic::error("E1001", at, "لا تُقارن القوائم مباشرة.")
                    .with_hint("قارن عناصرها واحدًا واحدًا."),
            );
        } else if known && matches!((&left.ty, &right.ty), (Type::Class(..), Type::Class(..))) {
            self.report(
                Diagnostic::error("E1001", at, "لا تُقارن الكائنات مباشرة.")
                    .with_hint("قارن خصائصها واحدة واحدة."),
            );
        } else if known && left.ty != right.ty {
            self.report(Diagnostic::error(
                "E1001",
                at,
                format!(
                    "لا يمكن مقارنة النوع «{}» بالنوع «{}».",
                    left.ty.name(),
                    right.ty.name()
                ),
            ));
        } else if known && !equality && !left.ty.is_number() {
            self.report(Diagnostic::error(
                "E1001",
                at,
                format!(
                    "مقارنة الأكبر والأصغر تعمل مع الأرقام فقط، وليس مع النوع «{}».",
                    left.ty.name()
                ),
            ));
        }
        let kind = ExprKind::Compare(operator, Box::new(left), Box::new(right));
        (boolean(kind, span), Facts::default())
    }

    fn compare_nothing(&mut self, equal: bool, value: &ast::Expr, span: Span) -> (Expr, Facts) {
        let checked = self.possibly_absent(value, None);
        let mut facts = Facts::default();
        match (&checked.ty, &checked.kind) {
            (Type::Nullable(_), ExprKind::Variable(variable)) if equal => {
                facts.when_false.push(*variable);
            }
            (Type::Nullable(_), ExprKind::Variable(variable)) => facts.when_true.push(*variable),
            (Type::Nullable(_) | Type::Unknown, _) => {}
            (ty, _) => {
                let message = format!(
                    "هذه القيمة من النوع «{}»، ولا يمكن أن تكون «لاشيء».",
                    ty.name()
                );
                self.report(Diagnostic::error("E1001", checked.span, message));
            }
        }
        let absent = boolean(ExprKind::IsAbsent(Box::new(checked)), span);
        let value = if equal {
            absent
        } else {
            boolean(ExprKind::Not(Box::new(absent)), span)
        };
        (value, facts)
    }

    // Recoverable failures

    /// `value والا fallback`. `mixed` allows two printable types, which are then
    /// both turned into text.
    fn fallback(
        &mut self,
        value: &ast::Expr,
        fallback: &ast::Expr,
        wanted: Option<&Type>,
        mixed: bool,
        span: Span,
    ) -> Expr {
        let handled = self.fallible;
        let value = self.possibly_absent(value, wanted);
        let fails = self.fallible > handled;
        // Failures inside the value are handled here.
        self.fallible = handled;
        let before = self.present.clone();
        let mut fallback = if mixed {
            self.output_side(fallback)
        } else {
            self.expression_as(fallback, wanted)
        };
        // The fallback may not run, so it proves nothing.
        self.present.retain(|variable| before.contains(variable));

        if value.ty == Type::Nothing {
            self.report(may_be_absent(&value));
            return unknown(span);
        }
        if !fails && !matches!(value.ty, Type::Nullable(_) | Type::Unknown) {
            self.report(
                Diagnostic::error(
                    "E1006",
                    value.span,
                    "القيمة قبل «والا» موجودة دائمًا، فلن تُستخدم القيمة البديلة أبدًا.",
                )
                .with_hint("تفيد «والا» بعد تحويل أو إدخال قد يفشل، أو بعد قيمة قد تكون غائبة."),
            );
        }
        if value.ty == Type::Unknown || fallback.ty == Type::Unknown {
            return unknown(span);
        }
        let mut value = value;
        let mut ty = value.ty.present().clone();
        if matches!(fallback.ty, Type::Nullable(_) | Type::Nothing) && !mixed {
            ty = ty.nullable();
        }
        if !mixed
            && matches!(value.kind, ExprKind::List(_))
            && matches!(fallback.ty, Type::List(_))
            && fallback.ty.is_complete()
            && !super::fits(&fallback, &ty)
            && super::fits(&value, &fallback.ty)
        {
            ty = fallback.ty.clone();
            value = self.fit(value, &ty, Target::Fallback);
        }
        let same = super::fits(&fallback, &ty) || !fallback.ty.is_complete();
        if mixed && !same {
            fallback = self.present_value(fallback);
            fallback = self.printable(fallback);
            value = self.printable(value);
            if fallback.ty == Type::Unknown || value.ty == Type::Unknown {
                return unknown(span);
            }
            fallback = to_text(fallback);
            // `value` keeps its `؟`: the conversion happens after the check.
            value = Expr {
                span: value.span,
                ty: match &value.ty {
                    Type::Nullable(_) => Type::Text.nullable(),
                    _ => Type::Text,
                },
                kind: ExprKind::ToText(Box::new(value)),
            };
            ty = Type::Text;
        } else {
            fallback = self.fit(fallback, &ty, Target::Fallback);
        }
        Expr {
            kind: ExprKind::Handle {
                value: Box::new(value),
                fallback: Box::new(fallback),
            },
            ty,
            span,
        }
    }

    /// The functions of the language that give a value.
    pub(super) fn built_in(
        &mut self,
        span: Span,
        function: &ast::Name,
        arguments: &[ast::Argument],
        wanted: Option<&Type>,
    ) -> Expr {
        let mut values = Vec::new();
        for argument in arguments {
            if !self.is_plain(argument) {
                return unknown(span);
            }
            let value = self.expression(&argument.value);
            values.push(self.present_value(value));
        }
        let name = function.text.as_str();
        let count = values.len();
        let mut values = values.into_iter();
        let first = values.next();
        if name == INPUT || name == INPUT_CHOICE {
            if count > 1 {
                self.wrong_count(function, "رسالة واحدة على الأكثر");
                return unknown(span);
            }
            if let Some(prompt) = &first {
                if !matches!(prompt.ty, Type::Text | Type::Unknown) {
                    let message = "رسالة الإدخال يجب أن تكون نصًا.";
                    self.report(Diagnostic::error("E1002", prompt.span, message));
                }
            }
            let ty = match wanted.map(Type::present) {
                _ if name == INPUT_CHOICE => Type::Choice,
                Some(number @ (Type::Integer | Type::Decimal)) => number.clone(),
                _ => Type::Text,
            };
            self.fallible += 1;
            return Expr {
                kind: ExprKind::Input(first.map(Box::new)),
                ty,
                span,
            };
        }
        let (Some(value), 1) = (first, count) else {
            self.wrong_count(function, "مدخل واحد");
            return unknown(span);
        };
        if value.ty == Type::Unknown {
            return value;
        }
        if name == LENGTH {
            if !matches!(value.ty, Type::Text | Type::List(_)) {
                self.report(Diagnostic::error(
                    "E1001",
                    value.span,
                    format!(
                        "«طول» تعمل مع النص والقائمة، وليس مع النوع «{}».",
                        value.ty.name()
                    ),
                ));
                return unknown(span);
            }
            return Expr {
                kind: ExprKind::Length(Box::new(value)),
                ty: Type::Integer,
                span,
            };
        }
        self.convert(name, value, span)
    }

    fn convert(&mut self, name: &str, value: Expr, span: Span) -> Expr {
        let ty = match name {
            "عدد" => Type::Integer,
            "عشري" => Type::Decimal,
            "منطقي" => Type::Boolean,
            "حرف" => Type::Character,
            _ => {
                let value = self.printable(value);
                return Expr {
                    span,
                    ..to_text(value)
                };
            }
        };
        let kind = match (&value.ty, &ty) {
            (from, to) if from == to => return Expr { span, ..value },
            (Type::Integer, Type::Decimal) => {
                return Expr {
                    span,
                    ..widen(value)
                }
            }
            (Type::Text, _)
            | (Type::Decimal, Type::Integer)
            | (Type::Choice, Type::Integer | Type::Decimal) => ExprKind::Convert(Box::new(value)),
            _ => {
                let error = Diagnostic::error(
                    "E1001",
                    value.span,
                    format!(
                        "لا يوجد تحويل من النوع «{}» إلى النوع «{name}».",
                        value.ty.name()
                    ),
                );
                self.report(match (&value.ty, &ty) {
                    (Type::Integer | Type::Decimal, Type::Boolean) => {
                        error.with_hint("اكتب مقارنة، مثل: س != 0")
                    }
                    (Type::Character | Type::Choice, _) => {
                        error.with_hint(format!("حوّل القيمة إلى نص أولًا: {name}(نص( ... ))"))
                    }
                    _ => error,
                });
                return unknown(span);
            }
        };
        self.fallible += 1;
        Expr { kind, ty, span }
    }

    pub(super) fn integer_value(&mut self, expr: &ast::Expr, what: &str) -> Expr {
        let value = self.expression(expr);
        let value = self.present_value(value);
        if matches!(value.ty, Type::Integer | Type::Unknown) {
            return value;
        }
        self.report(Diagnostic::error(
            "E1002",
            value.span,
            format!(
                "{what} يجب أن يكون من النوع «عدد»، لكن هذا من النوع «{}».",
                value.ty.name()
            ),
        ));
        unknown(value.span)
    }
}

/// The type that holds values of both types without losing anything.
fn common_type(first: &Type, second: &Type) -> Option<Type> {
    Some(match (first, second) {
        _ if first == second => first.clone(),
        (Type::Undecided, other) | (other, Type::Undecided) => other.clone(),
        (Type::Integer, Type::Decimal) | (Type::Decimal, Type::Integer) => Type::Decimal,
        (Type::Nothing, other) | (other, Type::Nothing) => other.clone().nullable(),
        (Type::Choice, Type::Integer | Type::Decimal | Type::Text)
        | (Type::Integer | Type::Decimal | Type::Text, Type::Choice) => Type::Choice,
        (Type::List(first), Type::List(second)) => {
            // Only a list that is written here can still change its type.
            Type::List(Box::new(common_type(first, second)?))
        }
        (Type::Nullable(_), _) | (_, Type::Nullable(_)) => {
            common_type(first.present(), second.present())?.nullable()
        }
        _ => return None,
    })
}

fn comparison(operator: BinaryOperator) -> Option<Comparison> {
    Some(match operator {
        BinaryOperator::Equal => Comparison::Equal,
        BinaryOperator::NotEqual => Comparison::NotEqual,
        BinaryOperator::Less => Comparison::Less,
        BinaryOperator::LessEqual => Comparison::LessEqual,
        BinaryOperator::Greater => Comparison::Greater,
        BinaryOperator::GreaterEqual => Comparison::GreaterEqual,
        _ => return None,
    })
}

fn boolean(kind: ExprKind, span: Span) -> Expr {
    Expr {
        kind,
        ty: Type::Boolean,
        span,
    }
}

fn too_large(span: Span) -> Diagnostic {
    Diagnostic::error("E1003", span, "هذا الرقم أكبر من المدى الذي تدعمه اللغة.")
}

fn to_text(value: Expr) -> Expr {
    if value.ty == Type::Text {
        return value;
    }
    Expr {
        span: value.span,
        ty: Type::Text,
        kind: ExprKind::ToText(Box::new(value)),
    }
}

fn widen(value: Expr) -> Expr {
    if value.ty != Type::Integer {
        return value;
    }
    Expr {
        ty: Type::Decimal,
        span: value.span,
        kind: ExprKind::Widen(Box::new(value)),
    }
}

/// Widens the integer side when the other side is a decimal.
fn widen_pair(left: Expr, right: Expr) -> (Expr, Expr) {
    match (&left.ty, &right.ty) {
        (Type::Integer, Type::Decimal) => (widen(left), right),
        (Type::Decimal, Type::Integer) => (left, widen(right)),
        _ => (left, right),
    }
}
