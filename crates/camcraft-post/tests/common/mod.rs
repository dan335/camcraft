//! What the post's integration tests share: one path exercising every move
//! role and every kind of arc, the program it is posted as, and three holes.

#![allow(dead_code, clippy::unwrap_used)]

use camcraft_job::{Coolant, SpindleDirection};
use camcraft_post::op::{DrillCycles, ProgramSpec};
use camcraft_post::profile::ProgramUnits;
use camcraft_toolpath::path::drilling::{DrillParams, Hole, drill, hole_facts};
use camcraft_toolpath::path::rate::FeedNumbers;
use camcraft_toolpath::path::toolpath::Arc;
use camcraft_toolpath::path::toolpath::{Entry, Linked, MoveRole, Toolpath};
use glam::{DVec3, dvec2, dvec3};

/// The build the tests' programs are posted by: fixed, so a program is the
/// same from one commit to the next, with a commit and a `+` to show how each
/// profile writes one.
pub const BUILD: &str = "1.2.3+0123abc";

/// A path exercising every move role the engine currently produces, plus the
/// coordinate cases that formatting gets wrong: negatives, a value that rounds, and
/// a move that changes only one axis.
pub fn fixture() -> Toolpath {
    let mut t = Toolpath::new();
    t.rapid_to(dvec3(0.0, 0.0, 25.0)).unwrap();
    t.rapid_to(dvec3(-12.3456, 7.5, 25.0)).unwrap();
    t.feed_to(dvec3(-12.3456, 7.5, 1.0), MoveRole::Plunge, 250.0)
        .unwrap();
    t.feed_to(dvec3(-12.3456, 7.5, -0.0001), MoveRole::Plunge, 250.0)
        .unwrap();
    t.feed_to(dvec3(10.0, 7.5, -0.0001), MoveRole::Cut, 1200.0)
        .unwrap();
    t.feed_to(dvec3(10.0, 9.5, -0.0001), MoveRole::Cut, 1200.0)
        .unwrap();
    // A quarter turn round a corner, level; a full turn of helix down; and a
    // quarter turn in a vertical plane, as a lead.
    t.arc_to(
        dvec3(12.0, 11.5, -0.0001),
        Arc {
            centre: dvec3(12.0, 9.5, -0.0001),
            axis: DVec3::Z,
            sweep: -std::f64::consts::FRAC_PI_2,
        },
        MoveRole::Cut,
        1200.0,
    )
    .unwrap();
    t.arc_to(
        dvec3(12.0, 11.5, -1.0),
        Arc {
            centre: dvec3(12.0, 9.5, 0.0),
            axis: DVec3::Z,
            sweep: std::f64::consts::TAU,
        },
        MoveRole::Ramp,
        400.0,
    )
    .unwrap();
    t.arc_to(
        dvec3(13.0, 11.5, -2.0),
        Arc {
            centre: dvec3(13.0, 11.5, -1.0),
            axis: DVec3::Y,
            sweep: -std::f64::consts::FRAC_PI_2,
        },
        MoveRole::Lead,
        1200.0,
    )
    .unwrap();
    t.feed_to(dvec3(10.0, 9.5, -2.5), MoveRole::Cut, 800.0)
        .unwrap();
    t.feed_to(dvec3(10.0, 9.5, 25.0), MoveRole::Retract, 900.0)
        .unwrap();
    t
}

pub fn spec() -> ProgramSpec {
    ProgramSpec {
        op_name: "finish".into(),
        strategy: "parallel".into(),
        tool: 3,
        tool_comment: "6mm ball (carbide)".into(),
        wcs: 54,
        rpm: 18000,
        spin: SpindleDirection::Clockwise,
        coolant: Coolant::Flood,
        units: ProgramUnits::Mm,
        drill: None,
        hole_dwell: None,
        work_zero: None,
    }
}

/// The three holes [`drilled`] drills, each 5 mm from its top down to -1.5.
pub fn holes() -> [Hole; 3] {
    let hole = |x: f64, y: f64| Hole {
        at: dvec2(x, y),
        top: 5.0,
        start: 5.0,
        bottom: -1.5,
        radius: 3.0,
        through: false,
    };
    [hole(10.0, 10.0), hole(30.0, 10.0), hole(-12.345, 40.0)]
}

/// The clearance height the holes are gone across at.
pub const CLEARANCE: f64 = 20.0;

/// [`holes`] drilled, `peck` deep at a time when it pecks, and linked as the
/// linker links them: from the clearance height down at rapid to each one's
/// R plane, down it and back up, and up again at rapid to go across. Each
/// hole is a pass that says which it is.
pub fn drilled(peck: Option<f64>) -> Toolpath {
    drilled_as(&DrillParams {
        peck,
        by_depth: None,
    })
}

/// [`holes`] drilled as `params` says, and linked as [`drilled`] links them.
pub fn drilled_as(params: &DrillParams) -> Toolpath {
    let feeds = FeedNumbers {
        plunge: 250.0,
        retract: 900.0,
        ..FeedNumbers::all(1000.0)
    };
    let mut t = Toolpath::new();
    for (i, h) in holes().iter().enumerate() {
        let start = t.len();
        if let Some(at) = t.end() {
            t.rapid_to(dvec3(at.x, at.y, CLEARANCE)).unwrap();
        }
        t.rapid_to(dvec3(h.at.x, h.at.y, CLEARANCE)).unwrap();
        t.rapid_to(dvec3(h.at.x, h.at.y, h.retract())).unwrap();
        t.join_from(start, Linked::Lifted(Entry::Plunge), hole_facts(i))
            .unwrap();
        let one = drill(&[*h], params).unwrap().written(&feeds).unwrap();
        t.append(one.moves().get(1..).unwrap()).unwrap();
    }
    let at = t.end().unwrap();
    t.rapid_to(dvec3(at.x, at.y, CLEARANCE)).unwrap();
    t
}

/// Three holes, drilled as canned cycles on a controller that takes them: across
/// to the first at the clearance height, one line a hole returning there, then
/// G80. The holes are the passes of [`drilled`].
pub fn drilling(peck: Option<f64>, dwell: Option<f64>) -> ProgramSpec {
    ProgramSpec {
        op_name: "holes".into(),
        strategy: "drill".into(),
        tool: 4,
        tool_comment: "6mm drill".into(),
        coolant: Coolant::Off,
        drill: Some(DrillCycles {
            peck,
            dwell,
            feed: 250.0,
            clearance: CLEARANCE,
        }),
        ..spec()
    }
}
