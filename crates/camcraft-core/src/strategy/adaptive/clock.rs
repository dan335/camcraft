//! Trial timers: how long each stage of adaptive clearing takes, summed over
//! every thread, each stage's own time only (what it spends in a stage inside
//! it is that stage's). Told on standard error where `CAMCRAFT_TRIAL_TIMERS`
//! is set; they change nothing that is cut.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// A stage of the work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    /// Making a level's regions and tiles before its first pass.
    Setup,
    /// Choosing a step's heading: every try of it.
    Steer,
    /// The width a move takes along itself.
    Width,
    /// The chip ahead half way along a move, fed from the cut.
    Lead,
    /// Making the window a pass reads again.
    Window,
    /// Taking what was swept out of the stock.
    Flush,
    /// Looking for the next start near the tool.
    StartNear,
    /// Looking for it over the whole level.
    StartEverywhere,
    /// How the tool comes to a start: staying down, rising.
    Arrive,
    /// What a way staying down is vouched in air.
    Vouch,
    /// Going into what has no way in from the side, and thin stock.
    Inward,
    /// The rest of a pass's loop.
    Pass,
    /// What a level left, told as it ends, and standing off.
    Ending,
}

/// Every stage, in the order told.
const ALL: [Stage; 13] = [
    Stage::Setup,
    Stage::Steer,
    Stage::Width,
    Stage::Lead,
    Stage::Window,
    Stage::Flush,
    Stage::StartNear,
    Stage::StartEverywhere,
    Stage::Arrive,
    Stage::Vouch,
    Stage::Inward,
    Stage::Pass,
    Stage::Ending,
];

static NANOS: [AtomicU64; ALL.len()] = [const { AtomicU64::new(0) }; ALL.len()];
static CALLS: [AtomicU64; ALL.len()] = [const { AtomicU64::new(0) }; ALL.len()];

/// Things counted beside the stages.
#[derive(Debug, Clone, Copy)]
pub(super) enum Count {
    /// Steps taken.
    Steps,
    /// Headings tried.
    Tries,
    /// Passes kept.
    Passes,
}

static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Stretches of the whole run by the clock on the wall, in the order told.
#[derive(Debug, Clone, Copy)]
pub(super) enum Wall {
    /// Where the tool may be at every level.
    Reach,
    /// The stock standing at every level.
    Stock,
    /// The slabs worked side by side.
    Slabs,
    /// Slabs worked again, one after another.
    Again,
    /// The order, the links and the path written.
    Written,
}

static WALLS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

thread_local! {
    /// The stages this thread is in, innermost last, each with when its own
    /// time last began.
    static STACK: RefCell<Vec<(Stage, Instant)>> = const { RefCell::new(Vec::new()) };
}

/// Whether the timers are on.
fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CAMCRAFT_TRIAL_TIMERS").is_some())
}

fn charge(stage: Stage, since: Instant, now: Instant) {
    #[allow(clippy::cast_possible_truncation)]
    let nanos = now.duration_since(since).as_nanos() as u64;
    if let Some(slot) = NANOS.get(stage as usize) {
        slot.fetch_add(nanos, Ordering::Relaxed);
    }
}

/// In a stage until dropped.
pub(super) struct In(bool);

/// Enter `stage`: what the thread does until this is dropped is its.
pub(super) fn stage(stage: Stage) -> In {
    if !on() {
        return In(false);
    }
    let now = Instant::now();
    STACK.with_borrow_mut(|s| {
        if let Some((outer, since)) = s.last_mut() {
            charge(*outer, *since, now);
        }
        s.push((stage, now));
    });
    if let Some(slot) = CALLS.get(stage as usize) {
        slot.fetch_add(1, Ordering::Relaxed);
    }
    In(true)
}

impl Drop for In {
    fn drop(&mut self) {
        if !self.0 {
            return;
        }
        let now = Instant::now();
        STACK.with_borrow_mut(|s| {
            if let Some((stage, since)) = s.pop() {
                charge(stage, since, now);
            }
            if let Some((_, since)) = s.last_mut() {
                *since = now;
            }
        });
    }
}

/// Count `n` more of `what`.
pub(super) fn count(what: Count, n: u64) {
    if on()
        && let Some(slot) = COUNTS.get(what as usize)
    {
        slot.fetch_add(n, Ordering::Relaxed);
    }
}

/// `since` until now is `what`'s, by the clock on the wall.
pub(super) fn wall(what: Wall, since: Instant) {
    #[allow(clippy::cast_possible_truncation)]
    let nanos = since.elapsed().as_nanos() as u64;
    if let Some(slot) = WALLS.get(what as usize) {
        slot.fetch_add(nanos, Ordering::Relaxed);
    }
}

/// What the bits read against what the regions did, kept while the trial
/// compares them: the width where a step ends, in millimetres, and the area
/// a step newly takes, in square millimetres, each the bits' less the
/// regions'.
static READ: std::sync::Mutex<(Vec<f64>, Vec<f64>)> = std::sync::Mutex::new((Vec::new(), Vec::new()));

/// Keep one step's differences: of the width, and of the area.
pub(super) fn compared(width: f64, area: f64) {
    if let Ok(mut read) = READ.lock() {
        read.0.push(width);
        read.1.push(area);
    }
}

/// What `values` are like: how many, their mean, and their sizes at the
/// middle, nineteen in twenty, ninety-nine in a hundred and the largest.
fn spread(values: &mut [f64]) -> String {
    if values.is_empty() {
        return "none".to_owned();
    }
    #[allow(clippy::cast_precision_loss)]
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    for v in values.iter_mut() {
        *v = v.abs();
    }
    values.sort_by(f64::total_cmp);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let at = |share: f64| {
        values
            .get(((n - 1.0) * share) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    format!(
        "{} read, mean {mean:+.4}, size at half {:.4}, at 95% {:.4}, at 99% {:.4}, largest {:.4}",
        values.len(),
        at(0.5),
        at(0.95),
        at(0.99),
        at(1.0)
    )
}

/// Tell every timer on standard error, and start them again.
pub(super) fn tell() {
    if !on() {
        return;
    }
    #[allow(clippy::cast_precision_loss)]
    let secs = |n: u64| n as f64 * 1e-9;
    let mut out = String::from("trial timers: by the clock on the wall\n");
    for (name, slot) in ["reach", "stock", "slabs", "again", "written"]
        .iter()
        .zip(&WALLS)
    {
        out += &format!("  {name:<16} {:>9.3} s\n", secs(slot.swap(0, Ordering::Relaxed)));
    }
    out += "trial timers: each stage's own time, every thread's together\n";
    for stage in ALL {
        let k = stage as usize;
        let (Some(nanos), Some(calls)) = (NANOS.get(k), CALLS.get(k)) else {
            continue;
        };
        out += &format!(
            "  {:<16} {:>9.3} s {:>10} calls\n",
            format!("{stage:?}"),
            secs(nanos.swap(0, Ordering::Relaxed)),
            calls.swap(0, Ordering::Relaxed)
        );
    }
    for (name, slot) in ["steps", "tries", "passes"].iter().zip(&COUNTS) {
        out += &format!("  {name:<16} {:>10}\n", slot.swap(0, Ordering::Relaxed));
    }
    if let Ok(mut read) = READ.lock()
        && !read.0.is_empty()
    {
        out += &format!("  bits less regions, width mm: {}\n", spread(&mut read.0));
        out += &format!("  bits less regions, area mm2: {}\n", spread(&mut read.1));
        read.0.clear();
        read.1.clear();
    }
    eprint!("{out}");
}
