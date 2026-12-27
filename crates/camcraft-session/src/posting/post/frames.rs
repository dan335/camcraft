//! One program of a whole setup held to its operations' own programs
//! ([decision 0074]): read back as a controller would, each operation's
//! motion in it is the motion of the program posted for that operation alone,
//! and what is written between two operations is exactly the frame the
//! decision gives, line for line.
//!
//! [decision 0074]: ../../../../../docs/decisions/0074-one-program-for-a-setup.md

use camcraft_core::job::{Coolant, SpindleDirection};
use camcraft_post::op::ProgramSpec;
use camcraft_post::profile::{Profile, ToolChangeStyle};
use camcraft_post::readback::{self, Action, Motion, Step};
use camcraft_post::work_zero::WorkZero;

use super::{Numbered, program, program_name, program_spec, setup_program, setup_program_name};

/// `line` without its block number.
fn bare(line: &str) -> &str {
    let Some(rest) = line.strip_prefix('N') else {
        return line;
    };
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    match rest.get(digits..).and_then(|r| r.strip_prefix(' ')) {
        Some(r) if digits > 0 => r,
        _ => line,
    }
}

/// The lines of `text`, without their block numbers.
fn lines(text: &str) -> Vec<&str> {
    text.lines().map(bare).collect()
}

/// The moves among `steps`, with their lines, from one.
fn moves(steps: &[Step]) -> Vec<(usize, &Motion)> {
    steps
        .iter()
        .filter_map(|s| match &s.action {
            Action::Move(m) => Some((s.line, m)),
            _ => None,
        })
        .collect()
}

/// The line, from one, the spindle is last stopped on: where what ends the
/// program begins.
fn last_stop(steps: &[Step]) -> usize {
    steps
        .iter()
        .rev()
        .find(|s| s.action == Action::SpindleOff)
        .map_or(usize::MAX, |s| s.line)
}

/// The words `S<rpm> M3` or `M4`.
fn spindle(spec: &ProgramSpec) -> String {
    let m = match spec.spin {
        SpindleDirection::Clockwise => "M3",
        SpindleDirection::CounterClockwise => "M4",
    };
    format!("S{} {m}", spec.rpm)
}

/// Exactly what is written between operation `a` and the next, `b`, of one
/// program for `profile`, block numbers left off, with `plane` in force
/// before it: `a`'s coolant off; `b`'s comment; for another tool, or the
/// spindle turned the other way, the spindle stopped (the plane put back to
/// `G17` first); the safe retract, always; for another tool, the tool change,
/// by `M6`, the only style a program of several tools is written in;
/// the work offset where it is another tool's or another offset; the spindle
/// started where it was stopped or its speed differs; and `b`'s coolant on.
fn frame(profile: &Profile, a: &ProgramSpec, b: &ProgramSpec, plane: &str) -> Vec<String> {
    let mut f = Vec::new();
    if a.coolant != Coolant::Off {
        f.push("M9".to_string());
    }
    f.push(profile.comment(&format!(
        "{} - {} - T{} G{}",
        b.op_name, b.strategy, b.tool, b.wcs
    )));
    let change = a.tool != b.tool;
    let stop = change || a.spin != b.spin;
    if stop {
        if plane != "G17" {
            f.push("G17".to_string());
        }
        f.push("M5".to_string());
    }
    f.extend(profile.safe_retract.iter().cloned());
    if change {
        match profile.tool_change {
            ToolChangeStyle::M6 => {
                if !b.tool_comment.is_empty() {
                    f.push(profile.comment(&b.tool_comment));
                }
                f.push(format!("T{} M6", b.tool));
            }
            // Refused before it is written (decision 0111).
            ToolChangeStyle::Pause | ToolChangeStyle::None => {
                unreachable!("a change of tool inside a program for {}", profile.name)
            }
        }
    }
    if change || a.wcs != b.wcs {
        f.push(format!("G{}", b.wcs));
    }
    if stop || a.rpm != b.rpm {
        f.push(spindle(b));
    }
    match b.coolant {
        Coolant::Off => {}
        Coolant::Mist => f.push("M7".to_string()),
        Coolant::Flood => f.push("M8".to_string()),
    }
    f
}

/// The plane last selected in `lines`.
fn plane_in<'l>(lines: &[&'l str]) -> &'l str {
    lines
        .iter()
        .rev()
        .find_map(|l| {
            l.split_whitespace()
                .rev()
                .find(|w| matches!(*w, "G17" | "G18" | "G19"))
        })
        .unwrap_or("G17")
}

/// The operations that were made of a setup whose files are named after
/// `setup`, `operations`, posted for `profile` at work offset `wcs` as one
/// program and each alone, compared as the module says. How many moves were
/// compared, none where `profile` cannot change tools inside a program and
/// the setup cuts with several; it panics, saying where, at the first
/// difference.
pub(crate) fn one_program_is_its_operations(
    setup: &str,
    wcs: u8,
    zero: &WorkZero,
    operations: &[Numbered<'_>],
    profile: &Profile,
) -> usize {
    let made: Vec<(usize, &Numbered<'_>)> = operations
        .iter()
        .enumerate()
        .filter(|(_, op)| op.made.has_paths())
        .collect();
    if made.is_empty() {
        return 0;
    }
    let ops: Vec<&Numbered<'_>> = made.iter().map(|&(_, op)| op).collect();
    let name = setup_program_name(setup);
    // A post that cannot change tools inside a program has no one program
    // for a setup of several tools (decision 0111): nothing to compare.
    let (one, _) = match setup_program(&ops, wcs, zero, profile, &name) {
        Ok(one) => one,
        Err(crate::SessionError::NoToolChange { .. }) => return 0,
        Err(e) => panic!("setup '{setup}' for {}: {e}", profile.name),
    };
    let whose = format!("setup '{setup}' as one program for {}", profile.name);
    let one_lines = lines(&one);
    let one_steps = readback::read(&one).unwrap();
    let one_moves = moves(&one_steps);
    let specs: Vec<ProgramSpec> = ops
        .iter()
        .map(|op| program_spec(op, wcs, zero, profile))
        .collect();

    // Where each operation begins: its comment, from one.
    let mut starts = Vec::new();
    let mut from = 0;
    for s in &specs {
        let c = profile.comment(&format!(
            "{} - {} - T{} G{}",
            s.op_name, s.strategy, s.tool, s.wcs
        ));
        let at = one_lines
            .iter()
            .skip(from)
            .position(|l| *l == c)
            .unwrap_or_else(|| panic!("{whose}: no {c} after line {from}"))
            + from;
        starts.push(at + 1);
        from = at + 1;
    }
    let end = last_stop(&one_steps);

    let mut compared = 0;
    let mut last_line = 0;
    let mut last_alone: Option<String> = None;
    for (n, &(k, op)) in made.iter().enumerate() {
        let alone_name = program_name(setup, k, &op.name);
        let (alone, _) = program(op, wcs, zero, profile, &alone_name).unwrap();
        let alone_steps = readback::read(&alone).unwrap();
        let alone_end = last_stop(&alone_steps);
        let mine: Vec<(usize, &Motion)> = moves(&alone_steps)
            .into_iter()
            .filter(|(l, _)| *l < alone_end)
            .collect();
        let lo = starts[n];
        let hi = starts.get(n + 1).copied().unwrap_or(end);
        let theirs: Vec<(usize, &Motion)> = one_moves
            .iter()
            .copied()
            .filter(|(l, _)| (lo..hi).contains(l))
            .collect();
        let at = format!("{whose}, operation '{}'", op.name);
        assert_eq!(mine.len(), theirs.len(), "{at}: another number of moves");
        let (Some(&(first, _)), Some(&(last, _))) = (theirs.first(), theirs.last()) else {
            continue;
        };

        // Coming to the operation's start: up to the first move that ends
        // where every axis is known. Each move after it the same, from where
        // it starts.
        let arrived = |ms: &[(usize, &Motion)]| {
            ms.iter()
                .position(|(_, m)| m.to.iter().all(Option::is_some))
                .map_or(ms.len(), |i| i + 1)
        };
        let (came, went) = (arrived(&mine), arrived(&theirs));
        assert_eq!(came, went, "{at}: comes to its start in other moves");
        for ((la, a), (lb, b)) in mine.iter().zip(&theirs).skip(came) {
            assert_eq!(a, b, "{at}: line {la} alone and line {lb} in one differ");
        }
        // Coming to its start, each move to the same place at the same feed;
        // where it starts from may be known in one and not alone. Only after
        // the same tool, where nobody has had the machine, does a profile
        // that stops for a tool come across at the top first and then down,
        // where alone it comes down to the height it crosses at, then
        // across.
        let same_tool = n > 0 && specs[n - 1].tool == specs[n].tool;
        let same_way = |a: &Motion, b: &Motion| a.to == b.to && a.feed == b.feed && a.arc == b.arc;
        if !same_tool || profile.tool_change != ToolChangeStyle::Pause {
            for ((la, a), (lb, b)) in mine.iter().zip(&theirs).take(came) {
                assert!(
                    same_way(a, b),
                    "{at}: line {la} alone and line {lb} in one come to its start otherwise"
                );
            }
        } else {
            let start = theirs[went - 1].1.to;
            assert_eq!(mine[came - 1].1.to, start, "{at}: comes to another start");
            assert_eq!(went, 2, "{at}: comes to its start in {went} moves");
            let (across, down) = (theirs[0].1, theirs[1].1);
            assert!(
                across.from[2].is_none()
                    && across.to[0] == start[0]
                    && across.to[1] == start[1]
                    && across.feed.is_none()
                    && down.feed.is_none(),
                "{at}: does not come across at the top and then down"
            );
        }

        // What comes before it: the head of its own program, or the frame
        // between the last operation and it.
        let one_before: Vec<String> = one_lines[last_line..first - 1]
            .iter()
            .map(|l| (*l).to_string())
            .collect();
        // The list of tools names the one tool alone, and every one in one
        // program.
        let after_tools = |head: Vec<String>, tools: usize| -> Vec<String> {
            let at = head
                .iter()
                .position(|l| *l == profile.comment("Tools"))
                .unwrap_or_else(|| panic!("{at}: lists no tools"));
            let (before, listed) = head.split_at(at);
            [before, listed.get(tools + 1..).unwrap_or_default()].concat()
        };
        if n == 0 {
            let alone_lines = lines(&alone);
            let head: Vec<String> = alone_lines[..mine[0].0 - 1]
                .iter()
                .map(|l| l.replace(&profile.escaped(&alone_name), &profile.escaped(&name)))
                .collect();
            let tools: std::collections::BTreeSet<u32> = specs.iter().map(|s| s.tool).collect();
            assert_eq!(
                after_tools(one_before, tools.len()),
                after_tools(head, 1),
                "{at}: begins otherwise"
            );
        } else {
            let plane = plane_in(&one_lines[..last_line]);
            let want = frame(profile, &specs[n - 1], &specs[n], plane);
            assert_eq!(
                one_before,
                want,
                "{at}: lines {}..{} between it and the last",
                last_line + 1,
                first - 1
            );
        }
        compared += mine.len();
        last_line = last;
        last_alone = Some(alone);
    }

    // What ends it: the end of the last operation's own program.
    if let Some(alone) = last_alone {
        let alone_lines = lines(&alone);
        let alone_steps = readback::read(&alone).unwrap();
        let alone_end = last_stop(&alone_steps);
        let alone_last = moves(&alone_steps)
            .into_iter()
            .rev()
            .find(|(l, _)| *l < alone_end)
            .map(|(l, _)| l)
            .unwrap();
        assert_eq!(
            one_lines[last_line..],
            alone_lines[alone_last..],
            "{whose}: ends otherwise than its last operation's own program"
        );
    }
    compared
}
