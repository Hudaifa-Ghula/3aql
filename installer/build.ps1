# Makes the wizard and the zip from files that are already on this computer.
#
#   .\build.ps1 [-Aql aql.exe] [-Vsix aql.vsix] [-Toolchain w64devkit]
#
# Nothing is downloaded or published. Results go to installer\out.

[CmdletBinding()]
param(
    # Without values: aql.exe and the newest extension in dist, and .tools.
    [string] $Aql,
    [string] $Vsix,
    [string] $Toolchain,
    # The wizard takes minutes to compress. This leaves it out.
    [switch] $ZipOnly
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem

if (-not $Aql) { $Aql = "$PSScriptRoot\..\dist\aql.exe" }
if (-not $Toolchain) { $Toolchain = "$PSScriptRoot\..\.tools\w64devkit" }
if (-not $Vsix) {
    $Vsix = Get-ChildItem "$PSScriptRoot\..\dist\*.vsix" |
        Sort-Object { [version][regex]::Match($_.Name, '\d+\.\d+\.\d+').Value } |
        Select-Object -Last 1 -ExpandProperty FullName
}
$Aql, $Vsix, $Toolchain = $Aql, $Vsix, $Toolchain | ForEach-Object { (Resolve-Path -LiteralPath $_).ProviderPath }
$build = Join-Path $PSScriptRoot 'build'
$out = Join-Path $PSScriptRoot 'out'
$files = Join-Path $build 'aql'
if (Test-Path $files) { Remove-Item $files -Recurse -Force }
foreach ($folder in "$files\bin", "$files\vscode", "$files\licenses", $out) {
    New-Item -ItemType Directory -Force $folder | Out-Null
}

$version = [regex]::Match((& $Aql --version), '\d+\.\d+\.\d+').Value
if (-not $version) { throw 'aql --version gave no version' }

# aql, the extension, setup.ps1
Copy-Item $Aql "$files\bin\aql.exe"
Copy-Item "$PSScriptRoot\setup.ps1" $files
$zip = [IO.Compression.ZipFile]::OpenRead($Vsix)
try {
    $reader = New-Object IO.StreamReader($zip.GetEntry('extension/package.json').Open())
    $manifest = $reader.ReadToEnd() | ConvertFrom-Json
    $reader.Close()
} finally { $zip.Dispose() }
$name = "aql-$($manifest.version).vsix"
Copy-Item $Vsix "$files\vscode\$name"
[IO.File]::WriteAllText("$files\vscode\extension.json",
    (@{ id = "$($manifest.publisher).$($manifest.name)"; file = $name } | ConvertTo-Json))

# The part of w64devkit that compiles 64-bit C. The rest is C++, Fortran,
# 32-bit libraries, an editor and other programs that aql does not use.
$gccVersion = (Get-ChildItem "$Toolchain\lib\gcc\x86_64-w64-mingw32" -Directory | Select-Object -First 1).Name
$gccLib = "lib\gcc\x86_64-w64-mingw32\$gccVersion"
$gccExec = "libexec\gcc\x86_64-w64-mingw32\$gccVersion"
$libraries = 'advapi32', 'bcrypt', 'comctl32', 'comdlg32', 'dbghelp', 'gdi32', 'kernel32', 'm', 'mingw32',
    'mingwex', 'moldname', 'msvcrt', 'msvcrt-os', 'ntdll', 'ole32', 'oleaut32', 'psapi', 'pthread', 'shell32',
    'shlwapi', 'synchronization', 'ucrt', 'ucrtbase', 'user32', 'userenv', 'uuid', 'version', 'winmm',
    'winpthread', 'ws2_32', 'chkstk', 'memory'
$parts = @('bin\gcc.exe', 'bin\as.exe', 'bin\ld.exe', "$gccExec\cc1.exe", "$gccExec\collect2.exe",
    "$gccLib\crtbegin.o", "$gccLib\crtend.o", "$gccLib\crtfastmath.o", "$gccLib\libgcc.a",
    "$gccLib\include", "$gccLib\include-fixed")
$parts += Get-ChildItem "$Toolchain\lib\*.o" | ForEach-Object { "lib\$($_.Name)" }
$parts += $libraries | ForEach-Object { "lib\lib$_.a" } | Where-Object { Test-Path "$Toolchain\$_" }
$parts += Get-ChildItem "$Toolchain\include" |
    Where-Object { $_.Name -notin 'c++', 'ddk', 'wrl', 'GL', 'KHR' -and $_.Extension -ne '.idl' } |
    ForEach-Object { "include\$($_.Name)" }
foreach ($part in $parts) {
    $target = "$files\toolchain\$part"
    New-Item -ItemType Directory -Force (Split-Path $target) | Out-Null
    Copy-Item -LiteralPath "$Toolchain\$part" $target -Recurse
}

# Licences of the parts, and where their source is.
$kit = (Get-Content "$Toolchain\VERSION.txt" -TotalCount 1).Trim()
Copy-Item "$PSScriptRoot\licenses\*" "$files\licenses"
Copy-Item "$Toolchain\COPYING.MinGW-w64-runtime.txt" "$files\licenses"
$notice = [IO.File]::ReadAllText("$PSScriptRoot\licenses\THIRD-PARTY.txt")
[IO.File]::WriteAllText("$files\licenses\THIRD-PARTY.txt",
    $notice.Replace('@KIT@', $kit).Replace('@GCC@', $gccVersion).Replace('@AQL@', $version))
Copy-Item "$PSScriptRoot\..\LICENSE" "$files\licenses"

# The zip, with forward slashes in its names.
$zipFile = "$out\aql-$version-windows-x64.zip"
if (Test-Path $zipFile) { Remove-Item $zipFile }
$zip = [IO.Compression.ZipFile]::Open($zipFile, 'Create')
try {
    foreach ($file in Get-ChildItem $files -Recurse -File) {
        $entry = 'aql/' + $file.FullName.Substring($files.Length + 1).Replace('\', '/')
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $file.FullName, $entry)
    }
} finally { $zip.Dispose() }

# The wizard. An old one must not stay beside a new zip.
$wizard = "$out\aql-$version-setup.exe"
if (Test-Path $wizard) { Remove-Item $wizard }
if (-not $ZipOnly) {
    $size = [int]((Get-ChildItem $files -Recurse -File | Measure-Object Length -Sum).Sum / 1KB)
    & "$Toolchain\bin\makensis.exe" -V2 -INPUTCHARSET UTF8 "-DVERSION=$version" "-DFILES=$files" "-DSIZE=$size" `
        "-DOUT=$wizard" "$PSScriptRoot\wizard.nsi"
    if ($LASTEXITCODE -ne 0) { throw 'makensis failed' }
}

$sums = foreach ($file in Get-ChildItem "$out\aql-$version-*", "$out\aql-toolchain-$kit-*" -Include *.zip, *.exe) {
    "$((Get-FileHash $file.FullName -Algorithm SHA256).Hash.ToLower())  $($file.Name)"
}
[IO.File]::WriteAllText("$out\SHA256SUMS.txt", (($sums -join "`n") + "`n"))
Get-ChildItem $out | ForEach-Object { '{0,8:N1} MB  {1}' -f ($_.Length / 1MB), $_.Name }
