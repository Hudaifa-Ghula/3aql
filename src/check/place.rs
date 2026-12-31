//! What is known at one place of a program that may be unfinished, for editors.
//!
//! The whole program is checked as usual. On the way the checker keeps the names
//! it sees at the place, so an editor never offers what the check would refuse.

use std::collections::{HashMap, HashSet};

use super::classes::Property;
use super::functions::Kind;
use super::{names, Checker, Declared, Role};
use crate::ast;
use crate::ir::{Type, Variable};
use crate::parser::STORED;
use crate::source::Span;

/// A name between dots, with the number of indexes after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub name: String,
    pub indexes: usize,
}

/// A variable or property, with its type as it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub constant: bool,
    pub ty: String,
}

/// What a name means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Meaning {
    Variable(Found),
    /// A property, with the name of its class.
    Property(Found, String),
    /// `القيمة` in an accessor: the value of this property.
    Stored(Found, String),
}

pub(super) struct Watch<'a> {
    offset: usize,
    /// Where the innermost block around the place begins.
    block: usize,
    /// The blocks that ended before the place, without those inside them.
    ended: Vec<Span>,
    seen: Option<Seen<'a>>,
    /// The value that begins at the place was reached.
    exact: bool,
    /// Every variable, by the place of its name.
    declared: HashMap<usize, (Variable, Role)>,
}

struct Seen<'a> {
    scopes: Vec<HashMap<&'a str, Declared>>,
    present: HashSet<Variable>,
    function: Option<usize>,
}

impl<'a> Checker<'a> {
    pub(super) fn watch_statement(&mut self, span: Span) {
        // The last statement that begins before the place, in the same block.
        let wanted = |watch: &Watch| {
            let next = watch.ended.partition_point(|ended| ended.end <= span.start);
            let in_ended = (watch.ended.get(next)).is_some_and(|ended| ended.start <= span.start);
            !watch.exact && watch.block <= span.start && span.start <= watch.offset && !in_ended
        };
        if self.watched.as_ref().is_some_and(wanted) {
            self.remember(false);
        }
    }

    pub(super) fn watch_value(&mut self, span: Span) {
        if matches!(&self.watched, Some(watch) if watch.offset == span.start) {
            self.remember(true);
        }
    }

    pub(super) fn watch_name(&mut self, span: Span, variable: Variable, role: Role) {
        if let Some(watch) = &mut self.watched {
            watch.declared.insert(span.start, (variable, role));
        }
    }

    fn remember(&mut self, exact: bool) {
        let seen = Seen {
            scopes: self.scopes.clone(),
            present: self.present.clone(),
            function: self.function,
        };
        if let Some(watch) = &mut self.watched {
            watch.seen = Some(seen);
            watch.exact = exact;
        }
    }
}

/// A checked program, as it looks from one place in it.
pub struct Place<'a> {
    checker: Checker<'a>,
    declared: HashMap<usize, (Variable, Role)>,
}

impl<'a> Place<'a> {
    pub fn new(program: &'a ast::Program, offset: usize) -> Self {
        let blocks = || program.blocks.iter().map(|block| block.span);
        let block = blocks()
            .filter(|block| block.start <= offset && offset < block.end)
            .map(|block| block.start)
            .max();
        let mut ended: Vec<Span> = blocks().filter(|block| block.end <= offset).collect();
        ended.sort_by_key(|block| (block.start, std::cmp::Reverse(block.end)));
        let mut last = 0;
        ended.retain(|block| {
            let outermost = block.start >= last;
            last = last.max(block.end);
            outermost
        });
        let mut checker = Checker {
            budget: names::COMPARISONS,
            watched: Some(Watch {
                offset,
                block: block.unwrap_or(0),
                ended,
                seen: None,
                exact: false,
                declared: HashMap::new(),
            }),
            ..Checker::default()
        };
        checker.functions(&program.statements);
        checker.enter_function(None);
        checker.statements(&program.statements);
        let watch = checker.watched.take();
        checker.enter_function(None);
        let mut declared = HashMap::new();
        if let Some(watch) = watch {
            declared = watch.declared;
            if let Some(seen) = watch.seen {
                checker.scopes = seen.scopes;
                checker.present = seen.present;
                checker.function = seen.function;
            }
        }
        checker.diagnostics.clear();
        Place { checker, declared }
    }

    /// The variables that can end a path, nearest first: every property on
    /// `path`, which is as written, exists in them and can be used here.
    /// `indexes` is the number of indexes after the variable. When the path is
    /// `assigned` to, only what can change is given.
    pub fn owners(&self, path: &[Step], indexes: usize, assigned: bool) -> Vec<Found> {
        let mut seen = HashSet::new();
        let mut owners = Vec::new();
        for scope in self.checker.scopes.iter().rev() {
            let mut names: Vec<_> = scope.iter().collect();
            names.sort_by_key(|(_, declared)| std::cmp::Reverse(declared.span.start));
            for (name, declared) in names {
                // An inner name hides an outer one, whatever its type is.
                if !seen.insert(*name) {
                    continue;
                }
                if assigned && declared.role != Role::Variable {
                    continue;
                }
                let ty = self.known_type(declared.variable);
                if self.leads(&ty, indexes, path, assigned) {
                    owners.push(self.variable(name, *declared));
                }
            }
        }
        owners
    }

    /// The properties of `owner` that can stand between it and `path`.
    pub fn between(
        &mut self,
        path: &[Step],
        indexes: usize,
        owner: &ast::Expr,
        assigned: bool,
    ) -> Vec<Found> {
        let Ok(ty) = self.type_of(owner) else {
            return Vec::new();
        };
        let found = self.properties(&ty).into_iter().filter(|found| {
            let mut whole = path.to_vec();
            whole.push(Step {
                name: found.name.clone(),
                indexes,
            });
            self.leads(&ty, 0, &whole, assigned)
        });
        found.collect()
    }

    /// True if every property on a path before a value of type `ty` exists and
    /// can be used, or changed, here.
    fn leads(&self, ty: &Type, indexes: usize, path: &[Step], assigned: bool) -> bool {
        let Some(mut ty) = element(ty, indexes) else {
            return false;
        };
        for (left, step) in path.iter().enumerate().rev() {
            let Some(property) = self.accessible(&ty, &step.name) else {
                return false;
            };
            let last = left == 0 && step.indexes == 0;
            if assigned && !property.can_change(last) {
                return false;
            }
            match element(&property.ty, step.indexes) {
                Some(next) => ty = next,
                None => return false,
            }
        }
        true
    }

    /// The properties of the object that a value gives here, or the reason why
    /// there are none.
    pub fn members(&mut self, value: &ast::Expr) -> Result<Vec<Found>, String> {
        match self.type_of(value) {
            Ok(ty @ Type::Class(..)) => {
                let found = self.properties(&ty);
                if found.is_empty() {
                    return Err("كل خصائص هذا الكائن خاصة بصنفه، فلا تُستعمل هنا.".into());
                }
                Ok(found)
            }
            Ok(Type::Nullable(inner)) if matches!(*inner, Type::Class(..)) => {
                Err("قد يكون هذا الكائن غائبًا. افحصه أولًا، مثل: اذا س != لاشيء".into())
            }
            Ok(other) => Err(format!("هذا من النوع «{}» وليس كائنًا.", other.name())),
            Err(message) => Err(message),
        }
    }

    /// The properties of an object that can be used here.
    fn properties(&self, object: &Type) -> Vec<Found> {
        let Type::Class(class, _) = object else {
            return Vec::new();
        };
        let inside = self.checker.is_inside(*class);
        let properties = self.checker.classes[*class].properties.iter();
        properties
            .filter(|property| property.ty != Type::Unknown && (inside || !property.syntax.private))
            .map(property)
            .collect()
    }

    /// What `name` means, where `value` is the path that begins with it.
    pub fn meaning(&mut self, name: &ast::Name, value: Option<&ast::Expr>) -> Option<Meaning> {
        if let Some((variable, role)) = self.declared.get(&name.span.start) {
            let ty = &self.checker.program.variables[variable.0].ty;
            return (*ty != Type::Unknown).then(|| {
                Meaning::Variable(Found {
                    name: name.text.clone(),
                    constant: *role != Role::Variable,
                    ty: ty.name(),
                })
            });
        }
        let mut value = value?;
        while let ast::ExprKind::Index { list, .. } = &value.kind {
            value = list;
        }
        if let ast::ExprKind::Property { object, .. } = &value.kind {
            let Ok(Type::Class(class, title)) = self.type_of(object) else {
                return None;
            };
            let mut properties = self.checker.classes[class].properties.iter();
            let found = properties.find(|property| property.syntax.name.text == name.text)?;
            return Some(Meaning::Property(property(found), title.to_string()));
        }
        if !matches!(value.kind, ast::ExprKind::Name(_)) {
            return None;
        }
        let declared = self.checker.find(&name.text)?;
        if name.text == STORED && self.checker.scopes[0].contains_key(STORED) {
            if let Some(function) = self.checker.function {
                let signature = &self.checker.signatures[function];
                if let Kind::Getter(class) | Kind::Setter(class) = signature.kind {
                    let class = &self.checker.classes[class];
                    let mut properties = class.properties.iter();
                    let owner = signature.name.span;
                    let found = properties.find(|found| found.syntax.name.span == owner)?;
                    return Some(Meaning::Stored(property(found), class.name.text.clone()));
                }
            }
        }
        let found = self.variable(&name.text, declared);
        (self.known_type(declared.variable) != Type::Unknown).then_some(Meaning::Variable(found))
    }

    fn type_of(&mut self, value: &ast::Expr) -> Result<Type, String> {
        self.checker.diagnostics.clear();
        let ty = self.checker.expression(value).ty;
        match self.checker.diagnostics.first() {
            Some(problem) => Err(problem.message.clone()),
            None => Ok(ty),
        }
    }

    /// The type of a variable, without `؟` where it is known to be present.
    fn known_type(&self, variable: Variable) -> Type {
        let ty = &self.checker.program.variables[variable.0].ty;
        if self.checker.present.contains(&variable) {
            ty.present().clone()
        } else {
            ty.clone()
        }
    }

    fn variable(&self, name: &str, declared: Declared) -> Found {
        Found {
            name: name.to_string(),
            constant: declared.role != Role::Variable,
            ty: self.known_type(declared.variable).name(),
        }
    }

    /// A property that can be used here.
    fn accessible(&self, object: &Type, name: &str) -> Option<&Property<'a>> {
        let Type::Class(class, _) = object else {
            return None;
        };
        let mut properties = self.checker.classes[*class].properties.iter();
        let property = properties.find(|property| property.syntax.name.text == name)?;
        let hidden = property.syntax.private && !self.checker.is_inside(*class);
        (!hidden && property.ty != Type::Unknown).then_some(property)
    }
}

fn property(property: &Property) -> Found {
    Found {
        name: property.syntax.name.text.clone(),
        constant: property.syntax.constant,
        ty: property.ty.name(),
    }
}

/// The type after some indexes.
fn element(ty: &Type, indexes: usize) -> Option<Type> {
    let mut ty = ty;
    for _ in 0..indexes {
        let Type::List(element) = ty else {
            return None;
        };
        ty = element;
    }
    (*ty != Type::Unknown).then(|| ty.clone())
}
