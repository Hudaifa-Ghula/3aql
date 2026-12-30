# Tests install.ps1 in a sandbox, with installer\out in place of the release page.
# Run build.ps1 first.

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2
$sandbox = Join-Path ([IO.Path]::GetTempPath()) "aql-setup-test-$PID"
$key = 'HKCU:\Software\aql-setup-test'
$failures = 0
function Check([string] $what, $actual, $expected) {
    if ("$actual" -cne "$expected") { $script:failures++; Write-Host "FAILED $what`n  expected: $expected`n  actual:   $actual" }
    else { Write-Host "ok     $what" }
}

# Everything but the last line, which starts the installation.
$text = [IO.File]::ReadAllText("$PSScriptRoot\..\install.ps1")
Invoke-Expression $text.Substring(0, $text.LastIndexOf('Install-Aql'))
$folder = "$sandbox\aql"
$release = "$sandbox\release"
New-Item -ItemType Directory -Force $release | Out-Null
try {
    $env:AQL_SETUP_TEST = $sandbox
    Copy-Item "$PSScriptRoot\..\out\SHA256SUMS.txt", "$PSScriptRoot\..\out\*.zip" $release
    Install-Aql -Folder $folder -From $release
    Check 'installed' (Test-Path "$folder\toolchain\bin\gcc.exe") $true
    Check 'PATH' (Get-Item $key).GetValue('Path') "$folder\bin"
    $state = [IO.File]::ReadAllText("$folder\setup-state.json")
    [IO.File]::WriteAllText("$folder\bin\old.txt", '')
    Install-Aql -Folder $folder -From $release
    Check 'updated' (Test-Path "$folder\bin\old.txt") $false
    Check 'still knows what to undo' (($state | ConvertFrom-Json).PSObject.Properties.Name | Sort-Object) `
        (([IO.File]::ReadAllText("$folder\setup-state.json") | ConvertFrom-Json).PSObject.Properties.Name | Sort-Object)

    # A damaged download changes nothing.
    $zip = (Get-Item "$release\*.zip").FullName
    [IO.File]::WriteAllText($zip, 'damaged')
    $message = ''
    try { Install-Aql -Folder "$sandbox\other" -From $release } catch { $message = "$_" }
    Check 'damaged download' ($message -like '*SHA-256*') $true
    Check 'nothing installed' (Test-Path "$sandbox\other") $false

    # Another program's folder is refused.
    New-Item -ItemType Directory "$sandbox\busy" | Out-Null
    [IO.File]::WriteAllText("$sandbox\busy\mine.txt", '')
    $message = ''
    try { Install-Aql -Folder "$sandbox\busy" -From $release } catch { $message = "$_" }
    Check 'folder in use' ($message -like '*other files*') $true
} finally {
    $env:AQL_SETUP_TEST = $null
    Remove-Item $key -Recurse -ErrorAction SilentlyContinue
    Remove-Item $sandbox -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failures) { exit 1 }
Write-Host 'download: all passed'
