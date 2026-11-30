# Builds Kiln and installs it for the current user on Windows.
#   .\install.ps1                          builds the program and installs it
#   $env:KILN_GODOT_BUILD = "C:\path\godot.windows.editor.x86_64.console.exe"; .\install.ps1   also installs a local engine build
# Kiln keeps its data in %APPDATA%\Kiln; only program files are replaced
$ErrorActionPreference = "Stop"
$source = Split-Path -Parent $MyInvocation.MyCommand.Path
$share = Join-Path $env:APPDATA "Kiln"
New-Item -ItemType Directory -Force -Path $share | Out-Null
Push-Location $source
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
} finally {
    Pop-Location
}
Copy-Item (Join-Path $source "target\release\kiln-rs.exe") (Join-Path $share "kiln.exe") -Force
New-Item -ItemType Directory -Force -Path (Join-Path $share "blender") | Out-Null
Copy-Item (Join-Path $source "tools\blender\*.py") (Join-Path $share "blender") -Force
if ($env:KILN_GODOT_BUILD -and (Test-Path $env:KILN_GODOT_BUILD)) {
    $engine = Join-Path $share "engine"
    New-Item -ItemType Directory -Force -Path $engine | Out-Null
    Copy-Item $env:KILN_GODOT_BUILD (Join-Path $engine "kiln-godot.exe") -Force
}
Write-Host "Installed to $share. Run: $share\kiln.exe"
