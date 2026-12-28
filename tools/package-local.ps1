#requires -Version 7.2
# Local builds only. No repository write, release upload or remote command.
param(
    [ValidateSet('win-x64','win-arm64','linux-x64','linux-arm64','osx-x64','osx-arm64')]
    [string[]]$Platform = @('win-x64','linux-x64'),
    [string]$Distribution = 'Ubuntu-24.04',
    [string]$LinuxTools,
    [switch]$Plan
)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE) {throw 'Cannot read Cargo workspace'}
    $version = ($metadata.packages | Where-Object name -eq 'ritsu-desktop').version
    foreach ($rid in $Platform) {
        if ($rid.StartsWith('osx-')) {
            Write-Host "macOS host required. On the Mac run python3 tools/package-native.py $rid"
            continue
        }
        if ($rid.StartsWith('win-')) {
            Write-Host "Ritsu $version / $rid / MSVC and Velopack"
            if (!$Plan) {
                & ./tools/package-installer.ps1 -Version $version -Local -Channel $rid
            }
        } else {
            Write-Host "Ritsu $version / $rid / WSL $Distribution"
            if ($Plan) { continue }
            if ($LinuxTools) {
                wsl.exe -d $Distribution -- bash tools/package-linux.sh $rid $LinuxTools
            } else {
                wsl.exe -d $Distribution -- bash tools/package-linux.sh $rid
            }
            if ($LASTEXITCODE) {throw "Linux packaging failed ($rid)"}
        }
    }
} finally {
    Pop-Location
}