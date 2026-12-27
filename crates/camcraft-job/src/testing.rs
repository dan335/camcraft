//! A job the tests share, here and in the crates above. Built always, so that
//! this crate is built one way whatever asks for it; for tests alone.

use crate::StrategySpec;

/// Drilling pecking by `peck`, the rest as a job file that gives none has
/// it.
pub const fn drilling(peck: Option<f64>) -> StrategySpec {
    StrategySpec::Drill {
        peck,
        dwell: None,
        peck_by_depth: false,
        break_through: None,
        spot: None,
    }
}

/// A dome, roughed in Z levels leaving stock with a flat mill, then finished with
/// a ball in parallel passes; traverses 6 mm over the stock. Its model is called
/// `dome`, for the tests to supply.
pub const JOB: &str = r#"
version = 7
tolerance = 0.05

[tools.rough]
kind = "flat"
diameter = 6.0

[tools.finish]
kind = "ball"
diameter = 4.0

[[model]]
name = "dome"
path = "dome.stl"
units = "mm"

[[layout]]
name = "block"

[[layout.part]]
model = "dome"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [1.0, 1.0, 2.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "block"

[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
tool = "rough"
passes = { stepdown = 2.5, stepover = 3.0, feed = 1800.0, stock_to_leave = { radial = 0.5, axial = 0.5 } }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }

[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "finish"
passes = { stepover = 0.8, feed = 2000.0 }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }
"#;

/// The job `text` says, read as a job file is: one of an older format taken
/// through the migration's steps ([`crate::migrate`]), so a test whose
/// subject is not the format keeps the text it was written in. What is
/// wrong, as text.
pub fn try_read(text: &str) -> Result<crate::Job, String> {
    let mut file: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    crate::migrate::migrate(&mut file, &mut Vec::new()).map_err(|e| e.to_string())?;
    let text = toml::to_string(&file).map_err(|e| e.to_string())?;
    toml::from_str(&text).map_err(|e| e.to_string())
}

/// [`try_read`], of a job that reads.
#[allow(clippy::unwrap_used)]
pub fn read(text: &str) -> crate::Job {
    try_read(text).unwrap()
}
