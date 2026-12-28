#requires -Version 7.2
[CmdletBinding(DefaultParameterSetName='Production')]
param(
    [ValidateSet('win-x64','win-arm64')][string]$Channel='win-x64',
    [Parameter(Mandatory)][ValidatePattern('^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$')][string]$Version,
    [Parameter(Mandatory,ParameterSetName='Local')][switch]$Local,
    [Parameter(Mandatory,ParameterSetName='Production')][string]$PrivateKey,
    [Parameter(Mandatory,ParameterSetName='Production')][Parameter(ParameterSetName='Prepare')][AllowEmptyString()][string]$SignTemplate,
    [Parameter(Mandatory,ParameterSetName='Prepare')][switch]$Prepare,
    [Parameter(Mandatory,ParameterSetName='Prepare')][ValidatePattern('^[0-9a-fA-F]+$')][string]$PublicHex,
    [Parameter(Mandatory,ParameterSetName='Prepare')][string]$OutputPath,
    [string]$Vpk
)
$ErrorActionPreference='Stop'
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') { throw 'Requires Windows x64' }
$oldKey=$env:RITSU_UPDATE_PUBLIC_HEX
Push-Location "$PSScriptRoot/.."
try {
    $manifest = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE -or ($manifest.packages | Where-Object name -eq 'ritsu-desktop').version -ne $Version) {throw 'Use the Cargo workspace version'}
    if ((!$Prepare -and !$Local -and !$SignTemplate) -or ($SignTemplate -and !$SignTemplate.Contains('{{file}}'))) {throw 'Expected {{file}} in signing command'}
    if ($Prepare) {
        $env:RITSU_UPDATE_PUBLIC_HEX=$PublicHex
    } elseif ($Local) {
        $keyName='RitsuDesktop.LocalUpdates.3072'
        if(![Security.Cryptography.CngKey]::Exists($keyName)){
            $options=[Security.Cryptography.CngKeyCreationParameters]::new()
            $options.KeyUsage=[Security.Cryptography.CngKeyUsages]::Signing
            $options.Parameters.Add([Security.Cryptography.CngProperty]::new('Length',[BitConverter]::GetBytes(3072),[Security.Cryptography.CngPropertyOptions]::None))
            $key=[Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::Rsa,$keyName,$options)
        } else {
            $key=[Security.Cryptography.CngKey]::Open($keyName)
        }
        $rsa=[Security.Cryptography.RSACng]::new($key)
    } else {
        $rsa=[Security.Cryptography.RSA]::Create()
        $rsa.ImportFromPem([IO.File]::ReadAllText((Resolve-Path $PrivateKey).Path))
    }
    if (!$Prepare) {
    if ($rsa.KeySize -lt 2048 -or $rsa.KeySize -gt 8192) { throw 'RSA 2048–8192 required' }
    $env:RITSU_UPDATE_PUBLIC_HEX=[Convert]::ToHexString($rsa.ExportRSAPublicKey())
    }
    $target=if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $toolDir=Join-Path $target 'vpk-1.3.39'
    if ($Vpk) {$vpk=(Get-Command $Vpk -CommandType Application -ErrorAction Stop).Source}
    else {$vpk=Join-Path $toolDir 'vpk.exe'}
    if (!(Test-Path $vpk)) {
        dotnet tool install vpk --tool-path $toolDir --version 1.3.39-g8d2844f
        if ($LASTEXITCODE) {throw 'vpk install failed'}
    }
    $stage=New-Item -ItemType Directory -Path (Join-Path $target ("stage-"+[guid]::NewGuid()))
    if ($Prepare) {$out=New-Item -ItemType Directory -Path $OutputPath}
    else {$out=New-Item -ItemType Directory -Path "builds/Installer-$Version-$Channel-$([guid]::NewGuid())" -Force}
    $cargoTarget=@()
    $binaryRoot=$target
    if ($Channel -eq 'win-arm64') {
        $triple='aarch64-pc-windows-msvc'
        $cargoTarget=@('--target',$triple)
        $binaryRoot=Join-Path $target $triple
    }
    cargo build --release --locked -p ritsu-desktop @cargoTarget
    if ($LASTEXITCODE) { throw 'Rust release build failed' }
    # A Console executable opens a terminal when launched from Explorer.
    $client = Join-Path $binaryRoot 'release/ritsu-desktop.exe'
    $reader = [System.Reflection.PortableExecutable.PEReader]::new([IO.File]::OpenRead($client))
    try {
        if ($reader.PEHeaders.PEHeader.Subsystem -ne [System.Reflection.PortableExecutable.Subsystem]::WindowsGui) {
            throw 'The packaged Ritsu client must use the Windows GUI subsystem.'
        }
    } finally { $reader.Dispose() }
    dotnet publish tools/lazer/Ritsu.Lazer.csproj -c Release -r $Channel --self-contained true -p:DebugType=None -p:DebugSymbols=false -o "$stage/lazer"
    if ($LASTEXITCODE) { throw 'Cannot publish the Realm reader' }
    Copy-Item crates/client/assets/menu/LICENCE.txt "$stage/LICENCE-menu.txt"
    Copy-Item crates/framework/assets/Lucide-ISC.txt -Destination $stage
    Copy-Item crates/framework/assets/fonts/Nunito-OFL.txt,crates/framework/assets/fonts/NotoSansJP-OFL.txt -Destination $stage
    Copy-Item "$binaryRoot/release/ritsu-desktop.exe",README.md,docs/rendering.md,Cargo.lock,docs/LICENCE-ppy.txt,vendor/egui-wgpu/LICENSE.APACHE,vendor/egui-wgpu/NOTICE -Destination $stage
    $sign=@()
    if ($SignTemplate) { $sign=@('--signTemplate',$SignTemplate) }
    & $vpk pack --runtime $Channel -u RitsuDesktop -v $Version -p $stage.FullName -e ritsu-desktop.exe -o $out.FullName --packTitle Ritsu --packAuthors Ritsuniverse --icon tools/ritsu.ico --channel $Channel --delta None @sign
    if ($LASTEXITCODE) {throw 'Velopack packaging failed'}
    $feed=Join-Path $out.FullName "releases.$Channel.json"
    $publicFeed=Join-Path $out.FullName "RitsuDesktop-$Channel.json"
    Copy-Item $feed $publicFeed
    $bytes=[IO.File]::ReadAllBytes($feed)
    $asset=(Get-Content $feed -Raw | ConvertFrom-Json).Assets | Where-Object Type -eq Full
    if ($asset.PackageId -ne 'RitsuDesktop' -or $asset.Version -ne $Version -or
        $asset.SHA256 -ne (Get-FileHash (Join-Path $out.FullName $asset.FileName)).Hash) {throw 'Unexpected feed'}
    if ($asset.FileName -ne "RitsuDesktop-$Version-$Channel-full.nupkg") {throw 'Wrong target in package'}
    if ($Prepare) {return}
    $sig=$rsa.SignData($bytes,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)
    [IO.File]::WriteAllBytes("$publicFeed.sig",$sig)
    if ($Local -and $Channel -eq 'win-x64') {
        $previous=$env:RITSU_TEST_RELEASE
        try {
            $env:RITSU_TEST_RELEASE=$out.FullName
            cargo test --release --locked -p ritsu-desktop --bin ritsu-desktop -- 'updates::tests::' --skip 'updates::tests::public_channel' --include-ignored --test-threads=1
            if ($LASTEXITCODE) {throw 'Signed package tests failed'}
        } finally { $env:RITSU_TEST_RELEASE=$previous }
    }
    Write-Host "Installer and signed feed in $out"
} finally {
    $env:RITSU_UPDATE_PUBLIC_HEX=$oldKey
    if (!$Prepare -and $rsa) { $rsa.Dispose() }
    if ($Local -and $key) { $key.Dispose() }
    Pop-Location
}
