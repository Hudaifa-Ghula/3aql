<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo.svg" alt="عقل" width="176">
  </picture>
</p>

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
| [تعلّم عقل](docs/learn.ar.md) | تسعة دروس قصيرة مع تمارين |
| [خوارزميات بالعربية](docs/examples.ar.md) | أمثلة كاملة، أولها مسألة الخوارزمي |
| [مرجع اللغة](docs/reference.ar.md) | القواعد باختصار |
| [ساهم معنا](CONTRIBUTING.md) | الإبلاغ عن الأخطاء والاقتراحات |

## الحالة: إصدار مبكر

قد تتغير اللغة، وقد تحتاج برامجك إلى تعديل بعد التحديث.

- **يعمل:** المتغيرات والحساب والنصوص والشروط والتكرار والدوال والإدخال والقوائم والأصناف، ورسائل الخطأ بالعربية، وإضافة VS Code التي تعرض الملفات من اليمين إلى اليسار.
- **الجديد في المصدر:** يقترح المحرر الكائن بعد اسم الخاصية، والخاصية بعد تحديد الكائن.
- **السرعة:** في 19 برنامجًا صغيرًا على جهاز لينكس كان عقل أسرع من البرامج نفسها في بايثون (CPython) بين 1.3 و73 مرة. وكان مقاربًا للغة C في 8 منها، وأسرع في 2، وأبطأ في 9. [التفاصيل، ومنها أين يخسر عقل](benchmarks/README.md) (بالإنجليزية).
- الإصدارات لويندوز (x86-64) فقط. المصدر يعمل على لينكس أيضًا، ولم يُجرّب على macOS. ومعالج التثبيت يضيف معه مترجم C الذي يحتاج إليه.
- طول القائمة ثابت، ولا ترى الدوال المتغيرات التي خارجها.
- نافذة Windows Terminal تعرض العربية بترتيب خاطئ. أما VS Code مع الإضافة فيعرضها بترتيبها الصحيح في نافذة الأوامر.
- **المصدر هنا أحدث من [الإصدار 0.2.0](https://github.com/Hudaifa-Ghula/3aql/releases/tag/v0.2.0):** في ذلك الإصدار تعمل البرامج في لوحة اسمها «عقل»، ونافذة أوامر VS Code تعرض العربية بترتيب خاطئ. وقد لا تحدد الفأرة النص في ملف كان مفتوحًا عند تشغيل VS Code، فاضغط `Ctrl+B` مرتين. وليست فيه الأصناف. يأتي كل هذا في الإصدار القادم.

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
| VS Code extension: right-to-left editing, coloring, live errors, completion, running programs | Working, with the known problems below |
| Classes with private and constant properties and accessors | New: only in the source, not in the download yet |
| Choosing a property from the object, or the object from the property, in the editor | New: only in the source, not yet in a download. Tests pass on Linux and Windows |
| Speed | On Linux, 19 small programs ran 1.3 to 73 times faster than the same programs in standard Python (CPython). Against C: about the same in 8, faster in 2, slower in 9. [Details, and where 3aql loses](benchmarks/README.md). Not measured on Windows with this version |

Known limits:

- Downloads are for Windows (x86-64) only. On Linux (x86-64) the source builds and its tests pass, but there is no package. macOS has never been built or run.
- Lists have a fixed length, and functions do not see variables declared outside them.
- Right-to-left editing relies on a CSS rule, because VS Code has no official setting for it. A future VS Code version could break it.
- In the VS Code terminal, Arabic lines are shown right to left, but the mouse can only select whole lines correctly. The extension turns terminal GPU acceleration off by default in every project, which can slow down terminals with much output.
- Windows Terminal lays Arabic out from left to right ([known issue](https://github.com/microsoft/terminal/issues/538)), so Arabic output looks wrong there. The text itself is correct.

**The source here is newer than the download.** [Release 0.2.0](https://github.com/Hudaifa-Ghula/3aql/releases/tag/v0.2.0) has extension 0.2.2. There, programs run in a separate panel called عقل, the VS Code terminal shows Arabic in the wrong order, and the mouse cannot select text in a file that was already open when VS Code started (press `Ctrl+B` twice to fix it). The source has `aql` 0.4.0 and extension 0.5.0, which change all three and add classes. They will be in the next release.

### Install on Windows

**The easy way:** download and run the file that ends in `-setup.exe` from the newest [release](https://github.com/Hudaifa-Ghula/3aql/releases) that has one. The wizard is in Arabic and English and needs no administrator rights. It installs `aql` and GCC, and sets up VS Code if you have it. The wizard is not signed, so Windows may warn about an unknown publisher.

**Without the wizard**, there is a zip and a one-line PowerShell command. The [installer guide](installer/README.md) explains both, what they change and how to uninstall.

**With your own compiler:** download only `aql.exe` or the `.vsix` file from the same release. Put GCC or Clang on `PATH`, or set `AQL_CC` to its full path. GCC cannot run from a folder with Arabic letters in its path.

Finished programs run without `aql` or a C compiler.

To build from source or change 3aql itself, see [CONTRIBUTING.md](CONTRIBUTING.md).

## الرخصة · Licence

[MIT](LICENSE). Release files also contain third-party software, listed in [THIRD_PARTY.md](THIRD_PARTY.md).
