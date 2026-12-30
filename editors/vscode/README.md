# عقل (3aql) في VS Code

> **مشكلة معروفة في الإصدار 0.2.0:** عرض الملفات من اليمين إلى اليسار لا يعمل بعد، فتظهر ملفات `.aql` من اليسار إلى اليمين. ما يُذكر أدناه عن هذا العرض هو المقصود لا الموجود الآن.
>
> **Known problem in 0.2.0:** right-to-left display does not work yet. Files still appear left to right, whatever the text below says about it.

يعرض ملفات `.aql` كلها من اليمين إلى اليسار، ويلوّنها، ويبيّن الأخطاء بالعربية أثناء الكتابة قبل الحفظ، ويكمل الأسماء والكلمات، ويشغّل البرنامج.

## قبل أن تبدأ

برنامج `aql` يأتي مع الإضافة. يحتاج التشغيل أيضًا إلى **مترجم C** (برنامج GCC أو Clang). إذا كان في `PATH` تجده الإضافة وحدها، وإلا فاضغط ▷ ثم «اختر البرنامج» وحدد مكانه مرة واحدة، مثل `gcc.exe`.

## الاستخدام

- **التشغيل:** زر ▷ أعلى المحرر، أو `Ctrl+F5`. يُحفظ الملف أولًا، ويظهر الناتج في لوحة «عقل» من اليمين إلى اليسار، وفيها تكتب ما يطلبه البرنامج.
- **الأوامر:** في لوحة «عقل» قسم «أوامر» يشغّل PowerShell أو CMD ويعرض العربية بترتيبها الصحيح. اختر بينهما في الإعداد `aql.shell`.
- **الكتل الجاهزة:** اكتب `اذا` أو `كرر` أو `طالما` أو `لكل` أو `دالة` ثم اختر الاقتراح الذي يضيف سطر الإغلاق.
- **الإصلاح السريع:** `Ctrl+.` فوق الخطأ إذا كان له تصحيح آمن.

لا يعمل أي برنامج إلا عندما تطلب تشغيله.

## حدود العرض من اليمين إلى اليسار

- لا يوفّر VS Code إعدادًا لهذا العرض، فالإضافة تطلبه بقاعدة تنسيق. لا يتغير محتوى الملف. إذا توقفت القاعدة في إصدار قادم تعود الأسطر إلى اليسار، ويمكنك إيقافها بالإعداد `aql.rightToLeft`.
- تبقى أرقام الأسطر على اليسار، وتُخفى الخريطة المصغرة لأنها لا تتبع الاتجاه.
- نافذة الأوامر العادية في VS Code تعكس ترتيب الكلمات العربية، ولا تستطيع أي إضافة تغيير ذلك. لوحة «عقل» هي البديل، لكنها ليست نافذة أوامر كاملة: لا تعمل فيها البرامج التي ترسم على الشاشة كلها، ولا الإكمال بمفتاح `Tab`، ولا تقرأ ملف إعدادات PowerShell الخاص بك. لا يصل النص العربي إلى CMD إلا عبر ملف مؤقت، فتُكتب فيه `%` مرتين.

---

**English.** Whole `.aql` files are shown from right to left, with coloring, live Arabic diagnostics, completion, snippets and a Run button. `aql` is included; you also need GCC or Clang, found on `PATH` or chosen once with a button. Programs run in a panel that shows Arabic correctly and accepts input. The same panel has a PowerShell or CMD prompt (`aql.shell`).

VS Code offers no setting for right-to-left editing, so the extension asks for it with a CSS rule on a decoration. The file is never changed. If a future version ignores the rule, lines go back to the left; `aql.rightToLeft` turns it off. Line numbers stay on the left. The built-in terminal puts Arabic words in the wrong order and no extension can change that. The panel is made of pipes, so it cannot run full-screen programs, complete with `Tab` or load your PowerShell profile.
