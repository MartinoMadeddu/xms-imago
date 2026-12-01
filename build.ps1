# Builds Imago on Windows: .\build.ps1 [--deps] [--debug] [--run]   (-Deps, -Debug and -Run work too)
#   --deps     install what the build needs first with winget: Visual Studio 2022 Build Tools with the C++ workload,
#              Rust (rustup, or brought up to date when it is there) and ffmpeg
#   --debug    debug build (target\debug) instead of release (target\release)
#   --run      start Imago when the build is done
# Imago is pure Rust: cargo fetches and builds everything else. Export Movie needs ffmpeg on the PATH.
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$deps = $false; $run = $false; $buildProfile = "release"
foreach ($a in $args) {
    switch -Regex ($a) {
        '^-{1,2}deps$'  { $deps = $true }
        '^-{1,2}debug$' { $buildProfile = "debug" }
        '^-{1,2}run$'   { $run = $true }
        default         { throw "unknown option $a" }
    }
}

# rustup's cargo, for a shell started before Rust was installed.
function Add-CargoPath {
    $bin = Join-Path $env:USERPROFILE ".cargo\bin"
    if ((Test-Path $bin) -and ($env:PATH -notlike "*$bin*")) { $env:PATH = "$bin;$env:PATH" }
}

if ($deps) {
    if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
        throw "winget is missing: install Visual Studio 2022 Build Tools with the C++ workload and Rust (https://rustup.rs) by hand"
    }
    $winget = @("-e", "--accept-source-agreements", "--accept-package-agreements")
    # The MSVC linker and Windows SDK, which Rust's Windows target needs.
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $vc = if (Test-Path $vswhere) {
        & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    }
    if (-not $vc) {
        Write-Host "Installing Visual Studio 2022 Build Tools with the C++ workload."
        winget install --id Microsoft.VisualStudio.2022.BuildTools @winget `
            --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
    }
    Add-CargoPath
    if (Get-Command rustup -ErrorAction SilentlyContinue) {
        rustup update stable
    } else {
        Write-Host "Installing Rust with rustup."
        winget install --id Rustlang.Rustup @winget
        Add-CargoPath
        rustup default stable
    }
    if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) {
        winget install --id Gyan.FFmpeg @winget
    }
}

Add-CargoPath
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Rust is missing (.\build.ps1 --deps installs it, or https://rustup.rs)"
}

if ($buildProfile -eq "release") { cargo build --release } else { cargo build }
if ($LASTEXITCODE) { throw "build failed" }
$bin = "target\$buildProfile\xms-imago.exe"
Write-Host "Built $bin"

if ($run) { & ".\$bin" }
