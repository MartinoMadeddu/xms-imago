# Builds and starts Imago on Windows: .\build.ps1 [--debug] [--no-run] [--no-build]   (-Debug, -NoRun and -NoBuild work too)
# Whatever the build needs and is missing is installed first with winget, every time, nothing to ask for:
# Visual Studio 2022 Build Tools with the C++ workload, Rust with rustup (brought up to date when older than
# Imago needs) and ffmpeg.
#   --debug     debug build (target\debug) instead of release (target\release)
#   --no-run    build, but do not start Imago
#   --no-build  only install what is missing
# --deps and --run, from before everything was installed and Imago started by itself, are still taken.
# Imago is pure Rust: cargo fetches and builds everything else. Export Movie needs ffmpeg on the PATH.
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$run = $true; $build = $true; $buildProfile = "release"
foreach ($a in $args) {
    switch -Regex ($a) {
        '^-{1,2}deps$'              { }
        '^-{1,2}debug$'             { $buildProfile = "debug" }
        '^-{1,2}run$'               { }
        '^-{1,2}no-?run$'           { $run = $false }
        '^-{1,2}no-?build$'         { $build = $false }
        default                     { throw "unknown option $a" }
    }
}

# The rustc Imago needs (rust-version in Cargo.toml).
$need = (Select-String -Path Cargo.toml -Pattern '^rust-version = "(.*)"' | Select-Object -First 1).Matches.Groups[1].Value
if (-not $need) { $need = "1.95" }

# rustup's cargo, for a shell started before Rust was installed.
function Add-CargoPath {
    $bin = Join-Path $env:USERPROFILE ".cargo\bin"
    if ((Test-Path $bin) -and ($env:PATH -notlike "*$bin*")) { $env:PATH = "$bin;$env:PATH" }
}

function Need-Winget {
    if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
        throw "winget is missing: install Visual Studio 2022 Build Tools with the C++ workload and Rust (https://rustup.rs) by hand"
    }
}
$winget = @("-e", "--accept-source-agreements", "--accept-package-agreements")
& {
    # The MSVC linker and Windows SDK, which Rust's Windows target needs.
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $vc = if (Test-Path $vswhere) {
        & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    }
    if (-not $vc) {
        Need-Winget
        Write-Host "Installing Visual Studio 2022 Build Tools with the C++ workload."
        winget install --id Microsoft.VisualStudio.2022.BuildTools @winget `
            --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
    }
    Add-CargoPath
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Need-Winget
        Write-Host "Installing Rust with rustup."
        winget install --id Rustlang.Rustup @winget
        Add-CargoPath
        rustup default stable
    }
    $have = ((rustc --version) -split ' ')[1]
    if ([version]($have -replace '-.*$', '') -lt [version]$need) {
        Write-Host "Rust $have is older than $need`: bringing it up to date."
        rustup update stable
    }
    if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) {
        Need-Winget
        winget install --id Gyan.FFmpeg @winget
    }
}

if (-not $build) { exit 0 }

if ($buildProfile -eq "release") { cargo build --release } else { cargo build }
if ($LASTEXITCODE) { throw "build failed" }
$bin = "target\$buildProfile\xms-imago.exe"
Write-Host "Built $bin"

if ($run) { & ".\$bin" }
