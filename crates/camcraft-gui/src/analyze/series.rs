//! The operations read, end to end on one time axis, and what each measure
//! does over it, a pixel column at a time.
//!
//! A column keeps the least and the most of each measure over every move that
//! runs during it, never an average: a one-move peak shows at any width. A
//! column no move of a measure's kind runs in is empty, a gap, not a zero:
//! a cutting measure's in air, the speed's on a rapid.

use camcraft_view::scene::{Contact, Playhead, Scene, Segment};

/// One operation's stretch of the axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    /// Which operation, from zero.
    pub op: usize,
    /// When it starts and ends in the program, in seconds.
    pub start: f64,
    pub end: f64,
    /// Where it starts on the axis, in seconds.
    pub at: f64,
}

impl Section {
    /// How long it is, in seconds.
    pub fn length(&self) -> f64 {
        self.end - self.start
    }
}

/// The operations read, end to end in machine order, the tool changes
/// between them left out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Axis {
    /// Each operation's stretch, in order.
    pub sections: Vec<Section>,
    /// How long they take together, in seconds.
    pub length: f64,
}

impl Axis {
    /// `ops` of `scene`, in the order given, each from its first move to its
    /// last.
    pub fn of(scene: &Scene, ops: &[usize]) -> Self {
        let mut axis = Self::default();
        for &op in ops {
            let Some(span) = scene.ops.get(op) else {
                continue;
            };
            let start = scene.time_of(Playhead::at(span.first));
            let end = scene.time_of(Playhead::at(span.first + span.count));
            axis.sections.push(Section {
                op,
                start,
                end,
                at: axis.length,
            });
            axis.length += end - start;
        }
        axis
    }

    /// Where the program's time `t` is on the axis, if it is in an operation
    /// read.
    pub fn on_axis(&self, t: f64) -> Option<f64> {
        self.sections
            .iter()
            .find(|s| t >= s.start && t <= s.end)
            .map(|s| s.at + (t - s.start))
    }

    /// The program's time at `a` on the axis.
    pub fn in_program(&self, a: f64) -> f64 {
        let a = a.clamp(0.0, self.length);
        let section = self
            .sections
            .iter()
            .rev()
            .find(|s| a >= s.at)
            .or(self.sections.first());
        section.map_or(0.0, |s| s.start + (a - s.at).min(s.length()))
    }

    /// The section at `a` on the axis.
    pub fn section_at(&self, a: f64) -> Option<&Section> {
        self.sections
            .iter()
            .rev()
            .find(|s| a >= s.at)
            .or(self.sections.first())
    }
}

/// What is graphed over time, in millimetres, mm/min, a share, mm³/min or kW.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trace {
    /// The largest chip a tooth takes, in material.
    Chip,
    /// The feed asked, on a move at a feed.
    Asked,
    /// The fastest the machine goes, on a move at a feed.
    Reached,
    /// How deep the material it cuts stood over the tip, in material.
    Depth,
    /// How wide a share of the bit it cuts, from 0 to 1, in material.
    Width,
    /// What it takes a minute, in material.
    Removal,
    /// The tip's height.
    Height,
    /// The power it asks of the spindle, in kW, in a metal, where it is
    /// worked out.
    Power,
}

/// Every trace, in the order a column keeps them.
pub const TRACES: [Trace; 8] = [
    Trace::Chip,
    Trace::Asked,
    Trace::Reached,
    Trace::Depth,
    Trace::Width,
    Trace::Removal,
    Trace::Height,
    Trace::Power,
];

impl Trace {
    /// Its place in a column.
    pub fn index(self) -> usize {
        self as usize
    }

    /// What move `s` comes to: its least and most, or `None` where it has
    /// none.
    pub fn of(self, s: &Segment) -> Option<(f32, f32)> {
        let cut = &s.cut;
        let material = cut.contact == Contact::Material;
        let one = |v: f32| Some((v, v));
        match self {
            Trace::Chip => cut.chip.filter(|_| material).and_then(one),
            Trace::Asked => s.feed.filter(|f| *f > 0.0).and_then(|f| one(narrow(f))),
            Trace::Reached => cut.reached.filter(|_| s.feed.is_some()).and_then(one),
            Trace::Depth => material.then_some(cut.depth).and_then(one),
            Trace::Width => {
                let width = if cut.full_width() { 1.0 } else { cut.width() };
                material.then(|| narrow(width)).and_then(one)
            }
            // Its stretch's, a quarter second of cutting at least.
            Trace::Removal => material.then_some(cut.rate).and_then(one),
            Trace::Height => {
                let (a, b) = (narrow(s.a.z), narrow(s.b.z));
                Some((a.min(b), a.max(b)))
            }
            Trace::Power => cut.power.filter(|_| material).and_then(one),
        }
    }
}

fn narrow(v: f64) -> f32 {
    camcraft_geom::heightmap::narrow(v)
}

/// One pixel column: each trace's least and most over the moves that run in
/// it, and the operation the first of them is of.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Column {
    /// By [`Trace::index`].
    pub range: [Option<(f32, f32)>; TRACES.len()],
    /// The operation of the first move in it.
    pub op: usize,
    /// Whether a move runs in it at all.
    pub any: bool,
    /// Each trace's figure by the time it holds in the column, added up,
    /// and that time: what its mean is worked out from.
    sum: [f64; TRACES.len()],
    weight: [f64; TRACES.len()],
}

impl Column {
    /// What `trace` comes to in it: its least and its most.
    pub fn of(&self, trace: Trace) -> Option<(f32, f32)> {
        self.range.get(trace.index()).copied().flatten()
    }

    /// Its mean over the time in the column, where any move holding it takes
    /// any; else the middle of its least and most, as a column of moves of
    /// no time has.
    pub fn mean(&self, trace: Trace) -> Option<f32> {
        let i = trace.index();
        let (lo, hi) = self.of(trace)?;
        match (self.sum.get(i), self.weight.get(i)) {
            (Some(&sum), Some(&w)) if w > 0.0 => Some(narrow(sum / w)),
            _ => Some(lo + (hi - lo) / 2.0),
        }
    }

    /// Add a move of operation `op` reading `values`, `time` of it in the
    /// column.
    fn add(&mut self, op: usize, values: &[Option<(f32, f32)>; TRACES.len()], time: f64) {
        if !self.any {
            self.op = op;
            self.any = true;
        }
        for (i, v) in values.iter().enumerate() {
            if let Some((lo, hi)) = *v {
                self.put(i, (lo, hi), time);
            }
        }
    }

    /// Take in all of `other`: its ranges, and its means by their time.
    fn merge(&mut self, other: &Column) {
        if !self.any {
            self.op = other.op;
            self.any = true;
        }
        for i in 0..TRACES.len() {
            if let (Some(slot), Some(Some((lo, hi)))) = (self.range.get_mut(i), other.range.get(i))
            {
                *slot = Some(slot.map_or((*lo, *hi), |(a, b)| (a.min(*lo), b.max(*hi))));
            }
            if let (Some(sum), Some(w), Some(os), Some(ow)) = (
                self.sum.get_mut(i),
                self.weight.get_mut(i),
                other.sum.get(i),
                other.weight.get(i),
            ) {
                *sum += os;
                *w += ow;
            }
        }
    }

    /// Take `(lo, hi)` into trace `i`, held for `time`: its middle is what
    /// it holds on average, a move's height going straight from one end to
    /// the other.
    fn put(&mut self, i: usize, (lo, hi): (f32, f32), time: f64) {
        if let Some(slot) = self.range.get_mut(i) {
            *slot = Some(slot.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
        }
        if let (Some(sum), Some(w)) = (self.sum.get_mut(i), self.weight.get_mut(i)) {
            *sum += (f64::from(lo) + f64::from(hi)) / 2.0 * time;
            *w += time;
        }
    }
}

/// How long `(a, b)` on the axis runs in column `c`, each column `span` long.
#[allow(clippy::cast_precision_loss)]
fn overlap(c: usize, span: f64, (a, b): (f64, f64)) -> f64 {
    let (lo, hi) = (c as f64 * span, (c + 1) as f64 * span);
    (b.min(hi) - a.max(lo)).max(0.0)
}

/// How many columns a kept reading's graphs are kept in, over its own time:
/// gathered to any width they are drawn at ([`Columns::rebin`]), each of
/// these a few pixels' worth at most.
pub const FINE: usize = 2048;

/// The axis `width` pixel columns wide.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Columns {
    pub columns: Vec<Column>,
}

impl Columns {
    /// `scene` over `axis`, in `width` columns: every move of each section in
    /// every column it runs in, however short.
    pub fn of(scene: &Scene, axis: &Axis, width: usize) -> Self {
        let mut columns = vec![Column::default(); width];
        if width == 0 || axis.length <= 0.0 {
            return Self { columns };
        }
        // A column's place, from a time on the axis: the last column holds
        // the end.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let column = |a: f64| -> usize {
            let x = (a / axis.length * width as f64).floor().max(0.0) as usize;
            x.min(width - 1)
        };
        #[allow(clippy::cast_precision_loss)]
        let span = axis.length / width as f64;
        for section in &axis.sections {
            let Some(op) = scene.ops.get(section.op) else {
                continue;
            };
            let moves = scene
                .segments
                .get(op.first..op.first + op.count)
                .unwrap_or_default();
            let mut start = section.start;
            for s in moves {
                // Its pause at its end, where it stands still, reads
                // nothing.
                let a = section.at + (start - section.start);
                let b = section.at + (s.ends_at - s.paused - section.start);
                start = s.ends_at;
                let values = TRACES.map(|t| t.of(s));
                let (first, last) = (column(a), column(b));
                // A move ending on a column's edge does not run in the next.
                #[allow(clippy::cast_precision_loss)]
                let last = if last > first
                    && (b / axis.length * width as f64 - last as f64).abs() < 1e-9
                {
                    last - 1
                } else {
                    last
                };
                for (c, column) in columns.iter_mut().enumerate().take(last + 1).skip(first) {
                    column.add(section.op, &values, overlap(c, span, (a, b)));
                }
            }
        }
        Self { columns }
    }

    /// These columns gathered into `width`, each new column every old one
    /// whose middle falls in it: its least and most the least and most of
    /// theirs, its mean theirs by the time each held. Gathered from columns
    /// a whole number of times as many, it is the columns worked out at
    /// `width` from the moves themselves.
    pub fn rebin(&self, width: usize) -> Self {
        let n = self.columns.len();
        let mut columns = vec![Column::default(); width];
        if width == 0 || n == 0 {
            return Self { columns };
        }
        for (i, old) in self.columns.iter().enumerate() {
            if !old.any {
                continue;
            }
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let c = (((i as f64 + 0.5) / n as f64) * width as f64).floor() as usize;
            if let Some(new) = columns.get_mut(c.min(width - 1)) {
                new.merge(old);
            }
        }
        Self { columns }
    }

    /// The most of `trace` over all of them.
    pub fn most(&self, trace: Trace) -> Option<f32> {
        self.columns
            .iter()
            .filter_map(|c| c.of(trace))
            .map(|(_, hi)| hi)
            .reduce(f32::max)
    }

    /// The least of `trace` over all of them.
    pub fn least(&self, trace: Trace) -> Option<f32> {
        self.columns
            .iter()
            .filter_map(|c| c.of(trace))
            .map(|(lo, _)| lo)
            .reduce(f32::min)
    }
}
