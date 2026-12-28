#Requires -Version 7.2
# One local rehearsal. Production signing is deliberately separate.
[CmdletBinding()]
param(
    [string[]]$Platforms=@('win-x64','linux-x64'),[switch]$SkipPublish,
    [switch]$Plan,[string]$Distribution='Ubuntu-24.04',[string]$LinuxTools,
    [string]$Vpk,[string]$ReleaseDirectory
)
$ErrorActionPreference='Stop'
& "$PSScriptRoot/Build-Release.ps1" -Local @PSBoundParameters
if ($Plan) {return}
$argsForRelease=@{Local=$true;Platforms=$Platforms;ReleaseDirectory=$ReleaseDirectory}
if (!$SkipPublish) { & "$PSScriptRoot/Sign-Release.ps1" @argsForRelease }
& "$PSScriptRoot/Publish-Release.ps1" @argsForRelease
