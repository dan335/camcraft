//! An operation's heights and their colours, the same in the help's figure and
//! as the view draws them.

use crate::ui::theme;

/// Which of an operation's heights a plane shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaneKind {
    /// Where it arrives and leaves.
    Clearance,
    /// Where it goes up to between cuts, at most, or at least with a full
    /// retraction.
    Retract,
    /// Where cutting starts.
    Top,
    /// How deep it cuts.
    Bottom,
}

impl PlaneKind {
    /// All of them, in the order their colours are kept.
    pub const ALL: [PlaneKind; 4] = [
        PlaneKind::Clearance,
        PlaneKind::Retract,
        PlaneKind::Top,
        PlaneKind::Bottom,
    ];

    /// Its colour, from the toolpath palette: rapids fly at the clearance, leads
    /// come in at the top, and cuts reach the bottom.
    pub const fn color(self) -> [u8; 3] {
        match self {
            PlaneKind::Clearance => theme::PATH_RAPID,
            // Rapids stop coming down here, and feeds start.
            PlaneKind::Retract => theme::PATH_PLUNGE,
            PlaneKind::Top => theme::PATH_LEAD,
            PlaneKind::Bottom => theme::PATH_CUT,
        }
    }

    /// Its place in [`PlaneKind::ALL`].
    pub fn index(self) -> usize {
        match self {
            PlaneKind::Clearance => 0,
            PlaneKind::Retract => 1,
            PlaneKind::Top => 2,
            PlaneKind::Bottom => 3,
        }
    }
}
