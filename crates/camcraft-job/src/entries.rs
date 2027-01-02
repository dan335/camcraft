//! One declared entry for each setting of an operation: its place in the
//! job file, which strategies have it, what kind of value it is (a number
//! with its unit and range, a choice and its names, a switch, a group), what
//! leaving it out means, how a panel labels it, the help that explains it and
//! the tab it is on ([decision 0085], stage 2).
//!
//! What can be made from the entries is made from them: the table of what
//! each number measures ([`super::quantity`]), the range each simple check
//! in [`super::validate`] holds a number to, with its words, the words a
//! panel says a value left out in, and the reference table of every setting
//! in `docs/jobs.md`, which a test writes and holds. What is written for
//! readers stays written by hand, and tests hold it to the entries: the
//! format's record of its keys and defaults, each panel row's label and help,
//! the rule's words in the help, and the docs naming every setting.
//!
//! A name that means different things for different strategies has an entry
//! for each (`stay_down_level`, `pass_extension`, `direction`), each naming
//! the strategies it is of: one setting of one strategy is one entry.
//!
//! [decision 0085]: ../../../docs/decisions/0085-an-operation-resolved.md

use super::quantity::Quantity;
use super::{JobError, Operation};
use crate::must;

mod own;
mod shared;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests;

pub use own::*;
pub use shared::*;

/// One setting of an operation, declared once.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    /// Its place in the job file, each place in a list left out:
    /// `passes.stepover`, a strategy's own `slope_from`, a group of surfaces'
    /// `surfaces.group.radial`.
    pub path: &'static str,
    /// Which strategies' operations have it.
    pub of: Of,
    /// Whether an operation that has it reads it, where its strategy or
    /// another of its settings decides that: one that does not reads the
    /// file that gives it and cuts as if it were left out. None where every
    /// one that has it does.
    read: Option<fn(&Operation) -> bool>,
    /// What kind of value it is.
    pub kind: Kind,
    /// What a job file that leaves it out means.
    pub left_out: LeftOut,
    /// How a panel shows it: its label and the help that explains it, the
    /// first as it usually is, the rest where it is shown otherwise (by its
    /// strategy's state, a group's action). None where a panel shows it as a
    /// part of another's row, as a height's offset beside the height.
    pub shown: [Option<Shown>; 3],
    /// The tab of an operation's panel it is on. None for what is on none:
    /// the name and the strategy, above the tabs, whether it is turned on,
    /// in the tree, and the formulas, beside each number.
    pub tab: Option<Tab>,
}

/// How a panel shows a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// Its label, as the panel shows it: its help's title too.
    pub label: &'static str,
    /// The help topic that explains it, as the app names it:
    /// `module::NAME` in `crates/camcraft-ui/src/help/topics/`.
    pub help: &'static str,
}

/// Which strategies' operations have a setting, by their names in a job file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of {
    /// Every operation's, whatever its strategy.
    Every,
    /// Only these strategies'.
    Only(&'static [&'static str]),
    /// Every strategy's but these, which have an entry of their own for it.
    Except(&'static [&'static str]),
}

impl Of {
    /// Whether an operation of `strategy` has it.
    pub fn has(&self, strategy: &str) -> bool {
        match self {
            Of::Every => true,
            Of::Only(these) => these.contains(&strategy),
            Of::Except(these) => !these.contains(&strategy),
        }
    }
}

/// What kind of value a setting is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// A number: what it measures, and the range a job is held to where its
    /// strategy reads it ([`super::validate`]), none where any number is
    /// read as it is.
    Number(Quantity, Option<Range>),
    /// One of these names.
    Choice(&'static [&'static str]),
    /// On or off.
    Switch,
    /// A table of settings of its own, or one given or not.
    Group,
    /// A list of groups, each a table of settings ([`Entry::path`] names
    /// their settings without the place in the list).
    List,
    /// A name: of the operation, or of a tool or preset of the job's.
    Name,
    /// Faces or edges picked on a model.
    Picks,
    /// The formulas kept for its number settings, by their places.
    Formulas,
}

/// The range a number is held to, and the words a job refused over it says
/// it must be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    /// Its least.
    pub least: End,
    /// Its most.
    pub most: End,
    /// What it must be, as the job's error says it.
    pub words: &'static str,
}

/// An end of a [`Range`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum End {
    /// None: any finite number.
    Free,
    /// This, itself not allowed.
    Past(f64),
    /// This, itself allowed.
    At(f64),
}

impl Range {
    /// Finite and greater than zero: a length, a feed, a tolerance.
    pub const POSITIVE: Range = Range {
        least: End::Past(0.0),
        most: End::Free,
        words: must::POSITIVE,
    };
    /// Finite and at least zero: a distance that may be nothing.
    pub const AT_LEAST_ZERO: Range = Range {
        least: End::At(0.0),
        most: End::Free,
        words: must::AT_LEAST_ZERO,
    };
    /// Any finite number: a height, a position, an offset either way.
    pub const FINITE: Range = Range {
        least: End::Free,
        most: End::Free,
        words: must::FINITE,
    };

    /// Whether `value` is in it: finite, and within both ends.
    pub fn holds(&self, value: f64) -> bool {
        let least = match self.least {
            End::Free => true,
            End::Past(x) => value > x,
            End::At(x) => value >= x,
        };
        let most = match self.most {
            End::Free => true,
            End::Past(x) => value < x,
            End::At(x) => value <= x,
        };
        value.is_finite() && least && most
    }

    /// Check `value`, the setting at `field`, is in it: a job refused where
    /// it is not, saying so in its words.
    pub fn check(&self, field: impl Into<String>, value: f64) -> Result<(), JobError> {
        if self.holds(value) {
            Ok(())
        } else {
            Err(JobError::BadValue {
                field: field.into(),
                value,
                range: self.words,
            })
        }
    }
}

/// What a job file that leaves a setting out means.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LeftOut {
    /// It cannot be left out: a file without it is refused.
    Given,
    /// This value.
    Is(Value),
    /// None of it, said in these words: no stepdown, no pecks, no tabs.
    Off(&'static str),
    /// Worked out when the job runs, by a rule.
    Rule(Rule),
    /// This value, which means what these words say: an outer radius of
    /// zero is all of the boundary, a least stepdown of zero none.
    Stands(Value, &'static str),
}

/// A value a setting left out has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    /// A number.
    Number(f64),
    /// A whole number.
    Whole(u32),
    /// A name, as a job file writes it.
    Name(&'static str),
    /// On, or off.
    Switch(bool),
    /// A height, measured from the place named, this far above it.
    Height(&'static str, f64),
    /// A group given, each of its settings as it is left out.
    On,
    /// Nothing: an empty list or table.
    Nothing,
}

/// A rule that works out a value left out, as the job runs.
#[derive(Debug, Clone, Copy)]
pub struct Rule {
    /// Where it is worked out: [`Operation::resolve`] or what it calls.
    pub by: &'static str,
    /// The rule in words, as the help and the reference say it.
    pub words: &'static str,
    /// The rule as a panel says it for an operation, where that depends on
    /// the operation: its strategy, or another of its settings.
    pub said: Option<fn(&Operation) -> String>,
}

impl PartialEq for Rule {
    fn eq(&self, other: &Self) -> bool {
        self.by == other.by && self.words == other.words
    }
}

/// The tabs of an operation's panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    /// Its tool, its feeds and speed, where it slows down, and its shaft and
    /// holder.
    Tool,
    /// What it cuts and is kept to.
    Geometry,
    /// Its heights.
    Heights,
    /// Its passes.
    Passes,
    /// How the tool goes into the stock, onto and off its passes, and between
    /// them: the job file's `linking`, mostly.
    EntryTravel,
}

impl Tab {
    /// Its name, as the panel shows it and messages say it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Tool => "Tool",
            Self::Geometry => "Geometry",
            Self::Heights => "Heights",
            Self::Passes => "Passes",
            Self::EntryTravel => "Entry & travel",
        }
    }
}

impl Entry {
    /// A setting of every operation, of `kind` at `path`, left out as
    /// `left_out`, on no tab and shown on no row until said.
    const fn new(path: &'static str, kind: Kind, left_out: LeftOut) -> Self {
        Self {
            path,
            of: Of::Every,
            read: None,
            kind,
            left_out,
            shown: [None; 3],
            tab: None,
        }
    }

    /// A number measuring `quantity`, held to `range`.
    pub(super) const fn number(path: &'static str, quantity: Quantity, range: Range) -> Self {
        Self::new(
            path,
            Kind::Number(quantity, Some(range)),
            LeftOut::Is(Value::Number(0.0)),
        )
    }

    /// A number measuring `quantity` read as it is, held to no range.
    pub(super) const fn any(path: &'static str, quantity: Quantity) -> Self {
        Self::new(
            path,
            Kind::Number(quantity, None),
            LeftOut::Is(Value::Number(0.0)),
        )
    }

    /// One of `names`.
    pub(super) const fn choice(path: &'static str, names: &'static [&'static str]) -> Self {
        Self::new(path, Kind::Choice(names), LeftOut::Given)
    }

    /// A switch, off when left out.
    pub(super) const fn switch(path: &'static str) -> Self {
        Self::new(path, Kind::Switch, LeftOut::Is(Value::Switch(false)))
    }

    /// A setting of another `kind`: a group, a list, a name, picks, formulas.
    pub(super) const fn other(path: &'static str, kind: Kind, left_out: LeftOut) -> Self {
        Self::new(path, kind, left_out)
    }

    /// Of only these strategies.
    pub(super) const fn only(mut self, strategies: &'static [&'static str]) -> Self {
        self.of = Of::Only(strategies);
        self
    }

    /// Of every strategy but these.
    pub(super) const fn except(mut self, strategies: &'static [&'static str]) -> Self {
        self.of = Of::Except(strategies);
        self
    }

    /// Read only by an operation `read` says reads it.
    pub(super) const fn read_where(mut self, read: fn(&Operation) -> bool) -> Self {
        self.read = Some(read);
        self
    }

    /// Left out, `value`.
    pub(super) const fn is(mut self, value: Value) -> Self {
        self.left_out = LeftOut::Is(value);
        self
    }

    /// Left out, the number `value`.
    pub(super) const fn at(self, value: f64) -> Self {
        self.is(Value::Number(value))
    }

    /// Left out, the name `name`.
    pub(super) const fn named(self, name: &'static str) -> Self {
        self.is(Value::Name(name))
    }

    /// Left out, none: off, said as `words`.
    pub(super) const fn off(mut self, words: &'static str) -> Self {
        self.left_out = LeftOut::Off(words);
        self
    }

    /// Left out, worked out by `by`, said as `words`.
    pub(super) const fn by(mut self, by: &'static str, words: &'static str) -> Self {
        self.left_out = LeftOut::Rule(Rule {
            by,
            words,
            said: None,
        });
        self
    }

    /// Left out, worked out by `by`, said as `words`, and by a panel for an
    /// operation as `said` says it.
    pub(super) const fn by_said(
        mut self,
        by: &'static str,
        words: &'static str,
        said: fn(&Operation) -> String,
    ) -> Self {
        self.left_out = LeftOut::Rule(Rule {
            by,
            words,
            said: Some(said),
        });
        self
    }

    /// Left out, `value`, which means what `words` say.
    pub(super) const fn stands(mut self, value: Value, words: &'static str) -> Self {
        self.left_out = LeftOut::Stands(value, words);
        self
    }

    /// Shown labelled `label`, explained by the help topic `help`, on `tab`.
    pub(super) const fn label(mut self, label: &'static str, help: &'static str, tab: Tab) -> Self {
        self.tab = Some(tab);
        self.also(label, help)
    }

    /// Shown labelled `label`, explained by `help`, besides how it is shown
    /// already.
    // Every entry is a constant: a fourth way stops the build, not a run.
    #[allow(clippy::panic)]
    pub(super) const fn also(mut self, label: &'static str, help: &'static str) -> Self {
        let s = Some(Shown { label, help });
        self.shown = match self.shown {
            [None, b, c] => [s, b, c],
            [a, None, c] => [a, s, c],
            [a, b, None] => [a, b, s],
            _ => panic!("an entry is shown at most three ways"),
        };
        self
    }

    /// On `tab`, shown as a part of another's row.
    pub(super) const fn on(mut self, tab: Tab) -> Self {
        self.tab = Some(tab);
        self
    }

    /// Whether every operation has it, whatever its strategy, rather than
    /// being a strategy's own: its place is in a section of an operation's
    /// (`passes.stepover`), or one of an operation's own (`name`).
    pub fn of_every_operation(&self) -> bool {
        shared::ALL.iter().any(|e| e.path == self.path)
    }

    /// Whether `op`, which has it, reads it ([`Operation::unread`]).
    pub fn reads(&self, op: &Operation) -> bool {
        self.read.is_none_or(|read| read(op))
    }

    /// The ways a panel shows it.
    pub fn shown(&self) -> impl Iterator<Item = Shown> + '_ {
        self.shown.iter().flatten().copied()
    }

    /// What it measures, for a number.
    pub fn quantity(&self) -> Option<Quantity> {
        match self.kind {
            Kind::Number(q, _) => Some(q),
            _ => None,
        }
    }

    /// The range a job holds it to, for a number held to one.
    pub fn range(&self) -> Option<Range> {
        match self.kind {
            Kind::Number(_, r) => r,
            _ => None,
        }
    }

    /// Check `value`, the setting at `field`, is in its range: a job refused
    /// where it is not, in its range's words. A number held to no range, or
    /// a setting that is no number, holds any.
    pub fn check(&self, field: impl Into<String>, value: f64) -> Result<(), JobError> {
        match self.range() {
            Some(r) => r.check(field, value),
            None => Ok(()),
        }
    }

    /// Its rule, where left out it is worked out.
    pub fn rule(&self) -> Option<Rule> {
        match self.left_out {
            LeftOut::Rule(r) => Some(r),
            _ => None,
        }
    }

    /// What a value left out comes to, in words, where that is not a plain
    /// value: its rule's, or what the value it reads as stands for. The help
    /// that explains it says these words.
    pub fn rule_words(&self) -> Option<&'static str> {
        match self.left_out {
            LeftOut::Rule(r) => Some(r.words),
            LeftOut::Stands(_, words) => Some(words),
            _ => None,
        }
    }

    /// What a value left out is, in words, the same for every operation: its
    /// rule's, or what none of it means. None where it is a plain value.
    pub fn words(&self) -> Option<&'static str> {
        match self.left_out {
            LeftOut::Rule(r) => Some(r.words),
            LeftOut::Off(words) | LeftOut::Stands(_, words) => Some(words),
            LeftOut::Given | LeftOut::Is(_) => None,
        }
    }

    /// What a value left out is, in words, as a panel says it for `op`: its
    /// rule, as it applies to `op`; or what none of it means. None where it
    /// is a plain value.
    pub fn left_out_words(&self, op: &Operation) -> Option<String> {
        match self.left_out {
            LeftOut::Rule(Rule {
                said: Some(said), ..
            }) => Some(said(op)),
            _ => self.words().map(str::to_string),
        }
    }
}

/// Every entry, those every operation has and each strategy's own.
pub fn all() -> impl Iterator<Item = &'static Entry> {
    shared::ALL.iter().chain(own::ALL).copied()
}

/// The entry for the setting at `path` of an operation of `strategy`, each
/// place in a list in the path left out.
pub fn of(path: &str, strategy: &str) -> Option<&'static Entry> {
    let general = super::quantity::general(path);
    all().find(|e| e.path == general && e.of.has(strategy))
}

/// The tab of an operation's panel the setting at `path`, or the group it is
/// in, is on, whatever its strategy: one place for each setting of every
/// strategy that has it. None for one on none.
pub fn tab_of(path: &str) -> Option<Tab> {
    let mut at = super::quantity::general(path);
    loop {
        if let Some(e) = all().find(|e| e.path == at) {
            return e.tab;
        }
        let (parent, _) = at.rsplit_once('.')?;
        at = parent.to_string();
    }
}

/// Declares entries, each `NAME = entry;`, and `ALL` of them, in order.
macro_rules! entries {
    ($($(#[$doc:meta])* $name:ident = $entry:expr;)*) => {
        $(
            $(#[$doc])*
            pub const $name: $crate::entries::Entry = $entry;
        )*
        /// Every entry here, in order.
        pub(super) const ALL: &[&$crate::entries::Entry] = &[$(&$name),*];
    };
}
use entries;
