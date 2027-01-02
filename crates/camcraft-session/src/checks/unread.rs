//! CC266: an operation given settings it does not use ([decision 0144]). Its
//! program is right without them; a person who gave one believes it does
//! something.
//!
//! [decision 0144]: ../../../../docs/decisions/0144-what-a-job-is-told-it-does-not-do.md

use camcraft_job::entries::Entry;
use camcraft_job::{HolderMode, Operation};

use crate::checks::{Finding, Level, finding as said};

/// CC266 of `op`, naming each setting it was given that it does not use, as
/// a panel labels it and as a job file does: none where it uses all it was
/// given ([`Operation::unread`]). The shaft and holder settings of one whose
/// cuts do not read them still keep its links clear, so they are said apart,
/// and nobody is told to clear them.
pub(crate) fn finding(op: &Operation) -> Option<Finding> {
    let links = op.passes.holder.mode != HolderMode::Off;
    let (held, unused): (Vec<&Entry>, Vec<&Entry>) = op
        .unread()
        .into_iter()
        .partition(|e| links && e.path.starts_with("passes.holder"));
    let (what, it) = match unused.len() {
        1 => ("a setting".to_string(), "it"),
        n => (format!("{n} settings"), "them"),
    };
    let message = match (unused.is_empty(), held.is_empty()) {
        (true, true) => return None,
        (true, false) => "This operation's cuts do not keep the shaft and holder clear.".into(),
        (false, _) => format!("This operation was given {what} it does not use."),
    };
    let mut detail = Vec::new();
    if !unused.is_empty() {
        detail.push(format!(
            "{}. Its cuts are the same without {it}. Clear {it}, or use an operation that has \
             {it}.",
            named(&unused)
        ));
    }
    if !held.is_empty() {
        detail.push(format!(
            "{}: only its moves between cuts are kept clear by this. The checks still find a \
             cut where the shaft or holder would hit (CC108).",
            named(&held)
        ));
    }
    Some(said(Level::Warn, "CC266", message, detail.join(" ")))
}

/// Each of `settings` as a panel labels it and as a job file does.
fn named(settings: &[&Entry]) -> String {
    settings
        .iter()
        .map(|e| match e.shown().next() {
            Some(s) => format!("{} (`{}`)", s.label, e.path),
            None => format!("`{}`", e.path),
        })
        .collect::<Vec<_>>()
        .join(", ")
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

    /// A holder mode a profile's cuts do not take still keeps its links
    /// clear: it is said, and nobody is told to clear it.
    #[test]
    fn a_holder_mode_that_clears_the_links_is_not_to_be_cleared() {
        let op = |passes: &str| {
            let text = format!("name = \"edge\"\nstrategy = \"profile\"\npasses = {passes}\n");
            finding(&toml::from_str::<Operation>(&text).unwrap()).unwrap()
        };
        let held = op("{ holder = { mode = \"trim\" } }");
        assert!(held.detail.contains("(`passes.holder.mode`)"), "{held:?}");
        assert!(!held.detail.contains("Clear it"), "{held:?}");
        let both = op("{ holder = { mode = \"trim\" }, fine_stepdown = 0.2 }");
        assert!(both.message.contains("a setting"), "{both:?}");
        assert!(both.detail.contains("Clear it"), "{both:?}");
        assert!(both.detail.contains("between cuts"), "{both:?}");
    }
}
