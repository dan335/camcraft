//! Blocks in groups: those near enough to be worked as one, and those apart
//! (decision 0091, as built: facing across separate blocks).

use glam::{DVec2, dvec2};

use super::operation::{block_groups, group_box};

/// A block 10 mm square with its least corner at `x`, `y`, its top at `top`.
fn block(x: f64, y: f64, top: f64) -> (DVec2, DVec2, f64) {
    (dvec2(x, y), dvec2(x + 10.0, y + 10.0), top)
}

/// One block is one group; two blocks are one where, each grown by the
/// reach, they meet, and two where they do not: 12 mm apart, each grown by
/// 6 mm, they just meet.
#[test]
fn blocks_meet_when_grown_by_the_reach() {
    assert_eq!(block_groups(&[block(0.0, 0.0, 5.0)], 6.0), vec![vec![0]]);
    let near = [block(0.0, 0.0, 5.0), block(22.0, 0.0, 5.0)];
    assert_eq!(block_groups(&near, 6.0), vec![vec![0, 1]]);
    let apart = [block(0.0, 0.0, 5.0), block(22.1, 0.0, 5.0)];
    assert_eq!(block_groups(&apart, 6.0), vec![vec![0], vec![1]]);
    // Apart along X but overlapping along Y is still apart.
    let beside = [block(0.0, 0.0, 5.0), block(40.0, 3.0, 5.0)];
    assert_eq!(block_groups(&beside, 6.0).len(), 2);
}

/// A block that meets two groups joins them, whatever order the blocks
/// come in; the groups come in the order of their first blocks, each its
/// blocks in theirs.
#[test]
fn a_block_between_two_joins_them() {
    let blocks = [
        block(0.0, 0.0, 5.0),
        block(100.0, 0.0, 5.0),
        block(40.0, 0.0, 5.0),
        block(20.0, 0.0, 5.0),
    ];
    // The first and the fourth meet, the fourth and the third, not the
    // second.
    assert_eq!(block_groups(&blocks, 6.0), vec![vec![0, 2, 3], vec![1]]);
    assert_eq!(block_groups(&blocks, 30.0), vec![vec![0, 1, 2, 3]]);
}

/// A group's box is the box round its blocks, its top their highest.
#[test]
fn a_group_box_is_round_its_blocks() {
    let blocks = [
        block(0.0, 0.0, 5.0),
        block(15.0, 20.0, 8.0),
        block(90.0, 0.0, 9.0),
    ];
    assert_eq!(
        group_box(&blocks, &[0, 1]),
        (dvec2(0.0, 0.0), dvec2(25.0, 30.0), 8.0)
    );
}
