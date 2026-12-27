//! The material is judged as the run's verdict judged it.

use camcraft_engine::run::LEFTOVER_LIMIT;
use camcraft_job::Job;

use super::*;
use camcraft_view::stock::stock_view::{Class, StockImage, classify, code};
use crate::test_jobs::run_setup_zero;

/// What the view's own tests judge a stock that is no metal by is the run's
/// limit for it.
#[test]
fn the_views_leftover_limit_is_the_runs() {
    assert_eq!(Judge::not_metal(0.1).leftover, LEFTOVER_LIMIT);
}

/// The app judges material left by the run's own limit, as the verifier
/// counts it (CC206) and the command line's picture colours it: in a steel
/// stock 0.3 mm left over the part is left, and drawn deeper than the
/// faintest leftover; in a wood stock it is on the part.
#[test]
fn a_metal_counts_finer_leftover_than_wood() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (material, left) in [("steel", true), ("hardwood", false)] {
        let job: Job = crate::test_jobs::read(&format!(
            r#"
version = 3
[tools.flat]
kind = "flat"
diameter = 6.0
[[model]]
name = "part"
box = [20.0, 20.0, 5.0]
[[stock]]
name = "block"
kind = "around-models"
material = {{ kind = "{material}" }}
[[setup]]
name = "top"
models = ["part"]
stocks = ["block"]
[[setup.operation]]
name = "face"
strategy = "face"
tool = "flat"
"#
        ))
        .unwrap();
        let judge = judge_of(&run_setup_zero(&job, &repo).result);
        let class = classify(10.3, Some((10.0, -0.3)), judge);
        if left {
            assert!(judge.leftover < 0.3, "{material}: {}", judge.leftover);
            assert_eq!(class, Class::Leftover, "{material}");
            assert!(code(class, 0.3, judge.leftover) > code(class, 0.0, judge.leftover));
        } else {
            assert_eq!(judge.leftover, LEFTOVER_LIMIT, "{material}");
            assert_eq!(class, Class::OnPart, "{material}");
        }
    }
}

/// The picture agrees with the verdict: on a real run, the cells drawn red and
/// amber are exactly the columns the verifier counted as gouged and left over.
#[test]
fn the_picture_counts_what_the_verdict_counts() {
    let job: Job = crate::test_jobs::read(
            r#"
version = 3
tolerance = 0.1
[tools.flat]
kind = "flat"
diameter = 6.0
[[model]]
name = "hinge"
path = "fixtures/step/hinge_jig.step"
[[stock]]
name = "block"
kind = "around-models"
margin = [2.0, 2.0, 2.0]
[[setup]]
name = "top"
models = ["hinge"]
stocks = ["block"]
[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
tool = "flat"
passes = { stepdown = 4.0, stepover = 3.0, feed = 1800.0, stock_to_leave = { radial = 0.3, axial = 0.3 } }
"#,
        )
        .unwrap();
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let result = run_setup_zero(&job, &repo).result;

    let finished = result.keyframes.last().unwrap().unpack().unwrap();
    let image = StockImage::build_shaded(&finished, &result.part, judge_of(&result), None).0;
    assert_eq!(image.count(Class::Gouge) as u64, result.verify.gouged);
    assert_eq!(image.count(Class::Leftover) as u64, result.verify.leftover);
    assert!(
        result.verify.leftover > 0,
        "a roughing pass that leaves stock should leave some over the limit"
    );
    let compared =
        image.count(Class::Gouge) + image.count(Class::Leftover) + image.count(Class::OnPart);
    assert_eq!(compared as u64, result.verify.compared);
    assert_eq!(image.heights.len(), (image.nx * image.ny) as usize);
    assert_eq!(image.codes.len(), image.heights.len());
}
