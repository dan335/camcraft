//! CC266: an operation given settings it does not use ([decision 0144]). Its
//! program is right without them; a person who gave one believes it does
//! something.
//!
//! [decision 0144]: ../../../../docs/decisions/0144-what-a-job-is-told-it-does-not-do.md

use camcraft_job::Operation;

use crate::checks::{Finding, Level, finding as said};

/// CC266 of `op`, naming each setting it was given that it does not use, as
/// a panel labels it and as a job file does: none where it uses all it was
/// given ([`Operation::unread`]).
pub(crate) fn finding(op: &Operation) -> Option<Finding> {
    let unread: Vec<String> = op
        .unread()
        .iter()
        .map(|e| match e.shown().next() {
            Some(s) => format!("{} (`{}`)", s.label, e.path),
            None => format!("`{}`", e.path),
        })
        .collect();
    let (what, it) = match unread.len() {
        0 => return None,
        1 => ("a setting".to_string(), "it"),
        n => (format!("{n} settings"), "them"),
    };
    Some(said(
        Level::Warn,
        "CC266",
        format!("This operation was given {what} it does not use."),
        format!(
            "{}. Its cuts are the same without {it}. Clear {it}, or use an operation that has \
             {it}.",
            unread.join(", ")
        ),
    ))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn what_an_operation_does_not_use_is_named() {
        let op = |text: &str| toml::from_str::<Operation>(text).unwrap();
        let one = finding(&op("name = \"walls\"\nstrategy = \"contour\"\n\
             passes = { stepdown = 1.0, fine_stepdown = 0.2 }\n"))
        .unwrap();
        assert_eq!((one.code, one.level), ("CC266", Level::Warn));
        assert!(
            one.detail
                .starts_with("Fine stepdown (`passes.fine_stepdown`). Its cuts"),
            "{}",
            one.detail
        );
        let two = finding(&op("name = \"holes\"\nstrategy = \"drill\"\n\
             passes = { smoothing = true, max_cut_step = 3.0 }\n"))
        .unwrap();
        assert!(two.message.contains("given 2 settings"), "{}", two.message);
        assert!(
            two.detail.contains("(`passes.max_cut_step`)")
                && two.detail.contains("(`passes.smoothing`)"),
            "{}",
            two.detail
        );
        assert_eq!(
            finding(&op("name = \"walls\"\nstrategy = \"contour\"\n\
                 passes = { stepdown = 1.0 }\n")),
            None
        );
    }
}
