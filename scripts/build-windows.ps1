$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $Root

Write-Host "==> Running Rust tests..."
cargo test --locked --workspace

Write-Host "==> Building Rust release binaries (autocapsd.exe, autocaps.exe)..."
cargo build --release --locked --workspace

Write-Host "==> Configuring and building Qt6 Settings GUI (autocaps-gui.exe)..."
$GuiBuild = Join-Path $Root "build-gui-win"
if (Test-Path $GuiBuild) { Remove-Item -Recurse -Force $GuiBuild }
cmake -S (Join-Path $Root "gui") -B $GuiBuild -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build $GuiBuild

$DistDir = Join-Path $Root "dist"
$PortableDir = Join-Path $DistDir "AutoCaps-Portable-x64"
$PortableZip = Join-Path $DistDir "AutoCaps-Portable-x64.zip"

if (Test-Path $PortableDir) { Remove-Item -Recurse -Force $PortableDir }
New-Item -ItemType Directory -Path $PortableDir -Force | Out-Null

Copy-Item (Join-Path $Root "target\release\autocapsd.exe") $PortableDir
Copy-Item (Join-Path $Root "target\release\autocaps.exe") $PortableDir
Copy-Item (Join-Path $GuiBuild "autocaps-gui.exe") $PortableDir
Copy-Item (Join-Path $Root "assets\icons\autocaps.ico") $PortableDir
Copy-Item (Join-Path $Root "README.md") $PortableDir
Copy-Item (Join-Path $Root "LICENSE") $PortableDir

Write-Host "==> Deploying Qt6 runtime dependencies via windeployqt..."
$WinDeployQt = Get-Command windeployqt -ErrorAction Stop
& $WinDeployQt.Source --release --no-translations --no-opengl-sw (Join-Path $PortableDir "autocaps-gui.exe")

Write-Host "==> Creating AutoCaps-Portable-x64.zip..."
if (Test-Path $PortableZip) { Remove-Item -Force $PortableZip }
Compress-Archive -Path (Join-Path $PortableDir "*") -DestinationPath $PortableZip -CompressionLevel Optimal

Write-Host "==> Building AutoCaps-Setup-x64.exe via Inno Setup..."
$Iscc = Get-Command iscc -ErrorAction SilentlyContinue
if (-not $Iscc) {
    $Candidates = @(
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "${env:ProgramFiles}\Inno Setup 6\ISCC.exe"
    )
    $Found = $Candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $Found) {
        throw "Inno Setup 6 (ISCC.exe) not found."
    }
    & $Found (Join-Path $Root "packaging\windows\autocaps.iss")
} else {
    & $Iscc.Source (Join-Path $Root "packaging\windows\autocaps.iss")
}

Write-Host "==> Done! Artifacts in $DistDir"
Get-ChildItem $DistDir
