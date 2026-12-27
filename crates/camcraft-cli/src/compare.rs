//! `camcraft compare`: another program cut from the same stock as one of a
//! job's operations, and compared with camcraft's own.

use camcraft_session::files::fs::job_dir;
use camcraft_session::runs::report::{self, ComparedReport, Document};
use camcraft_session::{Store, load_models, models_of, run_setups};
use camcraft_toolpath::threads::Threads;

use crate::args::CompareArgs;
use crate::{
    Fallible, check_programs, explain, log_run, operation_named, read_job_saying, report_checks,
    setup_named,
};

/// Run the setup `args` name, cut each program given from the material
/// before its operation, and print or add to `doc` how the two compare.
pub fn compare(
    args: CompareArgs,
    threads: &Threads,
    doc: &mut Option<Document>,
) -> Fallible<usize> {
    let job = read_job_saying(&args.job)?;
    let job_dir = job_dir(&args.job);
    let setup = setup_named(&job, args.setup.as_deref())?;
    let spec = job.setups.get(setup).ok_or("the job has no setups")?;
    // Each operation named and each program read before anything is run.
    let pairs: Vec<(String, String)> = args
        .programs
        .iter()
        .map(|p| {
            let (op, path) = p
                .split_once('=')
                .ok_or_else(|| format!("'{p}' is not OPERATION=PROGRAM"))?;
            operation_named(spec, op)?;
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
            Ok::<_, Box<dyn std::error::Error>>((op.to_string(), text))
        })
        .collect::<Result<_, _>>()?;

    // Its models and those of every setup it starts from.
    let needed = job.run_order(&[setup])?;
    let loaded = threads
        .install(|| load_models(&job, &job_dir, &needed))
        .map_err(explain)?;
    let models = models_of(&loaded);
    // For the machine of the first NC program that writes it, and compared
    // with its program as that one posts it; after every setup it starts
    // from.
    let machine = job.first_machine(setup).map(str::to_string);
    let mut runs = run_setups(
        &job,
        &[setup],
        &|_| vec![machine.clone()],
        &models,
        (threads, &|_| {}),
        &mut Store::default(),
        &mut log_run,
    )?;
    check_programs(&job, &job_dir, None, &mut runs);
    if let Some(doc) = doc.as_mut() {
        for ((i, _), ran) in &runs {
            doc.setups
                .push(report::setup_report(&job, *i, ran, *i == setup));
        }
    }
    let ran = runs
        .into_iter()
        .find(|((i, _), _)| *i == setup)
        .map(|(_, ran)| ran)
        .ok_or("the setup did not run")?;
    let name = spec.name.as_str();
    report_checks(&format!("setup {name}"), &ran.checks);

    let tolerance = args.tolerance.unwrap_or(job.tolerance);
    let mut out = String::new();
    for (op, text) in &pairs {
        let c = camcraft_session::posting::compare::compare(
            &job, setup, &job_dir, &ran, op, text, tolerance,
        )?;
        let compared = report::compared_report(name, &c, tolerance);
        match doc.as_mut() {
            Some(doc) => doc.compared.push(compared),
            None => out.push_str(&table(&compared)),
        }
    }
    print!("{out}");
    // Compared all the same, a setup that did not pass is said as `job`
    // says it.
    if !ran.passed() {
        return Err(format!("setup {name} did not pass its checks").into());
    }
    Ok(0)
}

/// One operation's comparison, as the document gives it, as a table and a
/// map.
fn table(c: &ComparedReport) -> String {
    use std::fmt::Write as _;
    let (a, b) = (&c.camcraft, &c.other);
    let mut s = String::new();
    let _ = writeln!(s, "\n== {}", c.operation);
    let _ = writeln!(s, "{:<26}{:>14}{:>14}", "", "camcraft", "other");
    let mut row = |label: &str, x: String, y: String| {
        let _ = writeln!(s, "{label:<26}{x:>14}{y:>14}");
    };
    row("moves", a.moves.to_string(), b.moves.to_string());
    row("  of them arcs", a.arcs.to_string(), b.arcs.to_string());
    row(
        "fed, mm",
        format!("{:.1}", a.fed_mm),
        format!("{:.1}", b.fed_mm),
    );
    row(
        "rapid, mm",
        format!("{:.1}", a.rapid_mm),
        format!("{:.1}", b.rapid_mm),
    );
    row(
        "feeding, min",
        format!("{:.2}", a.feeding_s / 60.0),
        format!("{:.2}", b.feeding_s / 60.0),
    );
    row("plunges", a.plunges.to_string(), b.plunges.to_string());
    row("lifts at rapid", a.lifts.to_string(), b.lifts.to_string());
    row(
        "lowest Z",
        format!("{:.3}", a.lowest_z_mm),
        format!("{:.3}", b.lowest_z_mm),
    );
    row(
        "removed, mm3",
        format!("{:.0}", a.removed_mm3),
        format!("{:.0}", b.removed_mm3),
    );
    row(
        "left on the part, mm3",
        format!("{:.0}", a.left_on_part_mm3),
        format!("{:.0}", b.left_on_part_mm3),
    );
    row("gouged columns", a.gouged.to_string(), b.gouged.to_string());
    row(
        "  deepest, mm",
        format!("{:.3}", a.deepest_gouge_mm),
        format!("{:.3}", b.deepest_gouge_mm),
    );
    row(
        "rapids into the stock",
        a.rapid_contacts.to_string(),
        b.rapid_contacts.to_string(),
    );
    // A share of the columns cut, in percent; counts past four billion read
    // as that many, which a grid never holds.
    let share = |n: usize| {
        let count = |n: usize| f64::from(u32::try_from(n).unwrap_or(u32::MAX));
        if c.columns_cut == 0 {
            0.0
        } else {
            100.0 * count(n) / count(c.columns_cut)
        }
    };
    let _ = writeln!(
        s,
        "columns cut {} at {:.3} mm: alike within {} mm {:.1}%, camcraft lower {:.1}% \
         (most {:.3}), other lower {:.1}% (most {:.3})",
        c.columns_cut,
        c.pitch_mm,
        c.tolerance_mm,
        share(c.alike),
        share(c.camcraft_lower),
        c.camcraft_lower_most_mm,
        share(c.other_lower),
        c.other_lower_most_mm
    );
    let [p50, p95, p99, most] = c.difference_mm;
    let _ = writeln!(
        s,
        "difference, mm: p50 {p50:.3}  p95 {p95:.3}  p99 {p99:.3}  most {most:.3}"
    );
    let _ = writeln!(s, "map (. alike, + camcraft lower, x other lower, # both):");
    for line in &c.map {
        let _ = writeln!(s, "  |{line}|");
    }
    s
}
