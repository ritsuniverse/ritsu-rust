#Requires -Version 7.3
# Export the authenticated feed separately from player-facing GitHub assets.
[CmdletBinding()]
param(
    [string[]]$Platforms = @('win-x64'),
    [string]$ReleaseDirectory,
    [switch]$Push
)
. "$PSScriptRoot/tools/release-common.ps1"
$Local = $false
$Version = Get-RitsuVersion
$dir = Get-RitsuDirectory
$channels = @(Get-RitsuChannels $Platforms)
& "$Root/Sign-Release.ps1" -ReleaseDirectory $dir -Channel $channels -VerifyOnly
$remote = 'https://github.com/ritsuniverse/ritsu-rust.git'
$stage = Join-Path $Root "builds/updates-$([guid]::NewGuid())"
New-Item -ItemType Directory -Force -Path $stage | Out-Null
function Invoke-UpdateGit {
    & git -C $stage @args
    if ($LASTEXITCODE) {throw "Git failed while preparing updates ($LASTEXITCODE)"}
}
if ($Push) {
    $tag = Invoke-UpdateGit ls-remote $remote "refs/tags/v$Version"
    if (!$tag -or ($tag -split '\s+')[0] -ne (git -C $Root rev-parse HEAD)) {
        throw 'Remote release tag must match the current commit'
    }
    Invoke-UpdateGit init -q -b updates
    Invoke-UpdateGit remote add origin $remote
    if (Invoke-UpdateGit ls-remote origin refs/heads/updates) {
        Invoke-UpdateGit fetch --depth=1 --no-tags origin refs/heads/updates
        Invoke-UpdateGit checkout -q --detach FETCH_HEAD
    }
}
foreach ($rid in $channels) {
    $os,$arch = $rid.Split('-')
    $platform = @{win='windows';linux='linux';osx='macos'}[$os]
    $folder = "$stage/$platform/$arch"
    $source = "$dir/$rid/RitsuDesktop-$rid.json"
    $feed = [IO.File]::ReadAllText($source)
    $asset = ($feed | ConvertFrom-Json).Assets[0]
    if ($asset.Size -ge 100MB) {throw "Package exceeds the updates branch size limit for $rid"}
    if (Test-Path "$folder.json") {
        $prior = (Get-Content "$folder.json" -Raw | ConvertFrom-Json).feed | ConvertFrom-Json
        if ([version]$prior.Assets[0].Version -ge [version]$Version) {throw "Refusing to overwrite or downgrade $rid"}
    }
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $package = $asset.FileName
    if (Test-Path "$folder/$package") {throw 'Package already exists'}
    Copy-Item -LiteralPath "$dir/$rid/$package" -Destination $folder
    if ((Get-FileHash "$folder/$package").Hash -ne $asset.SHA256) {throw 'Package copy mismatch'}
    $signature = [int[]][IO.File]::ReadAllBytes("$source.sig")
    @{feed=$feed;signature=$signature} | ConvertTo-Json -Compress | Set-Content "$folder.json" -Encoding utf8NoBOM
    $roundtrip = Get-Content "$folder.json" -Raw | ConvertFrom-Json
    $key = Get-RitsuKey
    try {
        if (!$key.VerifyData([Text.Encoding]::UTF8.GetBytes($roundtrip.feed),[byte[]]$roundtrip.signature,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)) {
            throw 'Exported feed signature mismatch'
        }
    } finally { $key.Dispose() }
    Write-Host "Verified $folder.json and $package"
    if ($Push) {Invoke-UpdateGit add -- "$platform/$arch.json" "$platform/$arch/$package"}
}
if (!$Push) {Write-Host 'Local export only.';return}
Invoke-UpdateGit commit -m "Update $($channels -join ', ') to $Version"
Invoke-UpdateGit push --no-follow-tags origin HEAD:refs/heads/updates
