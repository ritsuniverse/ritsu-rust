# Windows x64 package. Run from PowerShell with Rust MSVC and the .NET SDK.
param([switch]$SideBySide)
$name = if ($SideBySide) { 'Ritsu-Windows-3.4.2b' } else { 'Ritsu-Windows' }
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    cargo build --release --locked -p ritsu-desktop
    if ($LASTEXITCODE) { throw 'Rust release build failed' }
    dotnet publish tools/lazer/Ritsu.Lazer.csproj -c Release -r win-x64 --self-contained true -p:DebugType=None -p:DebugSymbols=false -o target/release/lazer
    if ($LASTEXITCODE) { throw 'Cannot publish the Realm reader' }

    $package = New-Item -ItemType Directory -Force "target/$name"
    Copy-Item crates/client/assets/menu/LICENCE.txt -Destination (Join-Path $package.FullName "LICENCE-menu.txt") -Force
    Copy-Item target/release/ritsu-desktop.exe,README.md,docs/rendering.md,Cargo.lock,docs/LICENCE-ppy.txt,vendor/egui-wgpu/LICENSE.APACHE,vendor/egui-wgpu/NOTICE -Destination $package -Force
    Copy-Item target/release/lazer -Destination $package -Recurse -Force
    Compress-Archive -Path $package.FullName -DestinationPath "target/$name.zip" -Force
} finally {
    Pop-Location
}
