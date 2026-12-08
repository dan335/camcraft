//! `camcraft picture`: a picture of a setup drawn with no window and no
//! graphics card, the same bytes however many threads the run worked on
//! (docs/command-line.md).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::{camcraft, scratch};

/// A file of the repository, from the root.
fn repo(path: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
        .to_string_lossy()
        .into_owned()
}

/// The picture drawn of `job` with `args` into `dir/name`, on `threads`
/// threads, which the run says it worked on: its bytes.
fn picture(job: &str, args: &[&str], dir: &Path, name: &str, threads: &str) -> Vec<u8> {
    let out: PathBuf = dir.join(name);
    let mut all = vec![
        "--threads",
        threads,
        "picture",
        job,
        "-o",
        out.to_str().unwrap(),
    ];
    all.extend_from_slice(args);
    let run = camcraft(&all);
    assert_eq!(
        run.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.stdout.is_empty());
    // Given as many threads as it asked for: one rather than eight proves
    // nothing where a run was held to fewer.
    let log = String::from_utf8_lossy(&run.stderr);
    let worked = format!("worked on {threads} thread(s)");
    assert!(log.contains(&worked), "{worked} not in {log}");
    std::fs::read(&out).unwrap()
}

/// How many colours the drawing in a PNG holds, and how many of its pixels
/// are not the background, its top left one's: the drawing being the rows
/// above the legend's strip, which starts on the first row whose left edge,
/// a margin in the drawing, is not the background.
fn colours_and_covered(bytes: &[u8]) -> (usize, usize) {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let width = info.width as usize;
    let pixels: Vec<[u8; 3]> = buf[..info.buffer_size()].as_chunks::<3>().0.to_vec();
    let background = pixels[0];
    let drawing: Vec<[u8; 3]> = pixels
        .chunks_exact(width)
        .take_while(|row| row[0] == background)
        .flatten()
        .copied()
        .collect();
    assert!(drawing.len() < pixels.len(), "no legend");
    let colours: BTreeSet<[u8; 3]> = drawing.iter().copied().collect();
    let covered = drawing.iter().filter(|p| **p != background).count();
    (colours.len(), covered)
}

/// Not blank: shades of more than one colour, and a good share of it
/// covered. A square view of flat ground has few shades; one in iso, many.
fn drawn(bytes: &[u8], what: &str) {
    let (colours, covered) = colours_and_covered(bytes);
    assert!(colours > 8, "{what}: {colours} colours");
    assert!(covered > 100_000, "{what}: {covered} pixels covered");
}

/// The rail jig, drawn whole from above the front right, is not blank, and
/// is the same bytes drawn again and on one thread rather than eight.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_rail_jig_is_drawn_the_same_on_one_thread_and_eight() {
    let dir = scratch("picture_rail_jig");
    let job = repo("examples/rail-jig.camcraft");
    let eight = picture(&job, &[], &dir, "eight.png", "8");
    drawn(&eight, "rail jig");
    assert!(eight == picture(&job, &[], &dir, "again.png", "8"));
    assert!(eight == picture(&job, &[], &dir, "one.png", "1"));
}

/// Both setups of the two-sided job: the top from above, the bottom from
/// above and from underneath, each not blank, and the bottom from
/// underneath the same on one thread as on eight.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn both_sides_of_the_two_sided_job_are_drawn() {
    let dir = scratch("picture_two_sides");
    let job = repo("fixtures/jobs/two-sides.camcraft");
    let top = picture(&job, &["--setup", "top"], &dir, "top.png", "8");
    drawn(&top, "top");
    let bottom = picture(&job, &["--setup", "bottom"], &dir, "bottom.png", "8");
    drawn(&bottom, "bottom");
    let under = ["--setup", "bottom", "--view", "top", "--below"];
    let below = picture(&job, &under, &dir, "below.png", "8");
    drawn(&below, "bottom from below");
    assert!(below != bottom);
    assert!(below == picture(&job, &under, &dir, "below-one.png", "1"));
}

/// How many pixels of a PNG are the fixtures' violet: blue the most, red
/// over green.
fn violet(bytes: &[u8]) -> usize {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    buf[..info.buffer_size()]
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|[r, g, b]| b > r && r > g && *b > 100 && r - g > 20)
        .count()
}

/// The clamped job's setup, drawn from above, shows its fixtures when
/// nothing is asked, as the setup has some, and not when only the stock and
/// the paths are asked for.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_clamped_jobs_fixtures_are_drawn_unless_left_out() {
    let dir = scratch("picture_clamped");
    let job = repo("fixtures/jobs/clamped.camcraft");
    let shown = picture(&job, &["--view", "top"], &dir, "shown.png", "8");
    drawn(&shown, "clamped");
    let left = ["--view", "top", "--show", "stock,paths"];
    let without = picture(&job, &left, &dir, "without.png", "8");
    let (with, none) = (violet(&shown), violet(&without));
    assert!(with > 5000, "{with} pixels of the fixtures");
    assert!(
        none < with / 50,
        "{none} pixels of violet with no fixtures shown"
    );
}

/// A setup or an operation the job does not have is refused, naming those
/// it has; so is a view from below that is not from above or the corner.
#[test]
fn a_wrong_name_is_refused_with_the_names_there_are() {
    let dir = scratch("picture_wrong");
    let job = repo("fixtures/jobs/two-sides.camcraft");
    let out = dir.join("x.png");
    let out = out.to_str().unwrap();
    let refused = |args: &[&str]| {
        let mut all = vec!["picture", job.as_str(), "-o", out];
        all.extend_from_slice(args);
        let run = camcraft(&all);
        assert_eq!(run.status.code(), Some(1));
        assert!(!Path::new(out).exists());
        String::from_utf8_lossy(&run.stderr).into_owned()
    };
    let err = refused(&["--setup", "side"]);
    assert!(
        err.contains("no setup called 'side': its setups are 'top', 'bottom'"),
        "{err}"
    );
    let err = refused(&["--setup", "top", "--operation", "drill"]);
    assert!(
        err.contains("no operation called 'drill': its operations are 'face', 'rough', 'walls'"),
        "{err}"
    );
    let err = refused(&["--view", "front", "--below"]);
    assert!(err.contains("--below goes with"), "{err}");
    let err = refused(&["--size", "10x10"]);
    assert!(err.contains("from 64 to 8192"), "{err}");
    let err = refused(&["--size", "1600x190"]);
    assert!(
        err.contains("1600 pixels wide is at least 254 high"),
        "{err}"
    );
}

/// A picture to be written into a folder that is not there is refused
/// before the setup is run, naming the folder.
#[test]
fn a_picture_with_nowhere_to_go_is_refused_before_the_run() {
    let dir = scratch("picture_nowhere");
    let job = repo("fixtures/jobs/two-sides.camcraft");
    let out = dir.join("nowhere").join("x.png");
    let run = camcraft(&["picture", &job, "-o", out.to_str().unwrap()]);
    assert_eq!(run.status.code(), Some(1));
    let err = String::from_utf8_lossy(&run.stderr);
    let folder = dir.join("nowhere");
    assert!(
        err.contains(&format!("there is no folder {}", folder.display())),
        "{err}"
    );
    assert!(!err.contains("checks passed"), "ran: {err}");
}
