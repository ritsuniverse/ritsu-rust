# Only prune packages generated here. Unmarked, edited or linked folders are protected.
function Get-RitsuBuildRoot {
    $repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
    $root = Join-Path $repo 'builds'
    if (!(Test-Path -LiteralPath $root)) { New-Item -ItemType Directory -Path $root | Out-Null }
    $item = Get-Item -LiteralPath $root -Force
    if (!$item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Expected a local builds directory at $root"
    }
    return $root
}

function Get-RitsuBuildFingerprint([string]$Folder) {
    $dir = Get-Item -LiteralPath $Folder -Force
    if (!$dir.PSIsContainer -or $dir.Parent.FullName -ne (Get-RitsuBuildRoot) -or
        ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Unsafe build path: $Folder" }
    $entries = Get-ChildItem -LiteralPath $dir.FullName -Force -Recurse | Sort-Object FullName
    $lines = foreach ($entry in $entries) {
        if ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Linked file: $entry" }
        $relative = $entry.FullName.Substring($dir.FullName.Length + 1)
        if ($relative -eq '.ritsu-build') { continue }
        if ($entry.PSIsContainer) { "D $relative" }
        else { "$( (Get-FileHash -LiteralPath $entry.FullName -Algorithm SHA256).Hash ) $relative" }
    }
    $stream = [IO.MemoryStream]::new([Text.Encoding]::UTF8.GetBytes(($lines -join "`n")))
    try { (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash }
    finally { $stream.Dispose() }
}

function Set-RitsuBuildStamp([string]$Folder) {
    $hash = Get-RitsuBuildFingerprint $Folder
    Set-Content -LiteralPath (Join-Path $Folder '.ritsu-build') -Value $hash -Encoding ascii -NoNewline
}

function Test-RitsuBuildSafe([string]$Folder) {
    try {
        $stamp = Join-Path $Folder '.ritsu-build'
        if (!(Test-Path -LiteralPath $stamp -PathType Leaf)) { return $false }
        $hash = Get-RitsuBuildFingerprint $Folder
        return (Get-Content -LiteralPath $stamp -Raw) -eq $hash
    } catch { Write-Warning $_; return $false }
}

function Remove-RitsuOldBuilds([string]$Current) {
    $root = Get-RitsuBuildRoot
    $versions = Get-ChildItem -LiteralPath $root -Directory | Where-Object {
        $_.Name -match '^Ritsu-Windows-\d[0-9A-Za-z.-]*$' -and $_.Name -ne $Current -and
        !($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -and
        (Test-Path -LiteralPath (Join-Path $_.FullName '.ritsu-build') -PathType Leaf)
    } | Sort-Object { (Get-Item -LiteralPath (Join-Path $_.FullName '.ritsu-build') -Force).LastWriteTimeUtc } -Descending
    foreach ($old in ($versions | Select-Object -Skip 1)) {
        $path = $old.FullName
        if (!(Test-RitsuBuildSafe $path)) { Write-Warning "Keeping modified package: $path"; continue }
        if (Get-Process ritsu-desktop -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Join-Path $path 'ritsu-desktop.exe') }) {
            Write-Warning "Keeping running package: $path"
            continue
        }
        try { Remove-Item -LiteralPath $path -Recurse -Force -ErrorAction Stop }
        catch { Write-Warning "Cannot retire $path. $_" }
    }
}

function Publish-RitsuBuild([string]$Stage, [string]$Name) {
    $root = Get-RitsuBuildRoot
    if ($Name -notmatch '^Ritsu-Windows(-\d[0-9A-Za-z.-]*)?$' -or $Name.EndsWith('.')) { throw 'Invalid package name' }
    $path = Join-Path $root $Name
    $backup = Join-Path $root ('.previous-' + [guid]::NewGuid())
    if ((Split-Path $Stage -Leaf) -notmatch '^\.staging-[0-9a-f-]+$') { throw 'Invalid stage' }
    foreach ($file in 'ritsu-desktop.exe','lazer/Ritsu.Lazer.exe',"$Name.zip") {
        if (!(Test-Path -LiteralPath (Join-Path $Stage $file) -PathType Leaf)) { throw "Missing $file" }
    }
    Set-RitsuBuildStamp $Stage
    if (Test-Path -LiteralPath $path) {
        if (!(Test-RitsuBuildSafe $path)) { throw "Keeping modified or unmanaged build: $path" }
        if (Get-Process ritsu-desktop -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Join-Path $path 'ritsu-desktop.exe') }) {
            throw "Close $path before replacing it"
        }
        [IO.Directory]::Move($path,$backup)
    }
    try { [IO.Directory]::Move($Stage,$path) }
    catch {
        if (Test-Path -LiteralPath $backup) { [IO.Directory]::Move($backup,$path) }
        throw
    }
    if ((Test-Path -LiteralPath $backup) -and (Test-RitsuBuildSafe $backup)) {
        Remove-Item -LiteralPath $backup -Force -Recurse
    }
    if ($Name -ne 'Ritsu-Windows') { Remove-RitsuOldBuilds $Name }
    Write-Output $path
}
