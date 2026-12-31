# Installing 3aql on Windows

Three ways, with the same result. All are for one Windows account, need no administrator rights, and include GCC, so nothing else has to be installed first.

| | How |
|---|---|
| **Wizard** | Run `aql-<version>-setup.exe`. It is in Arabic and English, and every part can be switched off. |
| **One line** | In PowerShell: `irm https://raw.githubusercontent.com/Hudaifa-Ghula/3aql/main/installer/install.ps1 \| iex` |
| **Zip** | Unpack `aql-<version>-windows-x64.zip` where it should stay, then run `powershell -ExecutionPolicy Bypass -File aql\setup.ps1`. Leave `setup.ps1` out to change nothing on the account and run `aql\bin\aql.exe` directly, with `AQL_CC` set to `aql\toolchain\bin\gcc.exe`. |

Anyone who has Rust can also build `aql` from source, see the main README, and use any GCC or Clang through PATH or `AQL_CC`.

The wizard is not signed, so Windows SmartScreen can warn about an unknown publisher.

## What it changes

| Part | Change | Uninstalling |
|---|---|---|
| `path` | Puts `bin` at the front of the account's PATH | Takes that entry out and leaves the rest as it is |
| `compiler` | Sets `AQL_CC` to the included GCC, unless it is already set | Removes it if it still has that value |
| `vscode` | Installs the extension and adds `aql.compiler` to the user settings, unless it is already set | Removes the extension if it was not there before, and the setting if it still has that value |

`setup.ps1 -Only path,compiler` does some of the parts. The settings file is edited in place: other settings, comments and layout stay. If it has a mistake in it, it is left alone and setup says so. VS Code's own rules (tab size, right to left and so on) come from the extension and apply to `.aql` files only, so they are not written into the settings.

GCC cannot run from a folder with Arabic letters in its path. When the installation folder has them, for example because the account name is Arabic, setup moves GCC to `C:\ProgramData\aql-<account id>`, which only that account and administrators can change.

To uninstall, use Windows Settings after the wizard. Otherwise run `setup.ps1 -Uninstall` and delete the folder.

## Making a release

```powershell
powershell -ExecutionPolicy Bypass -File installer\build.ps1
powershell -ExecutionPolicy Bypass -File installer\tests\text.ps1
powershell -ExecutionPolicy Bypass -File installer\tests\account.ps1
powershell -ExecutionPolicy Bypass -File installer\tests\download.ps1
powershell -ExecutionPolicy Bypass -File installer\tests\account.ps1 -Wizard
```

`build.ps1` takes `aql.exe` and the newest extension from `dist` and GCC and the wizard maker (NSIS) from `.tools\w64devkit`. It downloads nothing. The tests work in a sandbox and check at the end that the real account is unchanged.

GitHub does the same after every change on `main` (`.github/workflows/windows.yml`), with all tests of the compiler and the extension, on a new Windows machine. The finished files are under `aql-windows` in the run. Started by hand under Actions, with "draft" ticked, it also puts them on a draft release, which nobody sees until a person adds the notes and publishes it.

Upload everything in `installer\out` to the release. `install.ps1` needs the zip and `SHA256SUMS.txt` under those names. It takes the newest release that has both, pre-releases included, so releases with only the extension don't affect it.

**The source of GCC must be on the same release page.** GCC and binutils are under the GPL, which allows including them if their complete source is offered as well. `licenses\THIRD-PARTY.txt` promises it in `aql-toolchain-<w64devkit version>-source.zip`. `installer\source.ps1` makes that file: it downloads about 150 MB from the addresses in w64devkit's `Dockerfile`, checks them against the SHA-256 values there, and adds the build script and patches. It only changes when w64devkit does. This is a reading of the licence, not legal advice.
