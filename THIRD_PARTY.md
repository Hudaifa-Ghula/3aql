# Third-party software

3aql's own code is under the [MIT licence](LICENSE). The files in a release also contain:

| Part | Where | Licence |
|---|---|---|
| Rust standard library | `aql.exe`, also inside the extension | MIT or Apache 2.0, with parts under other permissive licences. The full notices are in `third-party-licences.zip`, released with `aql.exe`, and in the extension's `bin` folder |
| MinGW-w64 runtime and GCC runtime parts | `aql.exe`, also inside the extension | See `licenses/COPYING.MinGW-w64-runtime.txt`. GCC's runtime library is covered by the GCC Runtime Library Exception |
| `vscode-languageclient` and its dependencies | VS Code extension | MIT, ISC and BlueOak-1.0.0. Each package keeps its licence file in the extension |

A C compiler is not included.
