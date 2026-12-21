<#
.SYNOPSIS
  How fast camcraft generates: the bench set (decision 0126), run by hand.

.DESCRIPTION
  Builds the release command line, runs each job of fixtures\bench and the
  dish and ops-3d jobs of fixtures\jobs, and prints one table: each job's time
  and peak memory (the process's peak working set), then each operation's time
  and its largest stages, as the run's log gives them. The logs and JSON
  documents are kept in target\bench. It takes over ten minutes today, so no
  gate runs it; scripts/bench.sh is the same elsewhere. Nothing is written but
  into target\bench.

.EXAMPLE
  .\scripts\bench.ps1
  .\scripts\bench.ps1 -Threads 1
  .\scripts\bench.ps1 -Only bowl-rough, dish
#>
param(
    [int]$Threads = 12,
    [string[]]$Only = @()
)

$ErrorActionPreference = 'Continue'
Set-Location (Join-Path $PSScriptRoot '..')

$jobs = @(
    'fixtures\bench\bowl-rough.camcraft',
    'fixtures\bench\bowl-spiral.camcraft',
    'fixtures\bench\bowl-both.camcraft',
    'fixtures\jobs\dish.camcraft',
    'fixtures\jobs\ops-3d.camcraft'
)

cargo build --release -p camcraft-cli
if ($LASTEXITCODE -ne 0) { exit 1 }
$exe = (Resolve-Path 'target\release\camcraft.exe').Path
$out = 'target\bench'
New-Item -ItemType Directory -Force $out | Out-Null

$rows = @()
foreach ($job in $jobs) {
    $name = [IO.Path]::GetFileNameWithoutExtension($job)
    if ($Only.Count -gt 0 -and $Only -notcontains $name) { continue }
    Write-Host "== $name"
    $json = Join-Path $out "$name.json"
    $log = Join-Path $out "$name.log"
    $began = Get-Date
    $p = Start-Process -FilePath $exe -NoNewWindow -PassThru `
        -ArgumentList @('--threads', $Threads, 'job', $job, '--json') `
        -RedirectStandardOutput $json -RedirectStandardError $log
    # The peak working set is read while the process stands: once it has
    # ended, Windows no longer gives it.
    $peak = 0
    while (-not $p.HasExited) {
        try { $p.Refresh(); $peak = [math]::Max($peak, $p.PeakWorkingSet64) } catch {}
        Start-Sleep -Milliseconds 200
    }
    $p.WaitForExit()
    $took = ((Get-Date) - $began).TotalSeconds
    $rows += '{0,-12} {1,-10} {2,9:F1} s  peak {3:F0} MB, exit {4}' -f `
        $name, '(whole)', $took, ($peak / 1MB), $p.ExitCode
    # Each operation's line of the log: "timings: 'name' 12.34 s; largest: ...".
    foreach ($line in (Select-String -Path $log -Pattern "timings: '" -SimpleMatch)) {
        if ($line.Line -match "timings: '([^']*)' ([0-9.]+) s; largest: (.*)$") {
            $rows += '{0,-12} {1,-10} {2,9} s  {3}' -f $name, $Matches[1], $Matches[2], $Matches[3]
        }
    }
}

Write-Host ''
Write-Host ('{0,-12} {1,-10} {2,11}  {3}' -f 'job', 'operation', 'time', 'largest stages')
$rows | ForEach-Object { Write-Host $_ }
Write-Host ''
Write-Host "threads: $Threads; logs and documents in $out"
