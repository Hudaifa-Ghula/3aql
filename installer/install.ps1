# Installs the newest 3aql release for this Windows account, without the wizard:
#
#   irm https://raw.githubusercontent.com/Hudaifa-Ghula/3aql/main/installer/install.ps1 | iex
#
# It downloads the zip from the release page, compares it with the published
# SHA-256, unpacks it to %LOCALAPPDATA%\Programs\aql and runs setup.ps1 there.
# Run it again to update.

# The newest release that has the zip. Other releases can hold only the VS Code
# extension, and GitHub's own "latest" leaves out pre-releases.
function Select-AqlRelease($releases) {
    foreach ($release in $releases) {
        $names = @($release.assets | ForEach-Object { $_.name })
        if (-not $release.draft -and $names -contains 'SHA256SUMS.txt' -and $names -match '^aql-[0-9.]+-windows-x64\.zip$') {
            return $release.tag_name
        }
    }
    throw 'No 3aql release has a zip for Windows yet.'
}

function Install-Aql {
    param(
        [string] $Repository = 'Hudaifa-Ghula/3aql',
        [string] $Folder = "$env:LOCALAPPDATA\Programs\aql",
        # Tests give a folder here that stands in for the release page.
        [string] $From
    )
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor 'Tls12'

    if (Test-Path -LiteralPath "$Folder\uninstall.exe") {
        throw "3aql was installed here with the wizard. Update it with the newest wizard instead."
    }
    if ((Test-Path -LiteralPath $Folder) -and -not (Test-Path -LiteralPath "$Folder\setup.ps1") -and (Get-ChildItem -LiteralPath $Folder -Force)) {
        throw "$Folder already has other files in it."
    }

    if (-not $From) {
        $releases = Invoke-RestMethod "https://api.github.com/repos/$Repository/releases?per_page=100" -UseBasicParsing
        $tag = Select-AqlRelease $releases
    }

    $temporary = Join-Path ([IO.Path]::GetTempPath()) "aql-$([guid]::NewGuid())"
    New-Item -ItemType Directory $temporary | Out-Null
    try {
        $get = {
            param($name, $target)
            if ($From) { Copy-Item -LiteralPath (Join-Path $From $name) $target }
            else { Invoke-WebRequest "https://github.com/$Repository/releases/download/$tag/$name" -OutFile $target -UseBasicParsing }
        }
        & $get 'SHA256SUMS.txt' "$temporary\sums.txt"
        $line = Get-Content "$temporary\sums.txt" | Where-Object { $_ -match '^([0-9a-f]{64}) [ *](aql-[0-9.]+-windows-x64\.zip)$' } | Select-Object -First 1
        if (-not $line) { throw 'The release has no zip for Windows.' }
        $sum, $name = $line -split ' [ *]', 2
        Write-Host "Downloading $name"
        & $get $name "$temporary\aql.zip"
        if ((Get-FileHash "$temporary\aql.zip" -Algorithm SHA256).Hash -ne $sum) {
            throw 'The download does not match its published SHA-256. Nothing was installed.'
        }
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory("$temporary\aql.zip", "$temporary\new")

        # Only what came from an earlier zip is replaced. setup-state.json stays.
        New-Item -ItemType Directory -Force $Folder | Out-Null
        foreach ($item in Get-ChildItem "$temporary\new\aql") {
            $target = Join-Path $Folder $item.Name
            if (Test-Path -LiteralPath $target) { Remove-Item -LiteralPath $target -Recurse -Force }
            Copy-Item -LiteralPath $item.FullName $target -Recurse
        }
    } finally {
        Remove-Item -LiteralPath $temporary -Recurse -Force
    }

    & "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "$Folder\setup.ps1"
    if ($LASTEXITCODE -eq 1) { throw "3aql is in $Folder, but a step above failed." }
    Write-Host ''
    Write-Host 'Done. Open a new terminal and type: aql --version'
    Write-Host "To remove it: powershell -ExecutionPolicy Bypass -File `"$Folder\setup.ps1`" -Uninstall, then delete the folder."
}

Install-Aql
