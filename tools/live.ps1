# Keep Cargo's executable writable during a Windows development session.
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    # The development binary lives in target, outside Cargo's profile folder.
    $reader = Get-Item -LiteralPath target/lazer/Ritsu.Lazer.dll -ErrorAction SilentlyContinue
    $required = 'Ritsu.Lazer.exe', 'Ritsu.Lazer.runtimeconfig.json', 'Realm.dll', 'realm-wrappers.dll', 'coreclr.dll'
    $missing = $required | Where-Object { -not (Test-Path -LiteralPath (Join-Path target/lazer $_)) }
    $inputs = Get-ChildItem -LiteralPath tools/lazer -File | Where-Object Extension -In '.cs', '.csproj'
    if (-not $reader -or $missing -or ($inputs | Where-Object LastWriteTimeUtc -GT $reader.LastWriteTimeUtc)) {
        dotnet publish tools/lazer/Ritsu.Lazer.csproj -c Release -r win-x64 --self-contained true -p:DebugType=None -p:DebugSymbols=false -o target/lazer
        if ($LASTEXITCODE -ne 0) { throw 'Lazer reader build failed' }
    }
    cargo build --locked --manifest-path tools/live-edit/Cargo.toml --target-dir target/live-tools
    if ($LASTEXITCODE -ne 0) { throw 'Live tool build failed' }
    & .\target\live-tools\debug\ritsu-live-edit.exe prepare target/live-src
    if ($LASTEXITCODE -ne 0) { throw 'Could not prepare live workspace' }
    cargo build --locked --manifest-path target/live-src/Cargo.toml --profile live --target-dir target/live-build -p ritsu-desktop --bin ritsu-desktop
    if ($LASTEXITCODE -ne 0) { throw 'Ritsu build failed' }
    Copy-Item -LiteralPath target/live-build/live/ritsu-desktop.exe -Destination target/ritsu-dev.exe -Force
    & .\target\ritsu-dev.exe --hot-reload @args
    if ($LASTEXITCODE -ne 0) { throw "Ritsu exited with $LASTEXITCODE" }
} finally {
    Pop-Location
}
