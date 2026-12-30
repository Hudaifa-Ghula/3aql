# Connects an unpacked copy of 3aql to this Windows account, and disconnects it.
#
#   .\setup.ps1                      PATH, the C compiler and VS Code
#   .\setup.ps1 -Only path,compiler  some of them
#   .\setup.ps1 -Uninstall           undoes exactly what was done here
#
# The wizard runs this same file. It needs no administrator rights. What it
# changed is recorded in setup-state.json, beside it, so that uninstalling
# leaves everything it did not add as it was.
#
# Exit codes: 0 done, 1 failed, 2 kept the user's own choice, 3 VS Code missing.

[CmdletBinding()]
param(
    [string[]] $Only = @('path', 'compiler', 'vscode'),
    [switch] $Uninstall
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2

$Root = $PSScriptRoot
$StateFile = Join-Path $Root 'setup-state.json'
$Bin = Join-Path $Root 'bin'

# Tests set AQL_SETUP_TEST to a folder, which then stands in for the account.
$Test = $env:AQL_SETUP_TEST
if ($Test) {
    $EnvironmentKey = 'Software\aql-setup-test'
    $SharedData = Join-Path $Test 'ProgramData'
    $CodeData = Join-Path $Test 'vscode'
    $CodeArguments = @('--user-data-dir', $CodeData, '--extensions-dir', (Join-Path $Test 'extensions'))
} else {
    $EnvironmentKey = 'Environment'
    $SharedData = $env:ProgramData
    $CodeData = Join-Path $env:APPDATA 'Code'
    $CodeArguments = @()
}
$SettingsFile = Join-Path $CodeData 'User\settings.json'

# --- What this script has changed ---------------------------------------------

function Read-State {
    $state = @{}
    if (Test-Path -LiteralPath $StateFile) {
        $saved = [IO.File]::ReadAllText($StateFile) | ConvertFrom-Json
        foreach ($item in $saved.PSObject.Properties) { $state[$item.Name] = $item.Value }
    }
    $state
}

function Save-State($state) {
    if ($state.Count -eq 0) {
        if (Test-Path -LiteralPath $StateFile) { Remove-Item -LiteralPath $StateFile }
    } else {
        [IO.File]::WriteAllText($StateFile, ($state | ConvertTo-Json))
    }
}

# --- Environment variables ----------------------------------------------------

function Get-AccountVariable([string] $name) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($EnvironmentKey)
    try {
        # Unexpanded, or %USERPROFILE% in PATH would be replaced for good.
        $key.GetValue($name, $null, 'DoNotExpandEnvironmentNames')
    } finally { $key.Close() }
}

function Set-AccountVariable([string] $name, $value) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($EnvironmentKey)
    try {
        if ($null -eq $value) {
            $key.DeleteValue($name, $false)
        } else {
            $kind = [Microsoft.Win32.RegistryValueKind]::String
            if ($name -eq 'Path') { $kind = [Microsoft.Win32.RegistryValueKind]::ExpandString }
            if ($null -ne $key.GetValue($name)) { $kind = $key.GetValueKind($name) }
            $key.SetValue($name, $value, $kind)
        }
    } finally { $key.Close() }
    if (-not $Test) {
        # Deleting a variable that does not exist changes nothing, and tells
        # running programs such as Explorer to read the variables again.
        [Environment]::SetEnvironmentVariable('AQL_SETUP_REFRESH', $null, 'User')
    }
}

function Test-SamePath([string] $a, [string] $b) {
    $clean = { param($p) [Environment]::ExpandEnvironmentVariables($p).Trim().Trim('"').TrimEnd('\') }
    (& $clean $a) -eq (& $clean $b)
}

function Install-Path($state) {
    $old = [string](Get-AccountVariable 'Path')
    foreach ($entry in $old.Split(';')) {
        if ($entry -and (Test-SamePath $entry $Bin)) {
            Write-Host 'PATH: already there.'
            return 0
        }
    }
    # In front, so removing it later gives back the old value exactly.
    $new = $Bin
    if ($old) { $new = "$Bin;$old" }
    $state['path'] = $Bin
    Save-State $state
    Set-AccountVariable 'Path' $new
    Write-Host "PATH: added $Bin"
    0
}

function Uninstall-Path($state) {
    if (-not $state.ContainsKey('path')) { return 0 }
    $old = [string](Get-AccountVariable 'Path')
    $kept = @($old.Split(';') | Where-Object { $_ -cne $state['path'] })
    $new = $kept -join ';'
    if ($new -cne $old) {
        if ($new) { Set-AccountVariable 'Path' $new } else { Set-AccountVariable 'Path' $null }
    }
    $state.Remove('path')
    Write-Host 'PATH: removed.'
    0
}

# --- C compiler ---------------------------------------------------------------

function Test-Ascii([string] $text) { $text -notmatch '[^\x20-\x7e]' }

# GCC cannot start from a folder with Arabic letters in its path, which is
# where it lands when the account name is Arabic. It then goes to ProgramData.
function Move-Toolchain($state) {
    $here = Join-Path $Root 'toolchain'
    if (Test-Ascii $here) { return $here }
    $user = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    $there = Join-Path $SharedData "aql-$user"
    if (Test-Path -LiteralPath (Join-Path $here 'bin\gcc.exe')) {
        if (Test-Path -LiteralPath $there) { Remove-Item -LiteralPath $there -Recurse -Force }
        New-Item -ItemType Directory -Path $there | Out-Null
        # Other accounts can add files under ProgramData, but not in here.
        & "$env:SystemRoot\System32\icacls.exe" $there /inheritance:r /grant:r "*${user}:(OI)(CI)F" '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' /Q | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Could not protect $there" }
        $state['toolchain'] = $there
        Save-State $state
        Get-ChildItem -LiteralPath $here -Force | Copy-Item -Destination $there -Recurse -Force
        Remove-Item -LiteralPath $here -Recurse -Force
    }
    $there
}

function Install-Compiler($state) {
    $folder = Move-Toolchain $state
    $gcc = Join-Path $folder 'bin\gcc.exe'
    if (-not (Test-Path -LiteralPath $gcc)) {
        Write-Host "C compiler: this copy of 3aql has none. Install GCC or Clang yourself."
        return 1
    }
    $state['gcc'] = $gcc
    $old = [string](Get-AccountVariable 'AQL_CC')
    if ($old -and $old -cne $gcc) {
        Save-State $state
        Write-Host "C compiler: AQL_CC is already $old, so it was kept."
        return 2
    }
    $state['AQL_CC'] = $gcc
    Save-State $state
    Set-AccountVariable 'AQL_CC' $gcc
    Write-Host "C compiler: $gcc"
    0
}

function Uninstall-Compiler($state) {
    if ($state.ContainsKey('AQL_CC')) {
        if ([string](Get-AccountVariable 'AQL_CC') -ceq $state['AQL_CC']) { Set-AccountVariable 'AQL_CC' $null }
        $state.Remove('AQL_CC')
    }
    if ($state.ContainsKey('toolchain')) {
        $expected = Join-Path $SharedData ('aql-' + [Security.Principal.WindowsIdentity]::GetCurrent().User.Value)
        if ($state['toolchain'] -eq $expected -and (Test-Path -LiteralPath $expected)) {
            Remove-Item -LiteralPath $expected -Recurse -Force
        }
        $state.Remove('toolchain')
    }
    $state.Remove('gcc')
    Write-Host 'C compiler: removed.'
    0
}

# --- VS Code settings ---------------------------------------------------------
# settings.json allows comments, so rewriting it through a JSON library would
# lose them. These functions only find positions, and one property is inserted
# or cut out as text.

function Test-Blank([string] $text) { -not $text.Trim([char]0xFEFF, ' ', "`t", "`r", "`n") }

function Find-Properties([string] $text) {
    $found = @{ Open = -1; Close = -1; Items = New-Object Collections.ArrayList }
    if (Test-Blank $text) { return $found }
    $depth = 0; $i = 0
    $end = {
        param([int] $comma)
        if ($null -ne $script:pending) {
            $script:pending.Comma = $comma
            [void]$found.Items.Add([pscustomobject]$script:pending)
            $script:pending = $null
        }
    }
    $script:pending = $null
    while ($i -lt $text.Length) {
        $c = $text[$i]; $start = $i
        if ($c -eq '/' -and $i + 1 -lt $text.Length -and $text[$i + 1] -eq '/') {
            while ($i -lt $text.Length -and $text[$i] -ne "`n") { $i++ }
            continue
        }
        if ($c -eq '/' -and $i + 1 -lt $text.Length -and $text[$i + 1] -eq '*') {
            $close = $text.IndexOf('*/', $i + 2)
            if ($close -lt 0) { throw 'unfinished comment' }
            $i = $close + 2
            continue
        }
        if ([char]::IsWhiteSpace($c) -or $c -eq [char]0xFEFF) { $i++; continue }
        if ($found.Close -ge 0) { throw 'text after the last brace' }
        if ($c -eq '"') {
            $i++
            while ($i -lt $text.Length -and $text[$i] -ne '"') {
                if ($text[$i] -eq '\') { $i++ }
                $i++
            }
            if ($i -ge $text.Length) { throw 'unfinished string' }
        }
        $i++
        if ($depth -eq 0) {
            if ($c -ne '{') { throw 'not an object' }
            $found.Open = $start; $depth = 1
            continue
        }
        if ($depth -eq 1) {
            if ($c -eq '}') { & $end (-1); $found.Close = $start; $depth = 0; continue }
            if ($c -eq ',') { & $end $start; continue }
            if ($null -eq $script:pending) {
                if ($c -ne '"') { throw 'a name was expected' }
                $script:pending = @{
                    Name = $text.Substring($start, $i - $start) | ConvertFrom-Json
                    Start = $start; ValueStart = -1; ValueEnd = -1; Comma = -1
                }
                continue
            }
            if ($c -eq ':' -and $script:pending.ValueStart -lt 0) {
                $script:pending.ValueStart = $i
                continue
            }
            if ($script:pending.ValueStart -lt 0) { throw 'a colon was expected' }
            $script:pending.ValueEnd = $i
        }
        if ($c -eq '{' -or $c -eq '[') { $depth++ }
        elseif ($c -eq '}' -or $c -eq ']') {
            $depth--
            if ($depth -eq 1) { $script:pending.ValueEnd = $i }
        }
    }
    if ($found.Close -lt 0) { throw 'the last brace is missing' }
    foreach ($item in $found.Items) { if ($item.ValueEnd -lt 0) { throw 'a value is missing' } }
    $found
}

function Get-Setting([string] $text, [string] $name) {
    foreach ($item in (Find-Properties $text).Items) {
        if ($item.Name -ceq $name) {
            $value = $text.Substring($item.ValueStart, $item.ValueEnd - $item.ValueStart).Trim()
            if ($value.StartsWith('"')) { return $value | ConvertFrom-Json }
            return $value
        }
    }
}

function Add-Setting([string] $text, [string] $name, [string] $value) {
    $line = "`n"
    if ($text.Contains("`r`n")) { $line = "`r`n" }
    $property = '"' + $name + '": ' + ($value | ConvertTo-Json)
    if (Test-Blank $text) { return "{$line    $property$line}$line" }
    $found = Find-Properties $text
    if ($found.Items.Count -gt 0) { $property += ',' }
    elseif ($text.IndexOf("`n", $found.Open) -lt 0) { $property += $line }
    $text.Insert($found.Open + 1, "$line    $property")
}

function Remove-Setting([string] $text, [string] $name) {
    $found = Find-Properties $text
    for ($n = 0; $n -lt $found.Items.Count; $n++) {
        $item = $found.Items[$n]
        if ($item.Name -cne $name) { continue }
        $from = $item.Start
        while ($from -gt 0 -and " `t".Contains($text[$from - 1])) { $from-- }
        if ($from -gt 0 -and $text[$from - 1] -eq "`n") { $from-- }
        if ($from -gt 0 -and $text[$from - 1] -eq "`r") { $from-- }
        if ($item.Comma -ge 0) {
            $between = $text.Substring($item.ValueEnd, $item.Comma - $item.ValueEnd)
            return $text.Substring(0, $from) + $between + $text.Substring($item.Comma + 1)
        }
        $text = $text.Remove($from, $item.ValueEnd - $from)
        if ($n -gt 0) { $text = $text.Remove($found.Items[$n - 1].Comma, 1) }
        return $text
    }
    $text
}

function Read-Settings {
    # Throws on bytes that are not UTF-8 instead of damaging them.
    $strict = New-Object Text.UTF8Encoding($false, $true)
    if (Test-Path -LiteralPath $SettingsFile) { return $strict.GetString([IO.File]::ReadAllBytes($SettingsFile)) }
    ''
}

function Write-Settings([string] $text) {
    New-Item -ItemType Directory -Force -Path (Split-Path $SettingsFile) | Out-Null
    [IO.File]::WriteAllBytes($SettingsFile, (New-Object Text.UTF8Encoding($false)).GetBytes($text))
}

# --- VS Code ------------------------------------------------------------------

function Find-Code {
    $places = @(
        "$env:LOCALAPPDATA\Programs\Microsoft VS Code\bin\code.cmd"
        "$env:ProgramFiles\Microsoft VS Code\bin\code.cmd"
    )
    $found = Get-Command code.cmd -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { $places += $found.Source }
    $places | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
}

function Invoke-Code([string] $code, [string[]] $arguments) {
    # VS Code writes harmless warnings to its error stream.
    $ErrorActionPreference = 'Continue'
    $output = & $code @CodeArguments @arguments 2>&1 | ForEach-Object { "$_" }
    if ($LASTEXITCODE -ne 0) { throw "VS Code failed: $($output -join ' ')" }
    $output
}

function Install-VSCode($state) {
    $code = Find-Code
    if (-not $code) {
        Write-Host 'VS Code: not found. Run setup.ps1 -Only vscode after installing it.'
        return 3
    }
    $extension = [IO.File]::ReadAllText((Join-Path $Root 'vscode\extension.json')) | ConvertFrom-Json
    if (-not $state.ContainsKey('extension') -and (Invoke-Code $code '--list-extensions') -notcontains $extension.id) {
        $state['extension'] = $extension.id
        Save-State $state
    }
    Invoke-Code $code @('--install-extension', (Join-Path $Root "vscode\$($extension.file)"), '--force') | Out-Null
    Write-Host 'VS Code: extension installed.'

    # The extension brings its own aql and defaults, so the compiler is the only
    # setting it needs, and only when the one in this folder is in use.
    if (-not $state.ContainsKey('gcc')) { return 0 }
    $gcc = $state['gcc']
    try {
        $text = Read-Settings
        $old = Get-Setting $text 'aql.compiler'
        if ($old) {
            if ($old -ceq $gcc) { return 0 }
            if (-not $state.ContainsKey('setting') -or $old -cne $state['setting']) {
                Write-Host "VS Code: aql.compiler is already $old, so it was kept."
                return 2
            }
        }
        $new = Add-Setting (Remove-Setting $text 'aql.compiler') 'aql.compiler' $gcc
        if ((Get-Setting $new 'aql.compiler') -cne $gcc) { throw 'the change could not be checked' }
    } catch {
        Write-Host "VS Code: settings.json was left as it is, because it could not be read ($_)."
        return 1
    }
    $state['setting'] = $gcc
    Save-State $state
    Write-Settings $new
    Write-Host 'VS Code: aql.compiler added to the settings.'
    0
}

function Uninstall-VSCode($state) {
    $result = 0
    if ($state.ContainsKey('setting')) {
        try {
            $text = Read-Settings
            if ((Get-Setting $text 'aql.compiler') -ceq $state['setting']) {
                Write-Settings (Remove-Setting $text 'aql.compiler')
            }
            $state.Remove('setting')
        } catch {
            Write-Host "VS Code: settings.json was left as it is, because it could not be read ($_)."
            $result = 1
        }
    }
    if ($state.ContainsKey('extension')) {
        $code = Find-Code
        if ($code -and (Invoke-Code $code '--list-extensions') -contains $state['extension']) {
            Invoke-Code $code @('--uninstall-extension', $state['extension']) | Out-Null
        }
        $state.Remove('extension')
    }
    if ($result -eq 0) { Write-Host 'VS Code: removed.' }
    $result
}

# --- Run ----------------------------------------------------------------------

# `powershell -File` passes "path,compiler" as one word.
$wanted = @(($Only -join ',').Split(',') | ForEach-Object { $_.Trim() })
$known = 'path', 'compiler', 'vscode'
foreach ($name in $wanted) {
    if ($known -notcontains $name) { Write-Host "Unknown part '$name'. Choose from: path, compiler, vscode."; exit 1 }
}
$steps = @($known | Where-Object { $wanted -contains $_ })
$state = Read-State
$worst = 0
foreach ($step in $steps) {
    try {
        $code = switch ("$step$Uninstall") {
            'pathFalse' { Install-Path $state }
            'compilerFalse' { Install-Compiler $state }
            'vscodeFalse' { Install-VSCode $state }
            'pathTrue' { Uninstall-Path $state }
            'compilerTrue' { Uninstall-Compiler $state }
            'vscodeTrue' { Uninstall-VSCode $state }
        }
    } catch {
        Write-Host "${step}: $_"
        $code = 1
    }
    Save-State $state
    # A failure matters more than a kept choice or a missing VS Code.
    if ($code -eq 1 -or $worst -eq 0) { $worst = $code }
}
exit $worst
