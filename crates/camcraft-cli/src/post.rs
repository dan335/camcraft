//! `camcraft post`: one finishing operation described with flags, run as a
//! one-operation job and written.

use std::path::Path;

use camcraft_core::job::{Job as JobSpec, ModelDef, StrategySpec, ToolKind};
use camcraft_core::threads::Threads;
use camcraft_session::report::{self, Document};
use camcraft_session::{
    FinishSpec, Model, Models, Program, Store, load_model, load_profile, program, run_setups,
    single_operation, units_of,
};

use crate::args::{PostArgs, ToolArg, UnitArg};
use crate::{
    Fallible, check_gate, explain, log_measures, log_notes, log_run, report_checks, report_program,
    writable, write_to,
};

/// The model at `path`, in `units` where it does not say its own, its notes
/// logged.
fn load(path: &Path, units: Option<UnitArg>, tolerance: f64) -> Fallible<Model> {
    let units = units_of(units.map(UnitArg::length));
    let model = load_model(path, units, None, tolerance).map_err(explain)?;
    log_notes(None, &model);
    Ok(model)
}

/// The job `post` describes with flags, and its model, loaded.
fn flag_job(args: &PostArgs) -> Fallible<(JobSpec, Model)> {
    let model = load(&args.model, args.units, args.tolerance)?;
    let def = ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "model".into(),
        path: args.model.display().to_string(),
        units: args.units.map(UnitArg::length),
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    };
    let job = single_operation(&finish_spec(args)?, def);
    Ok((job, model))
}

/// Run the operation `args` describe and write its program, or say why not.
pub fn post(args: PostArgs, threads: &Threads, doc: &mut Option<Document>) -> Fallible<usize> {
    // The profile and where to write first: neither should cost a whole run.
    let profile = load_profile(&args.profile, None)?;
    writable(&args.out)?;
    let (job, model) = threads.install(|| flag_job(&args).map_err(|e| e.to_string()))?;
    log_measures(None, &model, job.unit, doc);
    let models: Models<'_> = [("model", &model)].into_iter().collect();
    // The one setup, run as `job` runs a setup.
    let machine = job.first_machine(0).map(str::to_string);
    let ran = run_setups(
        &job,
        &[0],
        &|_| vec![machine.clone()],
        &models,
        (threads, false),
        &mut Store::default(),
        &mut log_run,
    )?
    .into_iter()
    .find(|((i, _), _)| *i == 0)
    .map(|(_, ran)| ran)
    .ok_or("the setup did not run")?;
    report_checks("post", &ran.checks);
    if let Some(doc) = doc.as_mut() {
        doc.setups.push(report::setup_report(&job, 0, &ran, true));
    }
    // Written, or why not.
    let written = (|| -> Fallible<Program> {
        check_gate(
            &ran,
            args.force,
            "camcraft job with a job file and no --out, or open it in the app",
        )?;
        let op = ran
            .result
            .operations
            .first()
            .ok_or("the job produced no operation")?;
        let out = &args.out;
        let name = out
            .file_stem()
            .map_or_else(|| "camcraft".into(), |s| s.to_string_lossy().to_string());
        let setup = job.setups.first().ok_or("the job has no setup")?;
        let zero = camcraft_session::work_zero(&job, setup, &ran);
        let (text, report) = program(op, args.wcs, &zero, &profile, &name)?;
        write_to(out, &text)?;
        let written = Program {
            path: out.clone(),
            text,
            ops: vec![op.name.clone()],
            profile: profile.name.clone(),
            report,
            output: "post".into(),
            setup: ran.result.setup.clone(),
        };
        report_program(&written);
        Ok(written)
    })();
    if let Some(doc) = doc.as_mut() {
        let setup = ran.result.setup.clone();
        doc.programs.push(report::ProgramReport {
            name: "post".into(),
            post: args.profile.clone(),
            machine: None,
            setups: vec![setup],
            written: written.is_ok(),
            reason: written.as_ref().err().map(ToString::to_string),
            files: written
                .as_ref()
                .map(|p| vec![report::file_report(p, Path::new("."))])
                .unwrap_or_default(),
            removed: Vec::new(),
            standing: None,
            not_as_posted: Vec::new(),
        });
    }
    written?;
    Ok(ran.warnings.len() + ran.checks.failures().count())
}

/// The finishing operation that `post` describes with flags.
fn finish_spec(args: &PostArgs) -> Fallible<FinishSpec> {
    let mut strategy = args.strategy.spec()?;
    if let StrategySpec::Parallel { angle } = &mut strategy {
        *angle = args.angle;
    }
    Ok(FinishSpec {
        strategy,
        tool: match args.tool {
            ToolArg::Ball => ToolKind::Ball,
            ToolArg::Flat => ToolKind::Flat,
            ToolArg::Bullnose => ToolKind::Bullnose,
        },
        corner: args.corner,
        diameter: args.diameter,
        stepover: args.stepover,
        stepdown: args.stepdown,
        tolerance: args.tolerance,
        stock_radial: args.stock_radial,
        stock_axial: args.stock_axial,
        max_cut_step: args.max_cut_step,
        clearance: args.clearance,
        feed: args.feed,
        wcs: args.wcs,
        rpm: args.rpm,
        number: args.tool_number,
    })
}
