#Requires -Version 7.2
$ErrorActionPreference = 'Stop'
$Root = Split-Path $PSScriptRoot -Parent
$Targets = @('win-x64','win-arm64','linux-x64','linux-arm64','osx-x64','osx-arm64')
function Get-RitsuVersion {
    $meta = cargo metadata --manifest-path "$Root/Cargo.toml" --locked --format-version 1 --no-deps | ConvertFrom-Json
    if ($LASTEXITCODE) {throw 'Cannot read Cargo workspace'}
    $v = ($meta.packages | Where-Object name -eq 'ritsu-desktop').version
    if ($v -notmatch '^\d+\.\d+\.\d+$') {throw 'Expected a stable Cargo version'}
    return $v
}
function Get-RitsuDirectory {
    $prefix = if ($Local) {'trial'} else {'release'}
    if ($ReleaseDirectory) {return $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($ReleaseDirectory)}
    return "$Root/artifacts/$prefix-$Version"
}
function Get-RitsuChannels([string[]]$Names) {
    $items = @($Names -split ',' | ForEach-Object {$_.Trim().ToLowerInvariant()} | Sort-Object -Unique)
    if (!$items.Count) {throw 'Choose at least one platform'}
    foreach ($rid in $items) {
        if ($rid -notin $Targets) {throw "Unknown platform $rid"}
        $rid
    }
}
function Get-RitsuKey([switch]$Signing) {
    if ($Local -and !$PublicKeyPath) {
        if (!$IsWindows) {throw 'Supply a test -PublicKeyPath on this host'}
        $name='RitsuDesktop.LocalUpdates.3072'
        if (![Security.Cryptography.CngKey]::Exists($name)) {
            $options=[Security.Cryptography.CngKeyCreationParameters]::new()
            $options.KeyUsage=[Security.Cryptography.CngKeyUsages]::Signing
            $options.Parameters.Add([Security.Cryptography.CngProperty]::new('Length',[BitConverter]::GetBytes(3072),[Security.Cryptography.CngPropertyOptions]::None))
            $key=[Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::Rsa,$name,$options)
        } else { $key=[Security.Cryptography.CngKey]::Open($name) }
        try {return [Security.Cryptography.RSACng]::new($key)} finally {$key.Dispose()}
    }
    if (!$PublicKeyPath) {$PublicKeyPath="$Root/tools/ritsu-update.pub.pem"}
    $pem=[IO.File]::ReadAllText((Resolve-Path -LiteralPath $PublicKeyPath).Path)
    if ($pem -match 'PRIVATE KEY') {throw 'Expected a public PEM'}
    $rsa=[Security.Cryptography.RSA]::Create()
    $rsa.ImportFromPem($pem)
    if ($rsa.KeySize -lt 2048 -or $rsa.KeySize -gt 8192) {throw 'Expected RSA 2048 to 8192'}
    if ($Signing) {
        if (!$PrivateKeyPath) {throw 'Supply -PrivateKeyPath outside the repository'}
        $path=(Resolve-Path -LiteralPath $PrivateKeyPath).Path
        if ($path.StartsWith($Root+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)) {throw 'Private key inside repository'}
        $expected=[Convert]::ToHexString($rsa.ExportRSAPublicKey())
        $rsa.ImportFromPem([IO.File]::ReadAllText($path))
        if ([Convert]::ToHexString($rsa.ExportRSAPublicKey()) -ne $expected) {throw 'Mismatched key pair'}
    }
    return $rsa
}
function Get-RitsuFiles($Folder,$Rid) {
    $feed="RitsuDesktop-$Rid.json"
    $package="RitsuDesktop-$Version-$Rid-full.nupkg"
    $downloads = switch -Wildcard ($Rid) {
        'win-*' {"RitsuDesktop-$Rid-Setup.exe"; "RitsuDesktop-$Rid-Portable.zip"}
        'linux-*' {"RitsuDesktop-$Rid.AppImage"}
        'osx-*' {
            $mac = @(Get-ChildItem -LiteralPath $Folder -File | Where-Object {$_.Name -match "^RitsuDesktop-$Rid[-.].*\.(pkg|zip|dmg)$"})
            if (!$mac.Count) {throw "Missing macOS package for $Rid"}
            $mac.Name
        }
    }
    $names=@($downloads)+@($package,$feed)
    foreach ($name in $names) {
        $item=Get-Item -LiteralPath (Join-Path $Folder $name)
        if (!$item.Length -or $item.LinkType) {throw "Invalid file $name"}
    }
    $assets=@((Get-Content -Raw -LiteralPath "$Folder/$feed" | ConvertFrom-Json).Assets)
    $asset=$assets[0]
    $pkg=Get-Item -LiteralPath "$Folder/$package"
    if ($assets.Count -ne 1 -or $asset.PackageId -cne 'RitsuDesktop' -or $asset.Type -cne 'Full' -or
        $asset.Version -cne $Version -or $asset.FileName -cne $package -or $asset.Size -ne $pkg.Length -or
        $pkg.Length -gt 1GB -or $asset.SHA256 -ne (Get-FileHash -LiteralPath $pkg.FullName).Hash) {throw "Invalid feed or package for $Rid"}
    foreach ($name in $names) {Join-Path $Folder $name}
}
function Test-RitsuChecksum($File,[switch]$Write) {
    $line=(Get-FileHash -LiteralPath $File).Hash+'  '+(Split-Path $File -Leaf)
    if ($Write) {Set-Content -LiteralPath "$File.sha256" -Encoding ascii -Value $line}
    if ((Get-Content -Raw -LiteralPath "$File.sha256").Trim() -cne $line) {throw "Invalid checksum $File"}
}
function Test-RitsuChannel($Folder,$Rid,$Key) {
    $stamp=Get-Content -LiteralPath "$Folder/build.json" -Raw | ConvertFrom-Json
    if ($stamp.version -ne $Version -or $stamp.channel -ne $Rid -or $stamp.trial -ne [bool]$Local -or
        $stamp.publicKey -ne [Convert]::ToHexString($Key.ExportRSAPublicKey())) {throw "Wrong build or key for $Rid"}
    $files=@(Get-RitsuFiles $Folder $Rid)
    foreach ($path in $files) {Test-RitsuChecksum $path}
    return $files
}
