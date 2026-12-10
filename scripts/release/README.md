# Making a release

Releases carry builds for Windows and Linux, x86-64, made by hand from a
Windows machine with WSL's Ubuntu (glibc 2.39). macOS builds from source.

1. **Version.** Set `version` in the workspace `Cargo.toml`, and each internal
   crate's `version` under `[workspace.dependencies]`, and the tags in the
   README's *Using the engine in another program* example, and add the
   release to `CHANGELOG.md`. Bring
   `PROGRESS.md` up to date: its version and date, each row the release
   changed, and the summary's counts. Commit as "Release X.Y.Z".
2. **Gates.** The full run, `bash scripts/check.sh --all` (or
   `.\scripts\check.ps1`), all green, and Linux's held programs
   (`.\scripts\golden-linux.ps1` from Windows).
3. **Licences.** With [cargo-about](https://github.com/EmbarkStudios/cargo-about)
   (`cargo install --locked cargo-about --features cli`), from the repository's
   root, once for each platform's target:

   ```sh
   for t in x86_64-pc-windows-msvc x86_64-unknown-linux-gnu; do
       cargo about generate -c scripts/release/about.toml --workspace --target $t \
           scripts/release/about.hbs -o "$OUT/THIRD-PARTY-$t.txt"
   done
   ```

4. **Windows.** With the builder's home folder and the checkout's root written
   out of the paths the compiler keeps in the programs (its panic messages name
   the source files of the crates under them, and so the account that built
   them and where it keeps its work), in PowerShell, from the checkout's root:

   ```powershell
   $env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~ --remap-path-prefix=$((Get-Location).Path)=."
   cargo build --release --locked -p camcraft-cli -p camcraft-gui
   ```

   Both are needed. The home folder's covers the crates cargo downloaded; the
   checkout's covers source a build script generates into `target`, which
   the compiler names by its full path and the first leaves alone where the
   checkout is not under the home folder.

   then, from Git Bash:

   ```sh
   scripts/release/package.sh X.Y.Z "$OUT" target "$OUT/THIRD-PARTY-x86_64-pc-windows-msvc.txt"
   ```

5. **Linux**, in WSL from a fresh clone of the release commit, so nothing built
   for Windows is reused:

   ```sh
   git clone /mnt/<drive>/<the checkout> ~/camcraft-release-src && cd ~/camcraft-release-src
   RUSTFLAGS="--remap-path-prefix=$HOME=~"        cargo build --release --locked -p camcraft-cli -p camcraft-gui
   scripts/release/package.sh X.Y.Z "$OUT" target "$OUT/THIRD-PARTY-x86_64-unknown-linux-gnu.txt"
   ```

   Its `camcraft-gui` needs no newer glibc than the release notes' downloads
   table says:
   `objdump -T camcraft-gui | grep -o "GLIBC_[0-9.]*" | sort -V | tail -1`.

   Each package names the release commit: a build is named by the version
   and the commit it was built from. For each platform, confirm that a
   program the package posted when `package.sh` tried it
   (`$OUT/smoke-<platform>/programs-rail-jig/*.nc`) reads on its second line
   `(camcraft X.Y.Z+<the first seven digits of the release commit>)`, with no
   `.dirty` after it, as the `camcraft --version` it printed does.

   Unpack each archive somewhere new and search every file in it for the
   builder's account name, home folder, the checkout's path and the names of
   its worktrees, and for anything else that is not the release's to give
   out; none may be found. 0.12.0 was the first release made this way: the
   Windows programs of those before it name the account that built them.
   Search for each both as plain text and as wide characters (UTF-16), since
   a Windows program can hold text that way and a plain search passes over
   it; in WSL, for each `NAME`, in the folder `DIR` it was unpacked into:

   ```sh
   grep -rlaiF -e "$NAME" DIR                                              # plain
   LC_ALL=C grep -rlaiF -f <(printf '%s' "$NAME" | iconv -t UTF-16LE) DIR  # wide
   ```

6. **Checksums,** in `$OUT`: `sha256sum camcraft-X.Y.Z-*.zip camcraft-X.Y.Z-*.tar.gz > SHA256SUMS`.
7. **Publish.** Push main, tag `vX.Y.Z` on the release commit (annotated,
   "camcraft X.Y.Z"), push the tag, then
   `gh release create vX.Y.Z --title "camcraft X.Y.Z" --notes-file NOTES --verify-tag`
   with the two archives and `SHA256SUMS`. The notes keep the use-at-your-own-risk
   warning, worded as the README's is, which says what camcraft's programs
   are known to have been cut on and no more; the downloads table; what each
   archive holds; and what changed. They
   say what camcraft does in its own terms and name no other product, as the
   changelog does ([CONTRIBUTING.md](../../CONTRIBUTING.md)).
