$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$installer = Join-Path $projectRoot 'target/installer/WindowWings-Setup-x64.exe'
$builtExe = Join-Path $projectRoot 'target/x86_64-pc-windows-msvc/release/WindowWings.exe'
$installDir = Join-Path $env:LOCALAPPDATA 'Programs/WindowWings'
$installedExe = Join-Path $installDir 'WindowWings.exe'
$uninstaller = Join-Path $installDir 'unins000.exe'
$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'WindowWings.lnk'
$desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'WindowWings.lnk'
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\WindowWings_is1'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$startupCommand = '"' + $installedExe + '"'

function Invoke-SetupProgram([string] $Path) {
    $process = Start-Process -FilePath $Path -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne 0) {
        throw "Installer program $Path exited with code $($process.ExitCode)."
    }
}

function Get-LoginStartup {
    if (Test-Path -LiteralPath $runKey) {
        (Get-Item -LiteralPath $runKey).GetValue('WindowWings')
    }
}

if ((Test-Path $installDir) -or (Test-Path $startMenu) -or (Test-Path $desktop) -or
    (Test-Path $uninstallKey) -or $null -ne (Get-LoginStartup)) {
    throw 'The installer smoke test requires a user profile without an existing WindowWings installation.'
}

try {
    Invoke-SetupProgram $installer
    if ((Get-FileHash -LiteralPath $installedExe).Hash -ne (Get-FileHash -LiteralPath $builtExe).Hash) {
        throw 'The installed executable does not match the CI build.'
    }
    $shell = New-Object -ComObject WScript.Shell
    if (!(Test-Path $startMenu) -or $shell.CreateShortcut($startMenu).TargetPath -ne $installedExe) {
        throw 'The Start menu shortcut does not point to the installed executable.'
    }
    if ((Test-Path $desktop) -or !(Test-Path $uninstallKey)) {
        throw 'Expected a per-user uninstall entry and no desktop shortcut.'
    }

    if (!(Test-Path $runKey)) {
        New-Item -Path $runKey | Out-Null
    }
    New-ItemProperty -LiteralPath $runKey -Name WindowWings -Value $startupCommand -PropertyType String | Out-Null
    Invoke-SetupProgram $uninstaller

    if ((Test-Path $installedExe) -or (Test-Path $startMenu) -or (Test-Path $uninstallKey) -or
        $null -ne (Get-LoginStartup)) {
        throw 'Uninstall left behind an executable, shortcut, uninstall entry, or login startup entry.'
    }
} finally {
    if (Test-Path $uninstaller) {
        Invoke-SetupProgram $uninstaller
    }
    if ((Get-LoginStartup) -eq $startupCommand) {
        Remove-ItemProperty -LiteralPath $runKey -Name WindowWings
    }
}
