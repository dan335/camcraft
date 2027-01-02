use camcraft_toolpath::path::toolpath::{MoveKind, MoveRole};
use glam::{DVec2, DVec3};

use super::*;

/// A straight cutting move to `to`.
fn to(x: f64, y: f64, z: f64) -> Move {
    Move {
        to: DVec3::new(x, y, z),
        kind: MoveKind::Linear,
        role: MoveRole::Cut,
        feed: Some(1000.0),
    }
}

/// Operations that may each cut only where `meets` says two of them meet.
fn order(tools: &[&str], meets: &[(usize, usize)]) -> Option<Vec<usize>> {
    let tools: Vec<Option<&str>> = tools.iter().map(|t| Some(*t)).collect();
    let cuts = vec![true; tools.len()];
    tool_by_tool(&tools, &cuts, |i, j| {
        meets.contains(&(i, j)) || meets.contains(&(j, i))
    })
}

#[test]
fn a_tool_that_comes_back_is_changed_to_once() {
    // Two pockets with one tool, each drilled with another, nowhere meeting
    // but each pocket with its own holes.
    let order = order(&["flat", "drill", "flat", "drill"], &[(0, 1), (2, 3)]);
    assert_eq!(order, Some(vec![0, 2, 1, 3]));
}

#[test]
fn what_depends_keeps_its_place() {
    // The second flat's cut meets the drilling before it: nothing moves.
    assert_eq!(order(&["flat", "drill", "flat"], &[(1, 2)]), None);
    // Every one meeting every other, as roughing, finishing and rest
    // machining over one part do.
    let all = [(0, 1), (0, 2), (1, 2), (0, 3), (1, 3), (2, 3)];
    assert_eq!(order(&["rough", "finish", "rough", "finish"], &all), None);
}

#[test]
fn one_tools_operations_keep_their_order() {
    // Nothing meets, yet each tool's own stay in the order listed.
    let order = order(&["a", "b", "a", "b", "a"], &[]).unwrap();
    assert_eq!(order, vec![0, 2, 4, 1, 3]);
}

/// One listed last can change the order of those before it: here they gain
/// nothing by being cut tool by tool until it is there.
#[test]
fn one_listed_last_can_reorder_those_before_it() {
    assert_eq!(order(&["a", "b", "a", "a"], &[(1, 3)]), None);
    assert_eq!(
        order(&["a", "b", "a", "a", "b"], &[(1, 3)]),
        Some(vec![0, 2, 1, 4, 3])
    );
}

#[test]
fn grouping_again_changes_nothing() {
    let tools = ["a", "b", "c", "a", "b", "c", "a"];
    let meets = [(1, 5), (2, 3)];
    let first = order(&tools, &meets).unwrap();
    let again: Vec<&str> = first.iter().map(|&i| tools[i]).collect();
    // The same relation, between the operations in their new places.
    let place = |i: usize| first.iter().position(|&k| k == i).unwrap();
    let moved: Vec<(usize, usize)> = meets.iter().map(|&(i, j)| (place(i), place(j))).collect();
    assert_eq!(super::tests::order(&again, &moved), None);
}

#[test]
fn an_operation_that_cuts_nothing_changes_no_tool() {
    let tools = [Some("a"), Some("b"), Some("a")];
    // The one between is turned off: listed, the tool changes nowhere.
    assert_eq!(
        tool_by_tool(&tools, &[true, false, true], |_, _| false),
        None
    );
}

#[test]
fn moved_up_names_each_op_cut_before_one_listed_before_it() {
    assert_eq!(moved_up(&[0, 2, 1, 3]), vec![(2, Some(0))]);
    assert_eq!(moved_up(&[0, 2, 4, 1, 3]), vec![(2, Some(0)), (4, Some(2))]);
    assert_eq!(moved_up(&[1, 0]), vec![(1, None)]);
    assert!(moved_up(&[0, 1, 2]).is_empty());
}

#[test]
fn a_reach_holds_the_tool_round_its_passes_and_what_they_close_round() {
    let grid = Grid::over(DVec2::ZERO, DVec2::splat(100.0));
    // A square ring round the middle, 10 mm down: the middle is cut free.
    let ring = [
        to(30.0, 30.0, -10.0),
        to(70.0, 30.0, -10.0),
        to(70.0, 70.0, -10.0),
        to(30.0, 70.0, -10.0),
        to(30.0, 30.0, -10.0),
    ];
    let reach = grid.reach(
        std::iter::once((DVec3::new(30.0, 30.0, -10.0), &ring[..])),
        0.0,
        3.0,
    );
    // Moves above the top cut nothing.
    let above = [to(90.0, 90.0, 5.0), to(95.0, 95.0, 5.0)];
    let nothing = grid.reach(
        std::iter::once((DVec3::new(90.0, 90.0, 5.0), &above[..])),
        0.0,
        3.0,
    );
    assert_eq!(nothing, Reach::Nowhere);
    // A hole in the middle, inside the ring, meets it; one in a corner does not.
    let hole = |x: f64, y: f64| {
        let down = [to(x, y, -5.0)];
        grid.reach(
            std::iter::once((DVec3::new(x, y, 1.0), &down[..])),
            0.0,
            3.0,
        )
    };
    assert!(reach.meets(&hole(50.0, 50.0)));
    assert!(reach.meets(&hole(25.0, 50.0)));
    assert!(!reach.meets(&hole(5.0, 95.0)));
    assert!(!reach.meets(&Reach::Nowhere));
    assert!(Reach::Anywhere.meets(&hole(5.0, 95.0)));
}
