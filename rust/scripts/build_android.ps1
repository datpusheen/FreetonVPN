[CmdletBinding()]
param(
    [switch]$SkipTests,
    [switch]$IncludeX86_64
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Set-StrictMode -Version Latest

$repoRoot   = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$rustRoot   = Join-Path $repoRoot 'rust'
$flutterDir = Join-Path $repoRoot 'flutter'
$jniLibsDir = Join-Path $flutterDir 'android\app\src\main\jniLibs'
$distDir    = Join-Path $repoRoot 'dist\android'

function Require-Tool {
    param([string]$Name)
    if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) {
        throw "Required tool '$Name' was not found on PATH."
    }
}

Require-Tool 'cargo'
Require-Tool 'rustup'
Require-Tool 'flutter'

if (-not $env:ANDROID_HOME -and -not $env:ANDROID_SDK_ROOT) {
    throw 'ANDROID_HOME or ANDROID_SDK_ROOT must be set before building Android APK.'
}

if (-not $SkipTests) {
    Write-Host '==> Running Rust workspace tests...'
    cargo test --manifest-path (Join-Path $rustRoot 'Cargo.toml') --workspace
    if ($LASTEXITCODE -ne 0) { throw "cargo test failed ($LASTEXITCODE)" }

    Write-Host '==> Running Flutter analyze & tests...'
    Push-Location $flutterDir
    try {
        flutter analyze --no-fatal-infos
        if ($LASTEXITCODE -ne 0) { throw "flutter analyze failed ($LASTEXITCODE)" }
        flutter test
        if ($LASTEXITCODE -ne 0) { throw "flutter test failed ($LASTEXITCODE)" }
    } finally {
        Pop-Location
    }
}

New-Item -ItemType Directory -Path $jniLibsDir -Force | Out-Null
New-Item -ItemType Directory -Path $distDir -Force | Out-Null

$ndkArgs = @('ndk', '-t', 'arm64-v8a', '-t', 'armeabi-v7a')
if ($IncludeX86_64) {
    $ndkArgs += @('-t', 'x86_64')
}
$ndkArgs += @('-o', $jniLibsDir, 'build', '--release', '-p', 'freeton-android')

Write-Host '==> Building Rust native library (libfreeton_android.so)...'
Push-Location $rustRoot
try {
    & cargo @ndkArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo ndk build failed ($LASTEXITCODE)" }
} finally {
    Pop-Location
}

Write-Host '==> Building Flutter Android APK (release)...'
Push-Location $flutterDir
try {
    $flutterArgs = @('build', 'apk', '--release')
    if (-not $IncludeX86_64) {
        $flutterArgs += @('--target-platform', 'android-arm64,android-arm')
    }
    & flutter @flutterArgs
    if ($LASTEXITCODE -ne 0) { throw "flutter build apk failed ($LASTEXITCODE)" }
} finally {
    Pop-Location
}

$builtApk = Join-Path $flutterDir 'build\app\outputs\flutter-apk\app-release.apk'
if (-not (Test-Path -LiteralPath $builtApk)) {
    throw "Expected APK not found at $builtApk"
}

$outApk = Join-Path $distDir 'FreetonVPN-android-release.apk'
Copy-Item -LiteralPath $builtApk -Destination $outApk -Force

$hash = (Get-FileHash -LiteralPath $outApk -Algorithm SHA256).Hash.ToLowerInvariant()
$shaFile = "$outApk.sha256"
Set-Content -LiteralPath $shaFile -Value "$hash  FreetonVPN-android-release.apk" -Encoding ASCII

Write-Host "Built: $outApk"
Write-Host "SHA256: $hash"
