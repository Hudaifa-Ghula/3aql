# عقل (3aql) في VS Code

يعرض ملفات `.aql` كلها من اليمين إلى اليسار، ويلوّنها، ويبيّن الأخطاء بالعربية أثناء الكتابة قبل الحفظ، ويكمل الأسماء والكلمات، ويشغّل البرنامج.

## قبل أن تبدأ

برنامج `aql` يأتي مع الإضافة. يحتاج التشغيل أيضًا إلى **مترجم C** (برنامج GCC أو Clang). إذا كان في `PATH` تجده الإضافة وحدها، وإلا فاضغط ▷ ثم «اختر البرنامج» وحدد مكانه مرة واحدة، مثل `gcc.exe`.

## الاستخدام

- **التشغيل:** زر ▷ أعلى المحرر، أو `Ctrl+F5`. يُحفظ الملف أولًا، ويعمل البرنامج في نافذة أوامر VS Code: فيها يظهر الناتج، وفيها تكتب ما يطلبه البرنامج، ويوقفه `Ctrl+C`.
- **الأوامر:** افتح نافذة أوامر جديدة في VS Code واكتب مثلًا `aql run main.aql`. تجد النافذة برنامج `aql` الذي يأتي مع الإضافة دون إعداد.
- **الكتل الجاهزة:** اكتب `اذا` أو `كرر` أو `طالما` أو `لكل` أو `دالة` ثم اختر الاقتراح الذي يضيف سطر الإغلاق.
- **الخصائص من الجهتين:** اكتب الخاصية ثم نقطة، مثل `اسم.`، فتظهر المتغيرات التي لها هذه الخاصية. أو حدد الكائن واختر من قائمة الزر الأيمن «اختر خاصية»، فتُكتب الخاصية قبله.
- **أجزاء الصنف:** ضع المؤشر داخل صنف واختر «اكتب أجزاء الصنف» من القائمة نفسها. حدد ما تريد من `قراءة` و`تعديل` وكائن جديد، وترى معاينة، ولا يتغير الملف إلا بعد موافقتك.
- **معنى الاسم:** ضع الفأرة فوق اسم لترى نوعه.
- **الإصلاح السريع:** `Ctrl+.` فوق الخطأ إذا كان له تصحيح آمن.

لا يعمل أي برنامج إلا عندما تطلب تشغيله.

## حدود العرض من اليمين إلى اليسار

- لا يوفّر VS Code إعدادًا لهذا العرض، فالإضافة تطلبه بقاعدة تنسيق. لا يتغير محتوى الملف. إذا توقفت القاعدة في إصدار قادم تعود الأسطر إلى اليسار، ويمكنك إيقافها بالإعداد `aql.rightToLeft`.
- تبقى أرقام الأسطر على اليسار، وتُخفى الخريطة المصغرة لأنها لا تتبع الاتجاه.
- تعرض نافذة أوامر VS Code الأسطر العربية من اليمين إلى اليسار أيضًا، وتبقى المسارات والأوامر على اليسار. لكن الفأرة فيها ما زالت تحسب من اليسار، فلا يمكن تحديد كلمة واحدة من سطر عربي. حدد أسطرًا كاملة. قد يُقص آخر حرف من سطر يملأ النافذة. يوقف الإعداد `aql.terminalRightToLeft` هذا العرض.
- لكي تتصل الحروف في نافذة الأوامر تجعل الإضافة القيمة الافتراضية للإعداد `terminal.integrated.gpuAcceleration` هي `off`. يشمل هذا كل نوافذ الأوامر في كل المشاريع، وقد يبطئ التي تطبع كثيرًا. غيّره في إعداداتك إن شئت، وعندها يعود الترتيب المعكوس.
- إذا أوقفت التفاف الأسطر (`Alt+Z`) فلن تستطيع الوصول إلى نهاية السطر الطويل.

---

**English.** Whole `.aql` files are shown from right to left, with coloring, live Arabic diagnostics, completion, snippets and a Run button. `aql` is included; you also need GCC or Clang, found on `PATH` or chosen once with a button. Programs run in the terminal of VS Code, where you type their input and stop them with `Ctrl+C`. New terminals there also find `aql`.

Type a property and a dot (`اسم.`) to see the variables that have it, or select an object and use **Choose Member** to pick one of its properties. **Write Class Parts** shows the accessors a class has without saying so, and a line that makes an object. You pick, see a preview, and the file changes only after you confirm. Hovering over a name shows its type.

VS Code offers no setting for right-to-left editing, so the extension asks for it with a CSS rule on a decoration. The file is never changed. If a future version ignores the rule, lines go back to the left; `aql.rightToLeft` turns it off. Line numbers stay on the left. The built-in terminal follows the same kind of rule: Arabic lines start at the right, prompts and paths at the left (`aql.terminalRightToLeft`). The mouse still counts columns from the left there, so select whole lines, and the last letter of a full line can be cut off. This needs `terminal.integrated.gpuAcceleration` to be `off`, which the extension makes the default for every terminal in every project; that can slow down terminals with much output. With word wrap off, the end of a long line cannot be reached.
