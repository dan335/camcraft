//! Why a setup could not be run.

use camcraft_geom::contour::RegionError;
use camcraft_job::JobError;
use camcraft_job::tool_shape::ToolError;
use camcraft_sim::stock::StockError;
use camcraft_strategy::StrategyError;
use camcraft_strategy::chamfer::ChamferError;
use camcraft_strategy::engrave::EngraveError;
use camcraft_strategy::morph_curves::MorphError;
use camcraft_strategy::round::RoundError;
use camcraft_strategy::slot::SlotError;
use camcraft_strategy::thread::ThreadError;
use camcraft_strategy::trace::TraceError;
use camcraft_toolpath::cutter::allowance::AllowanceError;
use camcraft_toolpath::path::drilling::{DrillError, HoleError};
use camcraft_toolpath::path::linker::LinkError;
use camcraft_toolpath::path::toolpath::ToolpathError;
use camcraft_toolpath::reach::ReachError;
use camcraft_toolpath::threads::ThreadsError;

use crate::setup::PrepareError;
use crate::setup::features::FeatureError;

/// A setup that could not be run.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// The job was not valid.
    #[error(transparent)]
    Job(#[from] JobError),
    /// A setup that starts from what another left
    /// ([`Setup::starts_from`](camcraft_job::Setup::starts_from)) was given
    /// nothing to start from: run from fresh blocks, it would be planned and
    /// checked against material the other already took away.
    #[error("setup '{setup}' starts from what '{from}' left, and was given none")]
    StartNotMade {
        /// The setup.
        setup: String,
        /// The setup it starts from.
        from: String,
    },
    /// A setup laid out on its stock as other material stands than what it
    /// is run from (decision 0108): its heights and work zero would be
    /// measured on stock that is not there.
    #[error(
        "setup '{0}' was laid out on its stock standing otherwise than what it starts from \
         left: lay it out again from what they left"
    )]
    StandsOtherwise(String),
    /// The tabs a setup's layouts ask for could not be placed.
    #[error("setup '{setup}': its tabs could not be placed: {why}")]
    Tabs {
        /// Which setup.
        setup: String,
        /// Why.
        why: String,
    },
    /// The setup's models and stock could not be laid out.
    #[error(transparent)]
    Prepare(#[from] PrepareError),
    /// A strategy failed.
    #[error("operation '{op}': {source}")]
    Strategy {
        /// Which operation.
        op: String,
        /// Why.
        source: StrategyError,
    },
    /// Linking failed.
    #[error("operation '{op}': {source}")]
    Link {
        /// Which operation.
        op: String,
        /// Why.
        source: LinkError,
    },
    /// Where the cutter may not go could not be worked out from the model.
    #[error("operation '{op}': {source}")]
    Reach {
        /// Which operation.
        op: String,
        /// Why.
        source: ReachError,
    },
    /// What the operation was kept to could not be found or used.
    #[error("operation '{op}': {source}")]
    Feature {
        /// Which operation.
        op: String,
        /// Why.
        source: FeatureError,
    },
    /// A drilling operation's picks are not holes.
    #[error("operation '{op}': {source}")]
    Holes {
        /// Which operation.
        op: String,
        /// Why.
        source: HoleError,
    },
    /// A bore's or a circular's picks are not round walls, or one cannot be
    /// cut.
    #[error("operation '{op}': {source}")]
    Rounds {
        /// Which operation.
        op: String,
        /// Why.
        source: RoundError,
    },
    /// A thread's hole cannot be threaded.
    #[error("operation '{op}': {source}")]
    Thread {
        /// Which operation.
        op: String,
        /// Why.
        source: ThreadError,
    },
    /// A slot's picks are not slots, or one cannot be cut.
    #[error("operation '{op}': {source}")]
    Slots {
        /// Which operation.
        op: String,
        /// Why.
        source: SlotError,
    },
    /// A trace's picks cannot be followed.
    #[error("operation '{op}': {source}")]
    Trace {
        /// Which operation.
        op: String,
        /// Why.
        source: TraceError,
    },
    /// A morph's picks are not two curves to morph between.
    #[error("operation '{op}': {source}")]
    Morph {
        /// Which operation.
        op: String,
        /// Why.
        source: MorphError,
    },
    /// A 2D chamfer's picks cannot be chamfered.
    #[error("operation '{op}': {source}")]
    Chamfer {
        /// Which operation.
        op: String,
        /// Why.
        source: ChamferError,
    },
    /// An engraving's picks are not shapes, or cannot be engraved.
    #[error("operation '{op}': {source}")]
    Engrave {
        /// Which operation.
        op: String,
        /// Why.
        source: EngraveError,
    },
    /// The rest of the tool would meet the part, and the operation was to
    /// fail where it would.
    #[error(
        "operation '{op}': the shank or holder would meet the part at X{:.3} Y{:.3} Z{:.3}",
        at.x,
        at.y,
        at.z
    )]
    Held {
        /// Which operation.
        op: String,
        /// Where the tool tip was.
        at: glam::DVec3,
    },
    /// The stock could not be built.
    #[error("cannot build stock: {0}")]
    Stock(#[from] StockError),
    /// A tool dimension was not usable.
    #[error(transparent)]
    Tool(#[from] ToolError),
    /// Stock to leave was not usable.
    #[error(transparent)]
    Allowance(#[from] AllowanceError),
    /// A move could not be added.
    #[error(transparent)]
    Toolpath(#[from] ToolpathError),
    /// The run was stopped ([`camcraft_toolpath::control`]): what was made before stands,
    /// and was told as it was made.
    #[error("stopped")]
    Stopped,
    /// An operation's work ended without an answer: it panicked.
    #[error("operation '{op}': its work ended without an answer")]
    Lost {
        /// Which operation.
        op: String,
    },
    /// The run's threads could not be started.
    #[error(transparent)]
    Threads(#[from] ThreadsError),
    /// An operation was worked on other threads than the run's: a fault in
    /// camcraft, said rather than left to make the thread count a run is
    /// given mean nothing.
    #[error("operation '{op}': worked on other threads than the run's")]
    OffThreads {
        /// Which operation.
        op: String,
    },
    /// An operation resolved to another strategy's settings than its own: a
    /// fault in camcraft, said rather than left to make its paths from them.
    #[error("operation '{op}': its settings are not those of its strategy, {strategy}")]
    NotItsOwn {
        /// Which operation.
        op: String,
        /// Its strategy, as a job file names it.
        strategy: &'static str,
    },
}

impl RunError {
    /// Whether this is the run being stopped, however deep in an operation's
    /// work it was found, rather than anything gone wrong.
    pub fn is_stopped(&self) -> bool {
        matches!(
            self,
            RunError::Stopped
                | RunError::Strategy {
                    source: StrategyError::Stopped(_),
                    ..
                }
                | RunError::Link {
                    source: LinkError::Stopped(_),
                    ..
                }
        )
    }
}

/// What an operation's own work can fail with, which a [`RunError`] carries
/// together with the operation's name.
pub(crate) trait OperationError {
    /// This error, as operation `op`'s.
    fn named(self, op: String) -> RunError;
}

impl OperationError for StrategyError {
    fn named(self, op: String) -> RunError {
        RunError::Strategy { op, source: self }
    }
}

impl OperationError for DrillError {
    fn named(self, op: String) -> RunError {
        StrategyError::from(self).named(op)
    }
}

impl OperationError for LinkError {
    fn named(self, op: String) -> RunError {
        RunError::Link { op, source: self }
    }
}

impl OperationError for ReachError {
    fn named(self, op: String) -> RunError {
        RunError::Reach { op, source: self }
    }
}

impl OperationError for FeatureError {
    fn named(self, op: String) -> RunError {
        RunError::Feature { op, source: self }
    }
}

impl OperationError for HoleError {
    fn named(self, op: String) -> RunError {
        RunError::Holes { op, source: self }
    }
}

impl OperationError for RoundError {
    fn named(self, op: String) -> RunError {
        match self {
            // Stopped, or failed making the path, as any strategy does.
            RoundError::Strategy(e) => e.named(op),
            source => RunError::Rounds { op, source },
        }
    }
}

impl OperationError for ThreadError {
    fn named(self, op: String) -> RunError {
        match self {
            ThreadError::Strategy(e) => e.named(op),
            source => RunError::Thread { op, source },
        }
    }
}

impl OperationError for SlotError {
    fn named(self, op: String) -> RunError {
        match self {
            // Stopped, or failed making the path, as any strategy does.
            SlotError::Strategy(e) => e.named(op),
            source => RunError::Slots { op, source },
        }
    }
}

impl OperationError for TraceError {
    fn named(self, op: String) -> RunError {
        match self {
            TraceError::Strategy(e) => e.named(op),
            source => RunError::Trace { op, source },
        }
    }
}

impl OperationError for MorphError {
    fn named(self, op: String) -> RunError {
        match self {
            MorphError::Strategy(e) => e.named(op),
            source => RunError::Morph { op, source },
        }
    }
}

impl OperationError for ChamferError {
    fn named(self, op: String) -> RunError {
        match self {
            ChamferError::Strategy(e) => e.named(op),
            source => RunError::Chamfer { op, source },
        }
    }
}

impl OperationError for EngraveError {
    fn named(self, op: String) -> RunError {
        match self {
            EngraveError::Strategy(e) => e.named(op),
            source => RunError::Engrave { op, source },
        }
    }
}

impl OperationError for RegionError {
    fn named(self, op: String) -> RunError {
        StrategyError::from(self).named(op)
    }
}

impl OperationError for ToolpathError {
    fn named(self, op: String) -> RunError {
        StrategyError::from(self).named(op)
    }
}

/// Name operation `name` in whatever its work failed with, for `map_err`.
pub(crate) fn in_op<E: OperationError>(name: &str) -> impl Fn(E) -> RunError + '_ {
    move |source| source.named(name.to_owned())
}
