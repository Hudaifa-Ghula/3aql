//! Finding members from both sides of the dot, and writing out the parts of a
//! class (Gate 8).

mod common;

use aql::class_parts::{insertions, missing, Kind};
use aql::editor::{completions, hover, members};
use aql::source::{SourceFile, Span};
use common::*;

/// Only the teacher has a salary and only the student has a course.
const SCHOOL: &str = "صنف مقرر
    اسم: نص
    ساعات: قائمة<عدد>
انهاء صنف
صنف طالب
    اسم: نص
    مقرر: مقرر
    خاص سر: عدد
انهاء صنف
صنف معلم
    اسم: نص
    راتب: عدد
انهاء صنف
متغير المادة = مقرر(\"برمجة\"، [2، 3])
متغير الطالب = طالب(\"علي\"، المادة، 1)
ثابت teacher = معلم(\"سلمى\"، 900)
متغير عدد_الطلاب = 30
";

/// Splits a program at its `|`, or at two for a selection.
fn marked(text: &str) -> (String, Span) {
    let start = text.find('|').unwrap();
    let text = text.replacen('|', "", 1);
    let end = text.find('|').unwrap_or(start);
    (text.replacen('|', "", 1), Span::new(start, end))
}

fn parsed(text: &str) -> aql::Parsed {
    aql::parse(&SourceFile::new("main.aql", text.into()))
}

fn offered(text: &str) -> Vec<String> {
    let (text, at) = marked(text);
    let found = completions(&text, &parsed(&text).program, at.end);
    found
        .symbols
        .into_iter()
        .map(|symbol| symbol.name)
        .collect()
}

/// Property names for the marked object, and the text for the first of them.
fn chosen(text: &str) -> Result<(Vec<String>, String), String> {
    let (text, at) = marked(text);
    let found = members(&text, &parsed(&text).program, at)?;
    let names: Vec<_> = found
        .properties
        .into_iter()
        .map(|found| found.name)
        .collect();
    let mut edited = text.clone();
    let new = format!("{}.{}", names[0], found.written);
    edited.replace_range(found.object.start..found.object.end, &new);
    Ok((names, edited))
}

#[test]
fn offers_the_owners_of_a_property() {
    for (line, expected) in [
        ("اطبع(اسم.|)", vec!["teacher", "الطالب", "المادة"]),
        ("اطبع(اسم.الط|)", vec!["teacher", "الطالب", "المادة"]),
        ("اطبع(راتب.|)", vec!["teacher"]),
        ("اطبع(اسم.مقرر.|)", vec!["الطالب"]),
        ("اطبع(اسم . مقرر . |)", vec!["الطالب"]),
        ("اطبع(ساعات[0].مقرر.|)", vec!["الطالب"]),
        ("اطبع(ساعات[طول([1، 2][0])].|)", vec!["المادة"]),
        // Unfinished lines, and every place where a value can stand.
        ("اطبع(راتب.|", vec!["teacher"]),
        ("راتب.|", vec!["teacher"]),
        ("متغير س = 1 + راتب.|", vec!["teacher"]),
        ("اطبع(\"{راتب.|}\")", vec!["teacher"]),
        ("اطبع(\"{راتب.|", vec!["teacher"]),
        ("اذا راتب.| > 5\nانهاء اذا", vec!["teacher"]),
        (
            "اذا صحيح\nمتغير معلم2 = teacher\nوالا اذا راتب.|",
            vec!["teacher"],
        ),
        ("متغير س = ;\nاطبع(راتب.|)", vec!["teacher"]),
        // Nothing fits.
        ("اطبع(عنوان.|)", vec![]),
        ("اطبع(اسم.اسم.|)", vec![]),
        ("اطبع(اسم[0].|)", vec![]),
        ("اطبع(سر.|)", vec![]),
        ("اطبع(5.|)", vec![]),
        ("اطبع(\"راتب.|\")", vec![]),
        // Only what can change stands before `=`.
        ("راتب.| = 1", vec![]),
        ("راتب.| += 1", vec![]),
        ("راتب.| == 1", vec!["teacher"]),
        ("اسم.| = \"س\"", vec!["الطالب", "المادة"]),
        ("ساعات[0].مقرر.| = 1", vec!["الطالب"]),
        (
            "صنف أ\nثابت م: مقرر\nن: مقرر\nقراءة\nناتج مقرر(\"\"، [1])\nانهاء قراءة\nانهاء خاصية\nانهاء صنف\nمتغير ك = أ(المادة، المادة)\nاسم.|.ك = 1",
            vec![],
        ),
        // A path can follow already.
        ("اطبع(اسم.|.الطالب)", vec!["مقرر"]),
        ("اطبع(اسم.مق|.الطالب)", vec!["مقرر"]),
        ("اسم.|.الطالب = \"س\"", vec!["مقرر"]),
        ("اطبع(ساعات[0].|.الطالب)", vec!["مقرر"]),
        ("اطبع(اسم.|.teacher)", vec![]),
        ("اطبع(اسم.|.)", vec![]),
        // Default values use no variables.
        ("دالة ف(أ: عدد = راتب.|)\nانهاء دالة", vec![]),
        ("دالة ف(\nأ: عدد = راتب.|)\nانهاء دالة", vec![]),
        ("دالة ف(أ: عدد = راتب.|", vec![]),
        ("اطبع(1) # راتب.|", vec![]),
        ("اطبع(طول(\"\").|)", vec![]),
    ] {
        assert_eq!(offered(&format!("{SCHOOL}{line}\n")), expected, "{line}");
    }
}

#[test]
fn offers_only_names_in_reach() {
    let teacher = "معلم(\"أ\"، 1)";
    for (text, expected) in [
        // Hidden by a name of another type, in the inner block only.
        ("اذا صحيح\nمتغير teacher = 1\nاطبع(راتب.|)\nانهاء اذا".to_string(), vec![]),
        ("اذا صحيح\nمتغير teacher = 1\nانهاء اذا\nاطبع(راتب.|)".into(), vec!["teacher"]),
        // Not outside its block, before its line or from another function.
        (format!("كرر 2 مرات\nمتغير أ = {teacher}\nانهاء كرر\nاطبع(راتب.|)"), vec!["teacher"]),
        (format!("كرر 2 مرات\nمتغير أ = {teacher}\nاطبع(راتب.|)\nانهاء كرر"), vec!["أ", "teacher"]),
        (format!("اطبع(راتب.|)\nمتغير أ = {teacher}"), vec!["teacher"]),
        (format!("متغير أ = راتب.|\nمتغير ب = {teacher}"), vec!["teacher"]),
        (format!("دالة ف(أ: معلم، ب: عدد)\nمتغير ج = أ\nاطبع(راتب.|)\nانهاء دالة\nمتغير د = {teacher}"), vec!["ج", "أ"]),
        ("لكل م في [teacher]\nاطبع(راتب.|)\nانهاء لكل".into(), vec!["م", "teacher"]),
        // A result whose type is not written.
        (format!("دالة ف()\nناتج {teacher}\nانهاء دالة\nمتغير أ = ف()\nاطبع(راتب.|)"), vec!["أ", "teacher"]),
        // An object that may be absent, until it is checked.
        ("متغير أ: معلم؟ = teacher\nأ = لاشيء\nاطبع(راتب.|)".into(), vec!["teacher"]),
        ("متغير أ: معلم؟ = teacher\nأ = لاشيء\nاذا أ != لاشيء و راتب.| > 1\nانهاء اذا".into(), vec!["أ", "teacher"]),
        ("متغير أ: معلم؟ = teacher\nأ = لاشيء\nاذا أ != لاشيء\nاطبع(راتب.|)\nانهاء اذا".into(), vec!["أ", "teacher"]),
        // The list itself has no salary, its elements do.
        ("متغير ق = [teacher]\nاطبع(راتب.|)".into(), vec!["teacher"]),
        ("متغير ق = [teacher]\nاطبع(راتب.|[0])".into(), vec!["ق"]),
        // Private properties are used in the accessors of their class.
        ("صنف أ\nخاص رمز: عدد\nانهاء صنف\nصنف ب\nس: أ\nقراءة\nاطبع(رمز.|)".into(), vec![]),
        ("صنف أ\nس: مقرر\nقراءة\nاطبع(اسم.|)\nناتج القيمة\nانهاء قراءة\nانهاء خاصية\nانهاء صنف".into(), vec!["القيمة"]),
    ] {
        assert_eq!(offered(&format!("{SCHOOL}{text}\n")), expected, "{text}");
    }
}

/// Every name that is offered gives a program that the compiler accepts.
#[test]
fn both_ways_give_the_same_program() {
    let start = format!("{SCHOOL}اطبع(راتب.teacher)\n");
    let whole = format!("{start}اطبع(اسم.مقرر.الطالب)\n");
    runs(&whole, "", 0, "900\nبرمجة\n");
    let after_dot = format!("{start}اطبع(اسم.مقرر.|)\n");
    assert_eq!(offered(&after_dot), ["الطالب"]);
    let (names, edited) = chosen(&format!("{start}اطبع(|مقرر.الطالب|)\n")).unwrap();
    assert_eq!(names, ["اسم", "ساعات"]);
    assert_eq!(edited, whole);
    assert_eq!(edited, after_dot.replace('|', "الطالب"));
    assert_eq!(parsed(&edited), parsed(&whole));
}

#[test]
fn shows_the_properties_of_an_object() {
    for (line, expected) in [
        ("اطبع(|الطالب|)", "اطبع(اسم.الطالب)"),
        ("اطبع(الط|الب)", "اطبع(اسم.الطالب)"),
        ("اطبع(| الطالب |)", "اطبع( اسم.الطالب )"),
        ("|teacher|", "اسم.teacher"),
        ("اطبع(\"{|teacher|}\"، 1)", "اطبع(\"{اسم.teacher}\"، 1)"),
        ("اطبع(مق|رر.الطالب، 1)", "اطبع(اسم.مقرر.الطالب، 1)"),
        ("اطبع(س.|الطالب|)", "اطبع(س.اسم.الطالب)"),
        ("اطبع(|معلم(\"أ\"، 1)|)", "اطبع(اسم.معلم(\"أ\"، 1))"),
        ("اطبع(|(teacher)|)", "اطبع(اسم.(teacher))"),
        (
            "متغير م: معلم؟ = teacher\nم = لاشيء\nاطبع(|(م) والا (teacher)|)",
            "متغير م: معلم؟ = teacher\nم = لاشيء\nاطبع(اسم.((م) والا (teacher)))",
        ),
        (
            "متغير م: معلم؟ = teacher\nم = لاشيء\nاطبع(|م والا teacher # ت|\n)",
            "متغير م: معلم؟ = teacher\nم = لاشيء\nاطبع(اسم.(م والا teacher) # ت\n)",
        ),
        (
            "متغير ق = [teacher]\n|ق[0]| = 1",
            "متغير ق = [teacher]\nاسم.ق[0] = 1",
        ),
        (
            "متغير م: معلم؟ = teacher\nم = لاشيء\nاطبع(|م والا teacher|)",
            "متغير م: معلم؟ = teacher\nم = لاشيء\nاطبع(اسم.(م والا teacher))",
        ),
    ] {
        let (names, edited) = chosen(&format!("{SCHOOL}{line}\n")).expect(line);
        assert_eq!(edited, format!("{SCHOOL}{expected}\n"), "{line}");
        assert!(!names.contains(&"سر".to_string()), "{names:?}");
    }
    for (line, reason) in [
        ("اطبع(|عدد_الطلاب|)", "عدد"),
        ("اطبع(|غائب|)", "غير معروف"),
        ("اطبع(الط|ال|ب)", "الاسم كاملًا"),
        ("اطبع(|مقرر|.الطالب)", "المسار إلى آخره"),
        ("اطبع(|معلم|(\"أ\"، 1))", "حدد كائنًا"),
        ("اطبع(\"|teacher|\")", "حدد كائنًا"),
        ("اطبع(1) # |teacher|", "حدد كائنًا"),
        ("متغير |teacher| = 1", "حدد كائنًا"),
        ("متغير س: |teacher| = 1", "حدد كائنًا"),
        ("اطبع(1 |+| 2)", "حدد كائنًا"),
        ("اطبع(|)", "حدد كائنًا"),
        (
            "دالة ف(teacher: عدد)\nانهاء دالة\nف(|teacher| = 1)",
            "حدد كائنًا",
        ),
        ("متغير ق = [teacher]\nاطبع(|ق|)", "قائمة<معلم>"),
        (
            "صنف خفي\nخاص س: عدد\nانهاء صنف\nمتغير خ = خفي(1)\nاطبع(|خ|)",
            "خاصة بصنفه",
        ),
        ("|# تعليق|", "حدد كائنًا"),
        ("متغير م: معلم؟ = teacher\nم = لاشيء\nاطبع(|م|)", "غائبًا"),
    ] {
        let problem = chosen(&format!("{SCHOOL}{line}\n")).expect_err(line);
        assert!(problem.contains(reason), "{line}: {problem}");
    }
}

#[test]
fn explains_names() {
    let class = "صنف شخص
عمر: عدد
قراءة
ناتج القي|مة
انهاء قراءة
تعديل(جديد)
القيمة = جديد
انهاء تعديل
انهاء خاصية
انهاء صنف
متغير القيمة = شخص(5)
ثابت student = القيمة
اطبع(عمر.student)
";
    let shown = |text: &str| {
        let (text, at) = marked(text);
        let found = hover(&text, &parsed(&text).program, at.start);
        found.map(|(span, shown)| (text[span.start..span.end].to_string(), shown))
    };
    let own = "القيمة: عدد\nالقيمة المخزنة للخاصية «عمر» في الصنف «شخص»";
    assert_eq!(shown(class), Some(("القيمة".into(), own.into())));
    let plain = class.replace('|', "");
    for (before, after, expected) in [
        ("القيمة = جديد", "القي|مة = جديد", own),
        ("(جديد)", "(جد|يد)", "متغير جديد: عدد"),
        ("متغير القيمة", "متغير |القيمة", "متغير القيمة: شخص"),
        ("student = القيمة", "student = القيمة|", "متغير القيمة: شخص"),
        ("ثابت student", "ثابت |student", "ثابت student: شخص"),
        ("عمر.student", "عمر.|student", "ثابت student: شخص"),
        (
            "عمر.student",
            "ع|مر.student",
            "عمر: عدد\nخاصية في الصنف «شخص»",
        ),
        // An error in the line does not hide the names before it.
        (
            "اطبع(عمر.student)",
            "اطبع(ع|مر.student، )",
            "عمر: عدد\nخاصية في الصنف «شخص»",
        ),
    ] {
        let text = plain.replacen(before, after, 1);
        assert_eq!(
            shown(&text).map(|(_, shown)| shown),
            Some(expected.into()),
            "{after}"
        );
    }
    for text in [
        "اطبع|(1)",
        "اطبع(\"عم|ر\")",
        "# عم|ر",
        "|",
        "اطبع(غا|ئب)",
        "اذ|ا صحيح",
    ] {
        assert_eq!(shown(text), None, "{text}");
    }
}

/// Adds the parts of these kinds and returns the new text.
fn expanded(text: &str, kinds: &[Kind]) -> String {
    let parsed = parsed(text);
    let at = text.find("صنف").unwrap();
    let at = Span::new(at, at);
    let parts = missing(text, &parsed, at).unwrap().missing;
    let wanted: Vec<_> = (0..parts.len())
        .filter(|index| kinds.contains(&parts[*index].kind))
        .collect();
    let mut added = insertions(text, &parsed, at, &wanted).unwrap();
    added.sort_by_key(|(offset, _)| std::cmp::Reverse(*offset));
    let mut text = text.to_string();
    for (offset, new) in added {
        text.insert_str(offset, &new);
    }
    text
}

const ACCOUNT: &str = "صنف حساب
    اسم: نص # صاحب الحساب
    ثابت رقم: عدد
    خاص رمز: عدد؟
    رصيد: عدد
        تعديل(مبلغ)
            اذا مبلغ >= 0
                القيمة = مبلغ
            انهاء اذا
        انهاء تعديل
    انهاء خاصية
    سجل: قائمة<عدد>
انهاء صنف
";

const BOTH: [Kind; 2] = [Kind::Getter, Kind::Setter];

#[test]
fn writes_out_accessors() {
    let expected = "صنف حساب
    اسم: نص # صاحب الحساب
        قراءة
            ناتج القيمة
        انهاء قراءة

        تعديل(قيمة_جديدة)
            القيمة = قيمة_جديدة
        انهاء تعديل
    انهاء خاصية
    ثابت رقم: عدد
        قراءة
            ناتج القيمة
        انهاء قراءة
    انهاء خاصية
    خاص رمز: عدد؟
        قراءة
            ناتج القيمة
        انهاء قراءة

        تعديل(قيمة_جديدة)
            القيمة = قيمة_جديدة
        انهاء تعديل
    انهاء خاصية
    رصيد: عدد
        قراءة
            ناتج القيمة
        انهاء قراءة

        تعديل(مبلغ)
            اذا مبلغ >= 0
                القيمة = مبلغ
            انهاء اذا
        انهاء تعديل
    انهاء خاصية
    سجل: قائمة<عدد>
        قراءة
            ناتج القيمة
        انهاء قراءة

        تعديل(قيمة_جديدة)
            القيمة = قيمة_جديدة
        انهاء تعديل
    انهاء خاصية
انهاء صنف
";
    assert_eq!(expanded(ACCOUNT, &BOTH), expected);
    // Once everything is there, nothing is added again.
    assert_eq!(expanded(expected, &BOTH), expected);
    // One after the other gives the same parts.
    let steps = expanded(&expanded(ACCOUNT, &[Kind::Setter]), &[Kind::Getter]);
    assert_eq!(
        parsed_without_places(&steps),
        parsed_without_places(expected)
    );
    let steps = expanded(&expanded(ACCOUNT, &[Kind::Getter]), &[Kind::Setter]);
    assert_eq!(
        parsed_without_places(&steps),
        parsed_without_places(expected)
    );
    // The line ends of the file are kept.
    let windows = |text: &str| text.replace('\n', "\r\n");
    assert_eq!(expanded(&windows(ACCOUNT), &BOTH), windows(expected));
}

/// The order of the properties and which accessors they have.
fn parsed_without_places(text: &str) -> Vec<(String, bool, bool)> {
    let parsed = parsed(text);
    assert_eq!(parsed.diagnostics, []);
    let aql::ast::StatementKind::Class { properties, .. } = &parsed.program.statements[0].kind
    else {
        panic!("no class");
    };
    let shown = properties.iter().map(|property| {
        let (getter, setter) = (property.getter.is_some(), property.setter.is_some());
        (property.name.text.clone(), getter, setter)
    });
    shown.collect()
}

/// Also for changes inside a property, which an accessor of its own refuses.
#[test]
fn written_out_accessors_change_nothing() {
    let program = format!(
        "{ACCOUNT}صنف بنك
    أول: حساب
انهاء صنف
متغير ب = بنك(حساب(\"علي\"، 7، لاشيء، 5، [1، 2]))
سجل[1].أول.ب += 5
اسم.أول.ب = \"سارة\"
رصيد.أول.ب = -1
اطبع(اسم.أول.ب، رقم.أول.ب، رصيد.أول.ب، سجل.أول.ب)
"
    );
    let output = "سارة 7 5 [1، 7]\n";
    runs(&program, "", 0, output);
    let mut both = expanded(&program, &BOTH);
    let bank = both.find("صنف بنك").unwrap();
    let rest = expanded(&both[bank..], &BOTH);
    both.replace_range(bank.., &rest);
    assert_eq!(both.matches("انهاء خاصية").count(), 6);
    runs(&both, "", 0, output);
}

#[test]
fn writes_a_new_object() {
    let text = format!(
        "صنف كل
    أ: عدد
    ب: عشري
    ج: منطقي
    د: حرف
    ه: قائمة<نص>
    ز: نص؟
    ح: حساب
انهاء صنف
{ACCOUNT}اطبع(1)
"
    );
    let line = "متغير كل_جديد = كل(أ = 0، ب = 0.0، ج = خطأ، د = \" \"، ه = []، ز = لاشيء، ح = حساب(اسم = \"\"، رقم = 0، رمز = لاشيء، رصيد = 0، سجل = []))";
    let added = expanded(&text, &[Kind::Object]);
    let expected = text.replacen("انهاء صنف\n", &format!("انهاء صنف\n\n{line}\n"), 1);
    assert_eq!(added, expected);
    assert_eq!(expanded(&added, &[Kind::Object]), added);
    runs(&added, "", 0, "1\n");
}

#[test]
fn refuses_unclear_classes() {
    let parts = |text: &str| {
        let (text, at) = marked(text);
        missing(&text, &parsed(&text), at)
    };
    assert!(parts("|اطبع(1)").is_err());
    assert!(parts("صنف أ\nس: عدد\nقراءة\nناتج )\nانهاء قراءة\nانهاء خاصية\n|انهاء صنف").is_err());
    assert!(parts("صنف أ\nس|: عدد\n").is_err());
    // A mistake elsewhere does not matter.
    let found = parts("متغير = 1\nصنف أ\nس: عدد\n|ص: عدد\nع: عدد|\nف: نص\nانهاء صنف").unwrap();
    let selected: Vec<_> = (found.missing.iter())
        .filter(|part| part.selected)
        .map(|part| part.name.as_str())
        .collect();
    assert_eq!(selected, ["ص", "ص", "ع", "ع"]);
    // An object that cannot be written is not offered.
    let found = parts("صنف أ\nس: غائب\n|انهاء صنف").unwrap();
    assert!(found.missing.iter().all(|part| part.kind != Kind::Object));
}

/// Any place in a damaged program gets an answer.
#[test]
fn survives_damaged_programs() {
    let program = format!("{SCHOOL}{ACCOUNT}دالة ف(أ: معلم) -> عدد\nاذا راتب.أ > 1 و صحيح\nناتج راتب.أ\nوالا\nلكل س في ساعات.المادة\nاطبع(\"{{اسم.مقرر.الطالب}}\")\nانهاء لكل\nانهاء اذا\nناتج 0\nانهاء دالة\nاطبع(ف(teacher))\n");
    let characters: Vec<char> = program.chars().collect();
    let mut seed: u64 = 7;
    let mut random = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    for _ in 0..1500 {
        let mut damaged = characters.clone();
        for _ in 0..random(4) {
            let at = random(damaged.len());
            match random(3) {
                0 => drop(damaged.remove(at)),
                1 => damaged.insert(at, ['.', '(', '\n', '"', '{', ']', '|'][random(7)]),
                _ => drop(
                    damaged.drain(at..(at + random(30)).min(characters.len()).min(damaged.len())),
                ),
            }
        }
        let text: String = damaged.into_iter().collect();
        let places: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
        let start = random(places.len());
        let end = (start + random(12)).min(places.len() - 1);
        let selected = Span::new(places[start], places[end]);
        let parsed = parsed(&text);
        completions(&text, &parsed.program, selected.start);
        let _ = members(&text, &parsed.program, selected);
        hover(&text, &parsed.program, selected.start);
        if let Ok(parts) = missing(&text, &parsed, selected) {
            let all: Vec<usize> = (0..parts.missing.len()).collect();
            insertions(&text, &parsed, selected, &all).unwrap();
        }
    }
}
