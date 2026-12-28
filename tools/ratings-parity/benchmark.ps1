# Run the two release test executables on a single read-only map manifest.
param(
    [Parameter(Mandatory)][string]$Previous,
    [Parameter(Mandatory)][string]$Current,
    [Parameter(Mandatory)][string]$Manifest,
    [ValidateRange(1,8)][int]$Workers = 4,
    [ValidateRange(1,20)][int]$Rounds = 3
)
$ErrorActionPreference = 'Stop'
$previousExe = (Resolve-Path -LiteralPath $Previous).Path
$currentExe = (Resolve-Path -LiteralPath $Current).Path
$files = (Resolve-Path -LiteralPath $Manifest).Path
$names = 'RITSU_RATINGS_FILES','RITSU_RATINGS_THREADS','RITSU_RATINGS_VARIANTS','RITSU_RATINGS_SCALAR'
$original = @{}
foreach ($name in $names) { $original[$name] = [Environment]::GetEnvironmentVariable($name) }
try {
    $env:RITSU_RATINGS_FILES = $files
    $env:RITSU_RATINGS_THREADS = "$Workers"
    for ($i=0; $i -lt $Rounds; $i++) {
        foreach ($n in 1,8,36) {
            $env:RITSU_RATINGS_VARIANTS = "$n"
            $cases = if ($n -eq 1) { 'previous','current' } else { 'previous','current','scalar' }
            for ($j=0; $j -lt $cases.Count; $j++) {
                $case = $cases[($i + $j) % $cases.Count]
                $exe = if ($case -eq 'previous') { $previousExe } else { $currentExe }
                $env:RITSU_RATINGS_SCALAR = if ($case -eq 'scalar') {'1'} else {$null}
                $output = & $exe benchmark_local_ratings --ignored --nocapture
                if ($LASTEXITCODE) { throw "Benchmark failed for $case" }
                $values = @($output | Select-String "ratings .*: (\d+) maps $Workers threads ([0-9.]+) ms")
                if ($values.Count -ne 3) { throw "Unexpected benchmark output: $output" }
                [pscustomobject]@{
                    Round = $i + 1
                    Maps = $values[0].Matches[0].Groups[1].Value
                    Workers = $Workers
                    Grid = $n
                    Build = $case
                    Cold = $values[0].Matches[0].Groups[2].Value
                    Restart = $values[1].Matches[0].Groups[2].Value
                    Restart2 = $values[2].Matches[0].Groups[2].Value
                }
            }
        }
    }
} finally {
    foreach ($name in $names) { [Environment]::SetEnvironmentVariable($name,$original[$name]) }
}
