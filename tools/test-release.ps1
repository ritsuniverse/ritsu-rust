#Requires -Version 7.2
# Offline contract checks on a throwaway feed. Never contact GitHub.
$ErrorActionPreference='Stop'
. "$PSScriptRoot/release-common.ps1"
$Version=Get-RitsuVersion
$work=Join-Path ([IO.Path]::GetTempPath()) "ritsu-release-$([guid]::NewGuid())"
$folder="$work/output/linux-x64"
$pub="$work/public.pem"
$private="$work/test.key.pem"
$options=@{Local=$true;PublicKeyPath=$pub;ReleaseDirectory="$work/output"}
function Assert-RitsuRefusal([scriptblock]$Action,[string]$Expected) {
    try {& $Action} catch {
        if ($_.Exception.Message -like "*$Expected*") {Write-Host "Rejected $Expected";return}
        throw
    }
    throw "Expected refusal for $Expected"
}
try {
    New-Item -ItemType Directory -Path $folder -Force|Out-Null
    & "$Root/New-RitsuUpdateKey.ps1" -PrivateKeyPath $private -PublicKeyPath $pub
    Assert-RitsuRefusal {& "$Root/New-RitsuUpdateKey.ps1" -PrivateKeyPath $private -PublicKeyPath $pub} 'overwrite'
    $key=[Security.Cryptography.RSA]::Create()
    $key.ImportFromPem([IO.File]::ReadAllText($pub))
    $hex=[Convert]::ToHexString($key.ExportRSAPublicKey())
    $key.Dispose()
    Set-Content "$work/output/TRIAL-BUILD.txt" trial
    $pkg="RitsuDesktop-$Version-linux-x64-full.nupkg"
    $feed="$folder/RitsuDesktop-linux-x64.json"
    Set-Content "$folder/$pkg" -Value 'test'
    Set-Content "$folder/RitsuDesktop-linux-x64.AppImage" -Value 'test'
    $entry=@{PackageId='RitsuDesktop';Version=$Version;Type='Full';FileName=$pkg;SHA256=(Get-FileHash "$folder/$pkg").Hash;Size=(Get-Item "$folder/$pkg").Length}
    @{Assets=@($entry)}|ConvertTo-Json -Depth 4|Set-Content $feed
    @{version=$Version;channel='linux-x64';trial=$true;publicKey=$hex}|ConvertTo-Json|Set-Content "$folder/build.json"
    foreach ($path in (Get-RitsuFiles $folder linux-x64)) {Test-RitsuChecksum $path -Write}
    & "$Root/Sign-Release.ps1" @options -PrivateKeyPath $private
    $preview = & "$Root/Publish-Release.ps1" @options 6>&1 | Out-String
    if ($preview -notmatch '1 assets' -or $preview -notmatch 'AppImage' -or $preview -match '\.sha256|\.nupkg|\.json') {
        throw 'Public preview must list only the player download'
    }
    Assert-RitsuRefusal {& "$Root/Publish-Release.ps1" @options -Draft} 'cannot be uploaded'
    Add-Content "$feed.sig" 'broken'
    Test-RitsuChecksum "$feed.sig" -Write
    Assert-RitsuRefusal {& "$Root/Sign-Release.ps1" @options -VerifyOnly} 'Invalid signature'
    Add-Content "$folder/$pkg" 'broken'
    Assert-RitsuRefusal {& "$Root/Sign-Release.ps1" @options -VerifyOnly} 'Invalid feed'
    Write-Host 'Release contract checks passed'
} finally {
    if ((Test-Path -LiteralPath $work) -and (Resolve-Path -LiteralPath $work).Path -eq [IO.Path]::GetFullPath($work) -and (Split-Path $work -Leaf) -match '^ritsu-release-[a-f0-9-]{36}$') {
        Remove-Item -LiteralPath $work -Recurse -Force
    }
}
