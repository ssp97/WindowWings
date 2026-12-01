param(
    [string] $Compiler
)

$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot

if (-not $Compiler) {
    $Compiler = (Get-Command ISCC.exe -CommandType Application -ErrorAction SilentlyContinue).Source
    if (-not $Compiler) {
        $standardPaths = @(
            "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
            "$env:ProgramFiles\Inno Setup 7\ISCC.exe"
            "${env:ProgramFiles(x86)}\Inno Setup 7\ISCC.exe"
        )
        $Compiler = $standardPaths | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
    }
}
if (-not $Compiler -or -not (Test-Path -LiteralPath $Compiler -PathType Leaf)) {
    throw 'Inno Setup compiler not found. Install Inno Setup or pass -Compiler with the path to ISCC.exe.'
}

$metadata = cargo metadata --locked --no-deps --format-version 1 --manifest-path (Join-Path $projectRoot 'Cargo.toml')
if ($LASTEXITCODE -ne 0) {
    throw 'Could not read the package version from Cargo.'
}
$version = ($metadata | ConvertFrom-Json).packages[0].version

if ($env:GITHUB_REF_TYPE -eq 'tag' -and $env:GITHUB_REF_NAME -ne "v$version") {
    throw "The release tag $env:GITHUB_REF_NAME must match the Cargo package version v$version."
}

& $Compiler "/DAppVersion=$version" (Join-Path $PSScriptRoot 'WindowWings.iss')
if ($LASTEXITCODE -ne 0) {
    throw "Inno Setup failed with exit code $LASTEXITCODE."
}
