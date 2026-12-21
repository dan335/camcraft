//! What a session keeps of the runs it has made, for a later run to keep,
//! link again or make afresh ([decision 0086], stage 2): the one place that
//! decides it, for the app and the command line alike.
//!
//! For each setup, by name, and each machine it was run for, a store keeps
//! the last run's operations as far as they stand, each as it was made with
//! the material after it, and the stage keys that run was made from
//! ([`SetupKeys`]); and every operation's passes before they were linked,
//! kept by the key of what they were worked out from
//! ([`SetupKeys::passes`]), a few more than the setup has operations, so an
//! edit undone, or an operation moved, finds them again.
//!
//! Asked for a run of the setup as it is now ([`SetupStore::plans`]), it
//! keeps every operation, from the first, that stands as one of its runs
//! made it: its own machine's first, then another machine's where that
//! machine cannot change it, which its keys say. After the first that does
//! not stand, it links again the passes kept for each operation as it is
//! now ([`Plan::Relink`]), and works out the rest ([`Plan::Generate`]).
//!
//! A run is kept as a whole, with the keys it was made from: what stands is
//! asked of those keys against the keys of the job as it is now
//! ([`SetupKeys::against`]), as the app asked it before the store, so that a
//! run for another machine starts from what the setups it starts from left
//! for that machine, and a setup renamed keeps nothing of its run. A front
//! end that trims a run, as the app does to what an edit leaves standing,
//! trims it here too ([`SetupStore::cut_back`]).
//!
//! [decision 0086]: ../../../docs/decisions/0086-a-run-is-kept-by-what-each-stage-is-made-from.md

use std::collections::BTreeMap;
use std::sync::Arc;

use camcraft_core::run::{Kept, Plan, Planned, SetupResult};

use camcraft_core::keep::Key;

use crate::stage::SetupKeys;

/// How many operations' passes a setup keeps for each machine beyond one
/// for each of its operations: enough for an edit or two undone, and never
/// without bound.
const SPARE: usize = 8;

/// The keys of what a setup is made from now, for the machine asked, by
/// name, or for none ([`crate::stage::keys`]): `None` while they cannot be
/// told, as while where its parts stand is being worked out.
pub type Now<'a> = dyn Fn(Option<&str>) -> Option<Arc<SetupKeys>> + 'a;

/// What a session keeps of its runs, for each setup by name
/// ([`SetupStore`]): the command line keeps one for each time it is run.
#[derive(Debug, Clone, Default)]
pub struct Store {
    setups: BTreeMap<String, SetupStore>,
}

impl Store {
    /// What it keeps of setup `name`'s runs, where it keeps any.
    pub fn setup(&self, name: &str) -> Option<&SetupStore> {
        self.setups.get(name)
    }

    /// What it keeps of setup `name`'s runs, to keep more: nothing yet where
    /// it has kept none.
    pub fn setup_mut(&mut self, name: &str) -> &mut SetupStore {
        self.setups.entry(name.to_string()).or_default()
    }
}

/// What a session keeps of one setup's runs, for each machine it was run for.
#[derive(Debug, Clone, Default)]
pub struct SetupStore {
    /// One for each machine, in the order each was first kept.
    machines: Vec<Held>,
}

/// What is kept of a setup's runs for one machine.
#[derive(Debug, Clone)]
struct Held {
    /// The machine, by name: none for none.
    machine: Option<String>,
    /// Its last run, as far as it stands.
    last: Option<Last>,
    /// Its operations' passes, oldest first.
    passes: Vec<KeptPasses>,
}

/// A setup's last run for a machine: what it was made from, and each of its
/// operations, by its place, as far as the run stands.
#[derive(Debug, Clone)]
struct Last {
    keys: Arc<SetupKeys>,
    /// Each operation as it was made, with the material after it: none for
    /// one that made no paths, which nothing keeps.
    made: Vec<Option<Kept>>,
}

/// One operation's passes, and the key of what they were worked out from.
#[derive(Debug, Clone)]
struct KeptPasses {
    from: Key,
    planned: Arc<Planned>,
}

impl Held {
    fn new(machine: Option<&str>) -> Self {
        Self {
            machine: machine.map(str::to_string),
            last: None,
            passes: Vec::new(),
        }
    }

    /// The passes kept for operation `index` as `now` has it: worked out
    /// from the same.
    fn passes_for(&self, now: &SetupKeys, index: usize) -> Option<Arc<Planned>> {
        let from = now.passes(index)?;
        self.passes
            .iter()
            .rev()
            .find(|k| k.from == from)
            .map(|k| Arc::clone(&k.planned))
    }
}

impl Last {
    /// Operation `i` as the run made it, where it made paths.
    fn made(&self, i: usize) -> Option<&Kept> {
        self.made.get(i).and_then(Option::as_ref)
    }

    /// Whether each of the setup's `count` operations stands as this run made
    /// it, for a run for machine `machine` now: what shapes every cut, it,
    /// its tool, and the machine and the grain where they reach it, as they
    /// are now; where the part and stock sit, the grid and the setups it
    /// starts from, as they are now for the machine this run was for
    /// ([`crate::stage::Against::standing`]). None while the keys now cannot
    /// be told.
    fn standing(&self, count: usize, machine: Option<&str>, now: &Now<'_>) -> Vec<bool> {
        match (now(machine), now(self.keys.machine())) {
            (Some(now), Some(then_now)) => {
                now.against(&self.keys).starting_as(&then_now).standing()
            }
            _ => vec![false; count],
        }
    }
}

impl SetupStore {
    /// One that keeps nothing yet.
    pub const fn new() -> Self {
        Self {
            machines: Vec::new(),
        }
    }

    fn held(&self, machine: Option<&str>) -> Option<&Held> {
        self.machines
            .iter()
            .find(|h| h.machine.as_deref() == machine)
    }

    fn held_mut(&mut self, machine: Option<&str>) -> &mut Held {
        let at = match self
            .machines
            .iter()
            .position(|h| h.machine.as_deref() == machine)
        {
            Some(at) => at,
            None => {
                self.machines.push(Held::new(machine));
                self.machines.len() - 1
            }
        };
        // Found or just pushed.
        #[allow(clippy::indexing_slicing)]
        &mut self.machines[at]
    }

    /// What is kept for machine `machine` first, then for every other: the
    /// order the runs a run keeps from are asked in.
    fn own_first(&self, machine: Option<&str>) -> Vec<&Held> {
        let (mut own, others): (Vec<&Held>, Vec<&Held>) = self
            .machines
            .iter()
            .partition(|h| h.machine.as_deref() == machine);
        own.extend(others);
        own
    }

    /// Keep `result`, a run of the setup made from what `keys` are the keys
    /// of, as its last run for the machine they are for, in place of the
    /// one before; and the passes of each of its operations that has them,
    /// in place of any kept worked out from the same. What a run has made so
    /// far is kept so too.
    ///
    /// A run cut tool by tool in an order other than listed
    /// ([`SetupResult::order`]) is not kept, and the last one kept goes: the
    /// order was found from every operation's passes, so a run after any
    /// change works them all out again (decision 0122).
    pub fn keep(&mut self, keys: &Arc<SetupKeys>, result: &SetupResult) {
        let held = self.held_mut(keys.machine());
        if !result.order.is_empty() {
            held.last = None;
            return;
        }
        for (index, made) in result.operations.iter().enumerate() {
            let (Some(planned), Some(from)) = (&made.planned, keys.passes(index)) else {
                continue;
            };
            held.passes.retain(|k| k.from != from);
            held.passes.push(KeptPasses {
                from,
                planned: Arc::clone(planned),
            });
        }
        let most = keys.operations() + SPARE;
        if held.passes.len() > most {
            held.passes.drain(..held.passes.len() - most);
        }
        held.last = Some(Last {
            keys: Arc::clone(keys),
            made: result
                .operations
                .iter()
                .enumerate()
                .map(|(i, op)| {
                    op.made.has_paths().then(|| Kept {
                        result: op.clone(),
                        after: result.keyframes.get(i + 1).cloned(),
                    })
                })
                .collect(),
        });
    }

    /// Keep only the first `kept` operations of the last run for machine
    /// `machine`, as a front end keeps only those of its run that still
    /// stand: none kept is the run forgotten. Its passes stay, to be linked
    /// again.
    pub fn cut_back(&mut self, machine: Option<&str>, kept: usize) {
        let Some(held) = self
            .machines
            .iter_mut()
            .find(|h| h.machine.as_deref() == machine)
        else {
            return;
        };
        if kept == 0 {
            held.last = None;
        } else if let Some(last) = held.last.as_mut() {
            last.made.truncate(kept);
        }
    }

    /// Whether each of the setup's `count` operations stands as its last run
    /// for machine `machine` made it, laid out as it was and from the same
    /// material, with `now` the keys of the setup as it is now: one for each
    /// operation it has now; none where it has no run for that machine.
    pub fn standing(&self, count: usize, machine: Option<&str>, now: &Now<'_>) -> Vec<bool> {
        self.held(machine)
            .and_then(|h| h.last.as_ref())
            .map_or_else(Vec::new, |last| last.standing(count, machine, now))
    }

    /// Each of the setup's `count` operations as its last run for machine
    /// `machine` made it, where a run of another operation alone can keep
    /// it: it made paths, and it stands ([`SetupStore::standing`]). Empty
    /// where it has no run for that machine.
    fn kept(&self, count: usize, machine: Option<&str>, now: &Now<'_>) -> Vec<Option<&Kept>> {
        let Some(last) = self.held(machine).and_then(|h| h.last.as_ref()) else {
            return Vec::new();
        };
        last.standing(count, machine, now)
            .iter()
            .enumerate()
            .map(|(i, &stands)| last.made(i).filter(|_| stands))
            .collect()
    }

    /// Whether a run of one of the setup's `count` operations alone, for
    /// machine `machine`, keeps each of the others ([`SetupStore::plans`]):
    /// asked of each without copying what would be kept, for what is asked
    /// every frame. Empty where it has no run for that machine.
    pub fn keeps(&self, count: usize, machine: Option<&str>, now: &Now<'_>) -> Vec<bool> {
        self.kept(count, machine, now)
            .iter()
            .map(Option::is_some)
            .collect()
    }

    /// The operations a whole run for machine `machine` keeps, from the
    /// first, each with the material after it: of each of its runs, its own
    /// machine's first and then those for its other machines, the operations
    /// that stand, from the first up to one that does not; of a run for
    /// another machine only those the machine cannot change, which its keys
    /// say. Each cuts what the ones before it left, and those are the same
    /// in every run that keeps them, so an operation may be kept from one run
    /// and the next from another.
    fn whole(&self, count: usize, machine: Option<&str>, now: &Now<'_>) -> Vec<&Kept> {
        let runs: Vec<(&Last, usize)> = self
            .own_first(machine)
            .into_iter()
            .filter_map(|h| {
                let last = h.last.as_ref()?;
                let standing = last.standing(count, machine, now);
                let stands = (0..count)
                    .take_while(|&i| standing.get(i) == Some(&true) && last.made(i).is_some())
                    .count();
                Some((last, stands))
            })
            .collect();
        (0..count)
            .map_while(|i| {
                runs.iter()
                    .filter(|&&(_, stands)| i < stands)
                    .find_map(|&(last, _)| last.made(i))
            })
            .collect()
    }

    /// What a run of the setup, of its `count` operations, for machine
    /// `machine` does with each, with `now` the keys of the setup as it is
    /// now: keeps every one, from the first, that stands as one of its runs
    /// made it, with the material it left ([`Plan::Keep`]); and makes every
    /// one after the first that does not again, since each cuts what the ones
    /// before it left: linking again the passes kept for one as it is now
    /// ([`Plan::Relink`]), from a run for this machine or for another where
    /// the machine cannot change them, which their key says, and working out
    /// the rest ([`Plan::Generate`]). Or, for operation `only`, makes it
    /// alone, keeps each other that stands in this machine's last run, cut
    /// again into what is before it, and leaves out the rest ([`Plan::Skip`]).
    pub fn plans(
        &self,
        count: usize,
        machine: Option<&str>,
        only: Option<usize>,
        now: &Now<'_>,
    ) -> Vec<Plan> {
        let kept = self.kept(count, machine, now);
        let whole = self.whole(count, machine, now);
        let keep = |k: &Kept, after: bool| {
            Plan::Keep(Box::new(Kept {
                result: k.result.clone(),
                after: k.after.clone().filter(|_| after),
            }))
        };
        let now_here = now(machine);
        let make = |i: usize| {
            let now = now_here.as_deref()?;
            let found = self
                .own_first(machine)
                .into_iter()
                .find_map(|h| h.passes_for(now, i))?;
            Some(Plan::Relink(found))
        };
        (0..count)
            .map(|i| match (only, kept.get(i).copied().flatten()) {
                (Some(k), _) if i == k => make(i).unwrap_or(Plan::Generate),
                // Kept where what is before it is not: cut again, into it.
                (Some(_), Some(op)) => keep(op, false),
                (Some(_), None) => Plan::Skip,
                (None, _) => match whole.get(i) {
                    Some(op) => keep(op, true),
                    None => make(i).unwrap_or(Plan::Generate),
                },
            })
            .collect()
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::float_cmp
)]
mod tests;
