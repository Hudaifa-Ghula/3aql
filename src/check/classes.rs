//! Classes, their properties and who may use them.

use std::collections::HashMap;

use super::functions::{unknown, Kind, MAX_PARAMETERS};
use super::{closest, suggest, Checker};
use crate::ast::{self, StatementKind as Syntax};
use crate::diagnostics::{excerpt, Diagnostic};
use crate::ir::{self, Argument, ArgumentValue, Expr, ExprKind, Type};
use crate::source::Span;

/// Most values in one object, counting those of the objects inside it. An
/// object is copied as a whole, so this keeps copies and the stack small.
const MAX_VALUES: usize = 256;
/// Most classes inside each other.
const MAX_DEPTH: usize = 64;

pub struct Class<'a> {
    pub(super) name: &'a ast::Name,
    pub(super) properties: Vec<Property<'a>>,
    /// True once it is in `Program::types`.
    pub(super) used: bool,
}

pub struct Property<'a> {
    pub(super) syntax: &'a ast::Property,
    pub(super) ty: Type,
    /// Indexes of functions.
    pub(super) getter: Option<usize>,
    pub(super) setter: Option<usize>,
}

impl Property<'_> {
    /// Whether an existing object can change it, or what is inside it when it
    /// is not `last` on the path.
    pub(super) fn can_change(&self, last: bool) -> bool {
        let accessors = self.getter.is_some() || self.setter.is_some();
        !self.syntax.constant && (last || !accessors)
    }
}

/// A property of a class, by index.
#[derive(Clone, Copy)]
pub struct Found {
    pub(super) class: usize,
    pub(super) index: usize,
}

/// How far the size of a class is known.
#[derive(Clone, Copy)]
enum Size {
    Unknown,
    /// The classes inside it are being measured.
    Open,
    Values(usize),
}

impl<'a> Checker<'a> {
    /// Finds the classes of the file and the types of their properties.
    pub(super) fn class_types(&mut self, statements: &'a [ast::Statement]) {
        let classes = statements
            .iter()
            .filter_map(|statement| match &statement.kind {
                Syntax::Class { name, properties } => Some((name, properties)),
                _ => None,
            });
        let classes: Vec<_> = classes.collect();
        for (index, (name, _)) in classes.iter().enumerate() {
            self.class_names.entry(&name.text).or_insert(index);
        }
        for (name, properties) in &classes {
            if properties.is_empty() {
                let message = format!("ليس في الصنف «{}» أي خاصية.", excerpt(&name.text));
                self.report(
                    Diagnostic::error("E6004", name.span, message)
                        .with_hint("اكتب خاصية واحدة على الأقل، مثل: اسم: نص"),
                );
            }
            if let Some(extra) = properties.get(MAX_PARAMETERS) {
                let message = format!("للصنف {MAX_PARAMETERS} خاصية على الأكثر.");
                self.report(Diagnostic::error("E6003", extra.name.span, message));
            }
            let mut names: HashMap<&str, Span> = HashMap::new();
            let mut checked = Vec::new();
            for property in properties.iter() {
                let name = &property.name;
                if let Some(first) = names.get(name.text.as_str()) {
                    let message = format!("الخاصية «{}» معرّفة من قبل.", excerpt(&name.text));
                    self.report(
                        Diagnostic::error("E2002", name.span, message)
                            .with_related(*first, "التعريف الأول"),
                    );
                }
                names.entry(&name.text).or_insert(name.span);
                checked.push(Property {
                    syntax: property,
                    ty: self.resolve_type(&property.annotation),
                    getter: None,
                    setter: None,
                });
            }
            self.classes.push(Class {
                name,
                properties: checked,
                used: false,
            });
        }
        let mut sizes = vec![Size::Unknown; self.classes.len()];
        for class in 0..self.classes.len() {
            self.measure(class, 1, &mut sizes);
        }
        self.classes_known = true;
        for class in 0..self.classes.len() {
            let ty = self.class_type(class);
            self.use_type(&ty);
        }
    }

    /// Counts the values in an object of a class. A property that makes a
    /// class contain itself, or grow too large, loses its type.
    fn measure(&mut self, class: usize, depth: usize, sizes: &mut [Size]) -> usize {
        if let Size::Values(size) = sizes[class] {
            return size;
        }
        sizes[class] = Size::Open;
        let mut size = 0;
        for index in 0..self.classes[class].properties.len() {
            let property = &self.classes[class].properties[index];
            let span = property.syntax.annotation.span;
            let mut ty = &property.ty;
            let mut listed = false;
            let inner = loop {
                ty = match ty {
                    Type::Nullable(inner) => inner,
                    Type::List(element) => {
                        listed = true;
                        element
                    }
                    Type::Class(inner, _) => break Some(*inner),
                    _ => break None,
                };
            };
            let mut problem = None;
            let mut added = 1;
            if let Some(inner) = inner {
                if matches!(sizes[inner], Size::Open) {
                    let name = excerpt(&self.classes[inner].name.text);
                    problem = Some(
                        Diagnostic::error(
                            "E6003",
                            span,
                            format!("هذه الخاصية تجعل الصنف «{name}» يحتوي نفسه، فلا نهاية لحجمه."),
                        )
                        .with_hint("احفظ في الخاصية قيمة تدل على الكائن الآخر، مثل رقمه."),
                    );
                } else if depth < MAX_DEPTH {
                    let values = self.measure(inner, depth + 1, sizes);
                    // A list holds its elements outside the object.
                    added = if listed { 1 } else { values };
                } else {
                    added = MAX_VALUES + 1;
                }
            }
            if problem.is_none() && size + added > MAX_VALUES {
                let message = format!(
                    "الصنف «{}» كبير جدًا. في الكائن {MAX_VALUES} قيمة على الأكثر، مع الكائنات التي بداخله.",
                    excerpt(&self.classes[class].name.text)
                );
                problem = Some(
                    Diagnostic::error("E6003", span, message)
                        .with_hint("قسّمه، أو ضع القيم المتشابهة في قائمة."),
                );
            }
            match problem {
                Some(problem) => {
                    self.report(problem);
                    self.classes[class].properties[index].ty = Type::Unknown;
                }
                None => size += added,
            }
        }
        sizes[class] = Size::Values(size);
        size
    }

    pub(super) fn class_type(&self, class: usize) -> Type {
        // A repeated class was reported. Its name means the first one.
        let name = self
            .classes
            .get(class)
            .map(|class| class.name.text.as_str());
        let name = name.or_else(|| {
            let mut names = self.class_names.iter();
            names
                .find(|(_, index)| **index == class)
                .map(|(name, _)| *name)
        });
        Type::Class(class, name.unwrap_or_default().into())
    }

    /// Keeps what the later stages need, once the accessors have numbers.
    pub(super) fn note_class(&mut self, class: usize, properties: &[ast::Property]) {
        let checked = self.classes[class].properties.iter();
        self.program.classes.push(ir::Class {
            properties: (checked.zip(properties))
                .map(|(property, syntax)| ir::Property {
                    name: syntax.name.text.clone(),
                    ty: property.ty.clone(),
                    setter: property.setter,
                })
                .collect(),
        });
    }

    /// `اسم.مقرر.الطالب` written as `الطالب.مقرر.اسم`, the order of other
    /// languages.
    pub(super) fn reversed(&self, path: &ast::Expr) -> Option<Diagnostic> {
        // The names as they are written, each with its indexes.
        let mut names: Vec<(&str, Vec<&ast::Expr>)> = Vec::new();
        let mut next = path;
        loop {
            let mut indexes = Vec::new();
            while let ast::ExprKind::Index { list, index } = &next.kind {
                indexes.insert(0, &**index);
                next = list;
            }
            match &next.kind {
                ast::ExprKind::Property { name, object } => {
                    names.push((&name.text, indexes));
                    next = object;
                }
                ast::ExprKind::Name(name) => {
                    names.push((name, indexes));
                    break;
                }
                _ => return None,
            }
        }
        let [(owner, _), .., (last, _)] = names[..] else {
            return None;
        };
        if self.find(last).is_some() {
            return None;
        }
        let mut ty = &self.program.variables[self.find(owner)?.variable.0].ty;
        for (position, (name, indexes)) in names.iter().enumerate() {
            if position > 0 {
                let Type::Class(class, _) = ty.present() else {
                    return None;
                };
                let mut properties = self.classes[*class].properties.iter();
                ty = &properties
                    .find(|property| property.syntax.name.text == *name)?
                    .ty;
            }
            for _ in indexes {
                let Type::List(element) = ty.present() else {
                    return None;
                };
                ty = element;
            }
        }
        let shown = names.iter().rev().map(|(name, indexes)| {
            let indexes = indexes.iter().map(|index| match &index.kind {
                ast::ExprKind::Integer(digits) => format!("[{digits}]"),
                _ => "[...]".to_string(),
            });
            excerpt(name) + &indexes.collect::<String>()
        });
        let shown = shown.collect::<Vec<_>>().join(".");
        let error = Diagnostic::error("E6001", path.span, "تُكتب الخاصية أولًا ثم صاحبها.")
            .with_hint(format!("اكتب: {shown}"));
        // An index is not repeated as it was written.
        if names.iter().any(|(_, indexes)| !indexes.is_empty()) {
            return Some(error);
        }
        let names: Vec<&str> = names.iter().rev().map(|(name, _)| *name).collect();
        Some(error.with_replacement(path.span, names.join(".")))
    }

    /// Finds a property that can be used here, and reports why it cannot.
    pub(super) fn find_property(&mut self, name: &ast::Name, object: &Expr) -> Option<Found> {
        let object = self.present_value(object.clone());
        let class = match &object.ty {
            Type::Class(class, _) => *class,
            Type::Unknown => return None,
            other => {
                self.report(Diagnostic::error(
                    "E6001",
                    name.span,
                    format!(
                        "لا توجد خاصية «{}» هنا، لأن ما بعدها من النوع «{}» وليس كائنًا.",
                        excerpt(&name.text),
                        other.name()
                    ),
                ));
                return None;
            }
        };
        let properties = &self.classes[class].properties;
        let found = (properties.iter()).position(|property| property.syntax.name.text == name.text);
        let Some(index) = found else {
            let error = Diagnostic::error(
                "E6001",
                name.span,
                format!(
                    "ليس في الصنف «{}» خاصية اسمها «{}».",
                    excerpt(&self.classes[class].name.text),
                    excerpt(&name.text)
                ),
            );
            let known = properties
                .iter()
                .map(|property| property.syntax.name.text.as_str());
            let error = match closest(&name.text, known, &mut self.budget) {
                Some(similar) => suggest(error, name.span, similar),
                None => error.with_related(self.classes[class].name.span, "تعريف الصنف"),
            };
            self.report(error);
            return None;
        };
        let inside = self.is_inside(class);
        let property = properties[index].syntax;
        if property.private && !inside {
            let message = format!(
                "الخاصية «{}» خاصة بالصنف «{}»، فلا تُستخدم خارجه.",
                excerpt(&name.text),
                excerpt(&self.classes[class].name.text)
            );
            self.report(
                Diagnostic::error("E6002", name.span, message)
                    .with_related(property.name.span, "تعريف الخاصية"),
            );
            return None;
        }
        Some(Found { class, index })
    }

    /// True in the accessors of a class, where its private properties are used.
    pub(super) fn is_inside(&self, class: usize) -> bool {
        self.function.is_some_and(|function| {
            matches!(self.signatures[function].kind, Kind::Getter(own) | Kind::Setter(own) if own == class)
        })
    }

    /// Reads a property, through its `قراءة` when it has one.
    pub(super) fn property_value(&mut self, object: Expr, found: Found, span: Span) -> Expr {
        let property = &self.classes[found.class].properties[found.index];
        if property.ty == Type::Unknown {
            return unknown(span);
        }
        let ty = property.ty.clone();
        let stored = Expr {
            kind: ExprKind::Property(Box::new(object), found.index),
            ty: ty.clone(),
            span,
        };
        let Some(getter) = property.getter else {
            return stored;
        };
        Expr {
            kind: ExprKind::Call {
                function: getter,
                arguments: vec![Argument {
                    parameter: 0,
                    value: ArgumentValue::Value(stored),
                }],
            },
            ty,
            span,
        }
    }

    /// `last` is false for a property on the way to what changes.
    pub(super) fn can_change_property(
        &mut self,
        found: Found,
        name: &ast::Name,
        last: bool,
    ) -> bool {
        let property = &self.classes[found.class].properties[found.index];
        if property.can_change(last) {
            return true;
        }
        let defined = property.syntax.name.span;
        let shown = excerpt(&name.text);
        let error = if property.syntax.constant {
            Diagnostic::error(
                "E2003",
                name.span,
                format!("لا يمكن تغيير الخاصية «{shown}» لأنها ثابتة."),
            )
            .with_hint("تأخذ الخاصية الثابتة قيمتها عند إنشاء الكائن فقط.")
        } else {
            Diagnostic::error(
                "E6006",
                name.span,
                format!(
                    "للخاصية «{shown}» «قراءة» أو «تعديل» خاصة بها، فلا يتغير ما بداخلها مباشرة."
                ),
            )
            .with_hint("انسخها إلى متغير، ثم غيّر المتغير، ثم ضعه في الخاصية.")
        };
        self.report(error.with_related(defined, "تعريف الخاصية"));
        false
    }

    /// Reports an object where only text can be shown.
    pub(super) fn printable(&mut self, value: Expr) -> Expr {
        let mut ty = &value.ty;
        while let Type::List(inner) | Type::Nullable(inner) = ty {
            ty = inner;
        }
        let Type::Class(_, name) = ty else {
            return value;
        };
        let message = format!("لا يُعرض كائن من الصنف «{}» مباشرة.", excerpt(name));
        self.report(
            Diagnostic::error("E1001", value.span, message)
                .with_hint("اعرض خصائصه واحدة واحدة، مثل: اطبع(اسم.الطالب)"),
        );
        unknown(value.span)
    }
}
