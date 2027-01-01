//! The help for every input, one file per panel.
//!
//! How to write one:
//!
//! - The title is the field's label, as the panel shows it.
//! - The text is a sentence or two, at most 160 characters: what the field does,
//!   then one thing worth knowing, such as a rule of thumb or what leaving it
//!   empty does. Plain words, no units: the field shows them.
//! - A figure only where a sketch says more than the words: most feeds, names
//!   and notes have none.
//!
//! A topic whose meaning is the same wherever it shows is shared: the preset's
//! Stepover is the operation's.

/// Declares topics, each `NAME: "Title", "Text"` and optionally a figure, and,
/// for the tests, `ALL` of them.
macro_rules! topics {
    ($($name:ident: $title:literal, $text:literal $(, $figure:expr)?;)*) => {
        $(
            #[doc = concat!("Help for ", $title, ".")]
            pub const $name: $crate::help::Topic = $crate::help::Topic {
                title: $title,
                text: $text,
                figure: topics!(@figure $($figure)?),
            };
        )*
        /// Every topic here.
        #[cfg(any(test, feature = "testing"))]
        pub const ALL: &[&$crate::help::Topic] = &[$(&$name),*];
        /// Every topic here, by its name.
        #[cfg(any(test, feature = "testing"))]
        pub const NAMED: &[(&str, &$crate::help::Topic)] = &[$((stringify!($name), &$name)),*];
    };
    (@figure) => { None };
    (@figure $figure:expr) => { Some($figure) };
}

pub mod app;
pub mod entry_travel;
pub mod feeds;
pub mod fixtures;
pub mod geometry;
pub mod heights;
pub mod layout;
pub mod library;
pub mod machine;
pub mod model;
pub mod passes;
pub mod program;
pub mod setup;
pub mod stock;
pub mod variables;

/// The topic a setting's entry names (`passes::STEPOVER`), by its file
/// here and its name in it.
#[cfg(any(test, feature = "testing"))]
pub fn named(id: &str) -> Option<&'static crate::help::Topic> {
    let (file, name) = id.split_once("::")?;
    let named = match file {
        "app" => app::NAMED,
        "entry_travel" => entry_travel::NAMED,
        "feeds" => feeds::NAMED,
        "fixtures" => fixtures::NAMED,
        "geometry" => geometry::NAMED,
        "heights" => heights::NAMED,
        "layout" => layout::NAMED,
        "library" => library::NAMED,
        "machine" => machine::NAMED,
        "model" => model::NAMED,
        "program" => program::NAMED,
        "passes" => passes::NAMED,
        "setup" => setup::NAMED,
        "stock" => stock::NAMED,
        "variables" => variables::NAMED,
        _ => return None,
    };
    named.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every() -> impl Iterator<Item = &'static crate::help::Topic> {
        [
            app::ALL,
            entry_travel::ALL,
            feeds::ALL,
            fixtures::ALL,
            geometry::ALL,
            heights::ALL,
            layout::ALL,
            library::ALL,
            machine::ALL,
            model::ALL,
            program::ALL,
            passes::ALL,
            setup::ALL,
            stock::ALL,
            variables::ALL,
        ]
        .into_iter()
        .flatten()
        .copied()
    }

    /// Every topic has a name, and says what it does in a sentence or two that
    /// end properly: short enough to read at a glance.
    #[test]
    fn every_topic_is_short_and_finished() {
        for t in every() {
            assert!(!t.title.trim().is_empty(), "a topic has no title");
            let n = t.text.chars().count();
            assert!(
                (1..=160).contains(&n),
                "'{}' is {n} characters: keep it to 160",
                t.title
            );
            assert!(
                t.text.ends_with('.'),
                "'{}' should end with a full stop",
                t.title
            );
            assert!(!t.text.contains("  "), "'{}' has a double space", t.title);
        }
    }
}
