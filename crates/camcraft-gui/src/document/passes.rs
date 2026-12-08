//! Each operation's passes as a run worked them out, kept by the key of what
//! they were worked out from ([`SetupKeys::passes`], decision 0086): the
//! operation, its tool, what shapes the setup's cuts, and the machine where
//! it can change them
//! ([`machine_shapes`](camcraft_core::run::machine_shapes)). A run of the
//! setup after something before an operation has changed, or after an edit
//! to it is undone, or with it moved, links them again over the material as
//! it then stands ([`Plan::Relink`]) rather than working them out afresh; so
//! does a run for another machine, of the passes no machine changes.
//!
//! Passes are found from the part alone for every strategy but one that
//! clears what the operations before it left
//! ([`Uses::rest`](camcraft_core::job::Uses::rest)), whose passes are kept by
//! those operations too: found again only where every one before it, and its
//! tool, is as it was, and the setup starts from the same material.

use std::sync::Arc;

use camcraft_core::run::{Planned, SetupResult};
use camcraft_session::stage::{Key, SetupKeys};

/// How many operations' passes a setup keeps beyond one for each of its
/// operations: enough for an edit or two undone, and never without bound.
const SPARE: usize = 8;

/// One operation's passes, and the key of what they were worked out from
/// ([`SetupKeys::passes`]).
#[derive(Debug, Clone)]
struct KeptPasses {
    /// What they were worked out from.
    from: Key,
    /// The passes.
    planned: Arc<Planned>,
}

/// A setup's operations' passes, kept from its runs.
#[derive(Debug, Clone, Default)]
pub struct PassCache {
    /// Oldest first.
    kept: Vec<KeptPasses>,
}

impl PassCache {
    /// Keep the passes of every operation of `result` that has them, run from
    /// what `keys` are the keys of, in place of any kept worked out from the
    /// same.
    pub fn keep(&mut self, keys: &SetupKeys, result: &SetupResult) {
        for (index, made) in result.operations.iter().enumerate() {
            let (Some(planned), Some(from)) = (&made.planned, keys.passes(index)) else {
                continue;
            };
            self.kept.retain(|k| k.from != from);
            self.kept.push(KeptPasses {
                from,
                planned: Arc::clone(planned),
            });
        }
        let most = keys.operations() + SPARE;
        if self.kept.len() > most {
            self.kept.drain(..self.kept.len() - most);
        }
    }

    /// The passes kept for operation `index` as `now`, the keys of the job as
    /// it is now, has it: worked out from the same.
    pub fn find(&self, now: &SetupKeys, index: usize) -> Option<Arc<Planned>> {
        let from = now.passes(index)?;
        self.kept
            .iter()
            .rev()
            .find(|k| k.from == from)
            .map(|k| Arc::clone(&k.planned))
    }
}
