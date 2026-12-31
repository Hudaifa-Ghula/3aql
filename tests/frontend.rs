//! Lexer, parser, checker and position tests that need no C compiler.

use aql::ast::{Expr, ExprKind, StatementKind};
use aql::diagnostics::Diagnostic;
use aql::ir;
use aql::json;
use aql::lexer::{self, Keyword, TokenKind};
use aql::source::{SourceFile, Span};

fn check(text: &str) -> Result<ir::Program, Vec<Diagnostic>> {
    aql::check(&SourceFile::new("main.aql", text.into()))
}

/// The text of a program that is one `اطبع` with a plain string.
#[track_caller]
fn printed(text: &str) -> String {
    let program = check(text).expect(text);
    match &program.statements[..] {
        [ir::Statement {
            kind: ir::StatementKind::Output { values, line: true },
            ..
        }] => match &values[..] {
            [ir::Expr {
                kind: ir::ExprKind::Text(text),
                ..
            }] => text.clone(),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

/// Asserts the exact codes and the exact source text each one covers.
#[track_caller]
fn rejects_all(text: &str, expected: &[(&str, &str)]) {
    let errors = check(text).expect_err(text);
    let found: Vec<_> = errors
        .iter()
        .map(|error| {
            let span = error.span.expect("source errors have a span");
            (error.code, &text[span.start..span.end])
        })
        .collect();
    assert_eq!(found, expected, "{text:?}");
}

#[track_caller]
fn rejects(text: &str, code: &str, at: &str) {
    rejects_all(text, &[(code, at)]);
}

#[test]
fn accepts_the_greeting_and_layout_variants() {
    for text in [
        "اطبع(\"مرحبا\")",
        "اطبع(\"مرحبا\")\n",
        "اطبع(\"مرحبا\")\r\n",
        "\r\n\n  اطبع ( \"مرحبا\" )\t\r\n\r\n",
        "اطبع(\n\"مرحبا\"\r\n)",
        "\u{FEFF}اطبع(\"مرحبا\")\n",
        "# تعليق \u{202E} فيه أي شيء \" { ;\r\nاطبع(\"مرحبا\") # نهاية",
        "اطبع( # تعليق\n\"مرحبا\" # آخر\n)",
    ] {
        assert_eq!(printed(text), "مرحبا", "{text:?}");
    }
}

#[test]
fn decodes_escapes_and_keeps_other_text_unchanged() {
    assert_eq!(printed(r#"اطبع("أ\"ب\\ج\nد")"#), "أ\"ب\\ج\nد");
    assert_eq!(printed("اطبع(\"\")"), "");
    assert_eq!(printed("اطبع(\"{{س}} }}{{\")"), "{س} }{");
    // Aliases and digits are never normalized inside strings.
    let text = "إذا ولا ١٢ 12 🧪 e\u{301} \u{200F}#، ??/ %d";
    assert_eq!(printed(&format!("اطبع(\"{text}\")")), text);
}

#[test]
fn reports_exact_spans() {
    // Tokens
    rejects("اطبع(\"مرحبا\\\")", "E4004", "\"مرحبا\\\")");
    rejects("اطبع(\"مرحبا\\", "E4004", "\"مرحبا\\");
    rejects("اطبع(\"🧪\\t\")", "E4005", "\\t");
    rejects("اطبع(\"🧪 {س\")", "E4006", "{");
    rejects("اطبع(\"س}\")", "E4006", "}");
    rejects("اطبع(\"{ف(\"س\")}\")", "E4006", "{");
    rejects("اطبع(\"مرحبا\");", "E4001", ";");
    rejects("اطبع(\"{س ; ص}\")", "E4001", ";");
    rejects("اطبع(\"{س # ص}\")", "E4001", "#");
    rejects("متغير س = 5.", "E3001", ".");
    rejects("متغير س = ٢٫٥", "E4001", "٫");
    rejects("متغير س = 5كتب", "E4007", "5كتب");
    rejects("متغير س = 1_000", "E4007", "1_000");
    rejects("اطبع\u{202E}(\"مرحبا\")", "E4002", "\u{202E}");
    rejects("اطبع(\"{س\u{2067}}\")", "E4002", "\u{2067}");
    rejects("متغير س\u{200C}ص = 1", "E4001", "\u{200C}");
    // Names
    rejects("طبع(\"مرحبا\")", "E2001", "طبع");
    rejects("أطبع(\"مرحبا\")", "E2001", "أطبع");
    // Statements
    rejects("اطبع \"مرحبا\"", "E3001", "\"مرحبا\"");
    rejects("(\"مرحبا\")", "E3001", "(");
    rejects("اطبع(\"مرحبا\" س)", "E3001", "س");
    rejects("اطبع(\"مرحبا\"))", "E3001", ")");
    rejects("اطبع", "E3001", "");
    rejects("س", "E3001", "");
    rejects("س + 1", "E3001", "+");
    rejects("ف() = 1", "E3001", "ف()");
    rejects("متغير س", "E3001", "");
    rejects("متغير من = 1", "E3001", "من");
    rejects("متغير س؟: عدد = 1", "E3001", ":");
    rejects("متغير س: قائمة<قائمة<عدد>= 1", "E3001", "=");
    rejects("س = [1، 2،]", "E3001", "]");
    rejects("س = 1 +", "E3001", "");
    rejects("اطبع(\"{}\")", "E3001", "}");
    rejects("اطبع(\"{س +}\")", "E3001", "}");
    rejects("ف()[0] = 5", "E3001", "ف()[0]");
    rejects("ف(1)[0][1] += 5", "E3001", "ف(1)[0][1]");
    rejects("اطبع(\"{س ص}\")", "E3001", "ص");
    rejects("أذا س\nانهاء اذا", "E3001", "أذا");
    rejects("والا", "E3001", "والا");
    // Brackets
    rejects("اطبع(\"مرحبا\"", "E3003", "(");
    rejects("اطبع(", "E3003", "(");
    rejects("اطبع(س[1", "E3003", "[");
    rejects("دالة ف(\nانهاء دالة", "E3003", "(");
    // Chained comparisons, at the second operator
    rejects("س = 1 < 2 <= 3", "E3006", "<=");
    rejects("س = 1 == 2 != 3", "E3006", "!=");
    // Nothing to run
    rejects(" \n# تعليق\n", "E3005", "");
}

/// Gate 2: independent errors in one file are all reported, once each.
#[test]
fn recovers_at_statement_boundaries() {
    rejects_all(
        "اطبع(\"أ)\n; ; ;\nمتغير = 1\nاطبع(\"ب\")",
        &[("E4004", "\"أ)"), ("E4001", ";"), ("E3001", "=")],
    );
    rejects_all(
        "🧪\r\nمتغير س = \r\nاطبع(\"ب\")",
        &[("E4001", "🧪"), ("E3001", "\r\n")],
    );
    // A missing closing bracket does not hide the statement after it.
    rejects("اطبع(\"أ\"\nاطبع(\"ب\")", "E3003", "(");
    rejects_all("اطبع(\"أ\"\nمتغير = 5", &[("E3003", "("), ("E3001", "=")]);
    // An error inside brackets that span lines is reported once.
    rejects("ف(\n  1 2\n  3\n)\nاطبع(\"ب\")", "E3001", "2");
    // Problems in an opening line do not disturb the rest of the block.
    rejects("اذا 1 +\n اطبع(\"أ\")\nوالا\nانهاء اذا", "E3001", "\n");
    rejects("اذا ;\nانهاء اذا", "E4001", ";");
}

#[test]
fn matches_block_closers() {
    let text = "لكل س في ص\n  اذا س > 1\n    اطبع(\"أ\")\nانهاء لكل";
    rejects(text, "E3002", "انهاء لكل");
    let error = &check(text).unwrap_err()[0];
    assert_eq!(
        error.message,
        "بدأ الشرط «اذا» في السطر 2، لكنك كتبت «انهاء لكل»."
    );
    let related = error.related.as_ref().unwrap().span;
    assert_eq!(&text[related.start..related.end], "اذا");

    rejects("طالما س\nانهاء كرر", "E3002", "انهاء كرر");
    rejects("طالما س\nانهاء", "E3002", "انهاء");
    rejects("طالما س\nانهاء س", "E3002", "انهاء");
    rejects("انهاء اذا", "E3002", "انهاء");
    rejects("اذا س\nلكل ص في ع\nوالا\nانهاء اذا", "E3002", "والا");
    rejects("اذا س\nوالا\nوالا\nانهاء اذا", "E3001", "والا");
    rejects("كرر 3 مرات\n", "E3008", "كرر");
    rejects_all("اذا س\nكرر 3 مرات", &[("E3008", "اذا"), ("E3008", "كرر")]);
    rejects("اذا س\nدالة ف()\nانهاء دالة\nانهاء اذا", "E3001", "دالة");
}

/// Counterexamples from the independent Phase 2 review.
#[test]
fn one_mistake_gives_one_error() {
    // An unterminated text hides nothing on the lines after it.
    rejects_all(
        "اطبع(\"أ)\nاطبع \"ب\"\nاطبع(\"ج\")",
        &[("E4004", "\"أ)"), ("E3001", "\"ب\"")],
    );
    rejects_all(
        "اطبع(\"أ)\nأذا س > 5\n اطبع(\"ب\")\nانهاء اذا",
        &[("E4004", "\"أ)"), ("E3001", "أذا")],
    );
    // An unreadable character does not hide a block keyword.
    let mark = "\u{200F}";
    rejects(&format!("{mark}اذا س\nانهاء اذا"), "E4002", mark);
    rejects(&format!("اذا س\n{mark}انهاء اذا"), "E4002", mark);
    rejects_all(
        &format!("اذا س\n{mark}والا\nانهاء{mark} اذا"),
        &[("E4002", mark), ("E4002", mark)],
    );
    rejects(&format!("اذا{mark} س\nانهاء اذا"), "E4002", mark);
    rejects("🧪 اطبع(\"أ\")", "E4001", "🧪");
    rejects("ف(\n  ;\n  3\n)", "E4001", ";");
    // Calls that span lines.
    rejects(
        "اطبع(\n  \"أ\" \"ب\"،\n  ف(1)،\n  ف(2)\n)",
        "E3001",
        "\"ب\"",
    );
    rejects("اطبع(\n  \"أ\"\n  ف(1)\n)", "E3001", "ف");
    rejects(&format!("ف(\n 1 2{}\n)", "،\n 3".repeat(200)), "E3001", "2");
    rejects("ف(س\n= 1)", "E2001", "ف");
    rejects_all("ف(س\nوالا 1)", &[("E2001", "ف"), ("E2001", "س")]);
    // A bracket left open before each kind of `والا`.
    for branch in ["والا", "والا اذا ص"] {
        let text = format!("اذا س\n اطبع(\"أ\"\n{branch}\n اطبع(\"ب\")\nانهاء اذا");
        rejects(&text, "E3003", "(");
    }
    // Misspelled block words.
    rejects("اذا س\n اطبع(\"أ\")\nأنهاء اذا", "E3001", "أنهاء");
    rejects("اذا س\nوآلا\nانهاء اذا", "E3001", "وآلا");
    rejects_all(
        "لكل س في ص\nاذا س\nأنهاء لكل",
        &[("E3001", "أنهاء"), ("E3002", "أنهاء لكل")],
    );
}

/// Everything in docs/grammar.md parses.
#[test]
fn parses_the_mvp_grammar() {
    let fixture = std::fs::read_to_string("examples/grades.aql").unwrap();
    let programs = [
        fixture.as_str(),
        "متغير س: عدد؟ = لاشيء\nمتغير درجة؟ = درجات[\"يوسف\"]\nثابت ص? = 1",
        "متغير عمر: عدد = ادخل(\"العمر: \") والا 0",
        "متغير س: قائمة<قائمة<عدد>؟>؟ = []\nمتغير ص: قائمة<عدد>= [1, 2، ٣]",
        "اذا س\nوإلا اذا ص و ليس ع\nولا إذا ل أو م\nوالا\nإنهاء اذا",
        "كرر 3 مرات\nانهاء كرر\nكرر س من 1 الى 5 بخطوة -2\nانهاء كرر",
        "دالة زد(مرجع س: عدد، ص: عدد = 1) -> نص؟\n س += 1\n ناتج\nانهاء دالة\nزد(مرجع رقم، ص = 2)",
        "طالما صحيح\n ب[0][1] = 100\n ب[0] += -(٥ - 3.5) * 2 % 3 / س\nانهاء طالما",
        "اطبع(\"المجموع {س + ص} و {{ {قائمة[0]}\"، خطأ)",
        "لكل student في students # mixed\nانهاء لكل",
    ];
    for text in programs {
        let parsed = aql::parse(&SourceFile::new("main.aql", text.into()));
        assert_eq!(parsed.diagnostics, [], "{text}");
    }
}

/// Shows an expression with its grouping made explicit.
fn grouped(text: &str) -> String {
    fn show(expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::Integer(text) | ExprKind::Decimal(text) | ExprKind::Name(text) => {
                text.clone()
            }
            ExprKind::Unary { operator, operand } => format!("({operator:?} {})", show(operand)),
            ExprKind::Binary {
                operator,
                left,
                right,
                ..
            } => format!("({} {operator:?} {})", show(left), show(right)),
            ExprKind::Fallback { value, fallback } => {
                format!("({} ?? {})", show(value), show(fallback))
            }
            ExprKind::Index { list, index } => format!("{}[{}]", show(list), show(index)),
            other => format!("{other:?}"),
        }
    }
    let parsed = aql::parse(&SourceFile::new("main.aql", format!("س = {text}").into()));
    assert_eq!(parsed.diagnostics, [], "{text}");
    match &parsed.program.statements[0].kind {
        StatementKind::Assign { value, .. } => show(value),
        other => panic!("{other:?}"),
    }
}

#[test]
fn groups_operators_by_strength() {
    for (text, expected) in [
        ("1 + 2 * 3 - 4", "((1 Add (2 Multiply 3)) Subtract 4)"),
        ("(1 + 2) * 3", "((1 Add 2) Multiply 3)"),
        ("-a[0] * b", "((Negate a[0]) Multiply b)"),
        ("ليس a == b", "((Not a) Equal b)"),
        ("a < 1 == b > 2", "((a Less 1) Equal (b Greater 2))"),
        ("a او b و c", "(a Or (b And c))"),
        ("a و b == c + 1", "(a And (b Equal (c Add 1)))"),
        ("a والا b ولا c او d", "(a ?? (b ?? (c Or d)))"),
        ("- - 1 - -1", "((Negate (Negate 1)) Subtract (Negate 1))"),
    ] {
        assert_eq!(grouped(text), expected, "{text}");
    }
}

fn kinds(text: &str) -> Vec<TokenKind> {
    let (tokens, errors) = lexer::lex(text);
    assert_eq!(errors, [], "{text}");
    tokens.into_iter().map(|token| token.kind).collect()
}

/// Gate 2: spelling and digit variants give the same tokens.
#[test]
fn variants_share_one_token_stream() {
    use Keyword::*;
    let word = TokenKind::Keyword;
    let name = |text: &str| TokenKind::Identifier(text.to_string());
    let number = |text: &str| TokenKind::Integer(text.to_string());
    let expected = vec![
        word(If),
        name("س"),
        TokenKind::GreaterEqual,
        number("50"),
        word(Or),
        name("ص"),
        TokenKind::Newline,
        word(Else),
        TokenKind::Newline,
        word(End),
        word(If),
        TokenKind::End,
    ];
    for text in [
        "اذا س >= 50 او ص\nوالا\nانهاء اذا",
        "إذا س >= ٥٠ أو ص\r\nوإلا\r\nإنهاء إذا",
        "اذا\tس>=٥0 أو ص # ملاحظة\nولا\nانهاء إذا",
    ] {
        assert_eq!(kinds(text), expected, "{text}");
    }
    assert_eq!(kinds("ف(١٢.٥، 1)؟"), kinds("ف(12.5, ١)?"));

    // Whole words only, and OR is not the alternative keyword.
    assert_ne!(kinds("ولا"), kinds("او"));
    for text in [
        "ولادة",
        "اذان",
        "والا_",
        "وا",
        "اوّل",
        "فيل",
        "احمد",
        "أحمد",
        "ألا",
    ] {
        assert_eq!(kinds(text), [name(text), TokenKind::End]);
    }
}

#[test]
fn identifiers_follow_unicode() {
    for text in ["_", "س٣", "student_عمر", "مُدَرِّس", "س\u{301}", "℘", "é"] {
        let expected = TokenKind::Identifier(text.to_string());
        assert_eq!(kinds(text), [expected, TokenKind::End]);
    }
    for text in ["\u{345}", "\u{301}س", "²", "🧪", "۵"] {
        let (_, errors) = lexer::lex(text);
        assert_eq!(errors.len(), 1, "{text}");
        assert_eq!(errors[0].code, "E4001", "{text}");
    }
    rejects("س² = 1", "E4001", "²");
}

#[test]
fn offers_safe_replacements() {
    for (text, fixed) in [
        ("أطبع(\"س\")", "اطبع(\"س\")"),
        ("آلى = 1\nأذا س", "آلى = 1\nاذا س"),
        ("س = ٢٫٥", "س = ٢.٥"),
        ("طالما س\nانهاء\n", "طالما س\nانهاء طالما\n"),
        ("س\u{200F} = 1", "س = 1"),
    ] {
        let parsed = check(text).unwrap_err();
        let edit = parsed.iter().find_map(|error| error.replacement.as_ref());
        let edit = edit.unwrap_or_else(|| panic!("{text}: {parsed:?}"));
        let mut result = text.to_string();
        result.replace_range(edit.span.start..edit.span.end, &edit.text);
        assert_eq!(result, fixed);
    }
}

#[test]
fn counts_editor_columns_in_utf16() {
    let text = "\u{FEFF}س\r\n🧪 أ\u{301};";
    let source = SourceFile::new("main.aql", text.into());
    let at = text.find(';').unwrap();
    let person = source.position(at);
    let editor = source.position_utf16(at);
    assert_eq!((person.line, person.column), (2, 5));
    assert_eq!((editor.line, editor.column), (1, 5));
    assert_eq!(source.position_utf16(0).column, 0);
    assert_eq!(source.position(text.len() + 9).column, 6);
}

/// Hostile input must end with a diagnostic, not a crash or a long wait.
#[test]
fn limits_nesting_and_length() {
    let many = 100_000;
    for text in [
        format!("س = {}", "(".repeat(many)),
        format!("س = {}1", "-".repeat(many)),
        format!("س = {}", "[".repeat(many)),
        format!("س = {}", "ف(".repeat(many)),
        format!("س = 1{}", " + 1".repeat(many)),
        format!("س = 1{}", " والا 1".repeat(many)),
        format!("س = ا{}", "[0]".repeat(many)),
        format!("س = {}ا", "س.".repeat(many)),
        format!("{}ا = 1", "س[0].".repeat(many)),
        format!("متغير س: {}", "قائمة<".repeat(many)),
        "طالما س\n".repeat(many),
        format!("اذا س\n{}", "والا اذا س\n".repeat(many)),
        format!("اطبع(\"{{{}}}\")", "(".repeat(many)),
    ] {
        let errors = check(&text).unwrap_err();
        let codes: Vec<_> = errors.iter().map(|error| error.code).collect();
        assert_eq!(
            codes,
            ["E3007"],
            "{}",
            text.chars().take(30).collect::<String>()
        );
    }
    // Within the limits.
    let text = format!("س = {}1{}", "(".repeat(60), ")".repeat(60));
    check(&format!("متغير {text}")).unwrap();
}

/// Gate 3: names, constants and types.
#[test]
fn checks_names_and_types() {
    for text in [
        "متغير س = 5\nمتغير ص: عشري = س\nص = 3\nص += س",
        "ثابت احمد = 1\nثابت أحمد = \"نص\"\nاطبع(احمد + 1)\nاطبع(أحمد == \"\")",
        "متغير س = 1 < 2.5 و صحيح == ليس خطأ",
        "متغير س: عدد = -9223372036854775808",
        "متغير س = 7 % 2.5 * -1",
    ] {
        check(text).expect(text);
    }
    for (text, code, at) in [
        ("اطبع(س)", "E2001", "س"),
        ("س = 1", "E2001", "س"),
        ("س += 1", "E2001", "س"),
        ("متغير س = س", "E2001", "س"),
        ("اطبع(س)\nمتغير س = 1", "E2001", "س"),
        ("ثابت احمد = 1\nاطبع(أحمد)", "E2001", "أحمد"),
        ("متغير س = 1\nمتغير س = 2", "E2002", "س"),
        ("ثابت س = 1\nس = 2", "E2003", "س"),
        ("ثابت س = 1\nس += 2", "E2003", "س"),
        ("اطبع(1 + \"أ\")", "E1001", "\"أ\""),
        ("اطبع(\"أ\" + \"ب\")", "E1001", "\"أ\""),
        ("اطبع(صحيح + 1)", "E1001", "صحيح"),
        ("اطبع(-صحيح)", "E1001", "صحيح"),
        ("اطبع(ليس 1)", "E1001", "1"),
        ("اطبع(1 و صحيح)", "E1001", "1"),
        ("اطبع(1 == \"1\")", "E1001", "=="),
        ("اطبع(1 == صحيح)", "E1001", "=="),
        ("اطبع(\"أ\" < \"ب\")", "E1001", "<"),
        ("اطبع(صحيح >= خطأ)", "E1001", ">="),
        ("اطبع(1 + اطبع(2))", "E1001", "اطبع"),
        ("متغير س: عدد = 2.5", "E1002", "2.5"),
        ("متغير س: عدد = 4 / 2", "E1002", "4 / 2"),
        ("متغير س: منطقي = 1", "E1002", "1"),
        ("متغير س = 1\nس = \"أ\"", "E1002", "\"أ\""),
        ("متغير س = 1\nس += 0.5", "E1002", "س += 0.5"),
        ("متغير س: عدد = (1.5 + 2) * 3", "E1002", "(1.5 + 2) * 3"),
        ("اطبع(((1 < 2) == صحيح) + 1)", "E1001", "((1 < 2) == صحيح)"),
        ("متغير س = 1\nاطبع(س(2))", "E5001", "س"),
        ("متغير س = اطبع", "E5001", "اطبع"),
        ("متغير س = عدد", "E5001", "عدد"),
        (
            "متغير س = 1\nمتغير س = \"أ\"\nس = \"ب\"\nاطبع(س == \"أ\")",
            "E2002",
            "س",
        ),
        ("اطبع(9223372036854775808)", "E1003", "9223372036854775808"),
        (
            "اطبع(-9223372036854775809)",
            "E1003",
            "-9223372036854775809",
        ),
        ("متغير س: رقم = 1", "E1004", "رقم"),
        ("متغير س: عدد<نص> = 1", "E1004", "عدد<نص>"),
    ] {
        rejects(text, code, at);
    }
    // One mistake is not reported again where its result is used.
    rejects(
        "متغير س = مجهول + 1\nمتغير ص: نص = س * 2\nاطبع(ليس س)",
        "E2001",
        "مجهول",
    );
    // Independent mistakes are all reported.
    rejects_all(
        "متغير س: عدد = \"أ\"\nاطبع(ص)\nس = صحيح",
        &[("E1002", "\"أ\""), ("E2001", "ص"), ("E1002", "صحيح")],
    );
}

/// Phase 4: functions, blocks, conversions and absence.
#[test]
fn checks_functions_and_blocks() {
    for text in [
        "دالة ف(س: عدد)\n اذا س > 1\n  ناتج 1\n انهاء اذا\n ناتج ف(س + 1)\nانهاء دالة\nاطبع(ف(1) + 1)",
        "دالة أ() -> عدد\n ناتج ب()\nانهاء دالة\nدالة ب()\n ناتج أ()\nانهاء دالة",
        "دالة أ(س: عدد)\n أ(س)\n ناتج\nانهاء دالة\nأ(1)",
        "دالة أ() -> عدد\n طالما صحيح\n انهاء طالما\nانهاء دالة",
        "دالة أ() -> عشري؟\n ناتج 1\nانهاء دالة",
        // An inner block has names of its own, and a function sees none outside.
        "متغير س = 1\nاذا س == 1\n متغير س = \"أ\"\n اطبع(س == \"أ\")\nانهاء اذا\nس = 2",
        "دالة ف(س: عدد)\n متغير ص = س\nانهاء دالة\nمتغير ص = \"أ\"",
        "متغير طول = طول(\"أ\")\nاطبع(طول + طول(\"ب\"))",
        "متغير س: حرف = 'س'\nمتغير ص = 'أ' == س\nمتغير ع = [س، \"ب\"]\nمتغير ل: قائمة<حرف؟> = ['ب'، لاشيء، س]\nاطبع('\\''، '\\n'، '\\\\')",
        // Checked access.
        "متغير س: عدد؟ = 1\nاطبع(س + 1)",
        "دالة ف(س: عدد؟)\n اذا س != لاشيء و س > 1\n  ناتج س + 1\n انهاء اذا\n ناتج 0\nانهاء دالة",
        "دالة ف(س: عدد؟)\n اذا س == لاشيء او س > 1\n  ناتج 0\n انهاء اذا\n ناتج س + 1\nانهاء دالة",
        "دالة ف(س: عدد؟)\n اذا ليس (س != لاشيء)\n  س = 5\n انهاء اذا\n ناتج س + 1\nانهاء دالة",
        "دالة ف(س: عدد؟)\n طالما س == لاشيء\n  س = عدد(\"1\")\n انهاء طالما\n ناتج س + 1\nانهاء دالة",
        "دالة ف(س: عدد؟)\n اذا س != لاشيء\n  اطبع(س والا 0)\n  اطبع(س == لاشيء)\n انهاء اذا\nانهاء دالة",
        "متغير س = ادخل_تلقائيا() والا 0\nاطبع(س)\nمتغير ص = عدد(س) والا 0",
        "متغير س = عدد(\"5\")\nمتغير ص: عشري = ادخل() والا 0",
    ] {
        check(text).expect(text);
    }
    let maybe = "دالة ف(س: عدد؟)\n";
    let reference = "دالة زد(مرجع س: عدد)\n س += 1\nانهاء دالة\n";
    let add = "دالة جمع(أول: عدد، ثان: عدد = 1)\n ناتج أول + ثان\nانهاء دالة\n";
    for (before, text, code, at) in [
        ("", "ناتج 5", "E3009", "ناتج"),
        ("", "اذا 1\nانهاء اذا", "E1001", "1"),
        ("", "طالما \"أ\"\nانهاء طالما", "E1001", "\"أ\""),
        ("", "كرر 2.5 مرات\nانهاء كرر", "E1002", "2.5"),
        ("", "كرر س من 1 الى 2 بخطوة 0.5\nانهاء كرر", "E1002", "0.5"),
        ("", "كرر س من 1 الى 2\n س = 1\nانهاء كرر", "E2003", "س"),
        ("", "كرر س من 1 الى 2\nانهاء كرر\nاطبع(س)", "E2001", "س"),
        ("", "اذا صحيح\n متغير س = 1\nانهاء اذا\nاطبع(س)", "E2001", "س"),
        ("متغير س = 1\n", "دالة ف()\n ناتج س\nانهاء دالة", "E2001", "س"),
        // Results.
        ("", "دالة ف() -> عدد\nانهاء دالة", "E5006", "ف"),
        ("", "دالة ف(س: عدد)\n اذا س > 1\n  ناتج 1\n انهاء اذا\nانهاء دالة", "E5006", "ف"),
        ("", "دالة ف(س: عدد)\n طالما س > 1\n  ناتج 1\n انهاء طالما\nانهاء دالة", "E5006", "ف"),
        ("", "دالة ف() -> عدد\n ناتج\nانهاء دالة", "E5006", "ناتج"),
        ("", "دالة ف() -> عدد\n ناتج \"أ\"\nانهاء دالة", "E1002", "\"أ\""),
        ("", "دالة ف(س: عدد)\n اذا س > 1\n  ناتج 1\n انهاء اذا\n ناتج 1.5\nانهاء دالة", "E1002", "1.5"),
        ("", "دالة ف(س: عدد)\n ناتج ف(س) + 1\nانهاء دالة", "E5007", "ف"),
        ("", "دالة ف()\nانهاء دالة\nاطبع(ف())", "E1001", "ف"),
        ("", "دالة ف()\nانهاء دالة\nدالة ف()\nانهاء دالة", "E2002", "ف"),
        ("", "دالة طول()\nانهاء دالة", "E2002", "طول"),
        ("", "دالة ف(س: عدد، س: عدد)\nانهاء دالة", "E2002", "س"),
        // Arguments.
        (add, "اطبع(جمع())", "E5002", "جمع"),
        (add, "اطبع(جمع(ثان = 2))", "E5002", "جمع"),
        (add, "اطبع(جمع(1، 2، 3))", "E5003", "3"),
        (add, "اطبع(جمع(1، ثالث = 3))", "E5003", "ثالث"),
        (add, "اطبع(جمع(أول = 1، 2))", "E5003", "2"),
        (add, "اطبع(جمع(1، أول = 2))", "E5004", "أول"),
        (add, "اطبع(جمع(\"أ\"))", "E1002", "\"أ\""),
        (add, "متغير س = 1\nاطبع(جمع(مرجع س))", "E5005", "س"),
        (add, "جمع", "E3001", ""),
        ("", "دالة ف(س: عدد = 1، ص: عدد)\nانهاء دالة", "E5008", "ص"),
        ("", "دالة ف(س: عدد = ص)\nانهاء دالة", "E5008", "ص"),
        ("", "دالة ف(س: عدد = \"أ\")\nانهاء دالة", "E1002", "\"أ\""),
        (reference, "متغير س = 1\nزد(س)", "E5005", "س"),
        (reference, "زد(5)", "E5005", "5"),
        (reference, "ثابت س = 1\nزد(مرجع س)", "E2003", "س"),
        (reference, "متغير س = 1.5\nزد(مرجع س)", "E5005", "س"),
        (reference, "كرر س من 1 الى 2\n زد(مرجع س)\nانهاء كرر", "E2003", "س"),
        ("دالة ف(مرجع أ: عدد، مرجع ب: عدد)\nانهاء دالة\n", "متغير س = 1\nف(مرجع س، مرجع س)", "E5005", "س"),
        // Conversions and fallbacks.
        ("", "اطبع(5 والا 3)", "E1006", "5"),
        ("", "متغير س = عدد(\"1\") والا \"أ\"", "E1002", "\"أ\""),
        ("", "متغير س = عدد(\"1\") والا 1.5", "E1002", "1.5"),
        ("", "اطبع(1 + ادخل())", "E1001", "ادخل()"),
        ("", "متغير س = ادخل_تلقائيا()\nاطبع(س + 1)", "E1001", "س"),
        ("", "متغير س = ادخل_تلقائيا()\nاطبع(س == 1)", "E1001", "=="),
        ("", "اطبع(عدد(صحيح))", "E1001", "صحيح"),
        ("", "اطبع(منطقي(1))", "E1001", "1"),
        ("", "اطبع(طول(5))", "E1001", "5"),
        ("", "اطبع(عدد())", "E5002", "عدد"),
        ("", "متغير س: عدد = 'أ'", "E1002", "'أ'"),
        ("", "متغير س: حرف = 'أب'", "E1002", "'أب'"),
        ("", "متغير س: حرف = \"\"", "E1002", "\"\""),
        ("", "متغير س: حرف = \"{1}\"", "E1002", "\"{1}\""),
        ("", "متغير س = 'أ'\nمتغير ص: حرف = س", "E1002", "س"),
        ("متغير ح: حرف = 'أ'\n", "اطبع(ح == 'أب')", "E1001", "=="),
        ("متغير ح: حرف = 'أ'\n", "اطبع([ح، 'أب'])", "E1002", "'أب'"),
        ("", "اطبع('أ\")", "E4004", "'أ\")"),
        ("", "اطبع('{\"س'}\")", "E4006", "{"),
        // Absence.
        ("", "متغير س = لاشيء", "E1005", "لاشيء"),
        ("", "متغير س؟ = لاشيء", "E1005", "لاشيء"),
        ("", "متغير س: عدد = لاشيء", "E1005", "لاشيء"),
        ("", "متغير س = 1\nاطبع(س == لاشيء)", "E1001", "س"),
        ("", "متغير س: عدد؟ = لاشيء\nاطبع(س)", "E1005", "س"),
        ("", "متغير س؟ = عدد(\"1\")\nاطبع(س + 1)", "E1005", "س"),
        ("", "متغير س؟ = عدد(\"1\")\nاطبع(\"{س}\")", "E1005", "س"),
        (maybe, " ناتج س + 1\nانهاء دالة", "E1005", "س"),
        (maybe, " اذا س != لاشيء او صحيح\n  اطبع(س)\n انهاء اذا\nانهاء دالة", "E1005", "س"),
        (maybe, " اذا س != لاشيء\n  س = لاشيء\n  اطبع(س)\n انهاء اذا\nانهاء دالة", "E1005", "س"),
        (maybe, " اذا س != لاشيء\n  كرر 2 مرات\n   اطبع(س)\n   س = لاشيء\n  انهاء كرر\n انهاء اذا\nانهاء دالة", "E1005", "س"),
    ] {
        let program = format!("{before}{text}");
        let errors = check(&program).expect_err(&program);
        let found: Vec<_> = errors
            .iter()
            .map(|error| (error.code, &program[error.span.unwrap().start..error.span.unwrap().end]))
            .collect();
        if code == "E3001" {
            assert_eq!(found[0].0, code, "{program}");
        } else {
            assert_eq!(found, [(code, at)], "{program}");
        }
    }
    // Lists.
    for (text, code, at) in [
        ("متغير س = []", "E1005", "[]"),
        ("متغير س = [[]، []]", "E1005", "[[]، []]"),
        ("متغير س = [لاشيء]", "E1005", "[لاشيء]"),
        ("اطبع(طول([]))", "E1005", "[]"),
        ("لكل س في []\nانهاء لكل", "E1005", "[]"),
        ("دالة ف()\n ناتج []\nانهاء دالة", "E1005", "[]"),
        ("متغير س = [1، \"أ\"]", "E1002", "\"أ\""),
        ("متغير س: قائمة<عدد> = [1، 2.5]", "E1002", "[1، 2.5]"),
        ("متغير س: قائمة<عدد> = [\"أ\"]", "E1002", "[\"أ\"]"),
        ("متغير س: قائمة<عدد> = 5", "E1002", "5"),
        ("متغير س: قائمة = [1]", "E1004", "قائمة"),
        ("متغير س: قائمة<رقم> = [1]", "E1004", "رقم"),
        ("متغير س = [1]\nمتغير ص: قائمة<عشري> = س", "E1002", "س"),
        ("متغير س = [1]\nاطبع(س[1.0])", "E1002", "1.0"),
        ("متغير س = [1]\nاطبع(س[\"يوسف\"])", "E1002", "\"يوسف\""),
        ("متغير س = \"أب\"\nاطبع(س[0])", "E1001", "س"),
        ("متغير س = [1]\nاطبع(س[0][0])", "E1001", "س[0]"),
        ("متغير س = [1]\nس[0] = \"أ\"", "E1002", "\"أ\""),
        ("متغير س = [1]\nس[0] += 0.5", "E1002", "س[0] += 0.5"),
        ("ثابت س = [1]\nس[0] = 2", "E2003", "س"),
        ("ص[0] = 2", "E2001", "ص"),
        ("لكل س في [1]\n س = 2\nانهاء لكل", "E2003", "س"),
        ("لكل س في 5\nانهاء لكل", "E1001", "5"),
        ("اطبع([1] == [1])", "E1001", "=="),
        ("اطبع([1] + [2])", "E1001", "[1]"),
        ("اطبع([1][0] والا 5)", "E1006", "[1][0]"),
        (
            "متغير س: قائمة<عدد؟> = [1]\nاطبع(س[0] + 1)",
            "E1005",
            "س[0]",
        ),
        (
            "متغير س: قائمة<عدد>؟ = [1]\nس = لاشيء\nس[0] = 1",
            "E1005",
            "س",
        ),
    ] {
        rejects(text, code, at);
    }
    // A list that can become absent while its element is being changed.
    let absent = "دالة امسح(مرجع ق: قائمة<عدد>؟) -> عدد\n ق = لاشيء\n ناتج 0\nانهاء دالة\n\
                  متغير س: قائمة<عدد>؟ = [1، 2]\n";
    for change in [
        "س[0] = امسح(مرجع س)",
        "س[امسح(مرجع س)] += 1",
        "س[0] = س[امسح(مرجع س)]",
        "س[0] += 1 + امسح(مرجع س)",
    ] {
        rejects(&format!("{absent}{change}"), "E1005", "س");
    }
    // A call that changes the variable ends what was known about it.
    rejects(
        "دالة امسح(مرجع س: عدد؟)\n س = لاشيء\n ناتج صحيح\nانهاء دالة\n\
         متغير س: عدد؟ = 1\nاذا س != لاشيء و امسح(مرجع س) و 1 < س\nانهاء اذا",
        "E1005",
        "س",
    );
}

#[test]
fn suggests_similar_names() {
    let suggestion = |text: &str| {
        let error = check(text).unwrap_err().remove(0);
        error.replacement.map(|replacement| replacement.text)
    };
    for (text, expected) in [
        ("متغير المجموع = 1\nاطبع(المجموغ)", Some("المجموع")),
        ("متغير أحمد = 1\nاطبع(احمد)", Some("أحمد")),
        ("متغير س = 1\nاطبع(ص)", None),
        ("متغير المجموع = 1\nاطبع(العدد)", None),
        ("اطبغ(\"أ\")", Some("اطبع")),
        (
            "ثابت اسم = \"أ\"\nدالة ف(الاسم: نص)\nانهاء دالة\nف(الاسن = اسم)",
            Some("الاسم"),
        ),
        ("متغير س: عددد = 1", Some("عدد")),
    ] {
        assert_eq!(suggestion(text).as_deref(), expected, "{text}");
    }
}

#[test]
fn reports_many_errors_quickly() {
    let start = std::time::Instant::now();
    for line in ["; \n", "س(\n", "(1\n", "اذا\n والا والا\n", "انهاء\n"] {
        let source = SourceFile::new("main.aql", line.repeat(50_000).into());
        let errors = aql::parse(&source).diagnostics;
        assert!(!errors.is_empty(), "{line}");
        for error in &errors {
            error.render(&source);
        }
    }
    for line in [
        format!("س = [{}1]", "1<2<3,".repeat(100_000)),
        format!("اطبع(\"{}\")", "{ ".repeat(300_000)),
    ] {
        let source = SourceFile::new("main.aql", line.into());
        json::render(&aql::parse(&source).diagnostics, &source);
    }
    // Every unknown name is compared with the declared ones only up to a limit.
    let mut text = String::new();
    for index in 0..5000 {
        text += &format!("متغير اسم_طويل_{index} = 1\n");
    }
    for index in 0..5000 {
        text += &format!("اطبع(اسم_طويلة_{index})\n");
    }
    assert_eq!(check(&text).unwrap_err().len(), 5000);
    // Quadratic work took minutes here; linear work takes seconds.
    assert!(start.elapsed().as_secs() < 30, "{:?}", start.elapsed());
}

/// Random mixtures never panic and always give usable spans.
#[test]
fn survives_random_programs() {
    let words = [
        "اطبع",
        "ف",
        "دالة ف(س: عدد؟)\n",
        "دالة ف(مرجع س: عدد)\n",
        "صنف ك\nس: عدد\n",
        "صنف ك\nخاص ثابت س: ك\nانهاء صنف\n",
        "قراءة\nناتج القيمة\nانهاء قراءة\n",
        "تعديل(ص)\nالقيمة = ص\nانهاء تعديل\n",
        "انهاء خاصية\n",
        "انهاء صنف\n",
        "س.",
        "ك(1)",
        "انهاء دالة\n",
        "انهاء اذا\n",
        "عدد(",
        "ادخل()",
        "لاشيء",
        "'س'",
        "'",
        "س",
        "(",
        ")",
        "[",
        "]",
        "،",
        "=",
        "+=",
        "<",
        ">=",
        ">",
        "؟",
        ":",
        "->",
        "-",
        "+",
        "\n",
        "\r\n",
        " ",
        "اذا",
        "والا",
        "انهاء",
        "كرر",
        "من",
        "الى",
        "مرات",
        "لكل",
        "في",
        "دالة",
        "ناتج",
        "متغير",
        "مرجع",
        "ليس",
        "و",
        "س = ",
        "متغير س = 1\n",
        "و",
        "%",
        "\"أ\"",
        "\"{س}\"",
        "\"{",
        "}",
        "\"",
        "٥",
        "1.5",
        ".",
        "🧪",
        "\u{202E}",
        "\\",
        "#",
        "إلى",
        "\u{FEFF}",
        "\r",
    ];
    let mut state = 57u64;
    for round in 0..20_000 {
        let mut text = String::new();
        for _ in 0..round % 40 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            text.push_str(words[(state >> 33) as usize % words.len()]);
            if state >> 32 & 1 == 0 {
                text.push(' ');
            }
        }
        let source = SourceFile::new("main.aql", text.clone().into());
        let checked = aql::check(&source);
        if let Ok(program) = &checked {
            aql::cgen::emit(program, &source);
        }
        if let Err(errors) = checked {
            assert!(!errors.is_empty(), "{text:?}");
            for error in errors {
                let span = error.span.unwrap();
                assert!(
                    text.get(span.start..span.end).is_some(),
                    "{text:?}: {error:?}"
                );
                error.render(&source);
            }
        }
    }
}

#[test]
fn rejects_invalid_utf8_at_its_position() {
    let mut bytes = "اطبع(\"أ".as_bytes().to_vec();
    bytes.extend([0xFF, b'"', b')']);
    let source = SourceFile::new("main.aql", bytes);
    let errors = aql::check(&source).unwrap_err();
    assert_eq!(
        (errors[0].code, errors[0].span),
        ("E4003", Some(Span::new(12, 13)))
    );
    assert_eq!(source.position(12).column, 8);
}

#[test]
fn renders_line_and_scalar_column() {
    let text = "\u{FEFF}\r\n\"🧪أ\" ;";
    let source = SourceFile::new("مجلد/ma\u{202E}in.aql", text.into());
    let errors = aql::check(&source).unwrap_err();
    assert_eq!(errors[0].code, "E3001");
    assert_eq!(
        errors[1].render(&source),
        "خطأ [E4001] في مجلد/maU+202Ein.aql، السطر 2، العمود 6\n\
         الرمز «;» غير معروف أو غير مدعوم في هذا الإصدار.\n"
    );
    let first_line = SourceFile::new("main.aql", "\u{FEFF};".into());
    assert_eq!(first_line.position(3).column, 1);
}

#[test]
fn json_describes_every_field() {
    let text = "\"\u{202E}\n🧪";
    let source = SourceFile::new("a\"\\\n.aql", text.into());
    let mut errors = aql::check(&source).unwrap_err();
    errors.truncate(1);
    errors[0] = errors[0]
        .clone()
        .with_related(Span::new(5, 9), "ص\u{1}")
        .with_replacement(Span::new(0, 1), "");
    let hint = "أضف علامة الاقتباس \\\" في نهاية النص.";
    assert_eq!(
        json::render(&errors, &source),
        format!(
            "[{{\"code\":\"E4004\",\"severity\":\"error\",\"file\":\"a\\\"\\\\\\u000a.aql\",\
             \"range\":{{\"start\":{{\"offset\":0,\"line\":1,\"column\":1}},\"end\":{{\"offset\":4,\"line\":1,\"column\":3}}}},\
             \"message\":\"بدأ النص بعلامة اقتباس، لكنه لم يُغلق قبل نهاية السطر.\",\
             \"related\":{{\"message\":\"ص\\u0001\",\"range\":{{\"start\":{{\"offset\":5,\"line\":2,\"column\":1}},\"end\":{{\"offset\":9,\"line\":2,\"column\":2}}}}}},\
             \"hint\":\"{hint}\",\
             \"replacement\":{{\"range\":{{\"start\":{{\"offset\":0,\"line\":1,\"column\":1}},\"end\":{{\"offset\":1,\"line\":1,\"column\":2}}}},\"text\":\"\"}}}}]\n"
        )
    );
    assert_eq!(json::render(&[], &source), "[]\n");
}
