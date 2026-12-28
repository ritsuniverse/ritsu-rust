#Requires -Version 7.2
[CmdletBinding()]
param([switch]$Local,[string]$ReleaseDirectory,[string]$PublicKeyPath)
. "$PSScriptRoot/tools/release-common.ps1"
$Version=Get-RitsuVersion
$dir=Get-RitsuDirectory
$os=if ($IsWindows) {'win'} elseif ($IsLinux) {'linux'} elseif ($IsMacOS) {'osx'} else {throw 'Unsupported OS'}
$arch=[Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture.ToString().ToLowerInvariant()
$rid="$os-$arch"
& "$Root/Sign-Release.ps1" @PSBoundParameters -Channel $rid -VerifyOnly
$oldKey=$env:RITSU_UPDATE_PUBLIC_HEX
$oldPath=$env:RITSU_TEST_RELEASE
Push-Location $Root
try {
    $env:RITSU_TEST_RELEASE=Join-Path $dir $rid
    $hex=(Get-Content "$dir/$rid/build.json" -Raw | ConvertFrom-Json).publicKey
    $env:RITSU_UPDATE_PUBLIC_HEX=if ($IsWindows) {$hex} else {$hex.ToLowerInvariant()}
    cargo test --release --locked -p ritsu-desktop --bin ritsu-desktop -- 'updates::tests::' --skip 'updates::tests::public_channel' --include-ignored --test-threads=1
    if ($LASTEXITCODE) {throw "Update tests failed for $rid"}
} finally {
    $env:RITSU_UPDATE_PUBLIC_HEX=$oldKey
    $env:RITSU_TEST_RELEASE=$oldPath
    Pop-Location
}
