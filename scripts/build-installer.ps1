# Builds the one-step installer: Norbanner_<version>_x64-setup.exe.
# Usage: scripts/build-installer.ps1 [-GameSafe]   (from any folder)
#
# With -GameSafe, compiles `norbanner` and `norbanner-settings` with
# `--features game-safe` (no WH_KEYBOARD_LL hook, SendInput, AttachThreadInput,
# PrintWindow, or game-process OpenProcess calls).
#
# With TAURI_SIGNING_PRIVATE_KEY (and TAURI_SIGNING_PRIVATE_KEY_PASSWORD) set,
# it also writes the updater signature (<installer>.sig). Without them it
# looks for the key in %USERPROFILE%\.tauri\norbanner.key (no password);
# without either it builds an unsigned installer, fine for local testing.
#
# Uses the MSVC toolchain when Visual Studio's build tools are installed (as
# in CI) and the GNU one otherwise, with a MinGW from winget (WinLibs) on PATH.

param(
    [switch]$GameSafe
)

# Not 'Stop': Windows PowerShell turns cargo's progress on stderr into errors;
# each native step checks $LASTEXITCODE instead.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
$origPath = $env:PATH
$origToolchain = $env:RUSTUP_TOOLCHAIN
$origSigningKey = $env:TAURI_SIGNING_PRIVATE_KEY
$origSigningPassword = $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD
$unsigned = $null
Push-Location $root
try {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path $vswhere) {
        # The host toolchain, so outputs stay in target/release (CI expects it).
        $triple = 'x86_64-pc-windows-msvc'
        $targetArgs = @()
        $release = 'release'
    } else {
        $triple = 'x86_64-pc-windows-gnu'
        $mingw = Get-ChildItem (Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Packages') -Directory -Filter 'BrechtSanders.WinLibs*' -ErrorAction SilentlyContinue |
            ForEach-Object { Join-Path $_.FullName 'mingw64\bin' } |
            Where-Object { Test-Path $_ } |
            Select-Object -First 1
        if (-not $mingw) { throw 'Neither MSVC build tools nor WinLibs MinGW were found.' }
        $env:PATH = "$env:USERPROFILE\.cargo\bin;$mingw;$env:PATH"
        $env:RUSTUP_TOOLCHAIN = "stable-$triple"
        $targetArgs = @('--target', $triple)
        $release = "$triple/release"
    }

    $featureArgs = if ($GameSafe) { @('--features', 'game-safe') } else { @() }
    if ($GameSafe) {
        Write-Host 'Building Norbanner with --features game-safe...'
    }

    $metaRaw = cargo metadata --format-version 1 --no-deps
    if ($LASTEXITCODE) { throw 'cargo metadata failed' }
    $meta = $metaRaw | ConvertFrom-Json
    $target = $meta.target_directory
    $settingsPkg = $meta.packages | Where-Object { $_.name -eq 'norbanner-settings' } | Select-Object -First 1
    if (-not $settingsPkg) { throw 'could not find norbanner-settings package in cargo metadata' }
    $version = $settingsPkg.version
    cargo build --release -p norbanner @featureArgs @targetArgs
    if ($LASTEXITCODE) { throw 'cargo build norbanner failed' }
    # The animated window the installer shows (see installer/hooks.nsh).
    cargo build --release -p norbanner-splash @targetArgs
    if ($LASTEXITCODE) { throw 'cargo build norbanner-splash failed' }

    # Windows does not come with Visual C++'s runtime: a program that asks for
    # its DLL would not open on a clean PC (see static_vcruntime in build.rs).
    foreach ($program in 'norbanner.exe', 'norbanner-splash.exe') {
        $bytes = [IO.File]::ReadAllBytes((Join-Path $target "$release/$program"))
        if ([Text.Encoding]::ASCII.GetString($bytes) -match '(?i)(vcruntime|msvcp)\d+\w*\.dll') {
            throw "$program needs $($Matches[0]), which Windows does not include"
        }
    }

    # Tauri bundles sidecars from src-tauri/binaries/<name>-<target triple>.exe.
    $binaries = Join-Path $root 'apps/settings/src-tauri/binaries'
    New-Item -ItemType Directory -Force $binaries -ErrorAction Stop | Out-Null
    Copy-Item (Join-Path $target "$release/norbanner.exe") (Join-Path $binaries "norbanner-$triple.exe") -Force -ErrorAction Stop
    Copy-Item (Join-Path $target "$release/norbanner-splash.exe") $binaries -Force -ErrorAction Stop

    $localKey = Join-Path $env:USERPROFILE '.tauri\norbanner.key'
    if (-not $env:TAURI_SIGNING_PRIVATE_KEY -and (Test-Path $localKey)) {
        $env:TAURI_SIGNING_PRIVATE_KEY = $localKey
        $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
    }

    $configs = @('--config', 'src-tauri/tauri.bundle.conf.json')
    if (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
        Write-Warning 'TAURI_SIGNING_PRIVATE_KEY is not set: building without the updater signature.'
        $unsigned = Join-Path $env:TEMP 'norbanner-unsigned.conf.json'
        '{ "bundle": { "createUpdaterArtifacts": false } }' | Set-Content -Encoding ascii $unsigned
        $configs += @('--config', $unsigned)
    }

    $nsisDir = Join-Path $target "$release/bundle/nsis"
    $expectedName = "Norbanner_${version}_x64-setup.exe"
    $expectedInstaller = Join-Path $nsisDir $expectedName
    if ($GameSafe) {
        # Clear any stale standard installer for this version before building so
        # we only rename the freshly produced game-safe artifact.
        Remove-Item -LiteralPath $expectedInstaller, "$expectedInstaller.sig" -Force -ErrorAction SilentlyContinue
    }

    Push-Location (Join-Path $root 'apps/settings')
    try {
        pnpm tauri build @featureArgs @targetArgs @configs
        if ($LASTEXITCODE) { throw 'tauri build failed' }
    } finally { Pop-Location }

    if ($GameSafe) {
        if (-not (Test-Path -LiteralPath $expectedInstaller -PathType Leaf)) {
            throw "expected installer not found: $expectedInstaller"
        }
        $gameSafeName = "Norbanner_${version}_x64-game-safe-setup.exe"
        $gameSafePath = Join-Path $nsisDir $gameSafeName
        Move-Item -LiteralPath $expectedInstaller -Destination $gameSafePath -Force -ErrorAction Stop
        $sig = "$expectedInstaller.sig"
        if (Test-Path -LiteralPath $sig -PathType Leaf) {
            Move-Item -LiteralPath $sig -Destination "$gameSafePath.sig" -Force -ErrorAction Stop
        }
    }

    Get-ChildItem (Join-Path $nsisDir '*-setup.exe*') |
        Select-Object FullName, @{ n = 'MB'; e = { [math]::Round($_.Length / 1MB, 2) } }
} finally {
    if ($unsigned -and (Test-Path -LiteralPath $unsigned)) {
        Remove-Item -LiteralPath $unsigned -Force -ErrorAction SilentlyContinue
    }
    $env:PATH = $origPath
    $env:RUSTUP_TOOLCHAIN = $origToolchain
    $env:TAURI_SIGNING_PRIVATE_KEY = $origSigningKey
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $origSigningPassword
    Pop-Location
}
