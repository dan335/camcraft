//! Everything costly, kept by a key of what it is made from ([decision 0127]).
//!
//! A [`Key`] is a SHA-256 over what one piece of work is worked out from,
//! written part by part with a [`Writer`]. A [`Keep`] holds what was made
//! for each key: asked again with the same key, it hands the same thing back
//! and nothing is worked out. A key holds everything that can change its
//! answer, so the keep never changes an answer, only whether it is worked
//! out: what a run makes is the same bits with the keep full, empty, or
//! asked from any number of threads (decision 0043).
//!
//! One keep lives as long as a session, the app's or one command's. Nothing
//! is written to a file: a key made by an earlier build could be taken for
//! one made now, and a stale answer would be a wrong program.
//!
//! [decision 0127]: ../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md

use std::any::Any;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use sha2::{Digest, Sha256};

/// A SHA-256 over what one piece of work is worked out from.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key([u8; 32]);

impl fmt::Debug for Key {
    /// Its first eight bytes, in hex: enough to tell keys apart in a test's
    /// message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.0.iter().take(8) {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

/// A key being written: its `what`, then each part in turn, each told from
/// the next by its length.
pub struct Writer(Sha256);

impl Writer {
    /// A key of `what`: two keys of different things are never the same,
    /// whatever they are written from.
    pub fn new(what: &str) -> Self {
        let mut w = Self(Sha256::new());
        w.bytes(what.as_bytes());
        w
    }

    /// `bytes`, after their length.
    pub fn bytes(&mut self, bytes: &[u8]) -> &mut Self {
        self.0.update((bytes.len() as u64).to_le_bytes());
        self.0.update(bytes);
        self
    }

    /// Another key, as one part.
    pub fn key(&mut self, key: &Key) -> &mut Self {
        self.bytes(&key.0)
    }

    /// Whether what follows is there: written for each part that may be
    /// left out, so a key with it is never a key without it.
    pub fn flag(&mut self, on: bool) -> &mut Self {
        self.bytes(&[u8::from(on)])
    }

    /// A count, of the parts that follow or of anything else.
    pub fn count(&mut self, n: usize) -> &mut Self {
        self.bytes(&(n as u64).to_le_bytes())
    }

    /// A number, by its bits: two that differ in the last bit are two keys.
    pub fn number(&mut self, x: f64) -> &mut Self {
        self.bytes(&x.to_bits().to_le_bytes())
    }

    /// `it`, written out canonically as the fingerprint writes a job: as
    /// TOML. Anything TOML cannot hold is written as Rust shows it, marked
    /// so, rather than left out.
    pub fn text<T: Serialize + fmt::Debug>(&mut self, it: &T) -> &mut Self {
        #[derive(Serialize)]
        struct Wrapped<'a, T> {
            it: &'a T,
        }
        match toml::to_string(&Wrapped { it }) {
            Ok(text) => self.bytes(text.as_bytes()),
            Err(_) => self.bytes(b"debug").bytes(format!("{it:?}").as_bytes()),
        }
    }

    /// `it`, written as Rust shows it: for what is not written as TOML. A
    /// number is shown to the digits that tell it from every other.
    pub fn shown<T: fmt::Debug>(&mut self, it: &T) -> &mut Self {
        self.bytes(b"debug").bytes(format!("{it:?}").as_bytes())
    }

    /// The key of everything written.
    pub fn done(&self) -> Key {
        Key(self.0.clone().finalize().into())
    }
}

/// What a [`Keep`] can hold: shared between threads, owning all it reads,
/// and saying about how large it is.
pub trait Kept: Send + Sync + 'static {
    /// About how many bytes it holds, itself and all it owns: what the
    /// keep's bound is counted in. An estimate; what it shares with things
    /// outside the keep may be counted or not.
    fn bytes(&self) -> usize;
}

/// Something there may be none of: that there is none is an answer too.
impl<T: Kept> Kept for Option<T> {
    fn bytes(&self) -> usize {
        let own = |it: &T| it.bytes().saturating_sub(size_of::<T>());
        size_of::<Self>() + self.as_ref().map_or(0, own)
    }
}

/// How often a keep was asked for one kind of thing, and what it did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Worked out: asked for and not there.
    pub made: u64,
    /// Handed back as kept: asked for and there, or made by another thread
    /// while this one waited.
    pub kept: u64,
    /// Dropped to keep within the bound.
    pub dropped: u64,
}

/// How much a keep holds unless told otherwise ([`Keep::holding`]): 1 GiB,
/// by what each thing kept says of itself.
pub const BOUND: usize = 1 << 30;

/// What was made, by the key of what it was made from (see the module).
pub struct Keep {
    inner: Mutex<Inner>,
    /// Told whenever a key being made is made, or given up.
    changed: Condvar,
    bound: usize,
}

struct Inner {
    slots: HashMap<Key, Slot>,
    /// The bytes of everything made that is held.
    held: usize,
    /// Counts each asking, so the least recently asked is known.
    clock: u64,
    /// The next claim's number.
    claims: u64,
    counts: BTreeMap<&'static str, Counts>,
}

enum Slot {
    /// Being worked out, by the claim of this number.
    Making(u64),
    Made(Entry),
}

struct Entry {
    it: Arc<dyn Any + Send + Sync>,
    bytes: usize,
    /// When it was last asked for, by the keep's clock.
    asked: u64,
    what: &'static str,
}

impl fmt::Debug for Keep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let inner = self.lock();
        f.debug_struct("Keep")
            .field("held", &inner.held)
            .field("bound", &self.bound)
            .field("counts", &inner.counts)
            .finish()
    }
}

impl Default for Keep {
    fn default() -> Self {
        Self::holding(BOUND)
    }
}

/// A key being made by this thread: given up when dropped unmade, so a make
/// that fails, is stopped or panics leaves nothing behind, and whoever
/// waits for it is told.
struct Claim<'k> {
    keep: &'k Keep,
    key: Key,
    number: u64,
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        let mut inner = self.keep.lock();
        if matches!(inner.slots.get(&self.key), Some(Slot::Making(n)) if *n == self.number) {
            inner.slots.remove(&self.key);
        }
        drop(inner);
        self.keep.changed.notify_all();
    }
}

impl Keep {
    /// A keep that holds up to `bound` bytes, by what each thing kept says
    /// of itself ([`Kept::bytes`]). Over it, the least recently asked for is
    /// dropped first; what something outside the keep still holds is never
    /// dropped, as dropping it would free nothing.
    pub fn holding(bound: usize) -> Self {
        Self {
            inner: Mutex::new(Inner {
                slots: HashMap::new(),
                held: 0,
                clock: 0,
                claims: 0,
                counts: BTreeMap::new(),
            }),
            changed: Condvar::new(),
            bound,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // Nothing is left half changed under the lock: a panic elsewhere
        // while it was held leaves it whole.
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What was made for `key`, or else what `make` makes, kept for the next
    /// to ask. `what` names the kind of thing, for [`Keep::counts`].
    ///
    /// `make` must be a function of what `key` was written from and nothing
    /// else. Where it fails, nothing is kept, and the next to ask makes it.
    ///
    /// Asked for at once from two threads, it is made once and the second
    /// waits, where the second can wait: a thread that is not one of a
    /// Rayon pool's. One of a pool's threads makes it too, beside the
    /// first, and the first made is kept and handed to both: a pool's
    /// thread that waited could hold, lower on its stack, a piece of the
    /// very work it waited for, taken while that piece waited for another,
    /// and both would wait for ever. Both make the same bits, so which is
    /// kept changes nothing.
    pub fn get_or_make<T: Kept, E>(
        &self,
        what: &'static str,
        key: Key,
        make: impl FnOnce() -> Result<T, E>,
    ) -> Result<Arc<T>, E> {
        let claim = {
            let mut inner = self.lock();
            loop {
                match inner.slots.get(&key) {
                    Some(Slot::Made(_)) => {
                        if let Some(found) = inner.found::<T>(&key) {
                            inner.count(what).kept += 1;
                            return Ok(found);
                        }
                        // Not what was asked for: a key written two ways,
                        // which the next make puts right.
                        inner.forget(&key);
                    }
                    Some(Slot::Making(_)) if may_wait() => {
                        inner = self
                            .changed
                            .wait(inner)
                            .unwrap_or_else(PoisonError::into_inner);
                    }
                    // Made beside the one making it: the claim stays its.
                    Some(Slot::Making(_)) => break None,
                    None => {
                        inner.claims += 1;
                        let number = inner.claims;
                        inner.slots.insert(key, Slot::Making(number));
                        break Some(Claim {
                            keep: self,
                            key,
                            number,
                        });
                    }
                }
            }
        };
        let made = Arc::new(make()?);
        let mut inner = self.lock();
        // Made meanwhile by another, beside this one: that one is kept, and
        // this, the same bits, is let go.
        if let Some(found) = inner.found::<T>(&key) {
            inner.count(what).kept += 1;
            return Ok(found);
        }
        let bytes = made.bytes();
        inner.clock += 1;
        let asked = inner.clock;
        inner.forget(&key);
        inner.slots.insert(
            key,
            Slot::Made(Entry {
                it: Arc::clone(&made) as Arc<dyn Any + Send + Sync>,
                bytes,
                asked,
                what,
            }),
        );
        inner.held += bytes;
        inner.count(what).made += 1;
        inner.fit(self.bound);
        drop(inner);
        // Made: the claim has nothing to give up, and tells who waits.
        drop(claim);
        self.changed.notify_all();
        Ok(made)
    }

    /// Holds `it` under `key`, as a thing named `what`, where nothing is
    /// held or being made there: what was made elsewhere from what the key
    /// says, for a later asking to be handed. Counted as neither made nor
    /// handed back.
    pub fn put<T: Kept>(&self, what: &'static str, key: Key, it: &Arc<T>) {
        let mut inner = self.lock();
        if inner.slots.contains_key(&key) {
            return;
        }
        let bytes = it.bytes();
        inner.clock += 1;
        let asked = inner.clock;
        inner.slots.insert(
            key,
            Slot::Made(Entry {
                it: Arc::clone(it) as Arc<dyn Any + Send + Sync>,
                bytes,
                asked,
                what,
            }),
        );
        inner.held += bytes;
        inner.fit(self.bound);
    }

    /// What was made for `key`, where it is held: asked without making it.
    pub fn get<T: Kept>(&self, key: &Key) -> Option<Arc<T>> {
        self.lock().found::<T>(key)
    }

    /// Whether what was made for `key` is held: asked without counting as
    /// asked for, so asking changes nothing of what is dropped first.
    pub fn holds(&self, key: &Key) -> bool {
        matches!(self.lock().slots.get(key), Some(Slot::Made(_)))
    }

    /// How often things named `what` were asked for, and what was done.
    pub fn counts(&self, what: &str) -> Counts {
        self.lock().counts.get(what).copied().unwrap_or_default()
    }

    /// Every kind of thing asked for, by name, with its counts.
    pub fn all_counts(&self) -> Vec<(&'static str, Counts)> {
        self.lock().counts.iter().map(|(k, c)| (*k, *c)).collect()
    }

    /// About how many bytes it holds now.
    pub fn held(&self) -> usize {
        self.lock().held
    }

    /// How many bytes it may hold.
    pub fn bound(&self) -> usize {
        self.bound
    }
}

/// Whether this thread may wait for a key another thread is making: not
/// where it is one of a Rayon pool's (see [`Keep::get_or_make`]).
fn may_wait() -> bool {
    rayon::current_thread_index().is_none()
}

impl Inner {
    fn count(&mut self, what: &'static str) -> &mut Counts {
        self.counts.entry(what).or_default()
    }

    /// What is made for `key`, as a `T`, counted as asked for now.
    fn found<T: Kept>(&mut self, key: &Key) -> Option<Arc<T>> {
        self.clock += 1;
        let now = self.clock;
        let Some(Slot::Made(entry)) = self.slots.get_mut(key) else {
            return None;
        };
        let it = Arc::clone(&entry.it).downcast::<T>().ok()?;
        entry.asked = now;
        Some(it)
    }

    /// Lets go of what is made for `key`, if anything.
    fn forget(&mut self, key: &Key) {
        if let Some(Slot::Made(entry)) = self.slots.get(key) {
            self.held = self.held.saturating_sub(entry.bytes);
            self.slots.remove(key);
        }
    }

    /// Drops the least recently asked for, of what only the keep holds,
    /// until it holds no more than `bound`.
    fn fit(&mut self, bound: usize) {
        while self.held > bound {
            let oldest = self
                .slots
                .iter()
                .filter_map(|(key, slot)| match slot {
                    Slot::Made(e) if Arc::strong_count(&e.it) == 1 => Some((e.asked, *key)),
                    _ => None,
                })
                .min();
            let Some((_, key)) = oldest else {
                // All of it is in use: nothing to free.
                return;
            };
            if let Some(Slot::Made(entry)) = self.slots.remove(&key) {
                self.held = self.held.saturating_sub(entry.bytes);
                self.count(entry.what).dropped += 1;
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
