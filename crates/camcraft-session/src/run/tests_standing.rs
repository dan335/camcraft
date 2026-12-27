//! Heights and work zero measured on the stock as it stands (decision 0108),
//! on two public jobs: a block faced, turned over onto the faced side and
//! cut out (`fixtures/jobs/turned-over.camcraft`); and a setup zeroed on the
//! stock's top and posted one program for each operation, the first of
//! which faces that top away (`fixtures/jobs/zero-per-program.camcraft`).
//! Each is measured on what the simulator left and on the posted programs,
//! not on what the checks say.

use std::path::{Path, PathBuf};

use camcraft_core::control::Control;
use camcraft_core::job::Job;
use camcraft_core::threads::Threads;

use super::*;
use crate::{load_models, models_of, plan_posting, read_job};

/// A job in `fixtures/jobs/`, its folder.
fn fixture_job(name: &str) -> (Job, PathBuf) {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/jobs")
        .join(name);
    (read_job(&file).unwrap(), crate::files::fs::job_dir(&file))
}

/// Every setup of `job`, in `dir`, run for `machine`, each from the ones it
/// starts from, in order.
fn run_all(job: &Job, dir: &Path, machine: &str) -> Vec<Ran> {
    let threads = Threads::all().unwrap();
    let all: Vec<usize> = (0..job.setups.len()).collect();
    let loaded = threads.install(|| load_models(job, dir, &all)).unwrap();
    let models = models_of(&loaded);
    let mut ran: Vec<Ran> = Vec::new();
    for index in all {
        let from: Vec<&Ran> = job
            .starts(index)
            .unwrap()
            .into_iter()
            .map(|i| &ran[i])
            .collect();
        let one = run_setup_from(
            job,
            (index, Some(machine)),
            &models,
            &[],
            (LaidOut::Nothing, &from),
            &Control::new(job.setups[index].operations.len()),
            &threads,
            &mut |_| {},
        )
        .unwrap();
        ran.push(one);
    }
    ran
}

/// Each program `job`'s NC program on `machine` writes of `ran`, by file
/// name, with its text.
fn posted(job: &Job, dir: &Path, machine: &str, ran: &[Ran]) -> Vec<(String, String)> {
    let outputs: Vec<_> = job
        .outputs
        .iter()
        .filter(|o| o.machine == machine)
        .collect();
    let runs = |i: usize, _: Option<&str>| ran.get(i);
    plan_posting(job, &outputs, &runs, dir, Some(Path::new("programs")), None)
        .unwrap()
        .programs
        .into_iter()
        .map(|p| {
            let name = p.path.file_name().unwrap().to_string_lossy().into_owned();
            (name, p.text)
        })
        .collect()
}

/// Every Z a line of `program` moves to, in its own coordinates: the
/// moves G28 makes, measured from where the tool is, left out.
fn zs(program: &str) -> Vec<f64> {
    program
        .lines()
        .filter(|l| !l.starts_with('(') && !l.contains("G28") && !l.contains("G53"))
        .flat_map(|l| l.split_whitespace())
        .filter_map(|w| w.strip_prefix('Z')?.parse::<f64>().ok())
        .collect()
}

/// The stock's top at the setup point `(x, y)`, from what the simulator
/// left at keyframe `k` of `ran`.
fn top_at(ran: &Ran, k: usize, x: f64, y: f64) -> f64 {
    let stock = ran.result.keyframes[k].unpack().unwrap();
    stock.height_at(x, y).unwrap()
}

/// Turned over onto the side the top setup faced, the block is as thick as
/// the simulator left it, not as bought; the bottom setup's zero, on the
/// top of the stock, says so, and its cut-out goes 0.2 mm under the block
/// as it stands, the tabs it leaves standing in it. Before decision 0108 it
/// said 24 mm and went to Z-24.2, 4.2 mm into the bed, its tabs in air.
#[test]
fn a_block_turned_over_is_cut_as_thick_as_it_stands() {
    let (job, dir) = fixture_job("turned-over.camcraft");
    let ran = run_all(&job, &dir, "router");
    let top = &ran[0].result;
    // How thick the simulator left the block: its top in the margin round
    // the part, after the face, over the block's bottom as bought.
    let block = top.stocks[0];
    let corner = block.min.truncate() + glam::DVec2::splat(3.0);
    let thick = top_at(&ran[0], 1, corner.x, corner.y) - block.min.z;
    assert!((thick - 20.0).abs() < 0.01, "{thick}");
    assert!((block.max.z - block.min.z - 24.0).abs() < 1e-9);

    let programs = posted(&job, &dir, "router", &ran);
    let (_, bottom) = programs.iter().find(|(n, _)| n == "bottom.nc").unwrap();
    assert!(
        bottom.contains("(Z0 is the top of the stock, 20 mm above the bed. Touch off Z on the top of the stock.)"),
        "{}",
        &bottom[..600.min(bottom.len())]
    );
    // Zeroed on its top, the bed is at -thick: the cut-out goes 0.2 under.
    let z = zs(bottom);
    let lowest = z.iter().copied().fold(f64::INFINITY, f64::min);
    assert!((lowest + thick + 0.2).abs() < 0.01, "lowest Z {lowest}");
    // Its tabs, 2 mm high, stand in the block: their tops 1.8 mm over the bed.
    let tab = lowest + 2.0;
    assert!(tab > -thick, "tab top {tab}, bed {}", -thick);
    assert!(
        z.iter().any(|v| (v - tab).abs() < 0.005),
        "no move along the tabs' tops at Z{tab}"
    );

    // The bottom setup says the block as it stands: 20 mm, its top where
    // it was bought, its bottom 4 mm up.
    let bottom_run = &ran[1].result;
    let stands = bottom_run.standing[0].unwrap();
    assert!(
        (stands.max.z - stands.min.z - thick).abs() < 0.01,
        "{stands:?}"
    );
    assert_eq!(bottom_run.heights.stock_bottom, stands.min.z);
    assert!(ran[1].passed(), "{:?}", ran[1].checks.failure_lines());
}

/// Zeroed on the bed under the block turned over, the facing of its new
/// top cuts from the top as it stands down to the part, not 2 mm above the
/// block in the air (before decision 0108 the part came out 2 mm thick).
#[test]
fn a_block_turned_over_and_zeroed_on_the_bed_is_faced_where_it_stands() {
    let (mut job, dir) = fixture_job("turned-over.camcraft");
    // 2 mm over and 2 mm under the part, the zero on the bed.
    for stock in &mut job.layouts[0].stocks {
        if let camcraft_core::job::StockSpec::AroundModels { margin, below, .. } = &mut stock.spec {
            *margin = [8.0, 8.0, 2.0];
            *below = 2.0;
        }
    }
    if let camcraft_core::job::Origin::BoxPoint { z, .. } = &mut job.setups[1].origin {
        *z = camcraft_core::job::Along::Min;
    }
    let mut face = job.setups[0].operations[0].clone();
    face.name = "face under".into();
    job.setups[1].operations.insert(0, face);
    let ran = run_all(&job, &dir, "router");
    let block = ran[0].result.stocks[0];
    let corner = block.min.truncate() + glam::DVec2::splat(3.0);
    let thick = top_at(&ran[0], 1, corner.x, corner.y) - block.min.z;
    assert!((thick - 22.0).abs() < 0.01, "{thick}");

    let programs = posted(&job, &dir, "router", &ran);
    let (_, bottom) = programs.iter().find(|(n, _)| n == "bottom.nc").unwrap();
    let facing: String = bottom
        .split("(face under - ")
        .nth(1)
        .and_then(|s| s.split("(cutout - ").next())
        .unwrap_or_else(|| panic!("no facing in\n{bottom}"))
        .to_string();
    let z = zs(&facing);
    let deepest = z.iter().copied().fold(f64::INFINITY, f64::min);
    // The part is 20 mm; the block stands 22 mm on the bed.
    assert!((deepest - 20.0).abs() < 0.01, "faced down to Z{deepest}");
    let cut = ran[1].result.operations[0].sim.removed_mm3;
    assert!(cut > 116.0 * 86.0 * 1.9, "removed {cut} mm3");
}

/// Posted one program for each operation on the mill, each program after
/// the face says where Z0 is against the top the face left and how to set
/// it, and CC257 says so; posted as one program on the router, the program
/// says it once, as before, and there is no CC257.
#[test]
fn programs_after_the_face_say_how_to_set_z_on_what_stands() {
    let (job, dir) = fixture_job("zero-per-program.camcraft");
    let mill = run_all(&job, &dir, "mill");
    // What the face left: its top in the margin round the part.
    let block = mill[0].result.stocks[0];
    let corner = block.min.truncate() + glam::DVec2::splat(3.0);
    let after = top_at(&mill[0], 1, corner.x, corner.y);
    assert!((after + 2.0).abs() < 0.01, "{after}");
    let bed = block.min.z;

    let programs = posted(&job, &dir, "mill", &mill);
    let names: Vec<&str> = programs.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "mill-top-01-face.nc",
            "mill-top-02-pockets.nc",
            "mill-top-03-drill.nc"
        ]
    );
    let first =
        "Z0 is the top of the stock, 22 mm above the bed. Touch off Z on the top of the stock.";
    assert!(programs[0].1.contains(first), "{}", programs[0].1);
    let later = format!(
        "Z0 is 2 mm above the top of the stock as it now stands, and 22 mm above the bed. \
         Earlier programs cut away the top that Z0 was on. Touch off Z on the top of the stock \
         and set Z to {}, or touch off on the bed and set Z to {}.",
        after.round(),
        bed.round()
    );
    for (name, text) in &programs[1..] {
        assert!(
            text.contains(&later),
            "{name}:\n{}",
            &text[..700.min(text.len())]
        );
        assert!(!text.contains(first), "{name}");
    }
    let cc257: Vec<_> = mill[0]
        .checks
        .groups
        .iter()
        .flat_map(|g| &g.findings)
        .filter(|f| f.code == "CC257")
        .collect();
    assert_eq!(cc257.len(), 1, "{cc257:?}");
    assert!(
        cc257[0]
            .message
            .contains("'mill-top-02-pockets' and 'mill-top-03-drill'")
    );

    let router = run_all(&job, &dir, "router");
    let programs = posted(&job, &dir, "router", &router);
    assert_eq!(programs.len(), 1);
    assert_eq!(programs[0].1.matches("Z0 is").count(), 1);
    assert!(programs[0].1.contains(first));
    assert!(
        !router[0]
            .checks
            .groups
            .iter()
            .flat_map(|g| &g.findings)
            .any(|f| f.code == "CC257")
    );
}

/// Where the programs before only cut into some of the top, a later one
/// says to touch off on a corner of it that is still uncut: the pockets
/// leave the stock's front left corner whole.
#[test]
fn a_program_after_a_pocket_touches_off_on_an_uncut_corner() {
    let (mut job, dir) = fixture_job("zero-per-program.camcraft");
    job.setups[0].operations.remove(0);
    let mill = run_all(&job, &dir, "mill");
    let block = mill[0].result.stocks[0];
    let corner = block.min.truncate() + glam::DVec2::splat(3.0);
    assert!(top_at(&mill[0], 1, corner.x, corner.y).abs() < 0.01);
    let programs = posted(&job, &dir, "mill", &mill);
    let (name, drill) = &programs[1];
    assert_eq!(name, "mill-top-02-drill.nc");
    assert!(
        drill.contains(
            "Z0 is the top of the stock, 22 mm above the bed. Earlier programs cut away part of \
             it. Touch off Z on the top of the stock at its front left corner, which is still \
             uncut."
        ),
        "{}",
        &drill[..700.min(drill.len())]
    );
    assert!(
        mill[0]
            .checks
            .groups
            .iter()
            .flat_map(|g| &g.findings)
            .any(|f| f.code == "CC257")
    );
}
