# 3aql (عقل)

An Arabic-first programming language. The `aql` compiler is written in Rust, generates C and produces native executables.

```text
دالة مضروب(ن: عدد) -> عدد
    اذا ن <= 1
        ناتج 1
    انهاء اذا
    ناتج ن * مضروب(ن - 1)
انهاء دالة

كرر س من 1 الى 5
    اطبع("مضروب {س} هو {مضروب(س)}")
انهاء كرر
```

**دليل البداية بالعربية:** [docs/quickstart.ar.md](docs/quickstart.ar.md)

## Status: early version

The language and its tools can still change, and programs may need edits after an update.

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
- Lists have a fixed length.
- Right-to-left editing relies on a CSS rule, because VS Code has no official setting for it. A future VS Code version could break it. Arrow keys and mouse clicks in such files have had little testing by hand.
- VS Code sometimes leaves a typed `انهاء` line indented. This does not change how the program runs.
- Functions do not see variables declared outside them.
- Windows Terminal lays Arabic out from left to right ([known issue](https://github.com/microsoft/terminal/issues/538)), so Arabic output looks wrong there. The text itself is correct.

## Install on Windows

1. Download `aql.exe` from [Releases](https://github.com/Hudaifa-Ghula/3aql/releases) and put its folder on `PATH`. The file is not signed, so Windows may warn about it.
2. Install a C compiler, which `aql` needs to build and run programs. GCC from [w64devkit](https://github.com/skeeto/w64devkit) was used for testing. Keep it in a folder without Arabic letters in its path, then put its `bin` folder on `PATH` or set `AQL_CC` to the full path of `gcc.exe`.
3. For VS Code, download the `.vsix` file from [Releases](https://github.com/Hudaifa-Ghula/3aql/releases) and run `code --install-extension` with its path. It contains its own copy of `aql.exe`, but not a C compiler.

Finished programs run without `aql` or a C compiler.

## Build from source

Install Rust (1.101.0 was used) with rustfmt and clippy, and a C compiler as above. Then, from this folder:

```powershell
cargo build --release
cargo test --workspace
.\target\release\aql.exe run examples\grades.aql
```

The last command prints `12`. The tests need the C compiler.

With the `gnu` Rust toolchain on Windows, set `AQL_CC` instead of putting w64devkit on `PATH`. Rust would otherwise link with that GCC, which lacks a library Rust needs (`-lgcc_eh`).

With a Clang that has the address and undefined-behavior sanitizers, setting `AQL_TEST_SANITIZE=1` also turns them on for the tests that check memory. The folder with the sanitizer DLL must be on `PATH`.

To build the extension, install Node.js, then:

```powershell
cd editors\vscode
npm ci
npm run package
```

## Contents

| Path | Contents |
|---|---|
| `src/`, `runtime/` | Compiler, language server and the C runtime |
| `editors/vscode/` | VS Code extension |
| `docs/grammar.md`, `docs/diagnostics.md` | Exact syntax, error codes and JSON format |
| `examples/`, `tests/` | Sample programs and tests |
| `tools/` | Generator of `src/identifier_tables.rs` (Python 3) |

## Licence

[MIT](LICENSE). Release files also contain third-party software, listed in [THIRD_PARTY.md](THIRD_PARTY.md).
