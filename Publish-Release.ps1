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
    $paths=@(Get-RitsuFiles $folder $rid)+"$folder/RitsuDesktop-$rid.json.sig"
    foreach ($file in $paths) {
        $file
        "$file.sha256"
    }
})
if ($assets | Group-Object {Split-Path $_ -Leaf} | Where-Object Count -gt 1) {throw 'Duplicate release asset names'}
$log=Get-Content "$Root/CHANGELOG.md" -Raw
$section=[regex]::Match($log,'(?ms)^## \['+[regex]::Escape($Version)+'\]([^\r\n]*)\r?\n(.*?)(?=^## |\z)')
if (!$section.Success -or !$section.Groups[2].Value.Trim()) {throw "Missing CHANGELOG entry for $Version"}
if ($Draft -and $section.Groups[1].Value -match 'local|test|trial') {throw 'Test changelog cannot be published'}
$notes=Join-Path $dir "release-notes-$Version.md"
Set-Content -LiteralPath $notes -Value ("## What's new`n`n"+$section.Groups[2].Value.Trim()) -Encoding utf8NoBOM
Write-Host "v$Version · $($assets.Count) assets · $notes"
$assets | ForEach-Object {Write-Host "  $(Split-Path $_ -Leaf)"}
if (!$Draft) {Write-Host 'Local preview only. Nothing uploaded.';return}
& gh release create "v$Version" --repo ritsuniverse/ritsu-rust --verify-tag --draft --title "Ritsu $Version" --notes-file $notes @assets
if ($LASTEXITCODE) {throw 'GitHub draft creation failed'}
