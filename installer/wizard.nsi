; The setup wizard, in Arabic and English. build.ps1 calls makensis on it.
; It copies files and shows pages. Everything that touches the account is done
; by setup.ps1, because an NSIS string cannot hold a long PATH.

Unicode true
SetCompressor /SOLID lzma
ManifestDPIAware true
RequestExecutionLevel user

!include MUI2.nsh
!include LogicLib.nsh
!include FileFunc.nsh

Name "3aql ${VERSION}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\aql"
BrandingText " "
ShowInstDetails nevershow
ShowUninstDetails nevershow

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 ProductName "3aql"
VIAddVersionKey /LANG=1033 FileDescription "3aql setup"
VIAddVersionKey /LANG=1033 FileVersion "${VERSION}"
VIAddVersionKey /LANG=1033 LegalCopyright ""

!define POWERSHELL "$SYSDIR\WindowsPowerShell\v1.0\powershell.exe"

Var AppsKey
Var Notes

!define MUI_ICON "art\aql.ico"
!define MUI_UNICON "art\aql.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "art\side.bmp"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_SMALLDESC
!define MUI_WELCOMEPAGE_TITLE "$(WelcomeTitle)"
!define MUI_WELCOMEPAGE_TEXT "$(WelcomeText)"
!define MUI_FINISHPAGE_TITLE "$(FinishTitle)"
!define MUI_FINISHPAGE_TEXT "$(FinishText)$Notes"
!define MUI_FINISHPAGE_TEXT_LARGE

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE CheckFolder
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Arabic"

!macro Text name english arabic
  LangString ${name} ${LANG_ENGLISH} "${english}"
  LangString ${name} ${LANG_ARABIC} "${arabic}"
!macroend

!insertmacro Text WelcomeTitle "Set up 3aql" "تثبيت لغة عقل"
!insertmacro Text WelcomeText "This installs everything you need to write and run 3aql programs.$\r$\n$\r$\nIt is only for your account, needs no administrator rights, and can be removed from Windows Settings at any time." "يثبّت هذا المعالج كل ما تحتاج إليه لكتابة برامج عقل وتشغيلها.$\r$\n$\r$\nالتثبيت لحسابك وحده، ولا يحتاج إلى صلاحيات المسؤول، ويمكنك إزالته في أي وقت من إعدادات ويندوز."
!insertmacro Text FinishTitle "3aql is ready" "عقل جاهزة"
!insertmacro Text FinishText "In VS Code, open or create a file that ends in .aql and press the run button.$\r$\n$\r$\nIn a terminal, open a new window and type: aql run main.aql" "في VS Code افتح ملفًا امتداده aql أو أنشئه، ثم اضغط زر التشغيل.$\r$\n$\r$\nوفي نافذة الأوامر، افتح نافذة جديدة واكتب: aql run main.aql"
!insertmacro Text NameAql "3aql (required)" "عقل (مطلوب)"
!insertmacro Text NamePath "Use aql in any terminal" "استعمال aql في أي نافذة أوامر"
!insertmacro Text NameCompiler "C compiler" "مترجم C"
!insertmacro Text NameCode "VS Code" "VS Code"
!insertmacro Text AboutAql "The aql command, which checks, builds and runs programs." "الأمر aql الذي يفحص البرامج ويبنيها ويشغّلها."
!insertmacro Text AboutPath "Adds aql to PATH for your account." "يضيف aql إلى المتغير PATH في حسابك."
!insertmacro Text AboutCompiler "GCC, which 3aql needs to build programs. If you already use another one, it is kept." "برنامج GCC الذي تحتاج إليه عقل لبناء البرامج. إن كنت قد اخترت مترجمًا آخر فسيبقى اختيارك."
!insertmacro Text AboutCode "Adds the 3aql extension: colors, completion, Arabic errors, right to left and a run button. Your other settings stay as they are." "يضيف إضافة عقل: التلوين والإكمال والأخطاء بالعربية والكتابة من اليمين إلى اليسار وزر التشغيل. ولا تتغير إعداداتك الأخرى."
!insertmacro Text NotePathFailed "PATH could not be changed. Add this folder to it yourself: $INSTDIR\bin" "تعذر تغيير PATH. أضف إليه هذا المجلد بنفسك: $INSTDIR\bin"
!insertmacro Text NoteCompilerFailed "The C compiler could not be set up." "تعذر تجهيز مترجم C."
!insertmacro Text NoteCompilerKept "The C compiler you had already chosen in AQL_CC was kept." "بقي مترجم C الذي اخترته من قبل في المتغير AQL_CC."
!insertmacro Text NoteCodeFailed "The VS Code extension or its setting could not be added." "تعذرت إضافة إضافة VS Code أو إعدادها."
!insertmacro Text NoteCodeKept "The C compiler you had already chosen in the VS Code settings was kept." "بقي مترجم C الذي اخترته من قبل في إعدادات VS Code."
!insertmacro Text NoteCodeMissing "VS Code was not found. After installing it, run this wizard again." "لم يُعثر على VS Code. بعد تثبيته شغّل هذا المعالج من جديد."
!insertmacro Text FolderInUse "This folder already has other files in it. Choose a new or empty folder." "في هذا المجلد ملفات أخرى. اختر مجلدًا جديدًا أو فارغًا."
!insertmacro Text StepAccount "Setting up your account..." "يجري تجهيز حسابك..."
!insertmacro Text UndoFailed "Some settings could not be removed. The file setup-state.json lists what is left. Remove the files anyway?" "تعذرت إزالة بعض الإعدادات. يبيّن الملف setup-state.json ما بقي منها. هل تريد حذف الملفات مع ذلك؟"

; Tests set AQL_SETUP_TEST so that Windows Settings does not list the copy.
!macro FindAppsKey
  ReadEnvStr $0 AQL_SETUP_TEST
  ${If} $0 == ""
    StrCpy $AppsKey "Software\Microsoft\Windows\CurrentVersion\Uninstall\aql"
  ${Else}
    StrCpy $AppsKey "Software\aql-setup-test\Uninstall"
  ${EndIf}
!macroend

Function .onInit
  !insertmacro FindAppsKey
  !insertmacro MUI_LANGDLL_DISPLAY
  ; An update goes where the last version is, unless /D= names a folder.
  ReadRegStr $0 HKCU $AppsKey InstallLocation
  ${If} $0 != ""
  ${AndIf} $INSTDIR == "$LOCALAPPDATA\Programs\aql"
    StrCpy $INSTDIR $0
  ${EndIf}
FunctionEnd

Function un.onInit
  !insertmacro FindAppsKey
  ReadRegStr $LANGUAGE HKCU $AppsKey Language
FunctionEnd

; Uninstalling deletes folders, so they must have been made here.
Function CheckFolder
  ${IfNot} ${FileExists} "$INSTDIR\setup.ps1"
    ${DirState} "$INSTDIR" $0
    ${If} $0 == 1
      MessageBox MB_ICONEXCLAMATION "$(FolderInUse)" /SD IDOK
      Abort
    ${EndIf}
  ${EndIf}
FunctionEnd

; Leaves the exit code of setup.ps1 in $0.
!macro Setup arguments
  nsExec::ExecToLog '"${POWERSHELL}" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\setup.ps1" ${arguments}'
  Pop $0
!macroend

!macro Note text
  StrCpy $Notes "$Notes$\r$\n$\r$\n$(${text})"
!macroend

Section "$(NameAql)" SecAql
  SectionIn RO
  ${If} ${Silent}
    Call CheckFolder
  ${EndIf}
  SetOutPath "$INSTDIR"
  File "${FILES}\setup.ps1"
  SetOutPath "$INSTDIR\bin"
  File "${FILES}\bin\aql.exe"
  SetOutPath "$INSTDIR\licenses"
  File "${FILES}\licenses\*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU $AppsKey DisplayName "3aql (عقل)"
  WriteRegStr HKCU $AppsKey DisplayVersion "${VERSION}"
  WriteRegStr HKCU $AppsKey DisplayIcon "$INSTDIR\bin\aql.exe"
  WriteRegStr HKCU $AppsKey InstallLocation "$INSTDIR"
  WriteRegStr HKCU $AppsKey UninstallString '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU $AppsKey QuietUninstallString '"$INSTDIR\uninstall.exe" /S'
  WriteRegStr HKCU $AppsKey Language $LANGUAGE
  WriteRegDWORD HKCU $AppsKey EstimatedSize ${SIZE}
  WriteRegDWORD HKCU $AppsKey NoModify 1
  WriteRegDWORD HKCU $AppsKey NoRepair 1
SectionEnd

Section "$(NamePath)" SecPath
  DetailPrint "$(StepAccount)"
  !insertmacro Setup "-Only path"
  ${If} $0 != 0
    !insertmacro Note NotePathFailed
  ${EndIf}
SectionEnd

Section "$(NameCompiler)" SecCompiler
  SetOutPath "$INSTDIR\toolchain"
  File /r "${FILES}\toolchain\*"
  SetOutPath "$INSTDIR"
  DetailPrint "$(StepAccount)"
  !insertmacro Setup "-Only compiler"
  ${If} $0 == 2
    !insertmacro Note NoteCompilerKept
  ${ElseIf} $0 != 0
    !insertmacro Note NoteCompilerFailed
  ${EndIf}
SectionEnd

Section "$(NameCode)" SecCode
  SetOutPath "$INSTDIR\vscode"
  Delete "$INSTDIR\vscode\*.vsix"
  File "${FILES}\vscode\*"
  SetOutPath "$INSTDIR"
  DetailPrint "$(StepAccount)"
  !insertmacro Setup "-Only vscode"
  ${If} $0 == 2
    !insertmacro Note NoteCodeKept
  ${ElseIf} $0 == 3
    !insertmacro Note NoteCodeMissing
  ${ElseIf} $0 != 0
    !insertmacro Note NoteCodeFailed
  ${EndIf}
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAql} "$(AboutAql)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecPath} "$(AboutPath)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCompiler} "$(AboutCompiler)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCode} "$(AboutCode)"
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  ${If} ${FileExists} "$INSTDIR\setup.ps1"
    !insertmacro Setup "-Uninstall"
    ${If} $0 != 0
      MessageBox MB_YESNO|MB_ICONEXCLAMATION "$(UndoFailed)" /SD IDYES IDYES +2
      Abort
    ${EndIf}
  ${EndIf}
  Delete "$INSTDIR\bin\aql.exe"
  RMDir "$INSTDIR\bin"
  RMDir /r "$INSTDIR\toolchain"
  RMDir /r "$INSTDIR\vscode"
  RMDir /r "$INSTDIR\licenses"
  Delete "$INSTDIR\setup-state.json"
  Delete "$INSTDIR\setup.ps1"
  Delete "$INSTDIR\uninstall.exe"
  ; Stays if the user put something else in it.
  RMDir "$INSTDIR"
  DeleteRegKey HKCU $AppsKey
SectionEnd
