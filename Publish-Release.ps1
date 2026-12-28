#Requires -Version 7.2
[CmdletBinding()]
param(
    [switch]$Draft,[switch]$Local,[string]$ReleaseDirectory,[string]$PublicKeyPath,
    [Alias('Channel')][string[]]$Platforms
)
. "$PSScriptRoot/tools/release-common.ps1"
$Version=Get-RitsuVersion
$dir=Get-RitsuDirectory
if ($Draft -and ($Local -or (Test-Path "$dir/TRIAL-BUILD.txt") -or [version]$Version -lt [version]'0.5.0')) {
    throw 'Local and pre-0.5.0 builds cannot be uploaded'
}
if (!$Platforms) {$Platforms=@(Get-ChildItem -LiteralPath $dir -Directory | Select-Object -ExpandProperty Name)}
$channels=@(Get-RitsuChannels $Platforms)
& "$Root/Sign-Release.ps1" -ReleaseDirectory $dir -Channel $channels -Local:$Local -PublicKeyPath $PublicKeyPath -VerifyOnly
$assets=@(foreach ($rid in $channels) {
    $folder=Join-Path $dir $rid
    Get-RitsuFiles $folder $rid | Where-Object { $_ -notmatch '\.(json|nupkg)$' }
})
if ($assets | Group-Object {Split-Path $_ -Leaf} | Where-Object Count -gt 1) {throw 'Duplicate release asset names'}
$log=Get-Content "$Root/CHANGELOG.md" -Raw
$section=[regex]::Match($log,'(?ms)^## \['+[regex]::Escape($Version)+'\]([^\r\n]*)\r?\n(.*?)(?=^## |\z)')
if (!$section.Success -or !$section.Groups[2].Value.Trim()) {throw "Missing CHANGELOG entry for $Version"}
if ($Draft -and $section.Groups[1].Value -match 'local|test|trial') {throw 'Test changelog cannot be published'}
$notes=Join-Path $dir "release-notes-$Version.md"
$links = foreach ($asset in $assets) {
    $name = Split-Path $asset -Leaf
    $label = if ($name.EndsWith('-Setup.exe')) {'Install Ritsu for Windows'} elseif ($name.EndsWith('-Portable.zip')) {'Portable ZIP'} else {$name}
    "- [$label ($name)](https://github.com/ritsuniverse/ritsu-rust/releases/download/v$Version/$name)"
}
Set-Content -LiteralPath $notes -Value ("## Downloads`n`n"+($links -join "`n")+"`n`n## What's new`n`n"+$section.Groups[2].Value.Trim()) -Encoding utf8NoBOM
Write-Host "v$Version · $($assets.Count) assets · $notes"
$assets | ForEach-Object {Write-Host "  $(Split-Path $_ -Leaf)"}
if (!$Draft) {Write-Host 'Local preview only. Nothing uploaded.';return}
& gh release create "v$Version" --repo ritsuniverse/ritsu-rust --verify-tag --draft --title $(if ($channels.Count -eq 1 -and $channels[0] -eq 'win-x64') {"Ritsu $Version — Windows x64"} else {"Ritsu $Version"}) --notes-file $notes @assets
if ($LASTEXITCODE) {throw 'GitHub draft creation failed'}
