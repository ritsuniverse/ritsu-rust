#Requires -Version 7.2
[CmdletBinding()]
param(
    [Alias('Channel')][string[]]$Platforms=@('win-x64','linux-x64'),
    [switch]$Local, [switch]$Plan, [switch]$SkipPublish,
    [string]$ReleaseDirectory, [string]$PublicKeyPath, [string]$WindowsSignTemplate, [switch]$WithoutAuthenticode,
    [string]$Vpk, [string]$Distribution='Ubuntu-24.04', [string]$LinuxTools
)
. "$PSScriptRoot/tools/release-common.ps1"
$Version=Get-RitsuVersion
$dir=Get-RitsuDirectory
$channels=@(Get-RitsuChannels $Platforms)
foreach ($rid in $channels) {Write-Host "Ritsu $Version  $rid  ->  $dir/$rid"}
if ($Plan) {return}
if (!$Local -and (Test-Path "$dir/TRIAL-BUILD.txt")) {throw 'Cannot mix trials and releases'}
if ($Local -and (Test-Path $dir) -and !(Test-Path "$dir/TRIAL-BUILD.txt")) {throw 'Choose an empty trial location'}
$key=Get-RitsuKey
$hex=[Convert]::ToHexString($key.ExportRSAPublicKey())
Push-Location $Root
try {
    foreach ($rid in $channels) {
        $dest=Join-Path $dir $rid
        if ($SkipPublish) {
            $null=Test-RitsuChannel $dest $rid $key
            Write-Host "Verified existing $rid"
            continue
        }
        if (Test-Path $dest) {throw "Output already exists at $dest. Use -SkipPublish to verify, or choose another -ReleaseDirectory."}
        if ($rid -like 'osx-*' -and !$IsMacOS) {throw 'Build macOS packages on a Mac with this same command and version'}
        if ($rid -like 'win-*' -and !$IsWindows) {throw 'Build the Windows client on Windows'}
        if ($WithoutAuthenticode -and $WindowsSignTemplate) {throw 'Choose one Windows signing mode'}
        if (!$Local -and $rid -like 'win-*' -and !$WithoutAuthenticode -and $WindowsSignTemplate -notlike '*{{file}}*') {throw 'Supply -WindowsSignTemplate containing {{file}} or explicitly choose -WithoutAuthenticode'}
        $stage="builds/prepare-$([guid]::NewGuid())"
        if ($rid -like 'win-*') {
            & ./tools/package-installer.ps1 -Version $Version -Channel $rid -Prepare -PublicHex $hex -OutputPath $stage -SignTemplate $WindowsSignTemplate -Vpk $Vpk
        } elseif ($IsWindows) {
            if (!$LinuxTools) {$LinuxTools="-"}
            & wsl.exe -d $Distribution -- bash tools/package-linux.sh $rid "$LinuxTools" --prepare $hex $stage
            if ($LASTEXITCODE) {throw "WSL build failed for $rid"}
        } else {
            & python3 tools/package-native.py $rid --prepare $hex $stage
            if ($LASTEXITCODE) {throw "Native build failed for $rid"}
        }
        $files=@(Get-RitsuFiles $stage $rid)
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        if ($Local) {Set-Content "$dir/TRIAL-BUILD.txt" 'Local only'}
        New-Item -ItemType Directory -Path $dest | Out-Null
        foreach ($file in $files) {
            $copy=Copy-Item -LiteralPath $file -Destination $dest -PassThru
            Test-RitsuChecksum $copy.FullName -Write
        }
        @{version=$Version;channel=$rid;trial=[bool]$Local;publicKey=$hex} | ConvertTo-Json | Set-Content -LiteralPath "$dest/build.json"
        Write-Host "Prepared $rid. Run Sign-Release.ps1 next."
    }
} finally {Pop-Location; $key.Dispose()}
