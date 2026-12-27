<#
.SYNOPSIS
  Every gate that guards this repository, run locally.

.DESCRIPTION
  The repository has no CI: nothing runs these gates on a push or a pull
  request, so this script is the only thing standing between a mistake and main.
  Each gate is checked on its own exit status and reported in a summary, rather
  than chained in a way that can report success without having checked anything.

  Unlike scripts/check.sh, this is always the full run: every crate, and every
  test, the slow ones the everyday run leaves out among them (they are
  #[ignore]d), but for those scripts/by-hand.txt names, measurements and the
  like that no gate runs.

.EXAMPLE
  .\scripts\check.ps1
  .\scripts\check.ps1 -Full
#>
param([switch]$Full)

$ErrorActionPreference = 'Continue'
Set-Location (Join-Path $PSScriptRoot '..')

$pass = @()
$fail = @()

# Each gate's verdict, and how long it took.
function Invoke-Gate {
    param([string]$Name, [scriptblock]$Body)
    Write-Host ""
    Write-Host "== $Name ==" -ForegroundColor White
    $began = Get-Date
    & $Body
    $took = "$Name ($([int]((Get-Date) - $began).TotalSeconds) s)"
    if ($LASTEXITCODE -eq 0) { $script:pass += $took } else { $script:fail += $took }
}

# A crate and a test a line, from one of the lists beside this script.
function Read-TestList([string]$File) {
    Get-Content (Join-Path $PSScriptRoot $File) |
        Where-Object { $_.Trim() -and -not $_.StartsWith('#') } |
        ForEach-Object {
            $crate, $test = -split $_
            [pscustomobject]@{ Crate = $crate; Test = $test }
        }
}

# camcraft names no commercial CAD or CAM product: no tracked file may hold any
# of these names as a word, in any case, comments, strings, file contents and
# fixtures alike (binary files are searched as text, so a STEP header is too).
# The brackets keep the pattern from matching this line.
Invoke-Gate 'names' {
    $hits = git grep --text -c -i -w -E 'fusio[n]|autodes[k]|plasticit[y]'
    $code = $LASTEXITCODE
    if ($code -eq 0) {
        $hits | ForEach-Object { Write-Host "  $_" }
        Write-Host "$(@($hits).Count) file(s) name a commercial CAD or CAM product" -ForegroundColor Red
        $global:LASTEXITCODE = 1
    } elseif ($code -eq 1) {
        # git grep found nothing.
        $global:LASTEXITCODE = 0
    } else {
        Write-Host "git grep could not search the files" -ForegroundColor Red
        $global:LASTEXITCODE = 1
    }
}

# "Stock" is the block on the machine and what is left of it; "material" is
# only what a stock or a tool is made of (CONTRIBUTING.md). No text a person
# reads may call the stock material: the code's strings, its comments and tests
# left out, and the guides, but for the decision records, docs/history.md and
# the notes of released versions, which stay as they were written. The command
# line's doc comments in args.rs are its --help, so they are searched too. The
# same pattern as scripts/check.sh's.
Invoke-Gate 'words' {
    $pattern = '\b(in|into|through|touch(ed|es)?|meets?|met|meeting|reach(es)?|clears?|clearing|thin|leaves?|leaving|left|removed|rest|no|less|more|blocks? of|ring of|tiles of|stands? as|stand in) (the )?material([^_(a-z0-9]|$)|\bmaterial (left|removal|removed|as cut|beyond|above|below|before|after|starts)\b|\b(above|clear of|off|against|on|back to|beneath) the material([^_(a-z0-9]|$)'
    $code = @(git grep -n -i -E $pattern -- 'crates/*.rs' ':!*tests.rs' ':!*tests_*.rs' ':!*/tests/*' ':!*ui_snapshots*')
    $codeSearched = $LASTEXITCODE -le 1
    $docs = @(git grep -n -i -E $pattern -- README.md CONTRIBUTING.md PROGRESS.md 'docs/*.md' ':!docs/decisions/*' ':!docs/history.md')
    $docsSearched = $LASTEXITCODE -le 1
    if (-not ($codeSearched -and $docsSearched)) {
        Write-Host "git grep could not search the files" -ForegroundColor Red
        $global:LASTEXITCODE = 1
        return
    }
    # The changelog's unreleased notes: everything above the first release.
    $notes = @()
    $n = 0
    foreach ($line in Get-Content CHANGELOG.md) {
        $n++
        if ($line -match '^## \d') { break }
        if ($line -match $pattern) { $notes += "CHANGELOG.md:${n}:$line" }
    }
    $help = @($code | Where-Object { $_ -match '^crates/camcraft-cli/src/args\.rs:\d+:\s*///' })
    $hits = @($code | Where-Object { $_ -notmatch '^[^:]+:\d+:\s*//' }) + $help + $docs + $notes
    if ($hits.Count -gt 0) {
        $hits | ForEach-Object { Write-Host "  $_" }
        Write-Host "$($hits.Count) line(s) call the stock material; say stock, or cutting for the time the tool cuts" -ForegroundColor Red
        $global:LASTEXITCODE = 1
    } else {
        $global:LASTEXITCODE = 0
    }
}

# A merge leaves conflict markers, lines of seven <, = or > alone or before a
# space, in a file it could not join; one reached main's changelog once. No
# tracked text file may hold one.
Invoke-Gate 'markers' {
    $hits = git grep -n -I -E '^(<{7}|={7}|>{7})([[:space:]]|$)'
    $code = $LASTEXITCODE
    if ($code -eq 0) {
        $hits | ForEach-Object { Write-Host "  $_" }
        Write-Host "$(@($hits).Count) line(s) left by a merge that did not join" -ForegroundColor Red
        $global:LASTEXITCODE = 1
    } elseif ($code -eq 1) {
        # git grep found nothing.
        $global:LASTEXITCODE = 0
    } else {
        Write-Host "git grep could not search the files" -ForegroundColor Red
        $global:LASTEXITCODE = 1
    }
}
# No module may use one of a layer its own may not use (decision 0133), as
# scripts/layers.txt says them. It reads the source and builds nothing; the
# same script as scripts/check.sh's. On Windows `python3` can be the Store's
# stand-in, which only says Python was not found.
Invoke-Gate 'layers' {
    $python = 'python', 'python3' | Where-Object {
        (Get-Command $_ -ErrorAction SilentlyContinue) -and $(& $_ -c '' *> $null; $LASTEXITCODE -eq 0)
    } | Select-Object -First 1
    if ($python) {
        & $python scripts/layers.py
    } else {
        Write-Host 'no Python found' -ForegroundColor Red
        $global:LASTEXITCODE = 1
    }
}
Invoke-Gate 'fmt'    { cargo fmt --all --check }
# crates/camcraft-workspace-hack must be what `cargo hakari generate` makes of
# the crates' dependencies now, and every crate must depend on it; else a
# selection of crates builds a shared dependency, SolidCraft's kernel among
# them, a second way (decision 0119). The same check as scripts/check.sh's.
Invoke-Gate 'hakari' {
    cargo hakari --version *> $null
    if ($LASTEXITCODE) {
        Write-Host 'cargo-hakari is not installed: cargo install cargo-hakari --locked' -ForegroundColor Red
        return
    }
    cargo hakari generate --diff
    if ($LASTEXITCODE) {
        Write-Host 'the workspace-hack crate is out of date: run cargo hakari generate' -ForegroundColor Red
        return
    }
    cargo hakari manage-deps --dry-run
    if ($LASTEXITCODE) {
        Write-Host 'a crate does not depend on the workspace-hack crate: run cargo hakari manage-deps' -ForegroundColor Red
    }
}
Invoke-Gate 'clippy' { cargo clippy --workspace --all-targets -- -D warnings }
# Every test, the ignored ones too, but those scripts/by-hand.txt names, each
# skipped by its whole path. `--no-fail-fast`, so that a test failing in one
# crate does not keep the rest, the determinism ones among them, from running.
# What it prints is kept for the determinism gate.
$skip = @(Read-TestList 'by-hand.txt' | ForEach-Object { '--skip'; $_.Test })
$testLog = [System.Collections.Generic.List[string]]::new()
Invoke-Gate 'test' {
    cargo test --workspace --all-targets --no-fail-fast -- --include-ignored --exact @skip 2>&1 |
        ForEach-Object {
            $line = "$_"
            Write-Host $line
            $testLog.Add($line)
        }
}
# The examples in the API documentation, which `--all-targets` leaves out.
Invoke-Gate 'doctest' { cargo test --workspace --doc }
Invoke-Gate 'doc'    { cargo doc --workspace --no-deps }

# Identical inputs must produce identical results on any core count. The evidence
# is in tests that run their work on one thread and on eight and compare the two,
# and in the golden tests, which hold whole programs to their recorded SHA-256
# (decision 0043; see check.sh for why running the suite at two thread counts
# proved nothing). They are named in scripts/determinism.txt, which check.sh
# reads too, a crate and a test a line. The test gate has run them, as it runs
# every test: this gate holds that each one named is among the tests of its
# crate's library that the test gate ran, and that it passed, so a name that
# matches nothing fails it. (They were once run a second time here, with
# `cargo test -p`, which resolves the features of a crate's dependencies for that
# crate alone and so built every crate again.)
$determinism = @(Read-TestList 'determinism.txt')
Invoke-Gate 'determinism' {
    # How each test of a crate's library went, by crate and test, and each test
    # of a crate's test file, by the file and the test (`tests/picture.rs::a`):
    # cargo's line for a test file does not name its crate. Matched with case,
    # as cargo's "Running" heads a binary's tests and libtest's "running 9
    # tests" does not.
    $seen = @{}
    $lib = $null
    foreach ($line in $testLog) {
        if ($line -cmatch '^\s*Running ') {
            $lib = $null
            if ($line -cmatch 'Running unittests src.lib\.rs \((.*)\)') {
                $file = [IO.Path]::GetFileNameWithoutExtension(($Matches[1] -replace '\\', '/'))
                $lib = (($file -replace '-[0-9a-f]+$', '') -replace '_', '-') + ' '
            } elseif ($line -cmatch 'Running (tests.[^ ]+\.rs) \(') {
                $lib = ($Matches[1] -replace '\\', '/') + '::'
            }
        } elseif ($lib -and $line -cmatch '^test (\S+) \.\.\. (\w+)') {
            $seen["$lib$($Matches[1])"] = $Matches[2]
        }
    }
    $code = if ($determinism.Count -gt 0) { 0 } else { 1 }
    if ($code) { Write-Host 'scripts/determinism.txt names no test' -ForegroundColor Red }
    foreach ($d in $determinism) {
        $key = if ($d.Test.StartsWith('tests/')) { $d.Test } else { "$($d.Crate) $($d.Test)" }
        $status = $seen[$key]
        if ($status -eq 'ok') {
            Write-Host "  ran  $($d.Crate) $($d.Test)"
        } elseif (-not $status) {
            Write-Host "  MISSING  $($d.Crate) $($d.Test): the test gate ran no such test (a name that matches nothing, or a build that failed)" -ForegroundColor Red
            $code = 1
        } else {
            Write-Host "  $status  $($d.Crate) $($d.Test)" -ForegroundColor Red
            $code = 1
        }
    }
    $global:LASTEXITCODE = $code
}

if ($Full) { Invoke-Gate 'bench' { cargo bench --workspace --no-fail-fast } }

Write-Host ""
Write-Host "== summary ==" -ForegroundColor White
foreach ($p in $pass) { Write-Host "  pass  $p" -ForegroundColor Green }
foreach ($f in $fail) { Write-Host "  FAIL  $f" -ForegroundColor Red }

if ($fail.Count -gt 0) {
    Write-Host ""
    Write-Host "$($fail.Count) gate(s) failed."
    exit 1
}
Write-Host ""
Write-Host "All gates passed."
