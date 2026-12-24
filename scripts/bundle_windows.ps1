$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot
$ManifestPath = Join-Path $RootDir "Cargo.toml"
$ReleaseDir = Join-Path $RootDir "target\release"
$StagingDir = Join-Path $ReleaseDir "McClean-windows-x64"
$ZipPath = Join-Path $ReleaseDir "McClean-windows-x64.zip"

Write-Host "Building mcclean-gui and mcclean-tui (release)..."
cargo build --release -p mcclean-gui -p mcclean-tui --manifest-path $ManifestPath
if ($LASTEXITCODE -ne 0) {
    throw "cargo build failed with exit code $LASTEXITCODE"
}

if (Test-Path $StagingDir) {
    Remove-Item -Recurse -Force $StagingDir
}
New-Item -ItemType Directory -Path $StagingDir | Out-Null

Copy-Item (Join-Path $ReleaseDir "mcclean-gui.exe") (Join-Path $StagingDir "McClean.exe")
Copy-Item (Join-Path $ReleaseDir "mcclean-tui.exe") (Join-Path $StagingDir "mcclean-tui.exe")

if (Test-Path $ZipPath) {
    Remove-Item -Force $ZipPath
}
Compress-Archive -Path "$StagingDir\*" -DestinationPath $ZipPath -Force

Write-Host "Packaged: $ZipPath"
