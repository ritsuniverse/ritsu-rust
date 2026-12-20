param(
    [string[]] $Map = @("fixtures/pulse.osu", "fixtures/turns.osu", "fixtures/warmup.osu"),
    [string[]] $Trace = @("clean", "late", "miss", "break")
)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    cargo build --release --locked -p ritsu-desktop
    if ($LASTEXITCODE) { throw 'Rust build failed' }
    dotnet build tools/reference -c Release
    if ($LASTEXITCODE) { throw 'Build the reference C# client first' }
    $failed = 0
    foreach ($path in $Map) {
        foreach ($case in $Trace) {
            Write-Output "Comparing $path ($case)"
            & .\target\release\ritsu-desktop.exe --trace $path $case |
                dotnet tools/reference/bin/Release/net11.0/Reference.dll --compare $path
            if ($LASTEXITCODE) { $failed++ }
        }
    }
    if ($failed) { throw "$failed comparison(s) diverged or could not run" }
} finally {
    Pop-Location
}
