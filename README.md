<div dir="rtl">

# عقل (3aql)

**لغة برمجة عربية تكتب بها الخوارزميات، وتحوّلها إلى برامج حقيقية تعمل على جهازك.**

[English below](#english)

```aql
# خوارزمية إقليدس: القاسم المشترك الأكبر
دالة القاسم_المشترك(أ: عدد، ب: عدد) -> عدد
    طالما ب != 0
        متغير الباقي = أ % ب
        أ = ب
        ب = الباقي
    انهاء طالما
    ناتج أ
انهاء دالة

اطبع(القاسم_المشترك(48، 18))
```

الناتج:

```text
6
```

## رسالتنا

كلمة «خوارزمية» من اسم الخوارزمي، الذي كتب في بغداد بالعربية قبل نحو 1200 عام كيف تُحل المسائل خطوة خطوة. للخوارزميات جذور عميقة في لغتنا، ومن حقنا أن نكتبها بها اليوم.

نريد أن يتعلم كل من يفكر بالعربية البرمجة بالعربية: الكلمات والأسماء ورسائل الخطأ والدروس. وعقل للطلاب والمبتدئين أولًا، ثم لمن يعلّمهم.

## ابدأ

| الصفحة | لمن |
|---|---|
| [البداية السريعة](docs/quickstart.ar.md) | التثبيت وأول برنامج |
| [تعلّم عقل](docs/learn.ar.md) | ثمانية دروس قصيرة مع تمارين |
| [خوارزميات بالعربية](docs/examples.ar.md) | أمثلة كاملة، أولها مسألة الخوارزمي |
| [مرجع اللغة](docs/reference.ar.md) | القواعد باختصار |
| [ساهم معنا](CONTRIBUTING.md) | الإبلاغ عن الأخطاء والاقتراحات |

## الحالة: إصدار مبكر

قد تتغير اللغة، وقد تحتاج برامجك إلى تعديل بعد التحديث.

- **يعمل:** المتغيرات والحساب والنصوص والشروط والتكرار والدوال والإدخال والقوائم، ورسائل الخطأ بالعربية، وإضافة VS Code التي تعرض الملفات من اليمين إلى اليسار.
- **لم يُبنَ بعد:** الكائنات، واكتشاف الأعضاء في المحرر. ولم نقس السرعة بعد.
- جُرّب على ويندوز (x86-64) فقط، ويحتاج إلى مترجم C مثل GCC.
- طول القائمة ثابت، ولا ترى الدوال المتغيرات التي خارجها.
- نافذة Windows Terminal تعرض العربية بترتيب خاطئ. لوحة «عقل» في VS Code تعرضها بترتيبها الصحيح.
- الإضافة جديدة ولم تُراجع مراجعة مستقلة بعد. وقد تترك سطر `انهاء` مزاحًا أحيانًا، ولا يؤثر ذلك في عمل البرنامج.

</div>

---

## English

**3aql (عقل, "mind") is an Arabic-first programming language for writing algorithms in Arabic and turning them into real native programs.**

### Mission

The word "algorithm" comes from the name of al-Khwarizmi, who wrote in Arabic in Baghdad some 1,200 years ago about solving problems step by step. Algorithms have deep roots in Arabic, and people should be able to write them in Arabic today.

We want anyone who thinks in Arabic to learn programming in Arabic: the keywords, the names, the error messages and the lessons. 3aql is for students and beginners first, and then for their teachers.

### Documentation

The guides are in Arabic: [quick start](docs/quickstart.ar.md), [tutorial](docs/learn.ar.md), [algorithm examples](docs/examples.ar.md) and [language reference](docs/reference.ar.md). In English there are the [exact grammar](docs/grammar.md), the [error codes and JSON format](docs/diagnostics.md) and the [contributing guide](CONTRIBUTING.md).

### Status: early version

The language can still change, and programs may need edits after an update.

| Part | State |
|---|---|
| Variables, numbers, texts, conditions, loops, functions, input, conversions, absent values, lists | Working |
| Error messages in Arabic, and as JSON for other programs | Working |
| VS Code extension: right-to-left editing, coloring, live errors, completion, running programs | Working in version 0.2.1, but new and not independently reviewed yet |
| Objects | Not built yet |
| Two-way member discovery in the editor | Not built yet |
| Benchmarks | Not done, so there are no speed claims |

Known limits:

- Only Windows (x86-64) has been tested. Linux and macOS have never been built or run.
- Lists have a fixed length, and functions do not see variables declared outside them.
- Right-to-left editing relies on a CSS rule, because VS Code has no official setting for it. A future VS Code version could break it. Arrow keys and mouse clicks in such files have had little testing by hand.
- VS Code sometimes leaves a typed `انهاء` line indented. This does not change how the program runs.
- Windows Terminal lays Arabic out from left to right ([known issue](https://github.com/microsoft/terminal/issues/538)), so Arabic output looks wrong there. The text itself is correct.

### Install on Windows

1. Install a C compiler, which `aql` needs to build and run programs. GCC from [w64devkit](https://github.com/skeeto/w64devkit) was used for testing. Keep it in a folder without Arabic letters in its path, then put its `bin` folder on `PATH` or set `AQL_CC` to the full path of `gcc.exe`.
2. For VS Code, download the `.vsix` file from [Releases](https://github.com/Hudaifa-Ghula/3aql/releases) and run `code --install-extension` with its path. It contains its own copy of `aql.exe`.
3. For the command line, download `aql.exe` from [Releases](https://github.com/Hudaifa-Ghula/3aql/releases) and put its folder on `PATH`. The file is not signed, so Windows may warn about it.

Finished programs run without `aql` or a C compiler.

To build from source or change 3aql itself, see [CONTRIBUTING.md](CONTRIBUTING.md).

## الرخصة · Licence

[MIT](LICENSE). Release files also contain third-party software, listed in [THIRD_PARTY.md](THIRD_PARTY.md).
