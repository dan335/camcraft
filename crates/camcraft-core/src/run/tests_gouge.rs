//! Cuts into a part that the check of the finished material on its grid
//! (CC107) lets through, and that the check of the part itself ([`gouges`],
//! CC112) finds: each through the whole run, its program made by hand and
//! kept ([`Plan::Keep`]), so it is cut into the material and verified as any
//! operation's, on a small block and on a full sheet.
//!
//! The grid's verdict on each, with the pitch and budget it judged them to,
//! is in the simulation's documentation (`docs/simulation.md`, "What each
//! check can see"). Here the run's own agreement is held as everywhere a test
//! runs both ([`gouges_agree`]): a gouge the grid finds, the part's check
//! finds too.

use std::sync::{Arc, Mutex};

use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use camcraft_geom::topology::Body;
use glam::{DVec2, DVec3, dvec2, dvec3};

use super::pitch::sim_pitch;
use super::*;
use crate::job::{FaceDirection, Height, HeightRef, StockSpec};
use crate::path::toolpath::{Move, MoveKind, MoveRole, Toolpath};
use crate::testing::JOB;

/// The job's tolerance.
const TOLERANCE: f64 = 0.02;
/// A quarter-inch flat, the only tool.
const TOOL_DIAMETER: f64 = 6.35;
/// The plate's top; it stands on 0, 60 mm square from (20, 20).
const PLATE_TOP: f64 = 10.0;
/// How far a rib or a pin stands above the plate.
const FEATURE: f64 = 10.0;
/// The stock's top: above everything.
const STOCK_TOP: f64 = 25.0;
/// Where the tool goes between cuts: above the stock.
const ABOVE: f64 = STOCK_TOP + 5.0;

/// The stock the part is cut from.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Block {
    /// 100 mm square: the plate and 20 mm round it.
    Small,
    /// A full five by twelve foot sheet, the plate in its middle.
    Sheet,
}

impl Block {
    /// How much stock there is beside the plate, in X and Y.
    fn margin(self) -> DVec2 {
        match self {
            Block::Small => DVec2::splat(20.0),
            Block::Sheet => dvec2((1524.0 - 60.0) / 2.0, (3657.6 - 60.0) / 2.0),
        }
    }

    /// The grid the run simulates it on.
    fn grid(self) -> Grid {
        let m = self.margin();
        let origin = DVec2::splat(20.0) - m;
        let pitch = sim_pitch(TOLERANCE, DVec2::splat(60.0) + 2.0 * m, Some(TOOL_DIAMETER));
        Grid {
            origin,
            pitch,
            budget: TOLERANCE + pitch,
        }
    }
}

/// A full sheet's run holds a quarter of a gigabyte of material twice over:
/// one at a time.
static SHEET: Mutex<()> = Mutex::new(());

/// The grid a block is simulated on, and the budget it is verified to.
#[derive(Debug, Clone, Copy)]
struct Grid {
    origin: DVec2,
    pitch: f64,
    budget: f64,
}

impl Grid {
    /// The centre of the cell nearest `v` along X.
    fn on_cell(&self, v: f64) -> f64 {
        self.origin.x + ((v - self.origin.x) / self.pitch).round() * self.pitch
    }

    /// The centre of the cell nearest `v` along Y.
    fn on_row(&self, v: f64) -> f64 {
        self.origin.y + ((v - self.origin.y) / self.pitch).round() * self.pitch
    }
}

/// The job: the shared one's roughing, its tool a quarter-inch flat leaving
/// nothing, round a part whose top is `top`, from `block`.
fn job(block: Block, top: f64) -> Job {
    let mut job: Job = toml::from_str(JOB).unwrap();
    job.tolerance = TOLERANCE;
    job.setups[0].operations.retain(|op| op.name == "rough");
    job.tools.get_mut("rough").unwrap().diameter = TOOL_DIAMETER;
    let m = block.margin();
    job.layouts[0].stocks[0].spec = StockSpec::AroundModels {
        models: vec![],
        margin: [m.x, m.y, STOCK_TOP - top],
        below: 0.0,
    };
    job.setups[0].operations[0].passes.stock_to_leave = Default::default();
    job
}

/// A run, and each operation's program checked against the part.
struct Checked {
    result: SetupResult,
    gouges: Vec<Option<Gouges>>,
}

impl Checked {
    /// What the check of the part found of the one operation.
    fn incursion(&self) -> Incursion {
        self.gouges.iter().flatten().next().unwrap().into_part
    }

    /// The check of the part finds the cut, on the move the cut is.
    fn finds_it_at(&self, at: usize) {
        let found = self.incursion();
        assert!(
            found.found(),
            "not found: {found:?}, grid {:?}",
            self.result.verify
        );
        assert_eq!(found.first.map(|(i, _)| i), Some(at), "{found:?}");
    }
}

/// `part` laid out and run as `job` has it, `plans` saying what of each
/// operation to do, and checked.
fn checked(job: &Job, part: TriMesh, plans: &[Plan]) -> Checked {
    let body = Body::derived(part);
    let bodies: Bodies<'_> = [("dome", &body)].into_iter().collect();
    job.check_common().unwrap();
    job.check_setup(0).unwrap();
    let prepared = crate::setup::prepare(job, 0, &bodies).unwrap();
    let ops = job.setups[0].operations.len();
    let result = run_prepared_planned(
        job,
        0,
        None,
        &prepared,
        &bodies,
        plans,
        &Control::new(ops),
        &Threads::all().unwrap(),
        &mut |_| {},
    )
    .unwrap();
    let gouges = gouges_with(job, 0, &prepared, &bodies, &result).unwrap();
    gouges_agree(&result, &gouges);
    Checked { result, gouges }
}

/// `part`, its top `top`, cut from `block` by `path` alone, made by hand.
fn cut_by_hand(block: Block, (part, top): (TriMesh, f64), path: Toolpath) -> Checked {
    let _one = (block == Block::Sheet).then(|| SHEET.lock().unwrap_or_else(|e| e.into_inner()));
    let job = job(block, top);
    let op = &job.setups[0].operations[0];
    let spec = job.tool_for(op);
    let resolved = spec.map(|t| op.resolve(t, &job, None));
    let mut made = not_made(op, (resolved.as_ref(), spec), Made::Kept);
    made.path = Arc::new(path);
    let kept = Plan::Keep(Box::new(Kept {
        result: made,
        after: None,
    }));
    checked(&job, part, &[kept])
}

/// A move to `to`, `role`.
fn step(to: DVec3, role: MoveRole) -> Move {
    let feed = (role != MoveRole::Rapid).then_some(1000.0);
    Move {
        to,
        kind: MoveKind::Linear,
        role,
        feed,
    }
}

/// Passes along Y at each `(x, z)`, from off the plate to off it, each from
/// above the stock and back up: the first pass's cut is move 2.
fn passes_along_y(passes: &[(f64, f64)]) -> Toolpath {
    let mut path = Toolpath::new();
    for &(x, z) in passes {
        for m in [
            step(dvec3(x, -10.0, ABOVE), MoveRole::Rapid),
            step(dvec3(x, -10.0, z), MoveRole::Plunge),
            step(dvec3(x, 110.0, z), MoveRole::Cut),
            step(dvec3(x, 110.0, ABOVE), MoveRole::Retract),
        ] {
            path.push(m).unwrap();
        }
    }
    path
}

/// The move a pass's cut is, the first pass's.
const CUT: usize = 2;

/// A plate 60 mm square, its right edge at `edge`.
fn plate_to(edge: f64) -> TriMesh {
    synthetic::cuboid(dvec3(20.0, 20.0, 0.0), dvec3(edge, 80.0, PLATE_TOP))
}

/// The plate with `on` standing on it.
fn plate_with(on: &TriMesh) -> TriMesh {
    TriMesh::merged(&[&plate_to(80.0), on]).unwrap()
}

/// A rib `width` wide along Y on the plate, centred on the cell nearest
/// `x = 50`, cut straight through down to the plate.
fn rib_cut_through(block: Block, width: f64) -> Checked {
    let x = block.grid().on_cell(50.0);
    let rib = plate_with(&synthetic::cuboid(
        dvec3(x - width / 2.0, 30.0, PLATE_TOP),
        dvec3(x + width / 2.0, 70.0, PLATE_TOP + FEATURE),
    ));
    cut_by_hand(
        block,
        (rib, PLATE_TOP + FEATURE),
        passes_along_y(&[(x, PLATE_TOP)]),
    )
}

/// A square pin `side` across on the plate, centred on the cell nearest
/// `(50, 50)`, cut straight through down to the plate.
fn pin_cut_through(block: Block, side: f64) -> Checked {
    let grid = block.grid();
    let c = dvec2(grid.on_cell(50.0), grid.on_row(50.0));
    let pin = plate_with(&synthetic::cuboid(
        (c - side / 2.0).extend(PLATE_TOP),
        (c + side / 2.0).extend(PLATE_TOP + FEATURE),
    ));
    cut_by_hand(
        block,
        (pin, PLATE_TOP + FEATURE),
        passes_along_y(&[(c.x, PLATE_TOP)]),
    )
}

// 1. A rib on the plate, cut through to the plate.

#[test]
fn a_rib_half_the_budget_wide_cut_away_is_a_gouge_on_a_small_block() {
    rib_cut_through(Block::Small, Block::Small.grid().budget / 2.0).finds_it_at(CUT);
}

#[test]
fn a_rib_half_the_budget_wide_cut_away_is_a_gouge_on_a_sheet() {
    rib_cut_through(Block::Sheet, Block::Sheet.grid().budget / 2.0).finds_it_at(CUT);
}

#[test]
fn a_rib_the_budget_wide_cut_away_is_a_gouge_on_a_small_block() {
    rib_cut_through(Block::Small, Block::Small.grid().budget).finds_it_at(CUT);
}

#[test]
fn a_rib_the_budget_wide_cut_away_is_a_gouge_on_a_sheet() {
    rib_cut_through(Block::Sheet, Block::Sheet.grid().budget).finds_it_at(CUT);
}

#[test]
fn a_rib_four_budgets_wide_cut_away_is_a_gouge_on_a_small_block() {
    let cut = rib_cut_through(Block::Small, Block::Small.grid().budget * 4.0);
    cut.finds_it_at(CUT);
    assert!(cut.result.verify.gouged > 0, "{:?}", cut.result.verify);
}

#[test]
fn a_rib_four_budgets_wide_cut_away_is_a_gouge_on_a_sheet() {
    let cut = rib_cut_through(Block::Sheet, Block::Sheet.grid().budget * 4.0);
    cut.finds_it_at(CUT);
    assert!(cut.result.verify.gouged > 0, "{:?}", cut.result.verify);
}

/// The same half-millimetre rib, which the grid sees on a small block and
/// not on a sheet, is found on both.
#[test]
fn a_half_millimetre_rib_cut_away_is_a_gouge_on_a_small_block() {
    rib_cut_through(Block::Small, 0.5).finds_it_at(CUT);
}

#[test]
fn a_half_millimetre_rib_cut_away_is_a_gouge_on_a_sheet() {
    rib_cut_through(Block::Sheet, 0.5).finds_it_at(CUT);
}

// 2. A pin on the plate, cut through to the plate.

#[test]
fn a_pin_the_budget_across_cut_away_is_a_gouge_on_a_small_block() {
    pin_cut_through(Block::Small, Block::Small.grid().budget).finds_it_at(CUT);
}

#[test]
fn a_pin_the_budget_across_cut_away_is_a_gouge_on_a_sheet() {
    pin_cut_through(Block::Sheet, Block::Sheet.grid().budget).finds_it_at(CUT);
}

#[test]
fn a_pin_four_budgets_across_cut_away_is_a_gouge_on_a_small_block() {
    pin_cut_through(Block::Small, Block::Small.grid().budget * 4.0).finds_it_at(CUT);
}

#[test]
fn a_pin_four_budgets_across_cut_away_is_a_gouge_on_a_sheet() {
    pin_cut_through(Block::Sheet, Block::Sheet.grid().budget * 4.0).finds_it_at(CUT);
}

#[test]
fn a_half_millimetre_pin_cut_away_is_a_gouge_on_a_small_block() {
    pin_cut_through(Block::Small, 0.5).finds_it_at(CUT);
}

#[test]
fn a_half_millimetre_pin_cut_away_is_a_gouge_on_a_sheet() {
    pin_cut_through(Block::Sheet, 0.5).finds_it_at(CUT);
}

// 3. A cut into the plate's outer wall, within the budget of its edge.

/// The plate, its outer wall cut into by nine tenths of the grid's budget,
/// `depth` below its top: the wall halfway between two cells' centres, so
/// that the grid has one column of cells cut into, the one inside the wall.
fn wall_cut_into(block: Block, depth: f64) -> Checked {
    let grid = block.grid();
    let edge = grid.on_cell(80.0) + grid.pitch / 2.0;
    let into = grid.budget * 0.9;
    let x = edge + TOOL_DIAMETER / 2.0 - into;
    cut_by_hand(
        block,
        (plate_to(edge), PLATE_TOP),
        passes_along_y(&[(x, PLATE_TOP - depth)]),
    )
}

#[test]
fn a_cut_into_the_outer_wall_one_millimetre_down_is_a_gouge_on_a_small_block() {
    wall_cut_into(Block::Small, 1.0).finds_it_at(CUT);
}

#[test]
fn a_cut_into_the_outer_wall_ten_millimetres_down_is_a_gouge_on_a_small_block() {
    wall_cut_into(Block::Small, 10.0).finds_it_at(CUT);
}

#[test]
fn a_cut_into_the_outer_wall_one_millimetre_down_is_a_gouge_on_a_sheet() {
    wall_cut_into(Block::Sheet, 1.0).finds_it_at(CUT);
}

#[test]
fn a_cut_into_the_outer_wall_ten_millimetres_down_is_a_gouge_on_a_sheet() {
    wall_cut_into(Block::Sheet, 10.0).finds_it_at(CUT);
}

// 4. A shallow cut into the middle of the plate's top.

/// The plate's top cut `depth` deep along the middle.
fn top_cut_into(block: Block, depth: f64) -> Checked {
    cut_by_hand(
        block,
        (plate_to(80.0), PLATE_TOP),
        passes_along_y(&[(50.0, PLATE_TOP - depth)]),
    )
}

/// A tenth of a millimetre is five tolerances: found, as deep as it is past
/// the tolerance.
#[test]
fn a_tenth_of_a_millimetre_into_the_top_is_a_gouge_on_a_small_block() {
    let cut = top_cut_into(Block::Small, 0.1);
    cut.finds_it_at(CUT);
    assert!((cut.incursion().deepest - (0.1 - TOLERANCE)).abs() < 1e-9);
}

#[test]
fn a_tenth_of_a_millimetre_into_the_top_is_a_gouge_on_a_sheet() {
    let cut = top_cut_into(Block::Sheet, 0.1);
    cut.finds_it_at(CUT);
    assert!((cut.incursion().deepest - (0.1 - TOLERANCE)).abs() < 1e-9);
}

// 5. Following the part is clean to both checks; a gross gouge fails both.

/// The tool running on the plate's top, and down its outer wall beside it,
/// cuts nothing of the part; two millimetres into the top is a gouge to both
/// checks, the same depth.
fn follows_and_gouges(block: Block) {
    let edge = block.grid().on_cell(80.0) + block.grid().pitch / 2.0;
    let traced = cut_by_hand(
        block,
        (plate_to(edge), PLATE_TOP),
        passes_along_y(&[(50.0, PLATE_TOP), (edge + TOOL_DIAMETER / 2.0, 0.0)]),
    );
    assert!(
        traced.result.verify.is_clean(),
        "{:?}",
        traced.result.verify
    );
    let found = traced.incursion();
    assert!(!found.found(), "{found:?}");
    let deep = top_cut_into(block, 2.0);
    deep.finds_it_at(CUT);
    assert!((deep.result.verify.deepest_gouge_mm - 2.0).abs() < 1e-4);
    assert!((deep.incursion().deepest - (2.0 - TOLERANCE)).abs() < 1e-9);
}

#[test]
fn following_the_part_is_clean_and_a_gross_gouge_is_found_on_a_small_block() {
    follows_and_gouges(Block::Small);
}

#[test]
fn following_the_part_is_clean_and_a_gross_gouge_is_found_on_a_sheet() {
    follows_and_gouges(Block::Sheet);
}

// A through hole's edge, cut into.

/// A plate 40 mm square and 10 thick about the origin with a hole 10 across
/// through it, the tool plunged half way down the hole with its edge a fifth
/// of a millimetre into the wall: where the grid has no part beside the
/// wall's columns, so judges them against nothing, the part's check finds it.
#[test]
fn a_cut_into_a_through_holes_wall_is_a_gouge() {
    let plate = synthetic::plate_with_hole(20.0, 10.0, 5.0, 64);
    let mut job = job(Block::Small, 10.0);
    job.layouts[0].stocks[0].spec = StockSpec::AroundModels {
        models: vec![],
        margin: [5.0, 5.0, 2.0],
        below: 0.0,
    };
    let x = 5.0 - TOOL_DIAMETER / 2.0 + 0.2;
    let mut path = Toolpath::new();
    for m in [
        step(dvec3(x, 0.0, 15.0), MoveRole::Rapid),
        step(dvec3(x, 0.0, 5.0), MoveRole::Plunge),
        step(dvec3(x, 0.0, 15.0), MoveRole::Retract),
    ] {
        path.push(m).unwrap();
    }
    let op = &job.setups[0].operations[0];
    let spec = job.tool_for(op);
    let resolved = spec.map(|t| op.resolve(t, &job, None));
    let mut made = not_made(op, (resolved.as_ref(), spec), Made::Kept);
    made.path = Arc::new(path);
    let kept = Plan::Keep(Box::new(Kept {
        result: made,
        after: None,
    }));
    let cut = checked(&job, plate, &[kept]);
    cut.finds_it_at(1);
}

// The run's own operations: facing a plate with a rib down to the plate.

/// The plate with a rib `budgets` of the grid's budget wide on it, faced
/// down to the plate's top by a job with one facing operation: the run, and
/// the check of the part on it.
fn faced_through_a_rib(budgets: f64) -> Checked {
    let mut job: Job = toml::from_str(JOB).unwrap();
    job.setups[0].operations.retain(|op| op.name == "rough");
    let margin = 10.0;
    job.layouts[0].stocks[0].spec = StockSpec::AroundModels {
        models: vec![],
        margin: [margin, margin, 3.0],
        below: 0.0,
    };
    let op = &mut job.setups[0].operations[0];
    let diameter = job.tools[op.tool.as_ref().unwrap()].diameter;
    op.strategy = StrategySpec::Face {
        angle: 0.0,
        direction: FaceDirection::BothWays,
        pass_extension: None,
        stock_offset: 0.0,
        padding_left: 0.0,
        padding_right: 0.0,
        padding_front: 0.0,
        padding_back: 0.0,
    };
    op.passes.stepdown = Some(5.0);
    op.passes.stock_to_leave = Default::default();
    op.passes.stepover = 0.9 * diameter;
    op.heights.bottom = Some(Height {
        reference: HeightRef::Absolute,
        offset: PLATE_TOP,
    });
    job.validate().unwrap();
    // The stock is the plate's footprint and the margin, from its corner.
    let (origin, size) = (
        dvec2(20.0 - margin, 20.0 - margin),
        DVec2::splat(60.0 + 2.0 * margin),
    );
    let pitch = sim_pitch(job.tolerance, size, Some(diameter));
    let budget = job.tolerance + pitch;
    let x = origin.x + ((50.0 - origin.x) / pitch).round() * pitch;
    let width = budget * budgets;
    let part = plate_with(&synthetic::cuboid(
        dvec3(x - width / 2.0, 30.0, PLATE_TOP),
        dvec3(x + width / 2.0, 70.0, PLATE_TOP + FEATURE),
    ));
    let faced = checked(&job, part, &[]);
    assert_eq!(faced.result.verify_budget.to_bits(), budget.to_bits());
    faced
}

#[test]
fn facing_away_a_rib_the_budget_wide_fails_the_run() {
    let faced = faced_through_a_rib(1.0);
    assert!(faced.incursion().found(), "{:?}", faced.gouges);
}

#[test]
fn facing_away_a_rib_four_budgets_wide_fails_the_run() {
    let faced = faced_through_a_rib(4.0);
    assert!(faced.result.verify.gouged > 0, "{:?}", faced.result.verify);
    assert!(faced.incursion().found(), "{:?}", faced.gouges);
}
