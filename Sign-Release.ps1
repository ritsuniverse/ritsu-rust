#Requires -Version 7.2
[CmdletBinding()]
param(
    [string]$PrivateKeyPath, [string]$PublicKeyPath,
    [switch]$VerifyOnly, [switch]$Local, [string]$ReleaseDirectory,
    [Alias('Platforms')][string[]]$Channel
)
. "$PSScriptRoot/tools/release-common.ps1"
$Version=Get-RitsuVersion
$dir=Get-RitsuDirectory
if ((Test-Path "$dir/TRIAL-BUILD.txt") -ne [bool]$Local) {throw 'Trial and production modes differ'}
if (!$Channel) {$Channel=@(Get-ChildItem -LiteralPath $dir -Directory | Select-Object -ExpandProperty Name)}
$channels=@(Get-RitsuChannels $Channel)
$key=Get-RitsuKey -Signing:(!$VerifyOnly)
try {
    foreach ($rid in $channels) {
        $folder=Join-Path $dir $rid
        $null=Test-RitsuChannel $folder $rid $key
        $feed="$folder/RitsuDesktop-$rid.json"
        $data=[IO.File]::ReadAllBytes($feed)
        $algorithm=[Security.Cryptography.HashAlgorithmName]::SHA256
        $padding=[Security.Cryptography.RSASignaturePadding]::Pkcs1
        if (!$VerifyOnly) {
            $signature=$key.SignData($data,$algorithm,$padding)
            [IO.File]::WriteAllBytes("$feed.sig",$signature)
            Test-RitsuChecksum "$feed.sig" -Write
        }
        Test-RitsuChecksum "$feed.sig"
        if (!$key.VerifyData($data,[IO.File]::ReadAllBytes("$feed.sig"),$algorithm,$padding)) {throw "Invalid signature for $rid"}
        Write-Host "Verified signed feed and files for $rid $Version"
    }
} finally {$key.Dispose()}
