# Installs and uninstalls in a sandbox and compares everything before and after.
#
#   powershell -ExecutionPolicy Bypass -File tests\account.ps1 [-Wizard]
#
# The real PATH, AQL_CC and VS Code settings are never touched: setup.ps1 gets
# a registry key, VS Code folders and a ProgramData of their own.
# Run build.ps1 first. -Wizard tests the setup program instead of the zip.

param([switch] $Wizard)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2
$out = Join-Path $PSScriptRoot '..\out'
$key = 'HKCU:\Software\aql-setup-test'
$failures = 0

function Check([string] $what, $actual, $expected) {
    if ("$actual" -cne "$expected") {
        $script:failures++
        Write-Host "FAILED $what`n  expected: $expected`n  actual:   $actual"
    } else { Write-Host "ok     $what" }
}

function Get-Raw([string] $name) { (Get-Item $key).GetValue($name, $null, 'DoNotExpandEnvironmentNames') }

function Get-RealState {
    $environment = Get-Item HKCU:\Environment
    $settings = "$env:APPDATA\Code\User\settings.json"
    $environment.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    "AQL_CC=$($environment.GetValue('AQL_CC'))"
    if (Test-Path $settings) { (Get-FileHash $settings).Hash }
    "$(Test-Path HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\aql)"
}

function Expand-Copy([string] $folder) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = (Get-Item "$out\aql-*-windows-x64.zip").FullName
    [IO.Compression.ZipFile]::ExtractToDirectory($zip, $folder)
    Join-Path $folder 'aql'
}

function Invoke-Setup([string] $root, [string[]] $arguments) {
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$root\setup.ps1" @arguments | Out-Host
    $LASTEXITCODE
}

function Invoke-Wizard([string] $file, [string] $arguments) {
    (Start-Process $file -ArgumentList $arguments -Wait -PassThru).ExitCode
}

# Runs a program the way a new terminal of this account would.
function Invoke-Program([string] $sandbox) {
    $program = Join-Path $sandbox 'برنامج.aql'
    [IO.File]::WriteAllText($program, "اطبع(`"مرحبا`")`nاطبع(٦ * 7)`n")
    $saved = $env:PATH, $env:AQL_CC
    try {
        $env:PATH = "$(Get-Raw 'Path');$env:SystemRoot\System32"
        $env:AQL_CC = Get-Raw 'AQL_CC'
        [Console]::OutputEncoding = New-Object Text.UTF8Encoding($false)
        (& cmd.exe /d /c "aql run `"$program`" 2>&1") -join '|'
    } finally { $env:PATH, $env:AQL_CC = $saved }
}

$before = Get-RealState
$sandbox = Join-Path ([IO.Path]::GetTempPath()) "aql-setup-test-$PID"
$settings = "$sandbox\vscode\User\settings.json"
$path = '%USERPROFILE%\tools;C:\Program Files\Thing;;C:\أدوات;'
$json = "// mine`r`n{`r`n    `"editor.fontSize`": 15, // big`r`n    `"aql.rightToLeft`": true,`r`n}`r`n"
if (Test-Path $key) { Remove-Item $key -Recurse }
New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
try {
    $env:AQL_SETUP_TEST = $sandbox
    New-Item $key | Out-Null
    New-ItemProperty $key Path -Value $path -PropertyType ExpandString | Out-Null
    [IO.File]::WriteAllText($settings, $json)

    # An account with an Arabic name: GCC cannot start from there.
    $folder = "$sandbox\حذيفة"
    if ($Wizard) {
        $root = "$folder\aql"
        $file = (Get-Item "$out\aql-*-setup.exe").FullName
        Check 'install' (Invoke-Wizard $file "/S /D=$root") 0
        Check 'listed in Windows Settings' (Get-ItemProperty "$key\Uninstall").InstallLocation $root
        Check 'install again' (Invoke-Wizard $file "/S /D=$root") 0
    } else {
        $root = Expand-Copy $folder
        Check 'install' (Invoke-Setup $root) 0
        Check 'install again' (Invoke-Setup $root) 0
    }
    $gcc = Get-Raw 'AQL_CC'
    Check 'PATH' (Get-Raw 'Path') "$root\bin;$path"
    Check 'PATH stays expandable' (Get-Item $key).GetValueKind('Path') 'ExpandString'
    Check 'compiler path has no Arabic' ($gcc -match '[^\x20-\x7e]') $false
    Check 'compiler is there' (Test-Path $gcc) $true
    Check 'program' (Invoke-Program $sandbox) 'مرحبا|42'
    $text = [IO.File]::ReadAllText($settings)
    Check 'settings' $text $json.Replace("{`r`n", "{`r`n    `"aql.compiler`": $($gcc | ConvertTo-Json),`r`n")
    Check 'extension' @(Get-ChildItem "$sandbox\extensions" -Directory -Filter 'aql.aql-*').Count 1

    if ($Wizard) {
        # The uninstaller copies itself and returns at once without _?=.
        Check 'uninstall' (Invoke-Wizard "$root\uninstall.exe" "/S _?=$root") 0
        Check 'not listed any more' (Test-Path "$key\Uninstall") $false
        Check 'files' ((Get-ChildItem $root).Name -join ',') 'uninstall.exe'
    } else {
        Check 'uninstall' (Invoke-Setup $root '-Uninstall') 0
        Check 'nothing left to undo' (Test-Path "$root\setup-state.json") $false
    }
    Check 'PATH restored' (Get-Raw 'Path') $path
    Check 'AQL_CC removed' (Get-Raw 'AQL_CC') ''
    Check 'compiler folder removed' (Test-Path (Split-Path (Split-Path $gcc))) $false
    Check 'settings restored' ([IO.File]::ReadAllText($settings)) $json
    $listed = "$sandbox\extensions\extensions.json"
    Check 'extension removed' ([IO.File]::ReadAllText($listed)) '[]'

    if (-not $Wizard) {
        # Choices that the user made before stay, also after uninstalling.
        $root = Expand-Copy "$sandbox\second"
        $own = 'C:\mine\gcc.exe'
        $mine = "{ `"aql.compiler`": `"C:\\mine\\gcc.exe`" }"
        New-ItemProperty $key AQL_CC -Value $own | Out-Null
        [IO.File]::WriteAllText($settings, $mine)
        Check 'keeps own compiler' (Invoke-Setup $root @('-Only', 'path,compiler,vscode')) 2
        Check 'own AQL_CC' (Get-Raw 'AQL_CC') $own
        Check 'uninstall keeps it' (Invoke-Setup $root '-Uninstall') 0
        Check 'own AQL_CC after' (Get-Raw 'AQL_CC') $own
        Check 'own setting after' ([IO.File]::ReadAllText($settings)) $mine

        # A settings file with a mistake in it is not touched.
        Remove-ItemProperty $key AQL_CC
        [IO.File]::WriteAllText($settings, '{ "a": 1')
        Check 'broken settings' (Invoke-Setup $root) 1
        Check 'broken settings untouched' ([IO.File]::ReadAllText($settings)) '{ "a": 1'
        Check 'the rest still works' (Invoke-Program $sandbox) 'مرحبا|42'
        Check 'uninstall' (Invoke-Setup $root '-Uninstall') 0
        Check 'PATH restored' (Get-Raw 'Path') $path
    }
} finally {
    $env:AQL_SETUP_TEST = $null
    Remove-Item $key -Recurse -ErrorAction SilentlyContinue
    Remove-Item $sandbox -Recurse -Force -ErrorAction SilentlyContinue
}
Check 'the real account is unchanged' ((Get-RealState) -join "`n") ($before -join "`n")
if ($failures) { Write-Host "$failures failed"; exit 1 }
Write-Host 'account: all passed'
