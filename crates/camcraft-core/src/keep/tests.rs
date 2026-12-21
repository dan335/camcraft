use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use rayon::prelude::*;
use sha2::{Digest, Sha256};

use super::*;
use crate::threads::Threads;

/// A thing to keep: a number, said to be `bytes` large.
#[derive(Debug, PartialEq)]
struct Thing {
    n: u64,
    bytes: usize,
}

impl Kept for Thing {
    fn bytes(&self) -> usize {
        self.bytes
    }
}

fn thing(n: u64) -> Result<Thing, String> {
    Ok(Thing { n, bytes: 100 })
}

fn key(n: u64) -> Key {
    Writer::new("test").bytes(&n.to_le_bytes()).done()
}

/// A key is the SHA-256 of its `what` and each part, each after its length
/// as eight bytes, low byte first: written here by hand, as the session's
/// keys were written before the writer moved to this crate, so no key the
/// session writes moved with it.
#[test]
fn a_key_is_written_as_it_always_was() {
    let other = key(7);
    let mut by_hand = Sha256::new();
    let mut part = |bytes: &[u8]| {
        by_hand.update((bytes.len() as u64).to_le_bytes());
        by_hand.update(bytes);
    };
    part(b"camcraft stage 2 op");
    part(b"some bytes");
    part(&[1]);
    part(&3u64.to_le_bytes());
    part(b"it = 2.5\n");
    part(&other.0);
    let by_hand: [u8; 32] = by_hand.finalize().into();

    let written = Writer::new("camcraft stage 2 op")
        .bytes(b"some bytes")
        .flag(true)
        .count(3)
        .text(&2.5)
        .key(&other)
        .done();
    assert_eq!(written.0, by_hand);
}

#[test]
fn asked_again_it_is_handed_back_and_not_made() {
    let keep = Keep::default();
    let makes = AtomicUsize::new(0);
    let make = || {
        makes.fetch_add(1, Ordering::SeqCst);
        thing(5)
    };
    let first = keep.get_or_make("thing", key(1), make).unwrap();
    let again = keep.get_or_make("thing", key(1), make).unwrap();
    assert!(Arc::ptr_eq(&first, &again), "the very same thing");
    assert_eq!(makes.load(Ordering::SeqCst), 1);
    assert_eq!(
        keep.counts("thing"),
        Counts {
            made: 1,
            kept: 1,
            dropped: 0
        }
    );
    // Another key is another thing.
    let other = keep.get_or_make("thing", key(2), || thing(6)).unwrap();
    assert_eq!(other.n, 6);
    assert_eq!(keep.counts("thing").made, 2);
    assert!(keep.holds(&key(1)) && keep.holds(&key(2)) && !keep.holds(&key(3)));
    assert_eq!(keep.held(), 200);
}

/// Two threads asking one key make it once: the second waits for the first.
#[test]
fn two_threads_asking_one_key_make_it_once() {
    let keep = Keep::default();
    let makes = AtomicUsize::new(0);
    let (in_make, begun) = channel::<()>();
    let (release, released) = channel::<()>();
    let (keep, makes) = (&keep, &makes);
    std::thread::scope(|s| {
        let first = s.spawn(move || {
            keep.get_or_make("thing", key(1), || {
                makes.fetch_add(1, Ordering::SeqCst);
                in_make.send(()).unwrap();
                released.recv().unwrap();
                thing(9)
            })
            .unwrap()
        });
        // The first is making it: the second asks, and waits.
        begun.recv().unwrap();
        let second = s.spawn(|| {
            keep.get_or_make("thing", key(1), || {
                makes.fetch_add(1, Ordering::SeqCst);
                thing(9)
            })
            .unwrap()
        });
        std::thread::sleep(Duration::from_millis(100));
        assert!(!second.is_finished(), "the second did not wait");
        release.send(()).unwrap();
        let (a, b) = (first.join().unwrap(), second.join().unwrap());
        assert!(Arc::ptr_eq(&a, &b));
    });
    assert_eq!(makes.load(Ordering::SeqCst), 1, "made twice");
    assert_eq!(
        keep.counts("thing"),
        Counts {
            made: 1,
            kept: 1,
            dropped: 0
        }
    );
}

/// A make that fails, as a run stopped does, leaves nothing: the next to
/// ask makes it, and one that waited for it makes it itself.
#[test]
fn a_make_that_fails_leaves_nothing() {
    let keep = Keep::default();
    let failed: Result<Arc<Thing>, String> =
        keep.get_or_make("thing", key(1), || Err("stopped".to_string()));
    assert_eq!(failed.unwrap_err(), "stopped");
    assert!(!keep.holds(&key(1)));
    assert_eq!(keep.held(), 0);
    assert_eq!(keep.counts("thing"), Counts::default());
    assert_eq!(keep.get_or_make("thing", key(1), || thing(3)).unwrap().n, 3);

    // One that waits for a make that fails makes it itself.
    let (in_make, begun) = channel::<()>();
    let (release, released) = channel::<()>();
    let keep = &keep;
    std::thread::scope(|s| {
        let first = s.spawn(move || {
            keep.get_or_make::<Thing, String>("thing", key(2), || {
                in_make.send(()).unwrap();
                released.recv().unwrap();
                Err("stopped".to_string())
            })
        });
        begun.recv().unwrap();
        let second = s.spawn(|| keep.get_or_make("thing", key(2), || thing(4)).unwrap());
        std::thread::sleep(Duration::from_millis(50));
        release.send(()).unwrap();
        assert!(first.join().unwrap().is_err());
        assert_eq!(second.join().unwrap().n, 4);
    });
}

/// A make that panics leaves nothing either, and the keep can still be
/// asked.
#[test]
fn a_make_that_panics_leaves_nothing() {
    let keep = Keep::default();
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = keep.get_or_make::<Thing, String>("thing", key(1), || panic!("in the make"));
    }));
    assert!(caught.is_err());
    assert!(!keep.holds(&key(1)));
    assert_eq!(keep.get_or_make("thing", key(1), || thing(8)).unwrap().n, 8);
}

/// Asked from a pool's own threads, with a make that spreads its work over
/// that pool, nothing waits for ever, every asker is handed the same
/// thing, and it is the bits one thread makes.
#[test]
fn a_pool_asking_one_key_ends_and_agrees() {
    let make = || -> Result<Thing, String> {
        // Work spread over the pool, whose pieces wait for pieces of their
        // own: what a thread that waits here takes other work under.
        let n: u64 = (0..64u64)
            .into_par_iter()
            .map(|i| {
                (0..2000u64)
                    .into_par_iter()
                    .map(|j| (i * j) % 7)
                    .sum::<u64>()
            })
            .sum();
        Ok(Thing { n, bytes: 8 })
    };
    let alone = Threads::new(1).unwrap().install(make).unwrap();
    for _ in 0..20 {
        let keep = Keep::default();
        let pool = Threads::new(8).unwrap();
        let got: Vec<Arc<Thing>> = pool.install(|| {
            (0..32)
                .into_par_iter()
                .map(|_| keep.get_or_make("thing", key(1), make).unwrap())
                .collect()
        });
        let first = &got[0];
        assert_eq!(**first, alone);
        assert!(got.iter().all(|g| Arc::ptr_eq(g, first)), "two were kept");
        let counts = keep.counts("thing");
        assert_eq!(counts.made, 1, "one is kept, however many made it");
        assert_eq!(counts.kept, 31);
    }
}

/// Over its bound, the least recently asked for is dropped first, and
/// nothing still held outside the keep is dropped.
#[test]
fn over_its_bound_the_least_recently_asked_goes_first() {
    let keep = Keep::holding(300);
    keep.get_or_make("thing", key(1), || thing(1)).unwrap();
    keep.get_or_make("thing", key(2), || thing(2)).unwrap();
    // The third is held on to: in use for the rest of the test.
    let third = keep.get_or_make("thing", key(3), || thing(3)).unwrap();
    // The first is asked again: the second is now the least recently asked.
    keep.get_or_make("thing", key(1), || thing(1)).unwrap();
    keep.get_or_make("thing", key(4), || thing(4)).unwrap();
    assert!(keep.holds(&key(1)) && !keep.holds(&key(2)));
    assert!(keep.holds(&key(3)) && keep.holds(&key(4)));
    assert_eq!(keep.held(), 300);
    assert_eq!(keep.counts("thing").dropped, 1);

    // The third is now the least recently asked, and in use: the first
    // goes, not it.
    keep.get_or_make("thing", key(5), || thing(5)).unwrap();
    assert!(keep.holds(&key(3)), "dropped while in use");
    assert!(!keep.holds(&key(1)));
    assert!(keep.holds(&key(4)) && keep.holds(&key(5)));
    assert_eq!(third.n, 3);

    // One larger than the bound is handed back, and held only while in use.
    let big = keep
        .get_or_make("thing", key(9), || {
            Ok::<_, String>(Thing { n: 9, bytes: 1000 })
        })
        .unwrap();
    assert_eq!(big.n, 9);
    assert!(keep.held() >= 1000, "in use, it stays");
    drop(big);
    drop(third);
    keep.get_or_make("thing", key(10), || thing(10)).unwrap();
    assert!(!keep.holds(&key(9)));
    assert!(keep.held() <= 300);
}

/// A key written two ways never hands back the wrong kind of thing.
#[test]
fn a_key_of_another_kind_is_made_again() {
    struct Other(u8);
    impl Kept for Other {
        fn bytes(&self) -> usize {
            1
        }
    }
    let keep = Keep::default();
    keep.get_or_make("thing", key(1), || thing(1)).unwrap();
    let other = keep
        .get_or_make("other", key(1), || Ok::<_, String>(Other(2)))
        .unwrap();
    assert_eq!(other.0, 2);
    assert!(keep.get::<Thing>(&key(1)).is_none());
}

/// What was made elsewhere is put under its key and handed to who asks
/// next, counted as neither made nor, till then, handed back; and a thing
/// put where one is held changes nothing: the one held stays.
#[test]
fn a_thing_put_is_handed_to_who_asks_next() {
    let keep = Keep::default();
    let made = Arc::new(thing(7).unwrap());
    keep.put("thing", key(1), &made);
    assert_eq!(keep.counts("thing"), Counts::default());
    assert_eq!(keep.held(), 100);
    let got = keep
        .get_or_make("thing", key(1), || -> Result<Thing, String> {
            panic!("it is held")
        })
        .unwrap();
    assert!(Arc::ptr_eq(&made, &got));
    assert_eq!(
        keep.counts("thing"),
        Counts {
            made: 0,
            kept: 1,
            dropped: 0
        }
    );
    keep.put("thing", key(1), &Arc::new(thing(8).unwrap()));
    assert_eq!(keep.get::<Thing>(&key(1)).unwrap().n, 7);
    assert_eq!(keep.held(), 100);
}
