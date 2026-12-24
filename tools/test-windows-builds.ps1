# Isolated smoke test, no dependency on Cargo or the real builds folder.
$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ('ritsu-test-' + [guid]::NewGuid())
$tools = New-Item -ItemType Directory -Path (Join-Path $root 'tools') -Force
try {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'windows-builds.ps1') -Destination $tools.FullName
    . (Join-Path $tools.FullName 'windows-builds.ps1')
    $builds = Get-RitsuBuildRoot
    if ($builds -ne (Join-Path $root 'builds')) { throw 'Expected isolated builds directory' }
    function New-RitsuFakePackage([string]$Name) {
        $stage = Join-Path $builds ('.staging-' + [guid]::NewGuid())
        New-Item -ItemType Directory -Path (Join-Path $stage 'lazer') -Force | Out-Null
        foreach ($file in 'ritsu-desktop.exe','lazer/Ritsu.Lazer.exe',"$Name.zip") {
            Set-Content -LiteralPath (Join-Path $stage $file) -Value $Name
        }
        Publish-RitsuBuild $stage $Name
    }
    $unmanaged = New-Item -ItemType Directory -Path (Join-Path $builds 'Ritsu-Windows-0')
    $fixed = New-RitsuFakePackage 'Ritsu-Windows'
    $edited = New-RitsuFakePackage 'Ritsu-Windows-1'
    Set-Content (Join-Path $edited 'ritsu-desktop.exe') 'user change'
    $old = New-RitsuFakePackage 'Ritsu-Windows-2'
    (Get-Item (Join-Path $old '.ritsu-build')).LastWriteTimeUtc = [datetime]::UtcNow.AddDays(-1)
    (Get-Item (Join-Path $edited '.ritsu-build')).LastWriteTimeUtc = [datetime]::UtcNow.AddDays(-2)
    $keep = New-RitsuFakePackage 'Ritsu-Windows-3'
    $current = New-RitsuFakePackage 'Ritsu-Windows-4'
    $current = New-RitsuFakePackage 'Ritsu-Windows-4'
    if (Test-Path -LiteralPath $old) { throw 'Old build not removed' }
    foreach ($path in $keep,$current,$fixed) {
        if (!(Test-RitsuBuildSafe $path)) { throw "Missing or damaged $path" }
    }
    if (!(Test-Path -LiteralPath $unmanaged.FullName)) { throw 'Lost unmanaged folder' }
    if ((Get-Content (Join-Path $edited 'ritsu-desktop.exe')) -ne 'user change') { throw 'Lost user change' }
    Set-Content (Join-Path $current 'local.txt') 'protect me'
    $blocked = $false
    try { New-RitsuFakePackage 'Ritsu-Windows-4' | Out-Null }
    catch { if ($_.Exception.Message -like 'Keeping modified*') { $blocked = $true } else { throw } }
    if (!$blocked) { throw 'Overwrote modified package' }
    # Exercise packaging in a scratch repository with two local compiler stand-ins.
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'package-windows.ps1') -Destination $tools.FullName
    foreach ($file in 'README.md','docs/rendering.md','Cargo.lock','docs/LICENCE-ppy.txt','crates/client/assets/menu/LICENCE.txt','crates/framework/assets/fonts/Nunito-OFL.txt','crates/framework/assets/fonts/NotoSansJP-OFL.txt','vendor/egui-wgpu/LICENSE.APACHE','vendor/egui-wgpu/NOTICE') {
        New-Item -Path (Join-Path $root $file) -ItemType File -Force | Out-Null
    }
    function cargo { New-Item -ItemType File -Path target/release/ritsu-desktop.exe -Force | Out-Null }
    function dotnet { New-Item -ItemType File -Path target/release/lazer/Ritsu.Lazer.exe -Force | Out-Null }
    $LASTEXITCODE = 0
    $package = & (Join-Path $tools.FullName 'package-windows.ps1') -SideBySide -Version 5.1
    if (!(Test-RitsuBuildSafe $package)) { throw 'New package not stamped' }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive=[IO.Compression.ZipFile]::OpenRead((Join-Path $package 'Ritsu-Windows-5.1.zip'))
    try {
        $names=$archive.Entries | ForEach-Object { $_.FullName.Replace('\','/') }
        foreach ($file in 'ritsu-desktop.exe','lazer/Ritsu.Lazer.exe','LICENCE-menu.txt','Nunito-OFL.txt','NotoSansJP-OFL.txt') {
            if ($file -notin $names) { throw "Missing $file inside package" }
        }
    } finally { $archive.Dispose() }
    'Package retention checks passed'
} finally {
    $fixture = Get-Item -LiteralPath $root -Force
    if ($fixture.FullName -eq $root -and $fixture.Name -match '^ritsu-test-[0-9a-f-]{36}$' -and
        !($fixture.Attributes -band [IO.FileAttributes]::ReparsePoint) -and
        !(Get-ChildItem -LiteralPath $root -Recurse -Force -Attributes ReparsePoint)) {
        Remove-Item -LiteralPath $fixture.FullName -Recurse -Force
    }
}
