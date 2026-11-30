# Cross-compiles the Rust core for HarmonyOS and copies the static library to
# the location CMake expects. Run once (and after every Rust change), then build
# the HAP in DevEco Studio as usual.
#
#   .\build_ohos.ps1 -NdkHome "D:\DevEcoStudio\sdk\default\openharmony\native"
#
# The OHOS native toolchain ships with DevEco Studio. `OHOS_NDK_HOME` is used
# when -NdkHome is omitted. For the x86_64 emulator:
#   .\build_ohos.ps1 -RustTarget x86_64-unknown-linux-ohos -OhosArch x86_64

param(
    [string]$NdkHome = $env:OHOS_NDK_HOME,
    [string]$RustTarget = 'aarch64-unknown-linux-ohos',
    [string]$OhosArch = 'arm64-v8a',
    [switch]$Debug
)

$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($NdkHome)) {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Huawei\DevEco Studio\sdk\default\openharmony\native'),
        'D:\DevEcoStudio\sdk\default\openharmony\native',
        'C:\Program Files\Huawei\DevEco Studio\sdk\default\openharmony\native'
    )
    foreach ($c in $candidates) { if (Test-Path $c) { $NdkHome = $c; break } }
}
if ([string]::IsNullOrWhiteSpace($NdkHome) -or -not (Test-Path $NdkHome)) {
    throw 'OHOS NDK not found. Pass -NdkHome "<DevEco>/sdk/default/openharmony/native".'
}

$llvmBin = Join-Path $NdkHome 'llvm\bin'
$isWin = ($env:OS -eq 'Windows_NT')
$ext = if ($isWin) { '.exe' } else { '' }
$clang = Join-Path $llvmBin "clang$ext"
$clangxx = Join-Path $llvmBin "clang++$ext"
$ar = Join-Path $llvmBin "llvm-ar$ext"
$sysroot = Join-Path $NdkHome 'sysroot'
foreach ($tool in @($clang, $ar)) {
    if (-not (Test-Path $tool)) { throw "Missing NDK tool: $tool" }
}

$llvmTriple = switch ($OhosArch) {
    'x86_64' { 'x86_64-linux-ohos' }
    'armeabi-v7a' { 'armv7-linux-ohos' }
    default { 'aarch64-linux-ohos' }
}

# cc-rs splits CFLAGS on whitespace. Convert "C:\Program Files\..." to its
# 8.3 short form so the --sysroot argument stays a single token.
function Get-ShortPath([string]$path) {
    if (-not $isWin) { return $path }
    try {
        $fso = New-Object -ComObject Scripting.FileSystemObject
        return $fso.GetFolder($path).ShortPath
    } catch {
        return $path
    }
}
$shortNdk = Get-ShortPath $NdkHome
$shortSysroot = Join-Path $shortNdk 'sysroot'
$shortClang = Join-Path (Join-Path $shortNdk 'llvm\bin') "clang$ext"
$shortClangxx = Join-Path (Join-Path $shortNdk 'llvm\bin') "clang++$ext"
$shortAr = Join-Path (Join-Path $shortNdk 'llvm\bin') "llvm-ar$ext"

# ring / rustls compile a small amount of C; point cc-rs at the OHOS clang.
$envSlug = $RustTarget.Replace('-', '_')
$cargoSlug = $envSlug.ToUpper()
Set-Item -Path "Env:CC_$envSlug" -Value $shortClang
Set-Item -Path "Env:CXX_$envSlug" -Value $shortClangxx
Set-Item -Path "Env:AR_$envSlug" -Value $shortAr
Set-Item -Path "Env:CFLAGS_$envSlug" -Value "--target=$llvmTriple --sysroot=$shortSysroot -fPIC"
Set-Item -Path "Env:CARGO_TARGET_$($cargoSlug)_LINKER" -Value $shortClang
# PIC is mandatory because librust_core.a is linked into a shared NAPI object.
Set-Item -Path "Env:CARGO_TARGET_$($cargoSlug)_RUSTFLAGS" -Value "-C relocation-model=pic -C link-arg=--target=$llvmTriple"

$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$project = Split-Path -Parent $root
Push-Location $root
try {
    Write-Host "Building jandan_core for $RustTarget ($OhosArch) ..."
    if ($Debug) {
        & cargo build --target $RustTarget
    } else {
        & cargo build --target $RustTarget --release
    }
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with code $LASTEXITCODE" }

    $profile = if ($Debug) { 'debug' } else { 'release' }
    $lib = Join-Path $root "target\$RustTarget\$profile\libjandan_core.a"
    if (-not (Test-Path $lib)) { throw "Expected artifact not found: $lib" }

    $destDir = Join-Path $project "entry\src\main\cpp\thirdparty\rust\$OhosArch"
    New-Item -ItemType Directory -Force -Path $destDir | Out-Null
    Copy-Item -Force -Path $lib -Destination (Join-Path $destDir 'librust_core.a')
    Write-Host "Copied to $destDir\librust_core.a"
} finally {
    Pop-Location
}
