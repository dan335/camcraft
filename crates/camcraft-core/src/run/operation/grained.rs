//! An operation's passes read against the stock's grain, as one kept stage
//! ([decision 0131]): what the tool meets along them and how each stretch
//! meets the grain, which following the grain turns and feeds them by. It is
//! geometry, so a changed feed is handed it and only eases the feeds anew.
//!
//! As [`Cuts`](super::cut::Cuts) is for the cut, [`GrainAsked`] is everything
//! the reading is made from but the stock, and its key names every field.
//!
//! [decision 0131]: ../../../../../docs/decisions/0131-a-cut-kept-by-where-the-tool-goes.md

use camcraft_job::SpindleDirection;
use camcraft_toolpath::keep::Writer;
use camcraft_toolpath::load::Engagement;

use super::*;

/// All that reading a path against the grain is made from, but the stock.
#[derive(Clone, Copy)]
pub(super) struct GrainAsked<'a> {
    /// The passes, ready to link. Their feeds are not read.
    pub(super) path: &'a Toolpath,
    /// The tool as it cuts.
    pub(super) tool: &'a EffectiveTool,
    /// How many flutes it has, where the job says.
    pub(super) flutes: Option<u32>,
    /// Which way its spindle turns.
    pub(super) spindle: SpindleDirection,
    /// How the stock's grain lies.
    pub(super) grains: &'a Grains,
    /// Whether each move is read as it would meet the grain cut backwards
    /// too ([`GrainReading::both_ways`]).
    pub(super) both: bool,
}

/// A path read against the grain: as it is cut, and, where asked, as each
/// move would meet it cut backwards; and what its tool met.
pub(super) struct GrainRead {
    /// As it is cut.
    pub(super) ahead: GrainReading,
    /// Cut backwards, where asked.
    pub(super) back: Option<GrainReading>,
    /// What its tool met.
    pub(super) met: Engagement,
}

/// None where what its tool meets cannot be read.
impl camcraft_toolpath::keep::Kept for Option<GrainRead> {
    fn bytes(&self) -> usize {
        size_of::<Self>()
            + self.as_ref().map_or(0, |r| {
                r.met.bytes() + r.ahead.bytes() + r.back.as_ref().map_or(0, GrainReading::bytes)
            })
    }
}

impl GrainAsked<'_> {
    /// The key of what it comes to over the stock called `stock`.
    fn key(&self, stock: &Key) -> Key {
        let Self {
            path,
            tool,
            flutes,
            spindle,
            grains,
            both,
        } = self;
        let mut w = Writer::new("camcraft read against the grain");
        w.key(stock)
            .shown(tool)
            .shown(flutes)
            .shown(spindle)
            .shown(grains)
            .flag(*both);
        path.write_shape(&mut w);
        w.done()
    }

    /// The path read over `stock`, called `before`, as it stands before the
    /// operation: asked of the keep `stages` gives, where it gives one.
    pub(super) fn read(
        &self,
        stages: Option<&Stages>,
        (stock, before): (&Stock, &Key),
        watch: &Watch,
    ) -> Result<Arc<Option<GrainRead>>, RunError> {
        let (read, _) = asked(
            stages.map(|s| (s, self.key(before))),
            "grain",
            watch,
            || Ok(self.make(stock)),
        )?;
        Ok(read)
    }

    /// Read on a copy of `stock`, with the passes cut into it unlinked: the
    /// surface they leave, which the reading reads, is what linking them
    /// leaves, links cutting nothing of it.
    fn make(&self, stock: &Stock) -> Option<GrainRead> {
        let (path, tool) = (self.path, self.tool.base());
        let mut after = stock.clone();
        let mut recorder = Recorder::new(tool, self.flutes, &after)?;
        // Each run of passes between two unplanned links cut on its own, as
        // the linker cuts what it links: a link is a straight line from one
        // pass to the next, which the simulator would cut as a rapid, through
        // material the next pass is to cut, and a move that cuts nothing
        // reads nothing.
        let moves = path.moves();
        let mut start = 0;
        for end in (1..moves.len())
            .filter(|&k| moves.get(k).is_some_and(|m| m.role == MoveRole::Link))
            .chain([moves.len()])
        {
            let chunk = moves.get(start..end).unwrap_or_default();
            if chunk.len() > 1 {
                let mut reading = Reading::new(Some(&mut recorder), chunk, start);
                after.sweep_watched(&sim_moves_of(chunk), self.tool, &mut reading);
            }
            start = end;
        }
        let met = recorder.finish();
        let (grains, spindle) = (self.grains, self.spindle);
        let (ahead, back) = if self.both {
            let (ahead, back) = GrainReading::both_ways(path, &met, grains, spindle, &after, tool);
            (ahead, Some(back))
        } else {
            (
                GrainReading::of(path, &met, grains, spindle, &after, tool),
                None,
            )
        };
        Some(GrainRead { ahead, back, met })
    }
}
