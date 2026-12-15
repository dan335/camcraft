//! A finishing path kept between the Top and the Bottom of its Heights: what
//! of each pass goes above the Top or below the
//! Bottom is cut away, and what is left of it, in pieces, is passes of their
//! own, for the linker to join.
//!
//! A finishing pass follows the part, so where it leaves the band between the
//! two it is cut where it crosses the height, not where a sample happens to
//! fall: each move is cut at the point it reaches the height exactly. The tool
//! tip is what is kept to them.

use glam::DVec3;

use super::LEAST_CUT;
use super::toolpath::{Facts, Move, MoveKind, MoveRole, Toolpath, ToolpathError, starting_at};

/// How far past a height a point may be and still count as on it, in
/// millimetres: a pass along a floor at the Bottom is kept.
pub(crate) const ON_HEIGHT: f64 = 1.0e-6;

/// What trimming did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Trimmed {
    /// Passes in the path given.
    pub before: u64,
    /// Passes left: pieces of them, each a pass of its own.
    pub after: u64,
}

/// `path`, a strategy's passes each a [`MoveRole::Link`] to its start and then
/// its cuts, kept between `top` and `bottom` where they are given. Arcs are
/// followed by chords within `tolerance`, and the pieces left of a pass cut
/// are straight; a pass nothing is taken from is kept as it was.
///
/// A point of a pass under the Bottom by no more than `tolerance` is on it,
/// within what the strategy was asked for, and is raised onto it: a pass
/// along a floor at the Bottom that a strategy laid a little under it is
/// kept. Where a pass goes lower, it is cut away where it crosses the Bottom.
///
/// Each piece is open, and otherwise what its pass was told; a pass nothing
/// is taken from is kept with all it was told (decision 0046).
pub fn within_heights(
    path: &Toolpath,
    top: Option<f64>,
    bottom: Option<f64>,
    tolerance: f64,
) -> Result<(Toolpath, Trimmed), ToolpathError> {
    let lo = bottom.map_or(f64::NEG_INFINITY, |b| b - ON_HEIGHT);
    let hi = top.map_or(f64::INFINITY, |t| t + ON_HEIGHT);
    let mut pieces = Pieces::default();
    let mut before = 0;
    for told in path.pass_list() {
        let pass = [told.join_moves, told.body].concat();
        if pass.iter().any(|m| m.role == MoveRole::Cut) {
            before += 1;
        }
        let Some((first, rest)) = pass.split_first() else {
            continue;
        };
        let kept = pieces.kept.len();
        // A piece is what is left of the pass with what is past a height
        // taken away: it lies as the pass does, cuts on the same side and is
        // in the same area, and does not end where it starts. Only one that
        // starts where the pass did starts as it did.
        pieces.told = Facts {
            closed: Some(false),
            starts_clear: None,
            ..told.facts
        };
        // Each point the pass goes through, and the move it ends.
        let mut points = vec![(first.to, first)];
        for (at, m) in starting_at(first.to, rest) {
            points.extend(m.chords(at, tolerance).into_iter().map(|to| (to, m)));
        }
        let raised = bottom.is_some_and(|b| raise_onto(&mut points, b, tolerance));
        pieces.cut = !points
            .first()
            .is_some_and(|(at, _)| (lo..=hi).contains(&at.z));
        if let Some(&(at, _)) = points.first().filter(|_| !pieces.cut) {
            pieces.start(at, first.feed);
        }
        for pair in points.windows(2) {
            if let [(from, _), (to, m)] = pair {
                pieces.segment((*from, *to), (lo, hi), m);
            }
        }
        pieces.close();
        if let Some((piece, facts)) = pieces.kept.get_mut(kept) {
            if !pieces.cut && !raised {
                // Nothing taken away, it is the pass whole, as it was, arcs
                // and all, and all it was told.
                piece.truncate(1);
                piece.extend_from_slice(rest);
                *facts = told.facts;
            } else if piece.first().is_some_and(|m| m.to == first.to) {
                facts.starts_clear = told.facts.starts_clear;
            }
        }
    }
    let mut out = Toolpath::new();
    for (piece, facts) in &pieces.kept {
        // Each from its link, which opens it.
        out.append(piece)?;
        out.tell(*facts);
    }
    Ok((
        out,
        Trimmed {
            before,
            after: pieces.kept.len() as u64,
        },
    ))
}

/// Raises onto `bottom` each of `points` under it by no more than `slack`;
/// those lower are left for the trim. Whether any was raised.
fn raise_onto(points: &mut [(DVec3, &Move)], bottom: f64, slack: f64) -> bool {
    let under = (bottom - slack)..(bottom - ON_HEIGHT);
    let mut raised = false;
    for (at, _) in points.iter_mut().filter(|(at, _)| under.contains(&at.z)) {
        at.z = bottom;
        raised = true;
    }
    raised
}

/// The pieces of a path being kept.
#[derive(Default)]
struct Pieces {
    /// Every piece kept so far, each from its link on, and what it is.
    kept: Vec<(Vec<Move>, Facts)>,
    /// The piece being kept, from its link on.
    piece: Vec<Move>,
    /// What a piece of the pass being looked at is.
    told: Facts,
    /// Whether anything of the pass being looked at has been taken away.
    cut: bool,
}

impl Pieces {
    /// A piece starts at `at`, linked to.
    fn start(&mut self, at: DVec3, feed: Option<f64>) {
        self.piece.push(Move {
            to: at,
            kind: MoveKind::Linear,
            role: MoveRole::Link,
            feed,
        });
    }

    /// What of the straight stretch `a` to `b` of move `m` lies between `lo`
    /// and `hi`: carried on from the piece being kept, or a piece of its own.
    fn segment(&mut self, (a, b): (DVec3, DVec3), (lo, hi): (f64, f64), m: &Move) {
        // Where along it, 0 at `a` and 1 at `b`, it is between them.
        let dz = b.z - a.z;
        let (t0, t1) = if dz.abs() < f64::EPSILON {
            if (lo..=hi).contains(&a.z) {
                (0.0, 1.0)
            } else {
                (1.0, 0.0)
            }
        } else {
            let (p, q) = ((lo - a.z) / dz, (hi - a.z) / dz);
            (p.min(q).max(0.0), p.max(q).min(1.0))
        };
        if t0 > t1 {
            self.cut = true;
            self.close();
            return;
        }
        let (enter, leave) = (a.lerp(b, t0), a.lerp(b, t1));
        if t0 > 0.0 || self.piece.is_empty() {
            self.cut = true;
            self.close();
            if enter.distance(leave) < LEAST_CUT {
                return;
            }
            self.start(enter, m.feed);
        }
        self.piece.push(Move {
            to: leave,
            kind: MoveKind::Linear,
            ..*m
        });
        if t1 < 1.0 {
            self.cut = true;
            self.close();
        }
    }

    /// The piece being kept ends: kept if it cuts anything.
    fn close(&mut self) {
        let piece = std::mem::take(&mut self.piece);
        let cuts = piece.windows(2).any(|w| match w {
            [a, b] => a.to.distance(b.to) >= LEAST_CUT,
            _ => false,
        });
        if cuts {
            self.kept.push((piece, self.told));
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests {
    use super::*;
    use glam::dvec3;

    /// Passes as a strategy makes them: a link to each start, then its cuts.
    fn path(passes: &[&[DVec3]]) -> Toolpath {
        let mut p = Toolpath::new();
        for pass in passes {
            p.feed_to(pass[0], MoveRole::Link, 1000.0).unwrap();
            for &q in &pass[1..] {
                p.feed_to(q, MoveRole::Cut, 1000.0).unwrap();
            }
        }
        p
    }

    /// Each pass as its points, from its link.
    fn points(p: &Toolpath) -> Vec<Vec<DVec3>> {
        p.passes()
            .map(|pass| pass.iter().map(|m| m.to).collect())
            .collect()
    }

    /// The passes are these, each point to within a hundred-thousandth: a
    /// height is crossed where it is, less what counts as on it.
    fn assert_near(got: &[Vec<DVec3>], want: &[Vec<DVec3>]) {
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert_eq!(g.len(), w.len(), "{got:?}");
            assert!(
                g.iter().zip(w).all(|(a, b)| a.distance(*b) < 1e-5),
                "{got:?}"
            );
        }
    }

    /// A pass down into a hollow and up out of it, kept above a Bottom: what is
    /// below is cut away where the pass crosses it, and the two sides are passes
    /// of their own.
    #[test]
    fn a_pass_below_the_bottom_is_cut_at_it() {
        let valley = path(&[&[
            dvec3(0.0, 0.0, 10.0),
            dvec3(10.0, 0.0, 0.0),
            dvec3(20.0, 0.0, 10.0),
        ]]);
        let (kept, report) = within_heights(&valley, None, Some(5.0), 0.01).unwrap();
        assert_eq!(
            report,
            Trimmed {
                before: 1,
                after: 2
            }
        );
        assert_near(
            &points(&kept),
            &[
                vec![dvec3(0.0, 0.0, 10.0), dvec3(5.0, 0.0, 5.0)],
                vec![dvec3(15.0, 0.0, 5.0), dvec3(20.0, 0.0, 10.0)],
            ],
        );
        assert!(kept.passes().all(|p| p[0].role == MoveRole::Link));
        assert!(
            kept.passes()
                .all(|p| p[1..].iter().all(|m| m.role == MoveRole::Cut))
        );
    }

    /// Kept below a Top as well, a pass over a hump keeps its two feet; a pass
    /// along a floor at the Bottom is kept whole; one wholly outside goes.
    #[test]
    fn a_pass_is_kept_between_top_and_bottom() {
        let hump = [
            dvec3(0.0, 0.0, 0.0),
            dvec3(10.0, 0.0, 20.0),
            dvec3(20.0, 0.0, 0.0),
        ];
        let floor = [dvec3(0.0, 5.0, 2.0), dvec3(20.0, 5.0, 2.0)];
        let high = [dvec3(0.0, 9.0, 30.0), dvec3(20.0, 9.0, 30.0)];
        let p = path(&[&hump, &floor, &high]);
        let (kept, report) = within_heights(&p, Some(10.0), Some(2.0), 0.01).unwrap();
        assert_eq!(
            report,
            Trimmed {
                before: 3,
                after: 3
            }
        );
        assert_near(
            &points(&kept),
            &[
                vec![dvec3(1.0, 0.0, 2.0), dvec3(5.0, 0.0, 10.0)],
                vec![dvec3(15.0, 0.0, 10.0), dvec3(19.0, 0.0, 2.0)],
                floor.to_vec(),
            ],
        );
    }

    /// A pass along a floor a strategy laid a little under the Bottom, within
    /// the tolerance, is raised onto it and kept; one that then goes lower is
    /// cut where it crosses the Bottom, its stretch along the floor raised.
    #[test]
    fn a_pass_just_under_the_bottom_is_raised_onto_it() {
        let floor = [dvec3(0.0, 0.0, 1.995), dvec3(20.0, 0.0, 1.992)];
        let deeper = [
            dvec3(0.0, 5.0, 1.995),
            dvec3(10.0, 5.0, 1.995),
            dvec3(12.0, 5.0, 0.0),
        ];
        let p = path(&[&floor, &deeper]);
        let (kept, report) = within_heights(&p, None, Some(2.0), 0.01).unwrap();
        assert_eq!(
            report,
            Trimmed {
                before: 2,
                after: 2
            }
        );
        assert_near(
            &points(&kept),
            &[
                vec![dvec3(0.0, 0.0, 2.0), dvec3(20.0, 0.0, 2.0)],
                // Down from the floor at once: it crosses the Bottom there.
                vec![
                    dvec3(0.0, 5.0, 2.0),
                    dvec3(10.0, 5.0, 2.0),
                    dvec3(10.0, 5.0, 2.0),
                ],
            ],
        );
    }

    /// The pieces of a pass cut at a height are open, and otherwise what the
    /// pass was; a pass kept whole keeps all it was told, and one wholly
    /// outside is gone, and what it was with it.
    #[test]
    fn a_piece_is_open_and_keeps_the_rest() {
        use crate::testing::{all_told, facts_of, told_each};
        let hump = [
            dvec3(0.0, 0.0, 0.0),
            dvec3(10.0, 0.0, 20.0),
            dvec3(20.0, 0.0, 0.0),
        ];
        let high = [dvec3(0.0, 9.0, 30.0), dvec3(20.0, 9.0, 30.0)];
        let floor = [dvec3(0.0, 5.0, 2.0), dvec3(20.0, 5.0, 2.0)];
        let rise = [dvec3(0.0, 7.0, 5.0), dvec3(20.0, 7.0, 25.0)];
        let laid = told_each(&path(&[&hump, &high, &floor, &rise]), all_told);
        let (kept, report) = within_heights(&laid, Some(10.0), Some(2.0), 0.01).unwrap();
        assert_eq!(report.after, 4);
        // The hump's pieces start where it was cut, of which nothing is said;
        // the rise's starts where it did, and as it did.
        let piece = |i| Facts {
            closed: Some(false),
            starts_clear: None,
            ..all_told(i)
        };
        let from_start = Facts {
            closed: Some(false),
            ..all_told(3)
        };
        assert_eq!(
            facts_of(&kept),
            [piece(0), piece(0), all_told(2), from_start]
        );
        assert_eq!(kept.check(), Ok(()));
        let (all, _) = within_heights(&laid, None, None, 0.01).unwrap();
        assert_eq!(all, laid);
    }

    /// With neither given, the path is as it was; a pass that only touches the
    /// Bottom leaves nothing.
    #[test]
    fn nothing_given_keeps_everything() {
        let p = path(&[&[
            dvec3(0.0, 0.0, 3.0),
            dvec3(5.0, 0.0, 1.0),
            dvec3(9.0, 0.0, 4.0),
        ]]);
        let (kept, report) = within_heights(&p, None, None, 0.01).unwrap();
        assert_eq!(kept, p);
        assert_eq!(
            report,
            Trimmed {
                before: 1,
                after: 1
            }
        );

        let touching = path(&[&[
            dvec3(0.0, 0.0, 0.0),
            dvec3(5.0, 0.0, 5.0),
            dvec3(9.0, 0.0, 0.0),
        ]]);
        let (kept, report) = within_heights(&touching, None, Some(5.0), 0.01).unwrap();
        assert!(kept.is_empty(), "{kept:?}");
        assert_eq!(report.after, 0);
    }
}
