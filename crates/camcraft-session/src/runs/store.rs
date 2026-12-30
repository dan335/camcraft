//! What a session keeps of the runs it has made, for a later run to keep,
//! link again or make afresh ([decision 0086], stage 2): the one place that
//! decides it, for the app and the command line alike.
//!
//! For each setup, by name, and each machine it was run for, a store keeps
//! the last run's operations as far as they stand, each as it was made with
//! the material after it, and the stage keys that run was made from
//! ([`SetupKeys`]). Every operation's passes before they were linked, and
//! the stages of its work before them, are in the session's keep
//! ([`Keep`], [decision 0127]), each under the key of what it was worked
//! out from ([`SetupKeys::stages`]), so an edit undone, or an operation
//! moved, finds them again.
//!
//! Each operation as linked and cut, with the material after it, is in the
//! keep too, under the key of everything it was made from, the material it
//! met among it ([`SetupKeys::linked`]). Asked for a run of the setup as it
//! is now ([`SetupStore::plans`]), it keeps every operation, from the first,
//! that the keep holds as linked: by the key as it is now for its machine,
//! which holds the machine only where it can change the operation, then by
//! the key with the setups it starts from as they are for each other
//! machine it keeps runs for. After the first it does not hold, it links
//! again the passes the keep holds for each operation as it is now
//! ([`Plan::Relink`]), and has the rest worked out, each stage of the work
//! asked of the keep by its key ([`Plan::Make`]).
//!
//! The last run for each machine is kept as a whole too, with the keys it
//! was made from, holding what it made in the keep: what of it stands is
//! asked of those keys against the keys of the job as it is now
//! ([`SetupKeys::against`]), as the app asks it every frame, and a run of
//! one operation alone keeps each other that stands in it (decision 0086):
//! put back where the material before it is what it was cut into, by its name
//! ([`SetupResult::named`], [decision 0131]), and cut again into it where it
//! is not. A front end that trims a run, as the app does to what an edit
//! leaves standing, trims it here too ([`SetupStore::cut_back`]).
//!
//! [decision 0086]: ../../../../docs/decisions/0086-a-run-is-kept-by-what-each-stage-is-made-from.md
//! [decision 0127]: ../../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md
//! [decision 0131]: ../../../../docs/decisions/0131-a-cut-kept-by-where-the-tool-goes.md

use std::collections::BTreeMap;
use std::sync::Arc;

use camcraft_engine::run::{Kept, Made, Plan, Planned, SetupResult, Stages};
use camcraft_toolpath::keep::Keep;

use crate::runs::stage::SetupKeys;

/// The keys of what a setup is made from now, for the machine asked, by
/// name, or for none ([`crate::runs::stage::keys`]): `None` while they cannot be
/// told, as while where its parts stand is being worked out.
pub type Now<'a> = dyn Fn(Option<&str>) -> Option<Arc<SetupKeys>> + 'a;

/// What a session keeps of its runs, for each setup by name
/// ([`SetupStore`]): the command line keeps one for each time it is run.
#[derive(Debug, Clone, Default)]
pub struct Store {
    setups: BTreeMap<String, SetupStore>,
    /// What every setup's work is kept in.
    keep: Arc<Keep>,
}

impl Store {
    /// What it keeps of setup `name`'s runs, where it keeps any.
    pub fn setup(&self, name: &str) -> Option<&SetupStore> {
        self.setups.get(name)
    }

    /// What it keeps of setup `name`'s runs, to keep more: nothing yet where
    /// it has kept none.
    pub fn setup_mut(&mut self, name: &str) -> &mut SetupStore {
        let keep = &self.keep;
        self.setups
            .entry(name.to_string())
            .or_insert_with(|| SetupStore::new(Arc::clone(keep)))
    }

    /// The keep every setup's work is kept in.
    pub fn keep(&self) -> &Arc<Keep> {
        &self.keep
    }
}

/// What a session keeps of one setup's runs, for each machine it was run for.
///
/// It is made with the keep it keeps in ([`SetupStore::new`]) and keeps in
/// no other, so a store cannot keep in one of its own while the session's
/// goes unasked.
#[derive(Debug, Clone)]
pub struct SetupStore {
    /// One for each machine, in the order each was first kept.
    machines: Vec<Held>,
    /// What the stages of its operations' work are kept in: the session's,
    /// with every other setup's.
    keep: Arc<Keep>,
}

/// What is kept of a setup's runs for one machine.
#[derive(Debug, Clone)]
struct Held {
    /// The machine, by name: none for none.
    machine: Option<String>,
    /// Its last run, as far as it stands.
    last: Option<Last>,
}

/// A setup's last run for a machine: what it was made from, and each of its
/// operations, by its place, as far as the run stands.
#[derive(Debug, Clone)]
struct Last {
    keys: Arc<SetupKeys>,
    /// Each operation as it was made, with the material after it: none for
    /// one that made no paths, which nothing keeps. Shared with the keep,
    /// which lets none of them go while it is held here.
    made: Vec<Option<Arc<Kept>>>,
}

impl Held {
    fn new(machine: Option<&str>) -> Self {
        Self {
            machine: machine.map(str::to_string),
            last: None,
        }
    }
}

/// `keys`, for machine `to` where they are for machine `from`: it was renamed.
pub fn renamed_keys(keys: &Arc<SetupKeys>, from: &str, to: &str) -> Arc<SetupKeys> {
    if keys.machine() == Some(from) {
        Arc::new(keys.called(to))
    } else {
        Arc::clone(keys)
    }
}

impl Last {
    /// Operation `i` as the run made it, where it made paths.
    fn made(&self, i: usize) -> Option<&Kept> {
        self.made.get(i).and_then(Option::as_deref)
    }

    /// Whether each of the setup's `count` operations stands as this run made
    /// it, for a run for machine `machine` now: what shapes every cut, it,
    /// its tool, and the machine and the grain where they reach it, as they
    /// are now; where the part and stock sit, the grid and the setups it
    /// starts from, as they are now for the machine this run was for
    /// ([`crate::runs::stage::Against::standing`]). None while the keys now cannot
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
    /// One that keeps nothing yet, the stages of its operations' work kept
    /// in `keep`, the session's, with every other setup's.
    pub fn new(keep: Arc<Keep>) -> Self {
        Self {
            machines: Vec::new(),
            keep,
        }
    }

    /// What the stages of its operations' work are kept in.
    pub fn kept_in(&self) -> &Arc<Keep> {
        &self.keep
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
    /// one before; and in the keep, where it does not hold them already,
    /// the passes of each of its operations that has them, under the key of
    /// what they were worked out from, and each operation as linked and cut,
    /// with the material after it, under its `linked` key
    /// ([`SetupKeys::linked`]) where it met the material that key says. What
    /// a run has made so far is kept so too.
    ///
    /// A run cut tool by tool in an order other than listed
    /// ([`SetupResult::order`]) is not kept, and the last one kept goes: the
    /// order was found from every operation's passes, so a run after any
    /// change works them all out again (decision 0122).
    pub fn keep(&mut self, keys: &Arc<SetupKeys>, result: &SetupResult) {
        let keep = Arc::clone(self.kept_in());
        let held = self.held_mut(keys.machine());
        if !result.order.is_empty() {
            held.last = None;
            return;
        }
        // Whether an operation the job has on was left out of the run so
        // far: one that clears what is left then cleared material without
        // it, which is not what its key says.
        let mut left_out = false;
        for (index, made) in result.operations.iter().enumerate() {
            left_out |= matches!(made.made, Made::Skipped);
            let rest = made.resolved.as_ref().is_some_and(|r| r.uses.rest);
            let (Some(planned), Some(stages)) = (&made.planned, keys.stages(index)) else {
                continue;
            };
            if !(rest && left_out) {
                keep.put("passes", stages.passes, planned);
            }
        }
        let made: Vec<Option<Arc<Kept>>> = result
            .operations
            .iter()
            .enumerate()
            .map(|(i, op)| {
                op.made.has_paths().then(|| {
                    Arc::new(Kept {
                        result: op.clone(),
                        between: result.between(i),
                    })
                })
            })
            .collect();
        // Each operation as linked, under its key, while the material it met
        // is the material the key says: the operations a run keeps come
        // first, and those it makes after them, each over what the ones
        // before it left. One left out of the run, or one kept after one
        // made, as a run of one operation alone keeps another over what has
        // changed before it, ends that: from there on the material is not
        // what the keys say.
        let mut fresh = false;
        for (i, (op, kept)) in result.operations.iter().zip(&made).enumerate() {
            match op.made {
                Made::Skipped => break,
                Made::Kept if fresh => break,
                Made::Generated | Made::Replanned | Made::Relinked => fresh = true,
                Made::Kept | Made::Disabled => {}
            }
            if let (Some(kept), Some(key)) = (kept, keys.linked(i)) {
                keep.put("linked", key, kept);
            }
        }
        held.last = Some(Last {
            keys: Arc::clone(keys),
            made,
        });
    }

    /// What is kept for machine `from` kept as machine `to`'s: it was renamed.
    pub fn rename_machine(&mut self, from: &str, to: &str) {
        for held in &mut self.machines {
            if held.machine.as_deref() == Some(from) {
                held.machine = Some(to.to_string());
                if let Some(last) = &mut held.last {
                    last.keys = renamed_keys(&last.keys, from, to);
                }
            }
        }
    }

    /// Keep only the first `kept` operations of the last run for machine
    /// `machine`, as a front end keeps only those of its run that still
    /// stand: none kept is the run forgotten. What its operations were made
    /// as stays in the keep, under the keys of what each was made from, for
    /// a run after the edit is undone to keep or link again, but is no
    /// longer held here, so the keep may let it go.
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
    /// first, each with the material after it: each as linked, asked of the
    /// keep by its `linked` key ([`SetupKeys::linked`]), from the first up
    /// to one it does not hold. The key holds the machine only where it can
    /// change the operation, so one a run for another machine linked is
    /// found where the machine cannot change it. Each is asked by the key
    /// of the setup as it is now for this machine, then, for each other
    /// machine runs were kept for, with the setups it starts from as they
    /// are now for that one ([`SetupKeys::linked_starting_as`]): a run for
    /// another machine starts from what those left for it (decision 0086).
    /// Each cuts what the ones before it left, and those are the same in
    /// every run that keeps them, so an operation may be kept from one run
    /// and the next from another.
    fn whole(&self, count: usize, machine: Option<&str>, now: &Now<'_>) -> Vec<Arc<Kept>> {
        let Some(here) = now(machine) else {
            return Vec::new();
        };
        let others: Vec<Arc<SetupKeys>> = self
            .own_first(machine)
            .into_iter()
            .filter(|h| h.machine.as_deref() != machine)
            .filter_map(|h| now(h.machine.as_deref()))
            .collect();
        let keep = self.kept_in();
        let found =
            |key: Option<camcraft_toolpath::keep::Key>| key.and_then(|k| keep.get::<Kept>(&k));
        (0..count)
            .map_while(|i| {
                found(here.linked(i)).or_else(|| {
                    others
                        .iter()
                        .find_map(|then| found(here.linked_starting_as(i, then)))
                })
            })
            .collect()
    }

    /// What a run of the setup, of its `count` operations, for machine
    /// `machine` does with each, with `now` the keys of the setup as it is
    /// now: keeps every one, from the first, that the keep holds as linked
    /// by a run before, with the material it left ([`Plan::Keep`]); and makes every
    /// one after the first that does not again, since each cuts what the ones
    /// before it left: linking again the passes the keep holds for one as it
    /// is now ([`Plan::Relink`]), from a run for this machine or for another
    /// where the machine cannot change them, which their key says, and
    /// having the rest worked out, each stage of the work asked of the keep
    /// by its key ([`Plan::Make`]). Or, for operation `only`, makes it
    /// alone, keeps each other that stands in this machine's last run, cut
    /// again into what is before it where that is not the stock it cut, and
    /// leaves out the rest ([`Plan::Skip`]).
    pub fn plans(
        &self,
        count: usize,
        machine: Option<&str>,
        only: Option<usize>,
        now: &Now<'_>,
    ) -> Vec<Plan> {
        let kept = self.kept(count, machine, now);
        let whole = self.whole(count, machine, now);
        let keep = |k: &Kept| Plan::Keep(Box::new(k.clone()));
        let now_here = now(machine);
        let held_in = self.kept_in();
        // Operation `i` made: its passes linked again where the keep holds
        // them, else worked out, each stage asked of the keep. `whole`
        // says whether every operation before it is in the run: one that
        // clears what is left, cut from material without them, is kept
        // under no key.
        let make = |i: usize, whole: bool| {
            let Some(now) = now_here.as_deref() else {
                return Plan::Generate;
            };
            let Some(stages) = now.stages(i) else {
                return Plan::Generate;
            };
            let asked = Stages {
                keep: Arc::clone(held_in),
                world: now.world(),
                target: stages.target,
                paths: stages.paths,
                passes: stages.passes,
            };
            if let Some(found) = held_in.get::<Planned>(&stages.passes) {
                return Plan::Relink(found, Some(asked));
            }
            if !whole && now.clears_rest(i) {
                return Plan::Generate;
            }
            Plan::Make(asked)
        };
        let kept_before = |k: usize| (0..k).all(|j| kept.get(j).copied().flatten().is_some());
        (0..count)
            .map(|i| match (only, kept.get(i).copied().flatten()) {
                (Some(k), _) if i == k => make(i, kept_before(k)),
                // Kept where what is before it may not be: put back where
                // the stock it meets is the one it cut, by its name, and
                // cut again into it where it is not (decision 0131).
                (Some(_), Some(op)) => keep(op),
                (Some(_), None) => Plan::Skip,
                (None, _) => match whole.get(i) {
                    Some(op) => keep(op),
                    None => make(i, true),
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
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests_kept;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests_parts;
