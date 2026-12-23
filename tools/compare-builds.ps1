# Windows / PowerShell 7. Both builds must support the same replay worker protocol.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Before,
    [Parameter(Mandatory)][string]$After,
    [Parameter(Mandatory)][string]$Output,
    [string]$Map = (Join-Path $PSScriptRoot '../fixtures/turns.osu'),
    [string]$Replay,
    [string]$Skin,
    [ValidateSet('vulkan','dx12')][string]$Backend = 'vulkan',
    [ValidateSet('precise','standard','unlimited')][string[]]$Modes = @('precise','unlimited'),
    [switch]$Nvidia,
    [switch]$CheckFocus,
    [switch]$Diagnostics,
    [ValidateSet('hud','slider','geometry','active')][string]$DisableAfter
)
$ErrorActionPreference = 'Stop'
$bins = @{before=(Get-Item -LiteralPath $Before).FullName; after=(Get-Item -LiteralPath $After).FullName}
$inputs = @((Get-Item -LiteralPath $Map).FullName)
if ($Replay) { $inputs += (Get-Item -LiteralPath $Replay).FullName }
if ($Skin) { $Skin = (Get-Item -LiteralPath $Skin).FullName }
if ($Nvidia) { $smi = (Get-Command nvidia-smi.exe -CommandType Application).Source }
if ($CheckFocus -and !('RitsuBenchmarkFocus' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class RitsuBenchmarkFocus {
    [DllImport("user32.dll")] private static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    public static bool IsActive(int worker) {
        uint pid;
        return GetWindowThreadProcessId(GetForegroundWindow(), out pid) != 0 && pid == worker;
    }
}
"@
}
$dest = (New-Item -ItemType Directory -Path $Output).FullName
$meta = [ordered]@{
    before = (Get-FileHash -LiteralPath $bins.before).Hash
    after = (Get-FileHash -LiteralPath $bins.after).Hash
    disableAfter = $DisableAfter
    diagnostics = $Diagnostics.IsPresent
    runs = @()
}
function Write-ReplayReport($dest) {
    $meta = Get-Content -Raw -LiteralPath (Join-Path $dest 'runs.json') | ConvertFrom-Json
    foreach ($run in $meta.runs) {
        $raw = Get-Content -Raw -LiteralPath (Join-Path $dest ($run.name + '.json')) | ConvertFrom-Json
        $run | Add-Member -NotePropertyName result -NotePropertyValue $raw
    }
    $json = $meta | ConvertTo-Json -Compress -Depth 12 -EscapeHandling EscapeHtml
    $page = Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'replay-report.html')
    $page.Replace('__RITSU_JSON__', $json) | Set-Content -LiteralPath (Join-Path $dest 'index.html') -Encoding utf8
}
$priorSkin = $env:RITSU_BENCH_SKIN
$priorGpu = $env:RITSU_BENCH_NVIDIA
$toggles = @('RITSU_DISABLE_GEOMETRY_CACHE','RITSU_DISABLE_ACTIVE_OBJECTS','RITSU_DISABLE_CACHE')
$prior = @{}
foreach ($name in $toggles + 'RITSU_BENCH_DIAGNOSTICS') {
    $prior[$name] = [Environment]::GetEnvironmentVariable($name)
}
$identity = $null
try {
    $env:RITSU_BENCH_SKIN = $Skin
    $env:RITSU_BENCH_NVIDIA = '0' # same external sampler for both builds
    $env:RITSU_BENCH_DIAGNOSTICS = if ($Diagnostics) { '1' } else { '0' }
    foreach ($mode in $Modes) {
        $size = $null
        foreach ($build in 'before','after','after','before') {
            foreach ($toggle in $toggles) { Set-Item -LiteralPath "Env:$toggle" -Value $null }
            if ($build -eq 'after') {
                switch ($DisableAfter) {
                    'active'   { $env:RITSU_DISABLE_ACTIVE_OBJECTS = '1' }
                    'geometry' { $env:RITSU_DISABLE_GEOMETRY_CACHE = '1' }
                    'hud'      { $env:RITSU_DISABLE_CACHE = 'hud' }
                    'slider'   { $env:RITSU_DISABLE_CACHE = 'slider' }
                }
            }
            $name = '{0:D2}-{1}-{2}' -f ($meta.runs.Count + 1), $mode, $build
            $base = Join-Path $dest $name
            $params = @('--benchmark-worker',$Backend,"$base.json")
            if ($mode -ne 'unlimited') {
                $params[0] = '--pacing-worker'
                $params += '1000'
                if ($mode -eq 'precise') { $params += '--precise' }
            }
            $params += $inputs
            $monitor = $null
            if ($Nvidia) {
                $query = '--query-gpu=timestamp,temperature.gpu,clocks.gr,clocks.mem,pstate,utilization.gpu,power.draw,clocks_event_reasons.sw_thermal_slowdown,clocks_event_reasons.sw_power_cap'
                $monitor = Start-Process $smi -ArgumentList @('--id=0',$query,'--format=csv,noheader,nounits','--loop-ms=500') -PassThru -WindowStyle Hidden -RedirectStandardOutput "$base.csv"
            }
            try {
                $focus = @()
                if ($CheckFocus) {
                    $info = [Diagnostics.ProcessStartInfo]::new($bins[$build])
                    $info.UseShellExecute = $false
                    foreach ($arg in $params) { $info.ArgumentList.Add($arg) }
                    $start = Get-Date
                    $worker = [Diagnostics.Process]::Start($info)
                    try {
                        while (!$worker.WaitForExit(500)) {
                            $focus += @{at=Get-Date; active=[RitsuBenchmarkFocus]::IsActive($worker.Id)}
                        }
                        if ($worker.ExitCode) { throw "$name failed ($($worker.ExitCode))" }
                    } finally {
                        $worker.Dispose()
                    }
                } else {
                    $start = Get-Date
                    & $bins[$build] @params
                    if ($LASTEXITCODE) { throw "$name failed ($LASTEXITCODE)" }
                }
            } finally {
                if ($monitor) {
                    if (!$monitor.HasExited) { $monitor.Kill() }
                    $monitor.WaitForExit()
                    $monitor.Dispose()
                }
            }
            $r = Get-Content -Raw -LiteralPath "$base.json" | ConvertFrom-Json
            if (!$r.verified -or $r.backend -ne $Backend -or !$r.replay_id -or !$r.map_id -or !$r.frames -or
                $r.fullscreen -ne ($mode -eq 'unlimited') -or $r.fps_limit -ne $(if ($mode -eq 'unlimited') {0} else {1000}) -or
                ($mode -ne 'unlimited' -and $r.precise_limiter -ne ($mode -eq 'precise'))) { throw "$name invalid worker result" }
            $key = @($r.adapter,$r.backend,$r.skin,$r.map_id,$r.replay_id,$r.replay_frames,$r.score,$r.combo,$r.judgements,$r.warmup_ms) | ConvertTo-Json -Compress
            $resolution = "$($r.width)x$($r.height)"
            if ($identity -and $key -cne $identity) { throw "$name replay, result or environment changed" }
            if ($size -and $size -ne $resolution) { throw "$name resolution changed" }
            $identity = $key
            $size = $resolution
            $samples = @()
            $from = $start.AddSeconds($r.start_offset_s)
            $end = $from.AddMilliseconds($r.elapsed_ms)
            $active = @(
                foreach ($f in $focus) {
                    if ($f.at -ge $from -and $f.at -lt $end) {
                        @{ms=[math]::Round(($f.at-$from).TotalMilliseconds); active=$f.active}
                    }
                }
            )
            if ($CheckFocus -and (!$active.Count -or $active.active -contains $false)) {
                Write-Warning "$name foreground not confirmed throughout"
            }
            if ($Nvidia) {
                foreach ($line in Get-Content -LiteralPath "$base.csv") {
                    $v = $line -split ',\s*'
                    if ($v.Length -ne 9) { continue }
                    $time = [datetime]::ParseExact($v[0],'yyyy/MM/dd HH:mm:ss.fff',[CultureInfo]::InvariantCulture)
                    if ($time -lt $from -or $time -gt $end) { continue }
                    $samples += [ordered]@{
                        ms = [math]::Round(($time-$from).TotalMilliseconds)
                        temp = $v[1] -as [double]; mhz = $v[2] -as [double]; memory = $v[3] -as [double]
                        pstate = $v[4]; utilization = $v[5] -as [double]; watts = $v[6] -as [double]
                        thermal = $v[7]; power_cap = $v[8]
                    }
                }
                if (!$samples.Count) { Write-Warning "$name no NVIDIA samples" }
            }
            $bytes = ($r.layers | ForEach-Object { $_[2] } | Measure-Object -Sum).Sum
            $meta.runs += [ordered]@{name=$name; mode=$mode; build=$build; bytes=$bytes; gpu0=$samples; focus=$active}
            $meta | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $dest 'runs.json') -Encoding utf8
            Write-Output ("{0} {1} {2:F1} FPS, p99 {3:F3} ms, CPU {4:F1} us, {5:F0} B/frame, {6} samples" -f $name,$size,$r.fps,$r.p99_ms,($r.cpu_prepare_ms*1000),$bytes,$samples.Count)
        }
    }
    Write-ReplayReport $dest
} finally {
    $env:RITSU_BENCH_SKIN = $priorSkin
    $env:RITSU_BENCH_NVIDIA = $priorGpu
    foreach ($k in $prior.Keys) { Set-Item -LiteralPath "Env:$k" -Value $prior[$k] }
}
