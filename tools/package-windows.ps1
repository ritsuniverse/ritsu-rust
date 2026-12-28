# Windows x64 package. Run from PowerShell with Rust MSVC and the .NET SDK.
param([switch]$SideBySide, [ValidatePattern('^\d[0-9A-Za-z.-]*$')][string]$Version = '3.5-B')
. (Join-Path $PSScriptRoot 'windows-builds.ps1')
$name = if ($SideBySide) { "Ritsu-Windows-$Version" } else { 'Ritsu-Windows' }
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    cargo build --release --locked -p ritsu-desktop
    if ($LASTEXITCODE) { throw 'Rust release build failed' }
    dotnet publish tools/lazer/Ritsu.Lazer.csproj -c Release -r win-x64 --self-contained true -p:DebugType=None -p:DebugSymbols=false -o target/release/lazer
    if ($LASTEXITCODE) { throw 'Cannot publish the Realm reader' }

    $stage = Join-Path (Get-RitsuBuildRoot) ('.staging-' + [guid]::NewGuid())
    $package = New-Item -ItemType Directory -Path $stage
    Copy-Item crates/client/assets/menu/LICENCE.txt -Destination (Join-Path $package.FullName "LICENCE-menu.txt") -Force
    Copy-Item crates/framework/assets/fonts/Nunito-OFL.txt,crates/framework/assets/fonts/NotoSansJP-OFL.txt -Destination $package -Force
    Copy-Item target/release/ritsu-desktop.exe,README.md,docs/rendering.md,Cargo.lock,docs/LICENCE-ppy.txt,vendor/egui-wgpu/LICENSE.APACHE,vendor/egui-wgpu/NOTICE -Destination $package -Force
    Copy-Item target/release/lazer -Destination $package -Recurse -Force
    $archive = "$stage.zip"
    Compress-Archive -Path "$stage/*" -DestinationPath $archive
    Move-Item -LiteralPath $archive -Destination (Join-Path $stage "$name.zip")
    Publish-RitsuBuild $stage $name
} finally {
    Pop-Location
}
