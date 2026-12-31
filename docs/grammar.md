# 3aql grammar

Version 0.7, for the current language. The compiler runs everything here.

Version history: 0.1 (Phase 1) one `اطبع("...")` statement; 0.2 (Phase 2) the full MVP syntax; 0.3 (Phase 3) the same syntax, with the meaning of values and operators below; 0.4 (Phase 4) character literals, and the meaning of functions, input and `والا`; 0.5 (Phase 5) lists and `لكل`. Two choices of the owner were added to 0.5: single and double quotes mean the same, and `إلى` is accepted. 0.6 (Phase 7) classes and the property dot. 0.7 (Phase 8) accessors that only do what happens without them.

Notation: `{x}` zero or more, `[x]` optional, `a | b` choice, quoted text literal, `NL` a line end.

## Source text

- UTF-8, read in logical order. One byte order mark at the start is ignored.
- Lines end with LF or CRLF. Inside `(` `)` and `[` `]` line ends are ignored.
- Spaces and tabs separate tokens. Indentation has no meaning.
- `#` starts a comment that runs to the end of the line.
- Bidirectional control characters (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069) are rejected outside strings and comments.

## Tokens

```text
identifier = (XID_Start | "_") { XID_Continue }     Unicode 15.0
integer    = digit { digit }
decimal    = digit { digit } "." digit { digit }
digit      = "0".."9" | "٠".."٩"
text       = '"' { part } '"' | "'" { part } "'"
part       = character | escape | "{{" | "}}" | "{" expression "}"
escape     = '\"' | "\'" | '\\' | '\n'
```

- Identifiers are compared by exact spelling, with no normalization. `احمد` and `أحمد` are different names.
- Both digit sets mean the same and may be mixed. A letter directly after a number is an error.
- `"` and `'` mean the same, and a text ends with the one it started with. The other one can be used inside it, also inside `{ }`: `"{س والا 'لا يوجد'}"`.
- A text ends on the line where it begins. The expression inside `{ }` cannot contain `}`, a comment, or the quote around the text.
- `,` and `،` are the same token. So are `?` and `؟`.

## Reserved words

| Word | Also accepted |
|---|---|
| `اذا` | `إذا` |
| `والا` | `وإلا`، `ولا` |
| `انهاء` | `إنهاء` |
| `او` | `أو` |
| `الى` | `إلى` |
| `متغير` `ثابت` `طالما` `كرر` `مرات` `من` `بخطوة` `لكل` `في` `دالة` `صنف` `ناتج` `مرجع` `و` `ليس` `صحيح` `خطأ` `لاشيء` | |

Only whole words match: `ولادة` is an ordinary identifier. `خاص`, `عام`, `خاصية`, `قراءة`, `تعديل` and `القيمة` have a meaning only inside a class, and are ordinary names everywhere else. Type names and built-in functions such as `عدد`, `اطبع` and `طول` are ordinary identifiers in the grammar.

## Statements

```text
program     = { [ statement ] NL }
statement   = declaration | assignment | call | return
            | if | while | repeat | foreach | function | class
block       = NL { [ statement ] NL }

declaration = ("متغير" | "ثابت") identifier [ ":" type | "؟" ] "=" expression
assignment  = target ("=" | "+=") expression
target      = path
return      = "ناتج" [ expression ]

if          = "اذا" expression block
              { "والا" "اذا" expression block }
              [ "والا" block ]
              "انهاء" "اذا"
while       = "طالما" expression block "انهاء" "طالما"
repeat      = "كرر" expression "مرات" block "انهاء" "كرر"
            | "كرر" identifier "من" expression "الى" expression
              [ "بخطوة" expression ] block "انهاء" "كرر"
foreach     = "لكل" identifier "في" expression block "انهاء" "لكل"
function    = "دالة" identifier "(" [ parameter { "," parameter } ] ")"
              [ "->" type ] block "انهاء" "دالة"
parameter   = [ "مرجع" ] identifier ":" type [ "=" expression ]

class       = "صنف" identifier NL { [ property ] NL } "انهاء" "صنف"
property    = [ "خاص" | "عام" ] [ "ثابت" ] identifier ":" type
              [ NL { [ accessor ] NL } "انهاء" "خاصية" ]
accessor    = "قراءة" block "انهاء" "قراءة"
            | "تعديل" "(" identifier ")" block "انهاء" "تعديل"

type        = identifier [ "<" type ">" ] [ "؟" ]
```

Functions and classes are defined only at the top level of a file.

## Expressions

```text
expression  = or [ "والا" expression ]
or          = and { "او" and }
and         = equality { "و" equality }
equality    = order [ ("==" | "!=") order ]
order       = sum [ ("<" | "<=" | ">" | ">=") sum ]
sum         = product { ("+" | "-") product }
product     = unary { ("*" | "/" | "%") unary }
unary       = ("-" | "ليس") unary | postfix
postfix     = primary { index } | path
path        = { identifier { index } "." } last
last        = identifier { index } | call { index } | "(" expression ")" { index }
index       = "[" expression "]"
primary     = integer | decimal | text | "صحيح" | "خطأ" | "لاشيء"
            | identifier | call | list | "(" expression ")"
call        = identifier "(" [ argument { "," argument } ] ")"
argument    = [ identifier "=" ] ( expression | "مرجع" identifier )
list        = "[" [ expression { "," expression } ] "]"
```

- `ليس` binds tightly: `ليس س == ص` means `(ليس س) == ص`.
- Chained comparisons such as `1 < س < 5` are an error (E3006).

## Values and operators

| Type | Values | Printed as |
|---|---|---|
| `عدد` | Whole numbers from -9223372036854775808 to 9223372036854775807 | `25` |
| `عشري` | 64-bit binary floating point, always finite | The shortest digits that read back as the same value: `2.5`, `3.0`, `1e+16` |
| `منطقي` | `صحيح`, `خطأ` | The word |
| `نص` | UTF-8 text | As it is |
| `حرف` | One Unicode character: `متغير س: حرف = "س"` | As it is |
| `قائمة<T>` | Any number of values of type `T`: `[1، 2، 3]` | `[1، 2، 3]`, with texts and characters in quotes |
| A class | An object: one value for each property | Not directly |
| `T؟` | A value of type `T`, or `لاشيء` | Not directly: see "Values that may be absent" |

| Operators | Operands | Result |
|---|---|---|
| `+` `-` `*` `%` | Two numbers | `عدد` when both are `عدد`, otherwise `عشري` |
| `/` | Two numbers | Always `عشري`: `6 / 2` is `3.0` |
| `==` `!=` | Two numbers, or two values of the same type | `منطقي` |
| `<` `<=` `>` `>=` | Two numbers | `منطقي` |
| `و` `او` `ليس` | `منطقي` | `منطقي` |

- A text is a `نص`. Where a `حرف` is needed, a text written with exactly one character is that `حرف`; this is decided when the program is built. So `ح == "س"` works when `ح` is a `حرف`. A vowel mark counts as a character of its own.
- When `عدد` meets `عشري`, it is first converted to `عشري`. Above 2^53 the nearest `عشري` is used. `عشري` never becomes `عدد` by itself.
- `%` takes the sign of its left side: `-7 % 3` is `-1`.
- Operands are evaluated from left to right. The right side of `و` and `او` is skipped when the left side decides the result.
- Texts are equal when their characters are exactly the same. Their order and `+` between them are not defined.
- A result outside the range, or a division by zero, stops the program with an R1xxx error.

A declaration without a type takes the type of its value, and the type never changes. A name exists from the statement after its declaration, and is declared once in its scope. `س += ص` means `س = س + ص`.

## Blocks

- Every block is a scope. A name declared inside it ends with it, and may repeat a name from outside, which it hides.
- Conditions must be `منطقي`.
- `كرر ن مرات` evaluates `ن` once. Zero does nothing and a negative number stops the program.
- `كرر س من أ الى ب بخطوة ج` evaluates `أ`, `ب` and `ج` once, in that order, and includes `ب` when the steps reach it. The step is 1 by default. A step that points away from `ب` does nothing, and a zero step stops the program. All three are `عدد`. The program cannot assign to `س`.

## Functions

- A function can be called before its definition. It sees its parameters and its own variables, not the variables outside it.
- A parameter is a copy: changing it does not change the caller's variable. A `مرجع` parameter is the caller's variable itself. The word is written in the definition and in the call, the variable must have exactly the same type, and one call cannot pass the same variable twice this way.
- Arguments are evaluated in the order written. Named arguments come after the others.
- A default value contains no names or calls. Parameters with defaults come last. A function has at most 64 parameters.
- Without `->`, the first `ناتج` with a value gives the result type. A function that calls itself before that point must write its type. A function without a value has no result and cannot be used inside an expression.
- When there is a result, every way through the function must reach `ناتج`. `طالما صحيح` counts as never ending.
- A name directly before `(` is always a function, so a variable can be called `طول` and `طول("أ")` still works. A program cannot define a function with the name of a built-in one.

| Built-in | Gives |
|---|---|
| `اطبع(...)` | Prints the values with spaces between them, then a line end |
| `اكتب(...)` | The same without the line end |
| `ادخل()`, `ادخل("...")` | One line of input as `نص`, after printing the message |
| `ادخل_تلقائيا()` | One line as `عدد`, `عشري` or `نص`, whichever fits first |
| `طول(...)` | Number of Unicode characters in a `نص`, or of elements in a list |
| `نص(...)` | The text `اطبع` would print |
| `عدد(...)` | From `نص`, or from `عشري` by dropping the fraction |
| `عشري(...)` | From `نص` or `عدد` |
| `منطقي(...)`, `حرف(...)` | From a `نص` that is `صحيح` or `خطأ`, or one character |

- `ادخل` directly after a written type reads a number: `متغير س: عدد = ادخل() والا 0`. The same holds for `عشري`, and through `والا`. Everywhere else it gives the line as it is, without its line end.
- A text is a number when it has an optional sign, digits of either set, and for `عشري` an optional point followed by digits. Spaces around it are ignored.
- The value of `ادخل_تلقائيا` can be printed or converted. Arithmetic and comparisons need `عدد(...)`, `عشري(...)` or `نص(...)` first.

## Lists

- Elements are numbered from 0. An index is a `عدد`; below 0 or from the length up it stops the program with R2001. `والا` does not catch this.
- All elements have one type. `[1، 2.5]` holds `عشري` values, and `[1، لاشيء]` holds `عدد؟` values. A list written directly where a type is known takes that type: `متغير س: قائمة<عشري> = [1، 2]`. An existing `قائمة<عدد>` never becomes a `قائمة<عشري>`.
- `[]` needs a type from its surroundings.
- A list behaves as a value. After `ب = أ`, changing `ب` does not change `أ`, also for lists inside lists. The elements are shared until one of the two changes, and are copied once then.
- A list has a fixed length. This version has no way to add or remove elements, compare lists with `==` or join them.
- `س[أ] = ب` evaluates `أ`, then `ب`, then checks the index and changes the element. `س[أ] += ب` reads the old element before it evaluates `ب`.
- `ثابت` lists and the variable of `لكل` cannot be changed.
- `لكل س في ق` goes over the list as it was when the loop started, even if the body changes `ق`.

## Classes

```text
صنف طالب
    اسم: نص
    ثابت رقم: عدد
    خاص ملاحظة: نص
    عمر: عدد
        قراءة
            ناتج القيمة
        انهاء قراءة
        تعديل(قيمة_جديدة)
            اذا قيمة_جديدة >= 0
                القيمة = قيمة_جديدة
            انهاء اذا
        انهاء تعديل
    انهاء خاصية
انهاء صنف
```

- `طالب("علي"، 7، ""، 25)` makes an object. Values are given like arguments, in the order of the properties or by name, and none can be left out.
- The property comes before its owner: `اسم.الطالب`, and `اسم.مقرر.الطالب` for the name of the course of the student. An index belongs to the name it follows: `درجات[0].الطالب` is the first grade, and `اسم.الطلاب[0]` the name of the first student.
- An object behaves as a value. After `ب = أ`, changing `ب` does not change `أ`, also for the objects and lists inside. A `مرجع` parameter reaches the caller's object.
- Properties are changed through a variable that can change: not `ثابت`, not the variable of `لكل`, not the result of a call. A `ثابت` property, and everything inside it, gets its value only when the object is made.
- A `خاص` property is used only in the accessors of its own class, on any object of it. Its value is still given when an object is made. `عام` is the default and can be written.
- `قراءة` gives the value when the property is read, and `تعديل` receives the value when it is changed, also when the object is made. Without one of them, that half works as usual.
- In both, `القيمة` is the stored value. `قراءة` cannot change it. `تعديل` may leave it as it is, and so refuse the new value. When this happens while the object is made there is nothing to keep, and the program stops with R4001; reading `القيمة` before that first value stops it with R4002.
- An accessor sees `القيمة`, its parameter and its own variables, not the other properties. It cannot declare another `القيمة`.
- What is inside a property with an accessor cannot be changed directly (E6006). Copy it, change the copy and assign it.
- A `قراءة` whose only statement is `ناتج القيمة`, and a `تعديل` that only stores its parameter in `القيمة`, count as not written. Adding them changes nothing, so E6006 does not apply to that property.
- `+=` on a property reads through `قراءة` and stores through `تعديل`.
- A class has 1 to 64 properties and at most 256 values, counting those of the objects inside it. It cannot contain itself, also not through a list or `؟`.
- Objects cannot be printed, converted to text or compared.
- A class and a function cannot have the same name, but a variable or property can be called like a class: `مقرر: مقرر`.

## Failures and `والا`

Conversions and input can fail. `value والا fallback` evaluates `value` once, and evaluates `fallback` only if a conversion or input written inside `value` fails. Both have the same type; a `عدد` fallback fits a `عشري` value. Without `والا` a failure stops the program with an R3xxx error.

Other errors, such as division by zero, and failures inside a called function are not caught. Using `والا` after something that cannot fail is an error (E1006).

## Values that may be absent

- `متغير س: عدد؟ = لاشيء` writes the type. `متغير س؟ = value` takes it from the value, and turns a failed conversion or input into `لاشيء`.
- A `T؟` must be checked before it is used as `T`: with `والا`, or with `== لاشيء` or `!= لاشيء` in a condition. The check holds where the condition proves it, including after `و`, in the other branch, and after a branch that ends with `ناتج`. It ends when the variable may have changed.
- Inside `اطبع`, `اكتب` and `{ }` the two sides of `والا` can have different types: `اطبع(درجة والا "غير موجود")`.

## Limits

Brackets, prefix operators, `والا` fallbacks and blocks nest at most 64 deep in total. An expression has at most 256 levels of operations inside each other, counting the numbers and any call or list around them, and a condition has at most 256 `والا اذا` parts. Beyond that the compiler reports E3007.

## Working choices

These are working defaults. Changing them later could affect programs.

- Inequality is written `!=`.
- A named argument is written `اسم = قيمة`, like a default value.
- There is no trailing comma in lists and calls.
- `من`, `الى`, `في`, `مرات`, `بخطوة` and `مرجع` are reserved everywhere, not only inside loops and parameters. Freeing them later breaks nothing; reserving them later would.

- Functions do not see outside variables. Allowing it later breaks nothing.
- `اطبع` puts one space between values.
- Lists print as they are written, with `، ` between the elements.

- A property directly before the dot is never a call: `اسم().س` is an error.

Not in this version: recovery blocks after `والا`, dictionaries, methods and inheritance.
