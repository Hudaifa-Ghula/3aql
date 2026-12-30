# Checks how setup.ps1 edits settings.json, as text. Changes nothing outside
# this process. Run: powershell -ExecutionPolicy Bypass -File tests\text.ps1

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2
$tree = [Management.Automation.Language.Parser]::ParseFile("$PSScriptRoot\..\setup.ps1", [ref]$null, [ref]$null)
$tree.FindAll({ $args[0] -is [Management.Automation.Language.FunctionDefinitionAst] }, $false) |
    ForEach-Object { . ([scriptblock]::Create($_.Extent.Text)) }

$failures = 0
function Check([string] $what, $actual, $expected) {
    if ($actual -cne $expected) {
        $script:failures++
        Write-Host "FAILED $what`n  expected: $expected`n  actual:   $actual"
    }
}

$name = 'aql.compiler'
$arabic = -join [char[]](0x62D, 0x630, 0x64A, 0x641, 0x629)
$value = "C:\Users\$arabic\it's here\gcc.exe"

# Adding and then removing gives back the same characters.
$samples = [ordered]@{
    'empty object' = '{}'
    'empty with lines' = "{`n}`n"
    'one line' = '{ "a": 1 }'
    'plain' = "{`r`n    `"a`": 1,`r`n    `"b`": [1, 2, {`"c`": `"}`"}]`r`n}`r`n"
    'trailing comma' = "{`n  `"a`": 1,`n}"
    'comments' = "// first { `"aql.compiler`": 1 }`n{ // here`n  /* , } */ `"a`": `"// no \`" , }`", // why, not`n  `"b`": {`"aql.compiler`": `"inner`"} /* x */ , `n}`n// last"
    'comment in value' = "{`n  `"a`": /* 5, */ true`n  // `"b`": 2,`n}"
    'byte order mark' = [char]0xFEFF + "{`n  `"a`": null`n}"
    'only a comment' = "{`n  // nothing yet`n}"
}
foreach ($key in $samples.Keys) {
    $text = $samples[$key]
    Check "$key, absent" (Get-Setting $text $name) $null
    $added = Add-Setting $text $name $value
    Check "$key, added" (Get-Setting $added $name) $value
    $removed = Remove-Setting $added $name
    if ($key -eq 'empty object') { $removed = $removed.Replace("`n", '') }
    Check "$key, restored" $removed $text
}

Check 'no file, absent' (Get-Setting '' $name) $null
$new = Add-Setting (Remove-Setting '' $name) $name $value
Check 'no file' (Get-Setting $new $name) $value
Check 'no file, restored' (Remove-Setting $new $name).Trim() "{`n}"

# Where a user or VS Code moved the property.
Check 'last' (Remove-Setting "{`n  `"a`": 1,`n  `"aql.compiler`": `"x`"`n}" $name) "{`n  `"a`": 1`n}"
Check 'last, comma' (Remove-Setting "{`n  `"a`": 1,`n  `"aql.compiler`": `"x`",`n}" $name) "{`n  `"a`": 1,`n}"
Check 'middle' (Remove-Setting "{`n  `"a`": 1,`n  `"aql.compiler`": `"x`",`n  `"b`": 2`n}" $name) "{`n  `"a`": 1,`n  `"b`": 2`n}"
Check 'same line' (Get-Setting (Remove-Setting '{"a": 1, "aql.compiler": "x", "b": 2}' $name) 'b') '2'

# Text that is not settings is refused, so the file stays untouched.
foreach ($bad in '[]', '{', '{"a"}', '{"a": }', '{"a": 1} x', '{"a": "b}', '{ /* }', '{"a": 1 "b": 2', 'null', '{a: 1}') {
    $refused = $false
    try { [void](Find-Properties $bad) } catch { $refused = $true }
    Check "refuses $bad" $refused $true
}

if ($failures) { exit 1 }
Write-Host 'text: all passed'
