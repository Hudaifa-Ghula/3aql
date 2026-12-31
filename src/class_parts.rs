//! Writes out the parts of a class that exist without being written: `قراءة`,
//! `تعديل`, and a line that makes an object. It only adds text, and the same
//! text always gives the same result.

use crate::ast::{Accessor, Program, Property, Statement, StatementKind, Type};
use crate::lexer::Keyword;
use crate::parser::STORED;
use crate::source::Span;
use crate::Parsed;

/// Most values written for one new object.
const MAX_VALUES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Getter,
    Setter,
    Object,
}

/// Something that can be added to a class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub kind: Kind,
    /// The property, or the variable for the new object.
    pub name: String,
    /// Its property is in the selection.
    pub selected: bool,
    property: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts {
    pub class: String,
    /// What is not written yet, in the order of the properties.
    pub missing: Vec<Part>,
}

/// Text to insert at an offset.
pub type Insertion = (usize, String);

struct Class<'a> {
    name: &'a str,
    properties: &'a [Property],
    statement: &'a Statement,
}

/// What can be added to the class at the selection. An error says why nothing
/// can.
pub fn missing(text: &str, parsed: &Parsed, selected: Span) -> Result<Parts, String> {
    let class = class_at(parsed, selected)?;
    let mut parts = Vec::new();
    for (index, property) in class.properties.iter().enumerate() {
        let end = [&property.getter, &property.setter]
            .into_iter()
            .flatten()
            .filter_map(|accessor| accessor.body.last())
            .map(|last| last.span.end)
            .fold(property.annotation.span.end, usize::max);
        let start = line_start(text, property.name.span.start);
        let mut add = |kind| {
            parts.push(Part {
                kind,
                name: property.name.text.clone(),
                selected: selected.start <= end && start <= selected.end,
                property: index,
            });
        };
        if property.getter.is_none() {
            add(Kind::Getter);
        }
        // `ثابت` is read-only once the object exists.
        if property.setter.is_none() && !property.constant {
            add(Kind::Setter);
        }
    }
    let name = format!("{}_جديد", class.name);
    let exists = parsed.program.statements.iter().any(
        |statement| matches!(&statement.kind, StatementKind::Declare { name: used, .. } if used.text == name),
    );
    if !exists && new_object(&parsed.program, class.name, &mut 0).is_some() {
        parts.push(Part {
            kind: Kind::Object,
            name,
            selected: false,
            property: 0,
        });
    }
    Ok(Parts {
        class: class.name.to_string(),
        missing: parts,
    })
}

/// The text that adds some of the parts that `missing` gives for the same
/// selection, by their indexes there.
pub fn insertions(
    text: &str,
    parsed: &Parsed,
    selected: Span,
    wanted: &[usize],
) -> Result<Vec<Insertion>, String> {
    let class = class_at(parsed, selected)?;
    let missing = missing(text, parsed, selected)?.missing;
    let chosen = |kind, property| {
        let mut parts = missing.iter().enumerate();
        parts.any(|(index, part)| {
            wanted.contains(&index) && part.kind == kind && part.property == property
        })
    };
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let line_end = |offset: usize| {
        let rest = &text[offset..];
        offset + rest.find(['\r', '\n']).unwrap_or(rest.len())
    };
    let mut insertions = Vec::new();
    for (index, property) in class.properties.iter().enumerate() {
        let getter = chosen(Kind::Getter, index);
        let setter = chosen(Kind::Setter, index);
        if !getter && !setter {
            continue;
        }
        let outer = indentation(text, property.name.span.start);
        let step = if outer.is_empty() { "    " } else { outer };
        let write = |words: [&str; 3]| {
            let deeper = format!("{outer}{step}");
            let [open, inside, close] = words;
            format!("{deeper}{open}{end}{deeper}{step}{inside}{end}{deeper}{close}")
        };
        let read = write(["قراءة", "ناتج القيمة", "انهاء قراءة"]);
        let change = write([
            "تعديل(قيمة_جديدة)",
            &format!("{STORED} = قيمة_جديدة"),
            "انهاء تعديل",
        ]);
        let after_type = line_end(property.annotation.span.end);
        let has_accessor = property.getter.is_some() || property.setter.is_some();
        if !has_accessor {
            let accessors = match (getter, setter) {
                (true, true) => format!("{read}{end}{end}{change}"),
                (true, false) => read,
                _ => change,
            };
            let added = format!("{end}{accessors}{end}{outer}انهاء خاصية");
            insertions.push((after_type, added));
        } else if getter {
            insertions.push((after_type, format!("{end}{read}{end}")));
        } else if let Some(closer) = closer(&parsed.program, property) {
            insertions.push((line_start(text, closer), format!("{end}{change}{end}")));
        }
    }
    if chosen(Kind::Object, 0) {
        if let Some(object) = new_object(&parsed.program, class.name, &mut 0) {
            let line = format!("{end}{end}متغير {}_جديد = {object}", class.name);
            insertions.push((line_end(class.statement.span.end), line));
        }
    }
    Ok(insertions)
}

fn class_at(parsed: &Parsed, selected: Span) -> Result<Class<'_>, String> {
    let mut statements = parsed.program.statements.iter();
    let found = statements.find_map(|statement| match &statement.kind {
        StatementKind::Class { name, properties }
            if statement.span.start <= selected.start && selected.start <= statement.span.end =>
        {
            Some(Class {
                name: &name.text,
                properties,
                statement,
            })
        }
        _ => None,
    });
    let class = found.ok_or("ضع المؤشر داخل صنف أولًا.")?;
    // A part with a mistake is not in the tree, and could be written twice.
    let span = class.statement.span;
    let mut problems = parsed.diagnostics.iter().filter_map(|error| error.span);
    if problems.any(|problem| problem.start <= span.end && span.start <= problem.end) {
        return Err("أصلح الأخطاء داخل الصنف أولًا.".to_string());
    }
    Ok(class)
}

/// Where the `انهاء خاصية` of a property with accessors begins.
fn closer(program: &Program, property: &Property) -> Option<usize> {
    let last = |accessor: &Option<Accessor>| {
        accessor
            .as_ref()
            .map_or(0, |accessor| accessor.stored.span.end)
    };
    let inside = last(&property.getter).max(last(&property.setter));
    let mut blocks = program.blocks.iter();
    blocks
        .find(|block| {
            block.keyword == Keyword::Property
                && block.span.start <= inside
                && inside <= block.span.end
        })
        .map(|block| block.span.end)
}

fn line_start(text: &str, offset: usize) -> usize {
    text[..offset].rfind(['\n', '\r']).map_or(0, |at| at + 1)
}

fn indentation(text: &str, offset: usize) -> &str {
    let line = &text[line_start(text, offset)..offset];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// `طالب(اسم = ""، ...)` with a simple value for each property, or nothing when
/// a type is unknown or the object is too large to be useful.
fn new_object(program: &Program, class: &str, values: &mut usize) -> Option<String> {
    let mut statements = program.statements.iter();
    let properties = statements.find_map(|statement| match &statement.kind {
        StatementKind::Class { name, properties } if name.text == class => Some(properties),
        _ => None,
    })?;
    let mut written = Vec::new();
    for property in properties {
        *values += 1;
        if *values > MAX_VALUES {
            return None;
        }
        let value = simple_value(program, &property.annotation, values)?;
        written.push(format!("{} = {value}", property.name.text));
    }
    Some(format!("{class}({})", written.join("، ")))
}

fn simple_value(program: &Program, ty: &Type, values: &mut usize) -> Option<String> {
    let value = match ty.name.text.as_str() {
        _ if ty.nullable => "لاشيء",
        "عدد" => "0",
        "عشري" => "0.0",
        "منطقي" => "خطأ",
        "نص" => "\"\"",
        "حرف" => "\" \"",
        "قائمة" => "[]",
        class => return new_object(program, class, values),
    };
    Some(value.to_string())
}
