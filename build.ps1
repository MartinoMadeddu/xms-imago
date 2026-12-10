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

# Python 3.13, as ci/python.sh fetches it for Linux and macOS: the build
# pinned in ci/python.txt, fetched once into target\python, its SHA256
# checked, and PyO3's description of it beside it.
$pin = @{}
Get-Content ci\python.txt | Where-Object { $_ -match '^[^#].*=' } | ForEach-Object {
    $k, $v = $_ -split '=', 2; $pin[$k] = $v
}
$target = "x86_64-pc-windows-msvc"
$pyFolder = Join-Path $PSScriptRoot "target\python\$target"
$stamp = "$pyFolder\python\.pinned"
$want = "$($pin.version)+$($pin.release) $($pin[$target])"
if (-not (Test-Path $stamp) -or (Get-Content $stamp) -ne $want) {
    Write-Host "Fetching Python $($pin.version)"
    New-Item -ItemType Directory -Force $pyFolder | Out-Null
    $file = "cpython-$($pin.version)+$($pin.release)-$target-install_only_stripped.tar.gz"
    $url = "https://github.com/astral-sh/python-build-standalone/releases/download/$($pin.release)/$($file -replace '\+', '%2B')"
    Invoke-WebRequest $url -OutFile "$pyFolder\$file"
    $got = (Get-FileHash -Algorithm SHA256 "$pyFolder\$file").Hash.ToLower()
    if ($got -ne $pin[$target]) { throw "$file`: SHA256 $got, expected $($pin[$target])" }
    if (Test-Path "$pyFolder\python") { Remove-Item -Recurse -Force "$pyFolder\python" }
    tar xzf "$pyFolder\$file" -C $pyFolder
    Remove-Item "$pyFolder\$file"
    Set-Content $stamp $want
}
# NumPy (ci/python.txt), installed into it from PyPI's wheels
$site = "$pyFolder\python\Lib\site-packages"
if ($pin.numpy -and -not (Test-Path "$site\numpy-$($pin.numpy).dist-info")) {
    Write-Host "Installing NumPy $($pin.numpy)"
    & "$pyFolder\python\python.exe" -m pip install --quiet --disable-pip-version-check --no-deps --only-binary=:all: --target $site "numpy==$($pin.numpy)"
    if ($LASTEXITCODE) { throw "NumPy not installed" }
}
$short = ($pin.version -split '\.')[0..1] -join '.'
@(
    "implementation=CPython"
    "version=$short"
    "shared=true"
    "lib_name=python$($short -replace '\.', '')"
    "lib_dir=$($pyFolder -replace '\\', '/')/python/libs"
    "pointer_width=64"
) | Set-Content "$pyFolder\pyo3-config.txt"
$env:PYO3_CONFIG_FILE = "$pyFolder\pyo3-config.txt"

if ($buildProfile -eq "release") { cargo build --release } else { cargo build }
if ($LASTEXITCODE) { throw "build failed" }
$bin = "target\$buildProfile\xms-imago.exe"
# Windows finds Python's DLLs beside the program; its standard library is
# found from the build (XMS_PYTHON_HOME, build.rs).
Copy-Item "$pyFolder\python\python3*.dll" "target\$buildProfile\"
Write-Host "Built $bin"

if ($run) { & ".\$bin" }
