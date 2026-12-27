//! Names the build, once, as it is compiled: `CAMCRAFT_BUILD` is the version,
//! with the commit and whether tracked files are modified where git can say
//! (`src/build_name.rs`). Where git or the repository is not there, the
//! version alone; the build never fails over it.
//!
//! Only a release build asks git. Any other is named `<version>+dev`: every
//! edit moves what git says, and this crate and the two programs would be
//! built again for it (decision 0134).
//!
//! A release build's runs again when a commit, a checkout or a reset moves `HEAD`, when the
//! index changes, and when any tracked file does, so the name is right after
//! each; and only then, since a name that changed rebuilds what reads it.

use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "src/build_name.rs"]
mod build_name;

/// What git printed for `args`, run in `dir`, where it ran and succeeded.
fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

/// Run again when `path` changes.
fn watch(path: &Path) {
    println!("cargo:rerun-if-changed={}", path.display());
}

fn main() {
    watch(Path::new("build.rs"));
    watch(Path::new("src/build_name.rs"));
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    // Watching only the two files above.
    if std::env::var("PROFILE").as_deref() != Ok("release") {
        println!(
            "cargo:rustc-env=CAMCRAFT_BUILD={}",
            build_name::development(&version)
        );
        return;
    }
    let here = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let head = git(&here, &["rev-parse", "HEAD"]);
    // Without optional locks, so asking does not write the index, which is
    // watched: it would name the build again on every build.
    let status = git(
        &here,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=no",
        ],
    );
    if head.is_some() {
        if let Some(dir) = git(&here, &["rev-parse", "--absolute-git-dir"]) {
            let dir = PathBuf::from(dir.trim());
            // HEAD for a checkout, its log for every move of it (a commit
            // among them), the index for what is staged.
            for file in ["HEAD", "logs/HEAD", "index"] {
                let path = dir.join(file);
                if path.exists() {
                    watch(&path);
                }
            }
        }
        // The branch HEAD is on, where its commit is kept: a file of its own,
        // or packed with the others.
        let common = git(
            &here,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        );
        if let Some(common) = common.map(|c| PathBuf::from(c.trim())) {
            let branch = git(&here, &["symbolic-ref", "-q", "HEAD"]);
            for file in branch.iter().map(|b| b.trim()).chain(["packed-refs"]) {
                let path = common.join(file);
                if path.exists() {
                    watch(&path);
                }
            }
        }
        // Every tracked file, for whether it is modified. One deleted and not
        // yet staged is watched too, and runs this every build until it is.
        if let Some(top) = git(&here, &["rev-parse", "--show-toplevel"]) {
            let top = PathBuf::from(top.trim());
            if let Some(files) = git(&top, &["ls-files", "-z"]) {
                for file in files.split('\0').filter(|f| !f.is_empty()) {
                    watch(&top.join(file));
                }
            }
        }
    }
    let name = build_name::build_name(&version, head.as_deref(), status.as_deref());
    println!("cargo:rustc-env=CAMCRAFT_BUILD={name}");
}
