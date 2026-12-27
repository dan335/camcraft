# Give a new worktree the dependencies another checkout has compiled, so its
# first build compiles camcraft's own crates and not everything they stand on
# (docs/decisions/0134).
#
#     .\scripts\warm-target.ps1 -From D:\path\to\a\checkout\that\is\built
#
# Run it in the new worktree, before its first build. It copies the compiled
# dependencies with their times, which is what cargo tells a built one by, and
# none of camcraft's own crates. It stops where this worktree has a debug
# build already, and changes nothing in the other. Cargo decides what of it is
# right for this worktree: a dependency at another version is built as ever.
param([Parameter(Mandatory)][string]$From)
$ErrorActionPreference = 'Stop'

$source = Join-Path $From 'target\debug'
$target = Join-Path (Split-Path $PSScriptRoot) 'target\debug'
if (-not (Test-Path "$source\deps")) { throw "$source holds no build" }
if (Test-Path "$target\deps") { throw "$target holds a build already" }

$own = 'camcraft*', 'libcamcraft*', 'step_check*', 'step-check*', 'libstep_check*'
foreach ($part in 'deps', 'build', '.fingerprint') {
    $files = $own
    # A test program is no dependency; what builds a dependency is.
    if ($part -eq 'deps') { $files += '*.exe', '*.pdb' }
    robocopy "$source\$part" "$target\$part" /E /COPY:DAT /DCOPY:DAT /MT:8 /NFL /NDL /NJH /NJS /NP /XD $own /XF $files | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "copying $part failed ($LASTEXITCODE)" }
}
$size = (Get-ChildItem $target -Recurse -File | Measure-Object Length -Sum).Sum / 1GB
'{0:n1} GB of compiled dependencies copied from {1}' -f $size, $From
exit 0
