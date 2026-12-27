//! A place in a program, for a stock shown as it stands there.

/// A place in the program: the moves of one operation applied so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    /// Which operation, from zero.
    pub op: usize,
    /// How many of its moves have been made. Zero is the operation not started;
    /// its move count is the operation finished.
    pub moves: usize,
}
