# Makes out\aql-toolchain-<version>-source.zip, the source code that the GPL
# asks for beside a release that includes GCC. Needed again only when the
# version of w64devkit changes.
#
# Downloads about 150 MB, from the addresses in w64devkit's own Dockerfile, and
# compares every file with the SHA-256 written there.

[CmdletBinding()]
param([string] $Toolchain)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Set-StrictMode -Version 2
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor 'Tls12'

if (-not $Toolchain) { $Toolchain = "$PSScriptRoot\..\.tools\w64devkit" }
$Toolchain = (Resolve-Path -LiteralPath $Toolchain).ProviderPath
$version = (Get-Content "$Toolchain\VERSION.txt" -TotalCount 1).Trim()
$docker = [IO.File]::ReadAllText("$Toolchain\Dockerfile")
$values = @{}
foreach ($match in [regex]::Matches($docker, '(?m)^\s*(?:ARG\s+)?(\w+_(?:VERSION|SHA256))=(\S+)')) {
    $values[$match.Groups[1].Value] = $match.Groups[2].Value
}

$folder = "$PSScriptRoot\build\source"
New-Item -ItemType Directory -Force $folder, "$PSScriptRoot\out" | Out-Null
$archives = foreach ($part in 'BINUTILS', 'GCC', 'GMP', 'MPC', 'MPFR', 'MINGW') {
    $pattern = '--checksum=sha256:\$' + $part + '_SHA256\s*\\\s*(\S+)'
    $address = [regex]::Match($docker, $pattern).Groups[1].Value.Replace('$' + $part + '_VERSION', $values["${part}_VERSION"])
    if ($address -notmatch '^https://[^$]+$') { throw "No address for $part in the Dockerfile" }
    $file = Join-Path $folder ($address -split '/')[-1]
    # SourceForge answers PowerShell's own name, which looks like a browser, with a web page.
    if (-not (Test-Path $file)) { Write-Host $address; Invoke-WebRequest $address -OutFile $file -UseBasicParsing -UserAgent 'aql-source' }
    if ((Get-FileHash $file).Hash -ne $values["${part}_SHA256"]) { Remove-Item $file; throw "$address does not match its SHA-256" }
    $file
}

$zipFile = "$PSScriptRoot\out\aql-toolchain-$version-source.zip"
if (Test-Path $zipFile) { Remove-Item $zipFile }
$zip = [IO.Compression.ZipFile]::Open($zipFile, 'Create')
try {
    $top = "w64devkit-$version"
    foreach ($file in $archives) {
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $file, "$top/dl/$(Split-Path $file -Leaf)", 'NoCompression')
    }
    # The build script and patches come with w64devkit itself.
    $own = @(Get-Item "$Toolchain\Dockerfile", "$Toolchain\README.md") + @(Get-ChildItem "$Toolchain\src" -Recurse -File)
    foreach ($file in $own) {
        $name = $file.FullName.Substring($Toolchain.Length + 1).Replace('\', '/')
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $file.FullName, "$top/$name")
    }
} finally { $zip.Dispose() }
Get-Item $zipFile | ForEach-Object { '{0:N1} MB  {1}' -f ($_.Length / 1MB), $_.Name }
