#!/usr/bin/env bash
# Package a dcpcam release for this platform from built executables, and
# smoke-test it: the archive unpacked, the command line run on each example job.
#
#   scripts/release/package.sh VERSION OUT_DIR TARGET_DIR LICENCES
#
# VERSION is the workspace's (0.3.0); TARGET_DIR holds release/dcpcam and
# release/dcpcam-gui (.exe on Windows); LICENCES is the THIRD-PARTY-LICENSES
# text for this platform (scripts/release/README.md). Writes
# dcpcam-VERSION-PLATFORM.tar.gz on Linux, .zip on Windows, into OUT_DIR.
set -euo pipefail

version="$1"
out="$2"
target="$3"
licences="$4"
repo="$(cd "$(dirname "$0")/../.." && pwd)"

case "$(uname -s)" in
    Linux) platform=linux-x86_64; exe="" ;;
    MINGW* | MSYS* | CYGWIN*) platform=windows-x86_64; exe=".exe" ;;
    *) echo "no release is made for $(uname -s)" >&2; exit 1 ;;
esac
name="dcpcam-$version-$platform"
stage="$out/$name"

rm -rf "$stage"
mkdir -p "$stage/examples" "$stage/fixtures/step" "$stage/licenses/fonts"
for bin in dcpcam dcpcam-gui; do
    cp "$target/release/$bin$exe" "$stage/"
done
if [ "$platform" = linux-x86_64 ]; then
    strip "$stage/dcpcam" "$stage/dcpcam-gui"
fi
cp "$repo/examples/rail-jig.dcpcam" "$repo/examples/sheet.dcpcam" "$stage/examples/"
cp "$repo/fixtures/step/sled_base.step" "$repo/fixtures/step/ops_2d.step" \
    "$repo/fixtures/step/ops_block.step" "$stage/fixtures/step/"
cp "$repo/LICENSE-MIT" "$repo/LICENSE-APACHE" "$repo/NOTICE" "$repo/README.md" "$stage/"
fonts="$repo/crates/dcpcam-ui/assets/fonts"
cp "$fonts/OFL-FiraCode.txt" "$fonts/OFL-IBMPlexSans.txt" "$fonts/LICENSE-Lucide.txt" \
    "$stage/licenses/fonts/"
cp "$licences" "$stage/THIRD-PARTY-LICENSES.txt"

# The binaries alone executable.
find "$stage" -type f ! -name "dcpcam$exe" ! -name "dcpcam-gui$exe" -exec chmod 644 {} +

cd "$out"
if [ "$platform" = linux-x86_64 ]; then
    archive="$name.tar.gz"
    rm -f "$archive"
    tar czf "$archive" "$name"
else
    archive="$name.zip"
    rm -f "$archive"
    # Windows PowerShell with its own modules: started from PowerShell 7 it is
    # handed 7's, and its Archive module then fails to unpack.
    PSModulePath= powershell.exe -NoProfile -Command "Compress-Archive -Path '$name' -DestinationPath '$archive'"
fi
echo "packed $out/$archive"

# Unpacked somewhere new, the command line runs the example, its checks pass
# and its programs are written.
smoke="$out/smoke-$platform"
rm -rf "$smoke"
mkdir -p "$smoke"
cd "$smoke"
if [ "$platform" = linux-x86_64 ]; then
    tar xzf "$out/$archive"
else
    # PowerShell reads Windows paths, not Git Bash's.
    PSModulePath= powershell.exe -NoProfile -Command "Expand-Archive -Path '$(cygpath -w "$out/$archive")' -DestinationPath '.'"
fi
cd "$name"
"./dcpcam$exe" --version
# 0 is clean and 2 ran with warnings worth reading (docs/jobs.md); anything else
# failed.
for example in rail-jig sheet; do
    status=0
    rm -rf "../programs-$example"
    "./dcpcam$exe" job "examples/$example.dcpcam" --out "../programs-$example" \
        > "../$example.log" 2>&1 || status=$?
    tail -3 "../$example.log"
    if [ "$status" != 0 ] && [ "$status" != 2 ]; then
        echo "the example job $example failed: exit $status" >&2
        exit 1
    fi
    # Run without --out, a program that would be refused is never rendered: 0.7.0
    # to 0.8.1 went out unable to write rail-jig's roughing.
    if ! ls "../programs-$example"/*.nc > /dev/null 2>&1; then
        echo "the example job $example wrote no program" >&2
        exit 1
    fi
done
