//! What a build of camcraft is named, worked out once as it is compiled: the
//! crate's build script (`build.rs`) asks git and includes this file to name
//! the build from what git said, so the naming is tested here without git.

/// The name of a build of `version`, from what git said of the tree it was
/// built from: `head`, what `git rev-parse HEAD` printed, and `status`, what
/// `git status --porcelain --untracked-files=no` printed, each `None` where git
/// did not answer.
///
/// `0.11.1+a1b2c3d`: the version and the commit's first seven hex digits.
/// `0.11.1+a1b2c3d.dirty`: the same, where tracked files differ from the
/// commit. `0.11.1`: the version alone, where git or the repository is not
/// there, as in a source archive, or did not answer both.
pub fn build_name(version: &str, head: Option<&str>, status: Option<&str>) -> String {
    let commit = head.map(str::trim).and_then(|h| {
        let short = h.get(..7)?;
        h.chars()
            .all(|c| c.is_ascii_hexdigit())
            .then(|| short.to_ascii_lowercase())
    });
    match (commit, status) {
        (Some(commit), Some(status)) if status.trim().is_empty() => format!("{version}+{commit}"),
        (Some(commit), Some(_)) => format!("{version}+{commit}.dirty"),
        _ => version.to_string(),
    }
}

/// The name of a build of `version` that is not a release build:
/// `0.11.1+dev`. It says no commit, so that no edit renames it.
pub fn development(version: &str) -> String {
    format!("{version}+dev")
}

#[cfg(test)]
mod tests {
    use super::{build_name, development};

    /// A development build says so, and no commit.
    #[test]
    fn a_development_build_says_so() {
        assert_eq!(development("0.11.1"), "0.11.1+dev");
    }

    const HEAD: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678\n";

    /// A commit with nothing tracked modified is named by its first seven
    /// digits.
    #[test]
    fn a_commit_is_named_by_seven_digits() {
        assert_eq!(build_name("0.11.1", Some(HEAD), Some("")), "0.11.1+a1b2c3d");
        // Untracked files are not asked about: an empty answer is clean.
        assert_eq!(
            build_name("0.11.1", Some(&HEAD.to_uppercase()), Some("\n")),
            "0.11.1+a1b2c3d"
        );
    }

    /// Tracked files modified, it says so.
    #[test]
    fn modified_files_are_dirty() {
        assert_eq!(
            build_name(
                "0.11.1",
                Some(HEAD),
                Some(" M crates/camcraft-post/src/render.rs\n")
            ),
            "0.11.1+a1b2c3d.dirty"
        );
    }

    /// Without git, a repository or an answer to both questions, the version
    /// alone.
    #[test]
    fn without_git_the_version_alone() {
        assert_eq!(build_name("0.11.1", None, None), "0.11.1");
        assert_eq!(build_name("0.11.1", Some(HEAD), None), "0.11.1");
        assert_eq!(build_name("0.11.1", None, Some("")), "0.11.1");
        // What git says outside a repository is not a commit.
        for said in ["", "HEAD\n", "a1b2c3", "fatal: not a git repository"] {
            assert_eq!(
                build_name("0.11.1", Some(said), Some("")),
                "0.11.1",
                "{said}"
            );
        }
    }
}
