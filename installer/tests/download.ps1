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

# Which release is chosen, from a list like the one GitHub gives, newest first.
function New-Release([string] $tag, [string[]] $files, [bool] $draft = $false) {
    [pscustomobject]@{ tag_name = $tag; draft = $draft; prerelease = $true; assets = @($files | ForEach-Object { [pscustomobject]@{ name = $_ } }) }
}
$full = 'SHA256SUMS.txt', 'aql-0.2.0-windows-x64.zip', 'aql-0.2.0-setup.exe'
$list = @((New-Release 'draft' $full $true), (New-Release 'vscode-v0.3.0' 'aql-0.3.0.vsix'), (New-Release 'v0.2.0' $full), (New-Release 'v0.1.0' $full))
Check 'newest release with a zip' (Select-AqlRelease $list) 'v0.2.0'
$message = ''
try { Select-AqlRelease @($list[1]) } catch { $message = "$_" }
Check 'no release with a zip' ($message -like 'No 3aql release*') $true

$folder = "$sandbox\aql"
$release = "$sandbox\release"
New-Item -ItemType Directory -Force $release | Out-Null
try {
    $env:AQL_SETUP_TEST = $sandbox
    Copy-Item "$PSScriptRoot\..\out\SHA256SUMS.txt", "$PSScriptRoot\..\out\*-windows-x64.zip" $release
    Install-Aql -Folder $folder -From $release
    Check 'installed' (Test-Path "$folder\toolchain\bin\gcc.exe") $true
    Check 'PATH' (Get-Item $key).GetValue('Path') "$folder\bin"
    $state = [IO.File]::ReadAllText("$folder\setup-state.json")
    [IO.File]::WriteAllText("$folder\bin\old.txt", '')
    # sha256sum on Windows writes " *" between the sum and the name.
    $sums = [IO.File]::ReadAllText("$release\SHA256SUMS.txt")
    [IO.File]::WriteAllText("$release\SHA256SUMS.txt", $sums.Replace('  ', ' *'))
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
