<#
.SYNOPSIS
  The golden test, built and run in WSL's Linux: whether Linux posts the
  programs recorded for it, and which of them are the same as Windows's.

.DESCRIPTION
  The golden test (crates/camcraft-session/src/golden.rs) posts the example jobs
  on eight threads and holds every program to the SHA-256 recorded for it from
  one thread and eight agreeing, for each platform in crates/camcraft-session/golden/<platform>/: the
  maths libraries of Windows and Linux round some functions differently in their
  last bit, which moves some programs (decision 0043).

  This copies the working tree's files as they stand, committed or not (every
  file git tracks or would track, none it ignores), into a folder
  in the WSL distribution's home, builds them there with its own toolchain and
  runs scripts/golden.sh, at the lowest priority. The folder's build is kept
  between runs; the copy of the files is made anew each time. Then it says, from
  the hashes recorded, which programs Linux posts byte for byte as Windows does.

  With -Record, the Linux hashes are recorded anew and copied back into this
  tree, for a change meant to move the programs.

  Exits 0 when Linux posts every program as recorded, and otherwise with the
  test's status, its message naming each program that moved.

  Run it from PowerShell, not from bash: started from bash it inherits a PATH
  whose tar is Git's, which cannot read the Windows paths this hands it, and
  it stops with "could not copy the files".

.EXAMPLE
  .\scripts\golden-linux.ps1
  .\scripts\golden-linux.ps1 -Record
#>
param(
    # Record Linux's hashes anew, into this tree.
    [switch]$Record,
    # The WSL distribution, which must have rustup.
    [string]$Distro = 'Ubuntu',
    # The folder in the distribution's home that holds the copy and its build.
    [ValidatePattern('^[A-Za-z0-9._-]+$')]
    [string]$Folder = 'camcraft-determinism'
)

$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$golden = 'crates/camcraft-session/golden'

# The files as they stand, committed or not: every one git tracks or would
# track, none it ignores, and none deleted.
$tar = Join-Path ([IO.Path]::GetTempPath()) "camcraft-golden-$PID.tar"
$list = Join-Path ([IO.Path]::GetTempPath()) "camcraft-golden-$PID.txt"
$script = Join-Path ([IO.Path]::GetTempPath()) "camcraft-golden-$PID.sh"
git ls-files --cached --others --exclude-standard |
    Sort-Object -Unique |
    Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
    Set-Content -Encoding utf8NoBOM $list
tar.exe -cf $tar -T $list
if ($LASTEXITCODE -ne 0) { throw "could not copy the files" }
$tree = "$(git rev-parse --short=12 HEAD)$(if (git status --porcelain) { ' and the changes on it' })"

# A Windows path as the distribution sees it.
function ConvertTo-Linux([string]$path) {
    (wsl -d $Distro --exec wslpath -a ($path -replace '\\', '/')).Trim()
}

try {
    # What runs there, as a file: given on the command line, WSL's shell
    # would expand its variables before bash saw them.
    @'
set -uo pipefail
tar="$1"; folder="$2"; back="$4"
record=""; [ "$3" = record ] && record=--record
home="$HOME/$folder"
mkdir -p "$home"
# The copy of the files is this script's own, made anew each run.
rm -rf -- "$home/src"
mkdir "$home/src"
tar -xf "$tar" -C "$home/src"
cd "$home/src" || exit 1
echo "checking on $(uname -sr)"
CARGO_TARGET_DIR="$home/target" nice -n 19 bash scripts/golden.sh $record
status=$?
if [ "$status" -eq 0 ] && [ -n "$record" ]; then
  mkdir -p "$back" && cp crates/camcraft-session/golden/linux/*.{sha256,met} "$back/"
fi
exit "$status"
'@ -replace "`r", '' | Set-Content -NoNewline -Encoding utf8NoBOM $script
    $mode = if ($Record) { 'record' } else { 'check' }
    $back = ConvertTo-Linux (Join-Path (Get-Location).Path "$golden/linux")
    Write-Host "checking $tree"
    wsl -d $Distro --exec bash -l (ConvertTo-Linux $script) (ConvertTo-Linux $tar) $Folder $mode $back
    $code = $LASTEXITCODE
} finally {
    Remove-Item $tar, $list, $script -ErrorAction SilentlyContinue
}

# Which programs the two platforms post alike, by the hashes recorded.
function Read-Hashes([string]$dir) {
    $out = @{}
    Get-ChildItem $dir -Filter *.sha256 -ErrorAction SilentlyContinue | ForEach-Object {
        $job = $_.BaseName
        Get-Content $_.FullName | ForEach-Object {
            $hash, $program = $_ -split '  ', 2
            $out["$job/$program"] = $hash
        }
    }
    $out
}
$windows = Read-Hashes "$golden/windows"
$linux = Read-Hashes "$golden/linux"
Write-Host ""
foreach ($program in ($windows.Keys + $linux.Keys | Sort-Object -Unique)) {
    $verdict = if (-not $windows[$program] -or -not $linux[$program]) { 'on one only' }
               elseif ($windows[$program] -eq $linux[$program]) { 'the same' }
               else { 'differs' }
    Write-Host ("  {0,-12} {1}" -f $verdict, $program)
}
Write-Host ""
if ($code -eq 0) {
    Write-Host "Linux posts every program as recorded for it." -ForegroundColor Green
} else {
    Write-Host "Linux does not post every program as recorded for it: see above." -ForegroundColor Red
}
exit $code
