//! C11 emitter. The output is one self-contained ASCII translation unit.
//!
//! Each step of an expression is stored in its own temporary, so the order of
//! evaluation is the order of the C statements. Comments name the source line
//! of each statement, and `aql_places` maps every operation that can fail to
//! its source position.

use std::fmt::Write;

use crate::diagnostics::escape;
use crate::ir::*;
use crate::source::{Position, SourceFile, Span};

const HEADER: &str = "\
#if !defined(_WIN32)
#define _POSIX_C_SOURCE 200809L
#endif
#include <errno.h>
#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#if !defined(_WIN32_WINNT) || _WIN32_WINNT < 0x0602
#undef _WIN32_WINNT
#define _WIN32_WINNT 0x0602
#endif
#include <windows.h>
#else
#include <sys/resource.h>
#include <unistd.h>
#endif

typedef struct {
    int line;
    int column;
} aql_place;

";
const RUNTIME: &str = include_str!("../runtime/aql_rt.c");

/// Arabic used by the runtime. It is emitted as numbers so that the C source
/// does not depend on any encoding.
const MESSAGES: &[(&str, &str)] = &[
    ("write_failed", "خطأ أثناء التشغيل\nتعذرت كتابة المخرجات.\n"),
    ("error", "خطأ ["),
    ("in", "] في "),
    ("line", "، السطر "),
    ("column", "، العمود "),
    (
        "overflow",
        "نتيجة العملية أكبر من مدى النوع «عدد».\nاستخدم أرقامًا أصغر أو النوع «عشري».\n",
    ),
    (
        "zero",
        "لا يمكن القسمة على صفر.\nتأكد من أن المقسوم عليه ليس صفرًا قبل العملية.\n",
    ),
    ("too_large", "نتيجة العملية أكبر من مدى النوع «عشري».\n"),
    (
        "negative_count",
        "عدد مرات التكرار سالب.\nيجب أن يكون صفرًا أو أكثر.\n",
    ),
    (
        "zero_step",
        "خطوة التكرار صفر، فلن ينتهي التكرار.\nاستخدم خطوة موجبة أو سالبة.\n",
    ),
    (
        "too_deep",
        "استدعت الدوال بعضها مرات كثيرة جدًا دون أن تنتهي.\nتأكد من أن للدالة حالة تتوقف عندها عن استدعاء نفسها.\n",
    ),
    ("no_memory", "خطأ أثناء التشغيل\nلا توجد ذاكرة كافية لإكمال البرنامج.\n"),
    ("open_quote", "«"),
    ("close_quote", "» "),
    ("not_integer", "ليس عددًا صحيحًا.\n"),
    ("not_decimal", "ليس رقمًا.\n"),
    ("not_boolean", "ليس «صحيح» ولا «خطأ».\n"),
    ("not_character", "ليس حرفًا واحدًا.\n"),
    ("out_of_range", "أكبر من المدى الذي يتسع له النوع.\n"),
    ("end_of_input", "انتهى الإدخال قبل قراءة أي سطر.\n"),
    ("not_utf8", "السطر المدخل ليس بترميز UTF-8.\n"),
    (
        "use_fallback",
        "لمعالجة هذه الحالة دون إيقاف البرنامج أضف بعد القيمة: والا ثم قيمة بديلة.\n",
    ),
    ("no_item", "لا يوجد عنصر رقمه "),
    ("list_length", "، لأن طول القائمة "),
    (
        "index_rule",
        ".\nأرقام العناصر تبدأ من 0 وتنتهي قبل الطول بواحد.\n",
    ),
    ("nothing", "لاشيء"),
    ("separator", "، "),
    ("true", "صحيح"),
    ("false", "خطأ"),
];

pub fn emit(program: &Program, source: &SourceFile) -> String {
    let mut emitter = Emitter {
        source,
        program,
        body: String::new(),
        depth: 0,
        numbers: 0,
        texts: Vec::new(),
        places: Vec::new(),
        scopes: Vec::new(),
        handlers: Vec::new(),
        changing: Vec::new(),
    };
    for index in 0..program.functions.len() {
        let header = emitter.function_header(index);
        emitter.line(&format!("static {header};"));
    }
    for (index, function) in program.functions.iter().enumerate() {
        emitter.function(index, function);
    }
    emitter.line("\nint main(void)\n{");
    emitter.depth = 1;
    emitter.line("aql_line_output = aql_is_console(false);");
    emitter.line("aql_find_stack_limit();");
    emitter.block(&program.statements);
    emitter.line("aql_finish();");
    emitter.line("return 0;");
    emitter.depth = 0;
    emitter.line("}");

    let mut out = String::from(HEADER);
    for (name, text) in MESSAGES {
        byte_array(&mut out, &format!("aql_text_{name}"), text);
    }
    // The final zero keeps the array valid for an empty name.
    byte_array(
        &mut out,
        "aql_source",
        &format!("{}\0", escape(&source.name)),
    );
    out.push_str("static const aql_place aql_places[] = {\n    {0, 0},\n");
    for place in &emitter.places {
        let _ = writeln!(out, "    {{{}, {}}},", place.line, place.column);
    }
    out.push_str("};\n\n");
    out.push_str(RUNTIME);
    out.push('\n');
    for (index, text) in emitter.texts.iter().enumerate() {
        byte_array(&mut out, &format!("aql_b{index}"), text);
        let _ = writeln!(
            out,
            "static const aql_text_object aql_s{index} = {{0, sizeof aql_b{index}, aql_b{index}}};\n"
        );
    }
    for list in &program.lists {
        if let Type::List(element) = list {
            let (name, list) = (suffix(element), suffix(list));
            let _ = writeln!(out, "AQL_LIST({name}, {})", c_type(element));
            let _ = writeln!(out, "AQL_MAYBE({list}, aql_{list})\nAQL_MAYBE_ITEM({list})");
        }
    }
    out.push_str(&emitter.body);
    out
}

/// A C block. It holds the names whose memory is released at its end.
#[derive(Default)]
struct Scope {
    owned: Vec<(String, Type)>,
}

/// Where a conversion or input that fails continues.
struct Handler {
    label: String,
    /// Scopes from this one inwards end when jumping to the label.
    scope: usize,
    used: bool,
}

struct Emitter<'a> {
    source: &'a SourceFile,
    program: &'a Program,
    body: String,
    depth: usize,
    /// Numbers used in temporaries and labels so far.
    numbers: usize,
    /// Text literals, named `aql_s0` and so on.
    texts: Vec<&'a str>,
    /// Positions of the operations that can fail. Index 0 is unused.
    places: Vec<Position>,
    /// C blocks of the current function, innermost last.
    scopes: Vec<Scope>,
    handlers: Vec<Handler>,
    /// Variables that the current statement can change as it runs. A text or
    /// list read from one of them must be held on its own.
    changing: Vec<Variable>,
}

impl<'a> Emitter<'a> {
    fn line(&mut self, text: &str) {
        for _ in 0..self.depth {
            self.body.push_str("    ");
        }
        self.body.push_str(text);
        self.body.push('\n');
    }

    // Scopes and memory

    fn open(&mut self) {
        self.line("{");
        self.depth += 1;
        self.scopes.push(Scope::default());
    }

    fn close(&mut self) {
        self.release_from(self.scopes.len() - 1);
        self.scopes.pop();
        self.depth -= 1;
        self.line("}");
    }

    /// Emits the end of life of everything owned by the scopes from `first`
    /// inwards. The scopes stay open.
    fn release_from(&mut self, first: usize) {
        let owned = self.scopes[first..].iter().rev();
        let releases: Vec<_> = owned
            .flat_map(|scope| scope.owned.iter().rev())
            .map(|(name, ty)| format!("aql_release_{}({name});", suffix(ty)))
            .collect();
        for release in releases {
            self.line(&release);
        }
    }

    /// Makes the innermost scope release `name` at its end.
    fn own(&mut self, name: &str, ty: &Type) {
        if ty.is_managed() {
            if let Some(scope) = self.scopes.last_mut() {
                scope.owned.push((name.to_string(), ty.clone()));
            }
        }
    }

    /// The value of a temporary, for storing somewhere that outlives it.
    fn take(&mut self, name: String, ty: &Type) -> String {
        if !ty.is_managed() {
            return name;
        }
        if let Some(scope) = self.scopes.last_mut() {
            if let Some(index) = scope.owned.iter().position(|(owned, _)| *owned == name) {
                scope.owned.remove(index);
                return name;
            }
        }
        format!("aql_retain_{}({name})", suffix(ty))
    }

    fn number(&mut self) -> usize {
        self.numbers += 1;
        self.numbers
    }

    fn place(&mut self, span: Span) -> usize {
        self.places.push(self.source.position(span.start));
        self.places.len()
    }

    // Functions

    fn function_header(&self, index: usize) -> String {
        let function = &self.program.functions[index];
        let parameters: Vec<_> = (function.parameters.iter())
            .map(|variable| {
                let local = &self.program.variables[variable.0];
                let star = if local.by_reference { "*" } else { "" };
                format!("{} {star}aql_v{}", c_type(&local.ty), variable.0)
            })
            .collect();
        format!(
            "{} aql_f{index}({})",
            function.result.as_ref().map_or("void".to_string(), c_type),
            if parameters.is_empty() {
                "void".to_string()
            } else {
                parameters.join(", ")
            }
        )
    }

    fn function(&mut self, index: usize, function: &'a Function) {
        let header = self.function_header(index);
        let position = self.source.position(function.name.start);
        self.line(&format!(
            "\n/* {}:{} */\nstatic {header}",
            position.line, position.column
        ));
        self.open();
        for variable in &function.parameters {
            let local = &self.program.variables[variable.0];
            let name = format!("aql_v{}", variable.0);
            self.line(&format!("(void){name};"));
            // The caller keeps the value alive, unless it is replaced here.
            if local.changes && !local.by_reference && local.ty.is_managed() {
                self.line(&format!("aql_retain_{}({name});", suffix(&local.ty)));
                self.own(&name, &local.ty);
            }
        }
        if function.calls {
            let place = self.place(function.name);
            self.line(&format!("aql_enter({place});"));
        }
        self.block(&function.body);
        if function.result.is_some() {
            self.scopes[0].owned.clear();
            self.line("aql_unreachable();");
        }
        self.close();
    }

    // Statements

    fn block(&mut self, statements: &'a [Statement]) {
        self.open();
        for statement in statements {
            self.statement(statement);
        }
        self.close();
    }

    /// Emits a value that one statement uses.
    fn value(&mut self, expr: &'a Expr) -> String {
        self.start_values([expr]);
        self.expression(expr)
    }

    /// Prepares for the values of one statement.
    fn start_values(&mut self, values: impl IntoIterator<Item = &'a Expr>) {
        self.changing.clear();
        for value in values {
            value.changed_variables(&mut self.changing);
        }
    }

    fn statement(&mut self, statement: &'a Statement) {
        let position = self.source.position(statement.span.start);
        self.line(&format!("/* {}:{} */", position.line, position.column));
        match &statement.kind {
            StatementKind::Declare(variable, value) => {
                let ty = &self.program.variables[variable.0].ty;
                let name = format!("aql_v{}", variable.0);
                self.line(&format!("{} {name};", c_type(ty)));
                self.open();
                let value = self.value(value);
                let value = self.take(value, ty);
                self.line(&format!("{name} = {value};"));
                self.line(&format!("(void){name};"));
                self.close();
                self.own(&name, ty);
            }
            StatementKind::Assign(variable, value) => {
                let ty = &self.program.variables[variable.0].ty;
                let name = self.variable(*variable);
                self.open();
                let value = self.value(value);
                let value = self.take(value, ty);
                if ty.is_managed() {
                    // The new value may be the old one, so release it last.
                    self.line(&format!("const {} aql_old = {name};", c_type(ty)));
                    self.line(&format!("{name} = {value};"));
                    self.line(&format!("aql_release_{}(aql_old);", suffix(ty)));
                } else {
                    self.line(&format!("{name} = {value};"));
                }
                self.close();
            }
            StatementKind::AssignElement {
                variable,
                indexes,
                value,
            } => self.assign_element(*variable, indexes, value),
            StatementKind::Output { values, line } => {
                self.open();
                self.start_values(values);
                // Everything is evaluated first, so a failure prints nothing.
                let mut sends = Vec::new();
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        sends.push("aql_space();".to_string());
                    }
                    self.send("NULL", value, &mut sends);
                }
                for send in sends {
                    self.line(&send);
                }
                self.line(&format!("aql_end_output({line});"));
                self.close();
            }
            StatementKind::Evaluate(call) => {
                self.open();
                self.value(call);
                self.close();
            }
            StatementKind::If {
                branches,
                otherwise,
            } => {
                // Branches follow each other instead of nesting, because C
                // compilers limit the depth of blocks.
                let label = format!("aql_l{}", self.number());
                let several = branches.len() > 1 || !otherwise.is_empty();
                for (condition, body) in branches {
                    let condition = self.condition(condition);
                    self.line(&format!("if ({condition})"));
                    self.scoped(|emitter| {
                        emitter.block(body);
                        if several {
                            emitter.line(&format!("goto {label};"));
                        }
                    });
                }
                if several {
                    self.block(otherwise);
                    self.line(&format!("{label}:;"));
                }
            }
            StatementKind::While(condition, body) => {
                self.line("for (;;)");
                self.scoped(|emitter| {
                    let condition = emitter.condition(condition);
                    emitter.line(&format!("if (!{condition}) break;"));
                    emitter.block(body);
                });
            }
            StatementKind::Times(count, body) => {
                let place = self.place(count.span);
                self.scoped(|emitter| {
                    let count = emitter.value(count);
                    let number = emitter.number();
                    emitter.line(&format!(
                        "for (int64_t aql_i{number} = aql_repeat_count({count}, {place}); aql_i{number} > 0; aql_i{number}--)"
                    ));
                    emitter.block(body);
                });
            }
            StatementKind::Range {
                variable,
                from,
                to,
                step,
                body,
            } => self.scoped(|emitter| emitter.range(*variable, from, to, step.as_ref(), body)),
            StatementKind::ForEach {
                variable,
                list,
                body,
            } => self.scoped(|emitter| {
                // The loop is a user of the list, so changing the list in the
                // body makes a copy and the loop still sees the old elements.
                let value = emitter.value(list);
                let value = emitter.take(value, &list.ty);
                let number = emitter.number();
                let name = format!("aql_t{number}");
                emitter.line(&format!("const {} {name} = {value};", c_type(&list.ty)));
                emitter.own(&name, &list.ty);
                emitter.line(&format!(
                    "for (size_t aql_i{number} = 0; aql_i{number} < {name}->length; aql_i{number}++)"
                ));
                emitter.scoped(|emitter| {
                    let ty = &emitter.program.variables[variable.0].ty;
                    let item = format!("aql_v{}", variable.0);
                    emitter.line(&format!(
                        "const {} {item} = {name}->items[aql_i{number}];",
                        c_type(ty)
                    ));
                    emitter.line(&format!("(void){item};"));
                    emitter.block(body);
                });
            }),
            StatementKind::Return(value) => {
                self.open();
                match value {
                    Some(value) => {
                        let ty = &value.ty;
                        let value = self.value(value);
                        let value = self.take(value, ty);
                        self.line(&format!("const {} aql_result = {value};", c_type(ty)));
                        self.release_from(0);
                        self.line("return aql_result;");
                    }
                    None => {
                        self.release_from(0);
                        self.line("return;");
                    }
                }
                // Nothing after the return runs.
                if let Some(scope) = self.scopes.last_mut() {
                    scope.owned.clear();
                }
                self.close();
            }
        }
    }

    fn assign_element(
        &mut self,
        variable: Variable,
        indexes: &'a [(Variable, Expr)],
        value: &'a Expr,
    ) {
        self.open();
        self.start_values(indexes.iter().map(|(_, index)| index).chain([value]));
        for (stored, index) in indexes {
            let index = self.expression(index);
            self.line(&format!("const int64_t aql_v{} = {index};", stored.0));
        }
        let new = self.expression(value);
        let new = self.take(new, &value.ty);
        // Follow the lists down to the element, copying those that are shared.
        let mut ty = &self.program.variables[variable.0].ty;
        let mut place = self.variable(variable);
        for (stored, index) in indexes {
            if let Type::Nullable(inner) = ty {
                ty = inner;
                place.push_str(".value");
            }
            let Type::List(element) = ty else { break };
            let position = self.place(index.span);
            let name = format!("aql_t{}", self.number());
            self.line(&format!(
                "{} *const {name} = aql_own_{}(&{place}, aql_v{}, {position});",
                c_type(element),
                suffix(ty),
                stored.0
            ));
            place = format!("(*{name})");
            ty = element;
        }
        self.line(&format!("const {} aql_old = {place};", c_type(ty)));
        self.line(&format!("{place} = {new};"));
        self.line(&format!("aql_release_{}(aql_old);", suffix(ty)));
        self.close();
    }

    fn scoped(&mut self, emit: impl FnOnce(&mut Self)) {
        self.open();
        emit(self);
        self.close();
    }

    /// A boolean that stays valid after its temporaries are released.
    fn condition(&mut self, expr: &'a Expr) -> String {
        let name = format!("aql_c{}", self.number());
        self.line(&format!("bool {name};"));
        self.open();
        let value = self.value(expr);
        self.line(&format!("{name} = {value};"));
        self.close();
        name
    }

    fn range(
        &mut self,
        variable: Variable,
        from: &'a Expr,
        to: &'a Expr,
        step: Option<&'a Expr>,
        body: &'a [Statement],
    ) {
        self.start_values([from, to].into_iter().chain(step));
        let from = self.expression(from);
        let to = self.expression(to);
        let step = step.map_or("1".to_string(), |step| match step.kind {
            ExprKind::Integer(value) if value != 0 && value != i64::MIN => {
                format!("INT64_C({value})")
            }
            _ => {
                let value = self.expression(step);
                let place = self.place(step.span);
                let name = format!("aql_t{}", self.number());
                self.line(&format!(
                    "const int64_t {name} = aql_step({value}, {place});"
                ));
                name
            }
        });
        let name = format!("aql_v{}", variable.0);
        self.line(&format!("int64_t {name} = {from};"));
        self.line(&format!(
            "if ({step} > 0 ? {name} <= {to} : {name} >= {to}) do"
        ));
        self.block(body);
        self.line(&format!("while (aql_next(&{name}, {to}, {step}));"));
    }

    /// Evaluates a value to print or join, and adds the lines that write it.
    fn send(&mut self, target: &str, value: &'a Expr, sends: &mut Vec<String>) {
        match &value.kind {
            // The parts can be written directly, without building a text.
            ExprKind::Join(parts) => {
                for part in parts {
                    self.send(target, part, sends);
                }
            }
            ExprKind::ToText(inner) if !matches!(inner.ty, Type::Nullable(_)) => {
                self.send(target, inner, sends)
            }
            _ => {
                let name = self.expression(value);
                sends.push(format!("aql_send_{}({target}, {name});", suffix(&value.ty)));
            }
        }
    }

    // Expressions

    /// The C name that holds a variable.
    fn variable(&self, variable: Variable) -> String {
        if self.program.variables[variable.0].by_reference {
            format!("(*aql_v{})", variable.0)
        } else {
            format!("aql_v{}", variable.0)
        }
    }

    /// Emits the steps of an expression and returns the name of its result.
    /// The innermost scope releases the result, unless it is taken.
    fn expression(&mut self, expr: &'a Expr) -> String {
        if self.changing.is_empty() || may_share(expr) || changes_variables(expr) {
            return self.steps(expr);
        }
        // The result is ready before anything changes, and it shares nothing
        // with a variable that is not counted. So the lists it reads need no
        // further user, which would make the next change copy them.
        let changing = std::mem::take(&mut self.changing);
        let name = self.steps(expr);
        self.changing = changing;
        name
    }

    fn steps(&mut self, expr: &'a Expr) -> String {
        if let ExprKind::Call {
            function,
            arguments,
        } = &expr.kind
        {
            return self.call(*function, arguments);
        }
        let suffix = suffix(&expr.ty);
        // Set when the temporary holds a use of its own.
        let mut owned = false;
        let value = match &expr.kind {
            ExprKind::Integer(_)
            | ExprKind::Decimal(_)
            | ExprKind::Boolean(_)
            | ExprKind::Character(_) => constant(expr).unwrap_or_default(),
            ExprKind::Text(text) if text.is_empty() => "(aql_text)&aql_empty_text".to_string(),
            ExprKind::Text(text) => {
                self.texts.push(text);
                format!("(aql_text)&aql_s{}", self.texts.len() - 1)
            }
            // Copied now, so a later change does not affect this operand.
            ExprKind::Variable(variable) => {
                let name = self.variable(*variable);
                if expr.ty.is_managed() && self.changing.contains(variable) {
                    owned = true;
                    format!("aql_retain_{suffix}({name})")
                } else {
                    name
                }
            }
            ExprKind::List(items) => {
                // Constants are copied as data. Thousands of separate steps
                // would be slow to compile.
                let constants: Option<Vec<_>> = items.iter().map(constant).collect();
                if let Some(constants) = constants.filter(|constants| constants.len() > 4) {
                    let number = self.number();
                    let name = format!("aql_t{number}");
                    self.line(&format!(
                        "static const {} aql_d{number}[] = {{",
                        c_type(&items[0].ty)
                    ));
                    for constants in constants.chunks(8) {
                        self.line(&format!("{},", constants.join(", ")));
                    }
                    self.line("};");
                    self.line(&format!(
                        "const aql_{suffix} {name} = aql_new_{suffix}({});",
                        items.len()
                    ));
                    self.line(&format!(
                        "memcpy({name}->items, aql_d{number}, sizeof aql_d{number});"
                    ));
                    self.own(&name, &expr.ty);
                    return name;
                }
                // The list is created last, so a failure leaves no half of it.
                let names: Vec<_> = items.iter().map(|item| self.expression(item)).collect();
                let name = format!("aql_t{}", self.number());
                self.line(&format!(
                    "const aql_{suffix} {name} = aql_new_{suffix}({});",
                    items.len()
                ));
                for (index, (item, value)) in items.iter().zip(names).enumerate() {
                    let value = self.take(value, &item.ty);
                    self.line(&format!("{name}->items[{index}] = {value};"));
                }
                self.own(&name, &expr.ty);
                return name;
            }
            ExprKind::Index(list, index) => {
                let ty = self::suffix(&list.ty);
                let at = self.place(index.span);
                // Holding the element is enough, unless the index changes the
                // list before the element is read.
                let holds = !self.changing.is_empty()
                    && !changes_variables(list)
                    && !changes_variables(index);
                let changing = if holds {
                    std::mem::take(&mut self.changing)
                } else {
                    Vec::new()
                };
                let mut value = self.expression(list);
                let index = self.expression(index);
                value = format!("aql_get_{ty}({value}, {index}, {at})");
                if holds {
                    if expr.ty.is_managed() && reads_any(list, &changing) {
                        owned = true;
                        value = format!("aql_retain_{suffix}({value})");
                    }
                    self.changing = changing;
                }
                value
            }
            ExprKind::Widen(value) => format!("(double){}", self.expression(value)),
            ExprKind::Wrap(value) => {
                let name = self.expression(value);
                owned = true;
                format!("{{true, {}}}", self.take(name, &value.ty))
            }
            ExprKind::Unwrap(value) => format!("{}.value", self.expression(value)),
            ExprKind::Absent => "{0}".to_string(),
            ExprKind::IsAbsent(value) => format!("!{}.present", self.expression(value)),
            ExprKind::Choose(value) => {
                let name = self.expression(value);
                owned = true;
                let name = self.take(name, &value.ty);
                format!("aql_choose_{}({name})", self::suffix(&value.ty))
            }
            ExprKind::Not(value) => format!("!{}", self.expression(value)),
            ExprKind::Negate(value) => {
                let operand = self.expression(value);
                if expr.ty == Type::Integer {
                    let place = self.place(expr.span);
                    format!("aql_negate({operand}, {place})")
                } else {
                    format!("-{operand}")
                }
            }
            ExprKind::Arithmetic(operator, at, left, right) => {
                let left = self.expression(left);
                let right = self.expression(right);
                let place = self.place(*at);
                let name = match operator {
                    Arithmetic::Add => "add",
                    Arithmetic::Subtract => "subtract",
                    Arithmetic::Multiply => "multiply",
                    Arithmetic::Divide => "divide",
                    Arithmetic::Remainder => "remainder",
                };
                let decimal = expr.ty == Type::Decimal && *operator != Arithmetic::Divide;
                let suffix = if decimal { "_decimal" } else { "" };
                format!("aql_{name}{suffix}({left}, {right}, {place})")
            }
            ExprKind::Compare(operator, left, right) => {
                let ty = &left.ty;
                let left = self.expression(left);
                let right = self.expression(right);
                if *ty == Type::Text {
                    let not = if *operator == Comparison::Equal {
                        ""
                    } else {
                        "!"
                    };
                    format!("{not}aql_same_text({left}, {right})")
                } else {
                    let symbol = match operator {
                        Comparison::Equal => "==",
                        Comparison::NotEqual => "!=",
                        Comparison::Less => "<",
                        Comparison::LessEqual => "<=",
                        Comparison::Greater => ">",
                        Comparison::GreaterEqual => ">=",
                    };
                    format!("{left} {symbol} {right}")
                }
            }
            ExprKind::And(left, right) => return self.short_circuit(left, right, ""),
            ExprKind::Or(left, right) => return self.short_circuit(left, right, "!"),
            ExprKind::Join(_) => return self.build_text(expr),
            ExprKind::ToText(value) if matches!(value.ty, Type::Nullable(_)) => {
                return self.maybe_text(value)
            }
            ExprKind::ToText(_) => return self.build_text(expr),
            ExprKind::Length(value) if matches!(value.ty, Type::List(_)) => {
                format!("(int64_t){}->length", self.expression(value))
            }
            ExprKind::Length(value) => format!("aql_text_length({})", self.expression(value)),
            ExprKind::Convert(value) => {
                let name = self.expression(value);
                let call = match value.ty {
                    Type::Decimal => format!("aql_decimal_to_{suffix}({name}"),
                    Type::Choice => format!("aql_choice_to_{suffix}({name}"),
                    _ => format!("aql_parse_{suffix}({name}"),
                };
                return self.fallible(expr, &call);
            }
            ExprKind::Input(prompt) => {
                let prompt = match prompt {
                    Some(prompt) => self.expression(prompt),
                    None => "NULL".to_string(),
                };
                return self.fallible(expr, &format!("aql_read_{suffix}({prompt}"));
            }
            ExprKind::Handle { value, fallback } => {
                return self.handle(value, Some(fallback), &expr.ty)
            }
            ExprKind::AbsentOnFailure(value) => return self.handle(value, None, &expr.ty),
            ExprKind::Call { .. } => unreachable!("handled above"),
            ExprKind::Error => unreachable!("a program with errors is never emitted"),
        };
        let name = format!("aql_t{}", self.number());
        self.line(&format!("const {} {name} = {value};", c_type(&expr.ty)));
        if owned {
            self.own(&name, &expr.ty);
        }
        name
    }

    /// Emits a call. A function without a result gives an empty name.
    fn call(&mut self, function: usize, arguments: &'a [Argument]) -> String {
        let mut names = vec![String::new(); arguments.len()];
        for argument in arguments {
            names[argument.parameter] = match &argument.value {
                ArgumentValue::Value(value) => self.expression(value),
                ArgumentValue::Reference(variable) => {
                    let by_reference = self.program.variables[variable.0].by_reference;
                    let address = if by_reference { "" } else { "&" };
                    format!("{address}aql_v{}", variable.0)
                }
            };
        }
        let call = format!("aql_f{function}({})", names.join(", "));
        let Some(ty) = &self.program.functions[function].result else {
            self.line(&format!("{call};"));
            return String::new();
        };
        let name = format!("aql_t{}", self.number());
        self.line(&format!("const {} {name} = {call};", c_type(ty)));
        self.line(&format!("(void){name};"));
        self.own(&name, ty);
        name
    }

    fn short_circuit(&mut self, left: &'a Expr, right: &'a Expr, not: &str) -> String {
        let left = self.expression(left);
        let name = format!("aql_t{}", self.number());
        self.line(&format!("bool {name} = {left};"));
        self.line(&format!("if ({not}{name})"));
        self.open();
        let right = self.expression(right);
        self.line(&format!("{name} = {right};"));
        self.close();
        name
    }

    fn build_text(&mut self, expr: &'a Expr) -> String {
        let builder = format!("aql_t{}", self.number());
        let mut sends = Vec::new();
        self.send(&format!("&{builder}"), expr, &mut sends);
        self.line(&format!("aql_builder {builder} = {{0}};"));
        for send in sends {
            self.line(&send);
        }
        let name = format!("aql_t{}", self.number());
        self.line(&format!(
            "const aql_text {name} = aql_built_text(&{builder});"
        ));
        self.own(&name, &Type::Text);
        name
    }

    /// The text of a value that may be absent, absent when the value is.
    fn maybe_text(&mut self, value: &'a Expr) -> String {
        let ty = value.ty.present();
        let value = self.expression(value);
        let name = format!("aql_t{}", self.number());
        self.line(&format!("aql_maybe_text {name} = {{0}};"));
        self.line(&format!("if ({value}.present)"));
        self.open();
        self.line("aql_builder aql_new = {0};");
        self.line(&format!(
            "aql_send_{}(&aql_new, {value}.value);",
            suffix(ty)
        ));
        self.line(&format!("{name}.present = true;"));
        self.line(&format!("{name}.value = aql_built_text(&aql_new);"));
        self.close();
        self.own(&name, &Type::Text.nullable());
        name
    }

    /// Emits a call that can fail. `call` lacks its last argument.
    fn fallible(&mut self, expr: &Expr, call: &str) -> String {
        let number = self.number();
        let name = format!("aql_t{number}");
        let failure = format!("aql_e{number}");
        self.line(&format!("{} {name} = {{0}};", c_type(&expr.ty)));
        self.line(&format!("const int {failure} = {call}, &{name});"));
        self.line(&format!("if ({failure} != AQL_OK)"));
        self.line("{");
        self.depth += 1;
        if let Some(handler) = self.handlers.last_mut() {
            handler.used = true;
            let (label, scope) = (handler.label.clone(), handler.scope);
            self.release_from(scope);
            self.line(&format!("goto {label};"));
        } else {
            let place = self.place(expr.span);
            self.line(&format!("aql_unhandled({failure}, {place});"));
        }
        self.depth -= 1;
        self.line("}");
        self.own(&name, &expr.ty);
        name
    }

    /// Emits a value and what replaces it when it fails or is absent. Without
    /// a fallback, a failure gives absence.
    fn handle(&mut self, value: &'a Expr, fallback: Option<&'a Expr>, ty: &Type) -> String {
        let number = self.number();
        let name = format!("aql_t{number}");
        let done = format!("aql_d{number}");
        let label = format!("aql_l{number}");
        self.line(&format!("{} {name} = {{0}};", c_type(ty)));
        if fallback.is_some() {
            self.line(&format!("bool {done} = false;"));
        }

        self.handlers.push(Handler {
            label: label.clone(),
            scope: self.scopes.len(),
            used: false,
        });
        self.open();
        let result = self.expression(value);
        let was_nullable = matches!(value.ty, Type::Nullable(_));
        let is_nullable = matches!(ty, Type::Nullable(_));
        let result = self.take(result, &value.ty);
        let result = if was_nullable && value.ty.is_managed() {
            // Named, because it is used more than once below.
            self.line(&format!("const {} aql_got = {result};", c_type(&value.ty)));
            "aql_got".to_string()
        } else {
            result
        };
        match (was_nullable, is_nullable) {
            (true, false) => {
                self.line(&format!("if ({result}.present)"));
                self.line("{");
                self.line(&format!("    {name} = {result}.value;"));
                self.line(&format!("    {done} = true;"));
                self.line("}");
            }
            (false, true) => {
                self.line(&format!("{name}.value = {result};"));
                self.line(&format!("{name}.present = true;"));
                if fallback.is_some() {
                    self.line(&format!("{done} = true;"));
                }
            }
            _ => {
                self.line(&format!("{name} = {result};"));
                if fallback.is_some() {
                    let present = if was_nullable {
                        format!("{name}.present")
                    } else {
                        "true".to_string()
                    };
                    self.line(&format!("{done} = {present};"));
                }
            }
        }
        self.close();
        if self.handlers.pop().is_some_and(|handler| handler.used) {
            self.line(&format!("{label}:;"));
        }

        if let Some(fallback) = fallback {
            self.line(&format!("if (!{done})"));
            self.open();
            let result = self.expression(fallback);
            let result = self.take(result, ty);
            self.line(&format!("{name} = {result};"));
            self.close();
        }
        self.own(&name, ty);
        name
    }
}

fn c_type(ty: &Type) -> String {
    match ty {
        Type::Integer => "int64_t".to_string(),
        Type::Decimal => "double".to_string(),
        Type::Boolean => "bool".to_string(),
        other => format!("aql_{}", suffix(other)),
    }
}

/// The end of the names of the runtime functions for a type.
/// A number, character or Boolean that is known when the program is built.
fn constant(expr: &Expr) -> Option<String> {
    Some(match &expr.kind {
        ExprKind::Integer(i64::MIN) => "INT64_MIN".to_string(),
        ExprKind::Integer(value) => format!("INT64_C({value})"),
        // The debug form always has a point or an exponent.
        ExprKind::Decimal(value) => format!("{value:?}"),
        ExprKind::Boolean(value) => value.to_string(),
        ExprKind::Character(value) => format!("UINT32_C({})", *value as u32),
        ExprKind::Widen(value) => format!("(double){}", constant(value)?),
        _ => return None,
    })
}

/// True when the result can be a text or list that a variable also holds,
/// without being counted as a user of it.
fn may_share(expr: &Expr) -> bool {
    expr.ty.is_managed()
        && matches!(
            expr.kind,
            ExprKind::Variable(_)
                | ExprKind::Unwrap(_)
                | ExprKind::Index(..)
                | ExprKind::Handle { .. }
                | ExprKind::AbsentOnFailure(_)
        )
}

fn changes_variables(expr: &Expr) -> bool {
    let mut changed = Vec::new();
    expr.changed_variables(&mut changed);
    !changed.is_empty()
}

/// True when the list comes from one of the variables. Any other list belongs
/// to the statement itself.
fn reads_any(list: &Expr, variables: &[Variable]) -> bool {
    match &list.kind {
        ExprKind::Variable(variable) => variables.contains(variable),
        ExprKind::Unwrap(value) | ExprKind::Index(value, _) => reads_any(value, variables),
        _ => true,
    }
}

fn suffix(ty: &Type) -> String {
    match ty {
        Type::Integer => "integer",
        Type::Decimal => "decimal",
        Type::Boolean => "boolean",
        Type::Character => "character",
        Type::Text => "text",
        Type::Choice => "choice",
        Type::Nullable(inner) => return format!("maybe_{}", suffix(inner)),
        Type::List(element) => return format!("list_{}", suffix(element)),
        Type::Nothing | Type::Undecided | Type::Unknown => {
            unreachable!("a program with errors is never emitted")
        }
    }
    .to_string()
}

/// Text is emitted as numbers, so the C source is plain ASCII and no text can
/// be misread as a C escape, trigraph or end of literal.
fn byte_array(out: &mut String, name: &str, text: &str) {
    let _ = write!(out, "static const unsigned char {name}[] = {{");
    for (index, byte) in text.bytes().enumerate() {
        out.push_str(if index % 16 == 0 { "\n    " } else { " " });
        let _ = write!(out, "{byte},");
    }
    out.push_str("\n};\n\n");
}
