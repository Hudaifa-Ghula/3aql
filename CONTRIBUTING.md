<div dir="rtl">

# ساهم معنا

نرحب بكل مساعدة، ولو كانت تصحيح كلمة. [English below](#english)

- **وجدت خطأ؟** افتح [بلاغًا](https://github.com/Hudaifa-Ghula/3aql/issues) وفيه أصغر برنامج يُظهر الخطأ، وما توقعته، وما ظهر لك، وإصدار `aql --version`.
- **رسالة خطأ غير واضحة؟** هذا خطأ أيضًا، فأبلغنا به.
- **لديك اقتراح للغة؟** ابدأ ببلاغ قبل كتابة الشيفرة، وضع فيه مثالًا لبرنامج يستعمل اقتراحك.
- **تعلّم البرمجة؟** أخبرنا أين تعثر طلابك. ودرس أو مثال جديد مساهمة مفيدة.

اكتب بالعربية أو بالإنجليزية.

</div>

---

## English

- **Bugs:** open an [issue](https://github.com/Hudaifa-Ghula/3aql/issues) with the smallest program that shows the problem, what you expected, what you got and the output of `aql --version`. An unclear error message is a bug too.
- **Language ideas:** open an issue before writing code, with a sample program that uses the idea.
- **Lessons and examples:** these are welcome, especially from teachers. Run every sample before you send it.

Write in Arabic or English.

### Build and test

Install Rust (1.101.0 was used) with rustfmt and clippy, and a C compiler. GCC from [w64devkit](https://github.com/skeeto/w64devkit) was used for testing. Keep it in a folder without Arabic letters in its path, and set `AQL_CC` to the full path of `gcc.exe`. Then, from this folder:

```powershell
cargo build --release
cargo test --workspace
.\target\release\aql.exe run examples\grades.aql
```

The last command prints `12`. The tests need the C compiler.

With the `gnu` Rust toolchain on Windows, set `AQL_CC` instead of putting w64devkit on `PATH`. Rust would otherwise link with that GCC, which lacks a library Rust needs (`-lgcc_eh`).

With that toolchain, the path of this folder also can't contain Arabic letters: the build stops with `cannot open output file`. Your own programs can be in such folders.

With a Clang that has the address and undefined-behavior sanitizers, setting `AQL_TEST_SANITIZE=1` also turns them on for the tests that check memory. The folder with the sanitizer DLL must be on `PATH`.

To build the extension, install Node.js, then:

```powershell
cd editors\vscode
npm ci
npm run package
```

To test the extension inside VS Code, build the compiler, then run this in the same folder, with `AQL_VSCODE` set to the VS Code program:

```powershell
node test\run.mjs
```

On Linux without a screen, start it with `xvfb-run -a`.

Before a pull request, these must pass:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### Where things are

| Path | Contents |
|---|---|
| `src/`, `runtime/` | Compiler, language server and the C runtime |
| `editors/vscode/` | VS Code extension |
| `docs/` | Guides in Arabic, and the exact grammar and error codes in English |
| `installer/` | Windows installer: wizard, zip and one-line command |
| `examples/`, `tests/` | Sample programs and tests |
| `benchmarks/` | Speed against Python and C, and what happens after mistakes |
| `tools/` | Generator of `src/identifier_tables.rs` (Python 3) |
