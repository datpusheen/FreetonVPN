[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$rustManifest = Join-Path $repoRoot 'rust\Cargo.toml'
$flutterDir = Join-Path $repoRoot 'flutter'
$releaseDir = Join-Path $flutterDir 'build\windows\x64\runner\Release'
$bridgeReleaseExe = Join-Path $repoRoot 'rust\target\release\freeton-bridge.exe'
$flutterExe = Join-Path $releaseDir 'FreetonVPN.exe'
$legacyFlutterExe = Join-Path $releaseDir 'freeton_flutter.exe'

$flutterCmd = Get-Command flutter.bat -ErrorAction SilentlyContinue
$flutterBin = if ($flutterCmd) { $flutterCmd.Source } elseif (Test-Path 'E:\flutter\bin\flutter.bat') { 'E:\flutter\bin\flutter.bat' } else { throw 'flutter.bat not found on PATH or E:\flutter\bin' }

$vcvars = 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat'
if (Test-Path $vcvars) {
    Write-Host 'Building freeton-bridge (release) with MSVC environment...'
    & cmd.exe /c "`"$vcvars`" >nul && cargo build --manifest-path `"$rustManifest`" --release -p freeton-bridge"
} else {
    Write-Host 'Building freeton-bridge (release)...'
    & cargo build --manifest-path $rustManifest --release -p freeton-bridge
}
if ($LASTEXITCODE -ne 0) {
    throw "cargo build failed with exit code $LASTEXITCODE"
}

$cmakeCache = Join-Path $flutterDir 'build\windows\x64\CMakeCache.txt'
if (Test-Path -LiteralPath $cmakeCache) {
    $cacheContent = Get-Content -LiteralPath $cmakeCache -Raw -Encoding UTF8
    if ($cacheContent -match 'TARGET_FILE_DIR:freeton_flutter') {
        Write-Host 'Cleaning stale CMake cache with legacy freeton_flutter target...'
        Remove-Item -LiteralPath $cmakeCache -Force -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath (Join-Path $flutterDir 'build\windows\x64\CMakeFiles') -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Write-Host 'Building Flutter Windows desktop app (release)...'
Push-Location $flutterDir
try {
    & $flutterBin build windows --release
    if ($LASTEXITCODE -ne 0) {
        throw "flutter build windows --release failed with exit code $LASTEXITCODE"
    }
} finally {
    Pop-Location
}

Remove-Item -LiteralPath $legacyFlutterExe -Force -ErrorAction SilentlyContinue

if (-not (Test-Path $bridgeReleaseExe)) {
    throw "Missing freeton-bridge.exe at $bridgeReleaseExe"
}
if (-not (Test-Path $flutterExe)) {
    throw "Missing FreetonVPN.exe at $flutterExe"
}

$bundledBridgeExe = Join-Path $releaseDir 'freeton-bridge.exe'
Copy-Item -LiteralPath $bridgeReleaseExe -Destination $bundledBridgeExe -Force

$totalBytes = (Get-ChildItem -LiteralPath $releaseDir -Recurse -File | Measure-Object -Property Length -Sum).Sum
$totalMb = [Math]::Round($totalBytes / 1MB, 2)
$flutterMb = [Math]::Round(((Get-Item -LiteralPath $flutterExe).Length) / 1MB, 2)
$bridgeMb = [Math]::Round(((Get-Item -LiteralPath $bundledBridgeExe).Length) / 1MB, 2)

Write-Host "Release bundle ready: $releaseDir"
Write-Host "  FreetonVPN.exe      : $flutterMb MB"
Write-Host "  freeton-bridge.exe  : $bridgeMb MB"
Write-Host "  Total Release dir   : $totalMb MB"
