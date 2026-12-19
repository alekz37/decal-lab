$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$Root = Split-Path -Parent $ScriptDir
$DistRoot = Join-Path $Root "dist"
$BuildRoot = Join-Path $Root "build\pyinstaller"
$VersionFile = Join-Path $Root "src\version.py"
$VersionMatch = Select-String -Path $VersionFile -Pattern '^__version__\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $VersionMatch) {
    throw "Cannot read version from src\version.py"
}

$Version = $VersionMatch.Matches[0].Groups[1].Value
$VersionedExePath = Join-Path $DistRoot "forza-painter-fh6-enhanced-v$Version.exe"
$SpecPath = Join-Path $ScriptDir "forza_painter.spec"
$IconPath = Join-Path $Root "assets\icon.ico"
$VinylZipPath = Join-Path $BuildRoot "fh6_vinyl_resources.zip"
$VinylSourceDir = Join-Path $Root "src\data\fh6_vinyl_resources\Vinyls"
$Python = Join-Path $Root ".venv\Scripts\python.exe"
if (!(Test-Path $Python)) {
    throw "Missing .venv Python. Run start_app.bat or install_dependencies.bat first."
}
if (!(Test-Path $IconPath)) {
    throw "Missing application icon: $IconPath"
}
if (!(Test-Path $VinylSourceDir)) {
    throw "Missing vinyl resources directory: $VinylSourceDir"
}

cmd /c "`"$Python`" -m pip show pyinstaller >nul 2>nul"
if ($LASTEXITCODE -ne 0) {
    & $Python -m pip install pyinstaller
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to install pyinstaller (exit code $LASTEXITCODE)"
    }
}

& $Python -m pip install -r (Join-Path $Root "requirements.txt")
if ($LASTEXITCODE -ne 0) {
    throw "Failed to install requirements.txt (exit code $LASTEXITCODE)"
}
& $Python -m pip install -r (Join-Path $Root "requirements-preview.txt")
if ($LASTEXITCODE -ne 0) {
    throw "Failed to install requirements-preview.txt (exit code $LASTEXITCODE)"
}

cmd /c "`"$Python`" -c `"import webview`" >nul 2>nul"
if ($LASTEXITCODE -ne 0) {
    throw "pywebview cannot be imported under $Python. Run install_dependencies.bat or pip install -r requirements.txt first."
}

$EngineDir = Join-Path $Root "engine"
$EngineTargetExe = Join-Path $Root "target\release\forza-painter-engine.exe"
$BinEngineExe = Join-Path $Root "bin\forza-painter-engine.exe"

if (!(Test-Path $EngineDir)) {
    throw "Missing Rust engine directory: $EngineDir"
}

Push-Location $EngineDir
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release failed with exit code $LASTEXITCODE"
    }
} finally {
    Pop-Location
}
if (!(Test-Path $EngineTargetExe)) {
    throw "Expected built generator engine not found: $EngineTargetExe"
}
Copy-Item -LiteralPath $EngineTargetExe -Destination $BinEngineExe -Force

if (Test-Path $BuildRoot) {
    Remove-Item -LiteralPath $BuildRoot -Recurse -Force
}
New-Item -ItemType Directory -Path $BuildRoot | Out-Null
if (!(Test-Path $DistRoot)) {
    New-Item -ItemType Directory -Path $DistRoot | Out-Null
}

# Pack the 2,800 loose vinyl resource files into one compressed zip archive so
# the frozen single-file EXE does not extract 2,800 files on every cold start.
& $Python -c "import os, zipfile; src = r'$VinylSourceDir'; dst = r'$VinylZipPath'; zf = zipfile.ZipFile(dst, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=9); [zf.write(os.path.join(r, f), os.path.relpath(os.path.join(r, f), src).replace(os.sep, '/')) for r, _, files in os.walk(src) for f in sorted(files)]; zf.close()"
if ($LASTEXITCODE -ne 0 -or !(Test-Path $VinylZipPath)) {
    throw "Failed to pack fh6_vinyl_resources.zip"
}

$env:FORZA_PAINTER_ROOT = $Root
$env:FORZA_PAINTER_VINYL_ZIP = $VinylZipPath

& $Python -m PyInstaller --noconfirm --clean --workpath $BuildRoot --distpath $BuildRoot $SpecPath
if ($LASTEXITCODE -ne 0) {
    throw "PyInstaller build failed with exit code $LASTEXITCODE"
}

$BuiltExe = Join-Path $BuildRoot "forza-painter-fh6-enhanced.exe"
if (!(Test-Path $BuiltExe)) {
    throw "Expected built executable not found: $BuiltExe"
}

Copy-Item -LiteralPath $BuiltExe -Destination $VersionedExePath -Force

$SizeMB = [Math]::Round((Get-Item -LiteralPath $VersionedExePath).Length / 1MB, 2)
Write-Host "Standalone single-file EXE written to $VersionedExePath ($SizeMB MB)"
