//! `camcraft job`: a job file's setups run, checked and, asked, written.

use std::path::Path;

use camcraft_job::{Job as JobSpec, JobMachine, ProgramOf};
use camcraft_session::files::fs::job_dir;
use camcraft_session::posting::fingerprint::{known, standing_with};
use camcraft_session::posting::on_disk::{self, not_as_written};
use camcraft_session::runs::report::{self, Document, ResumedReport};
use camcraft_session::{
    InTheWay, ProgramFile, Removed, ResumeAt, SessionError, SetupRun, Store, expected_in_the_way,
    load_models, machine_profile, models_of, plan_posting_with, resume, run_setups, write_job,
    write_posting, write_resumed,
};
use camcraft_toolpath::threads::Threads;

use crate::args::JobArgs;
use crate::{
    Fallible, check_gate, check_programs, explain, log_measures, log_notes, log_run,
    operation_named, read_job_saying, report_checks, report_program, setup_named,
};

/// Run the setups of the job `args` name, check each, and write its
/// programs where they ask.
pub fn job(args: JobArgs, threads: &Threads, doc: &mut Option<Document>) -> Fallible<usize> {
    let mut job = read_job_saying(&args.job)?;
    let job_dir = job_dir(&args.job);
    job.check_machines()?;

    // The machines it keeps to.
    let machines: Vec<&JobMachine> = match &args.machine {
        Some(name) => vec![
            job.machine(name)
                .ok_or_else(|| SessionError::NoMachine(name.clone()))?,
        ],
        None => job.machines.iter().collect(),
    };
    let chosen: Vec<usize> = if !args.setups.is_empty() {
        args.setups
            .iter()
            .map(|name| setup_named(&job, Some(name)))
            .collect::<Result<_, _>>()?
    } else if args.machine.is_some() {
        (0..job.setups.len())
            .filter(|&i| {
                job.setups
                    .get(i)
                    .is_some_and(|s| machines.iter().any(|m| m.cuts(&s.name)))
            })
            .collect()
    } else {
        (0..job.setups.len()).collect()
    };
    if chosen.is_empty() {
        return Err("the job has no setups to run".into());
    }
    // Where a program resuming a setup starts, when one is asked for: its
    // setup, its operation and the move, found before the run.
    let resuming = match &args.from_operation {
        None => None,
        Some(said) => {
            let [index] = chosen.as_slice() else {
                return Err("--from-operation resumes one setup: name it with --setup".into());
            };
            let setup = job.setups.get(*index).ok_or("the job has no such setup")?;
            Some((
                *index,
                operation_said(setup, said)?,
                args.from_move.unwrap_or(0),
            ))
        }
    };
    // Where a program this job recorded writing is not the file on disk,
    // said before anything else: what is there is not this job's program.
    for of in machines.iter().flat_map(|m| m.each()) {
        for (path, now) in not_as_written(of, &job_dir) {
            tracing::warn!(
                "{}: {}. What is in its folder is not this job's program: post it again",
                program_said(of),
                on_disk::said(&path, &now)
            );
        }
    }
    // The programs of the setups chosen, by machine and setup.
    let is_chosen = |name: &str| {
        chosen
            .iter()
            .filter_map(|&i| job.setups.get(i))
            .any(|s| s.name == name)
    };
    let kept: Vec<(String, String)> = machines
        .iter()
        .flat_map(|m| m.each())
        .filter(|of| is_chosen(&of.program.setup))
        .map(|of| (of.machine.name.clone(), of.program.setup.clone()))
        .collect();
    let on: Vec<String> = machines.iter().map(|m| m.name.clone()).collect();
    let writing = args.post || args.out.is_some();
    if writing && kept.is_empty() && resuming.is_none() {
        return Err("no machine cuts the setups chosen: nothing to write".into());
    }

    // The machine profiles first, when writing: a wrong one should not cost a
    // whole run.
    if writing {
        for of in programs_of(&job, &kept) {
            machine_profile(of.machine, &job_dir, args.profile.as_deref())?;
        }
    }
    // Nor should a file in the way of a program: one this job did not write,
    // found before the run where its name can be told.
    if args.post && !args.replace && resuming.is_none() {
        let programs = programs_of(&job, &kept);
        let found = expected_in_the_way(&job, &programs, &job_dir, args.profile.as_deref())?;
        if !found.is_empty() {
            return Err(in_the_way_said(&found).into());
        }
    }

    // Each model once, however many setups use it, at the job's tolerance: it
    // decides how finely a STEP model is tessellated.
    // How each sheet is laid is logged with each setup that uses it.
    // Those of every setup they start from too, which runs before them.
    let needed = job.run_order(&chosen)?;
    let loaded = threads
        .install(|| load_models(&job, &job_dir, &needed))
        .map_err(explain)?;
    for (name, model) in &loaded.models {
        log_notes(Some(name), model);
        log_measures(Some(name), model, job.unit, doc);
    }
    let models = models_of(&loaded);

    // Each setup once for each machine kept to that cuts it, or once for no
    // machine where none does; each after every setup it starts from, which
    // runs too, but is written only if chosen.
    let machines = |i: usize| -> Vec<Option<String>> {
        let Some(name) = job.setups.get(i).map(|s| s.name.as_str()) else {
            return Vec::new();
        };
        let mut cut_on: Vec<Option<String>> = job
            .machines_cutting(name)
            .filter(|m| on.contains(&m.name))
            .map(|m| Some(m.name.clone()))
            .collect();
        if cut_on.is_empty() {
            cut_on.push(None);
        }
        cut_on
    };
    let mut runs: Vec<SetupRun> = run_setups(
        &job,
        &chosen,
        &machines,
        &models,
        (threads, &|control| {
            if args.chips {
                control.read_chips();
            }
        }),
        &mut Store::default(),
        &mut log_run,
    )?;
    check_programs(&job, &job_dir, args.profile.as_deref(), &mut runs);

    for ((i, machine), ran) in &runs {
        let name = job.setups.get(*i).map_or("setup", |s| s.name.as_str());
        let title = match machine {
            Some(m) => format!("setup {name} on machine '{m}'"),
            None => format!("setup {name}"),
        };
        report_checks(&title, &ran.checks);
        if let Some(doc) = doc.as_mut() {
            doc.setups
                .push(report::setup_report(&job, *i, ran, chosen.contains(i)));
        }
    }

    let mut programs: Vec<ProgramFile> = Vec::new();
    let mut removed: Vec<Removed> = Vec::new();
    let posted = if let Some(at) = resuming {
        resume_setup(&args, (&job, &job_dir), &runs, at, doc)
    } else if writing {
        write_programs(
            &args,
            (&mut job, &job_dir),
            (&kept, &runs),
            &loaded,
            (&mut programs, &mut removed),
        )
    } else {
        Ok(())
    };
    if let Some(doc) = doc.as_mut() {
        let reason = match &posted {
            Err(e) => Some(e.to_string()),
            Ok(()) if resuming.is_some() => Some(
                "--from-operation was given: one program resuming the setup is written in \
                 place of the machine's programs"
                    .to_string(),
            ),
            Ok(()) if !writing => {
                Some("neither --post nor --out was given: nothing is written".to_string())
            }
            Ok(()) => None,
        };
        // Where each stands now, what was written recorded: by the job, its
        // models as they were loaded to run, and by the files it wrote.
        let contents = loaded.contents(&job, &job_dir);
        for of in programs_of(&job, &kept) {
            let stands = standing_with(&job, of, &job_dir, &mut known(&contents))
                .on_disk(not_as_written(of, &job_dir));
            doc.programs.push(report::program_report(
                of,
                (&programs, &removed),
                &job_dir,
                reason.clone(),
                args.profile.as_deref(),
                &stands,
            ));
        }
    }
    posted?;

    let failed: usize = runs.iter().map(|(_, r)| r.checks.failures().count()).sum();
    if !writing && failed > 0 {
        return Err(format!("{failed} check(s) failed").into());
    }
    // Written anyway with --force, a failed check is still worth reading.
    Ok(runs.iter().map(|(_, r)| r.warnings.len()).sum::<usize>() + failed)
}

/// The programs of `job` that `named` names, each by its machine and its setup.
fn programs_of<'a>(job: &'a JobSpec, named: &[(String, String)]) -> Vec<ProgramOf<'a>> {
    named
        .iter()
        .filter_map(|(machine, setup)| job.program(machine, setup))
        .collect()
}

/// Program `of`, as it is said: its setup and its machine.
fn program_said(of: ProgramOf<'_>) -> String {
    format!(
        "the program of setup '{}' on machine '{}'",
        of.program.setup, of.machine.name
    )
}

/// Why nothing is written while the files `found` are where programs go:
/// each file and what it is, and what to do about it.
fn in_the_way_said(found: &[InTheWay]) -> String {
    let (these, them) = match found {
        [_] => ("A file is", "it"),
        _ => ("Files are", "them"),
    };
    let files: String = found.iter().map(|f| format!("\n  {}.", f.said())).collect();
    format!(
        "nothing was written. {these} in the way of this job's programs:{files}\nGive the \
         program another folder or file name, or pass --replace to write over {them}"
    )
}

/// The operation of `setup` that `said` names: by its name, or by its
/// number in the setup, from 1.
fn operation_said(setup: &camcraft_job::Setup, said: &str) -> Fallible<usize> {
    if setup.operations.iter().any(|o| o.name == said) {
        return operation_named(setup, said);
    }
    match said.parse::<usize>() {
        Ok(n) if (1..=setup.operations.len()).contains(&n) => Ok(n - 1),
        Ok(n) => Err(format!(
            "setup '{}' has {} operations, numbered from 1: there is no operation {n}",
            setup.name,
            setup.operations.len()
        )
        .into()),
        Err(_) => operation_named(setup, said),
    }
}

/// Write the program that resumes setup `index` of `job`, read from
/// `job_dir`, at move `at` of its operation at place `op`, from its run among
/// `runs` for its machine: `--machine`, or the first that cuts the
/// setup; none where none does. Refused where the
/// setup did not pass its checks, unless `--force`. Said, and put in the
/// document where one is asked for.
fn resume_setup(
    args: &JobArgs,
    (job, job_dir): (&JobSpec, &Path),
    runs: &[SetupRun],
    (index, op, at): (usize, usize, usize),
    doc: &mut Option<Document>,
) -> Fallible<()> {
    let setup = job.setups.get(index).ok_or("the job has no such setup")?;
    let machine = match &args.machine {
        Some(name) => job.machine(name).map(|m| m.name.clone()),
        None => job
            .machines_cutting(&setup.name)
            .next()
            .map(|o| o.name.clone()),
    };
    let ran = runs
        .iter()
        .find(|((i, m), _)| *i == index && *m == machine)
        .map(|(_, ran)| ran)
        .ok_or_else(|| format!("setup '{}' was not run for its machine", setup.name))?;
    check_gate(
        ran,
        args.force,
        "open the job in the app, or draw it: camcraft picture JOB -o JOB.png",
    )?;
    let r = resume(
        (job, setup, ran),
        job_dir,
        (args.machine.as_deref(), args.out.as_deref()),
        // Counted in the order cut, which grouping by tool may change
        // (decision 0122).
        ResumeAt {
            op: ran.result.place_of(op),
            at,
        },
    )?;
    write_resumed(&r, args.replace)?;
    tracing::info!(
        "resumes setup '{}' at operation {} '{}', move {}: {} lines, {} motion blocks for {} -> {}",
        r.setup,
        r.from.op + 1,
        r.op_name,
        r.from.at,
        r.report.lines,
        r.report.motion_blocks,
        r.profile.name,
        r.path.display()
    );
    if r.moved_back() {
        tracing::info!(
            "move {} is in a hole, a plunge, a ramp or a helix: the program starts at move {}, \
             where that began",
            r.asked.at,
            r.from.at
        );
    }
    if !r.then.is_empty() {
        tracing::info!("then run {}, as posting writes them", r.then.join(", "));
    }
    if let Some(doc) = doc.as_mut() {
        doc.resumed = Some(ResumedReport {
            setup: r.setup.clone(),
            machine: r.machine.clone(),
            operation: r.op_name.clone(),
            operation_number: r.from.op + 1,
            asked_move: r.asked.at,
            from_move: r.from.at,
            path: report::shown(&r.path, job_dir),
            resumes: r.of.clone(),
            then: r.then.clone(),
            lines: r.report.lines,
        });
    }
    Ok(())
}

/// Write the programs `kept` of `job`, read from `job_dir`, from the
/// setups' `runs`, with the models as `loaded` to run them, as `args` say:
/// every setup written passes, or nothing is; each program written is added
/// to `programs`, and each file an earlier posting wrote that this one did
/// not, removed, to `removed` with its program; and with `--post`
/// what was written is recorded in the job file.
fn write_programs(
    args: &JobArgs,
    (job, job_dir): (&mut JobSpec, &Path),
    (kept, runs): (&[(String, String)], &[SetupRun]),
    loaded: &camcraft_session::Loaded,
    (programs, removed): (&mut Vec<ProgramFile>, &mut Vec<Removed>),
) -> Fallible<()> {
    // Every setup written passes, or no program is written: half a job's
    // programs are a trap on the machine.
    for ((i, machine), ran) in runs {
        let Some(name) = job.setups.get(*i).map(|s| s.name.as_str()) else {
            continue;
        };
        if kept
            .iter()
            .any(|(m, s)| s == name && Some(m) == machine.as_ref())
        {
            check_gate(
                ran,
                args.force,
                "open the job in the app, or draw it: camcraft picture JOB -o JOB.png",
            )?;
        }
    }
    // Everything is rendered before anything is written.
    let run_of = |i: usize, m: Option<&str>| {
        runs.iter()
            .find(|((j, n), _)| *j == i && n.as_deref() == m)
            .map(|(_, ran)| ran)
    };
    // What is recorded is of the models as they were loaded to run.
    let contents = loaded.contents(job, job_dir);
    let posting = plan_posting_with(
        job,
        &programs_of(job, kept),
        &run_of,
        job_dir,
        (args.out.as_deref(), args.profile.as_deref()),
        &mut known(&contents),
    )?;
    if !posting.in_the_way.is_empty() && !args.replace {
        return Err(in_the_way_said(&posting.in_the_way).into());
    }
    let done = write_posting(&posting, args.replace)?;
    posting.programs.iter().for_each(report_program);
    programs.extend(posting.programs.iter().cloned());
    for r in &done.removed {
        tracing::info!(
            "removed {}, which machine '{}' no longer writes",
            r.path.display(),
            r.machine
        );
    }
    for warning in &done.warnings {
        tracing::warn!("{warning}");
    }
    removed.extend(done.removed);
    // What was written, recorded where it was the programs' own.
    if args.post {
        if posting.record(job) {
            write_job(&args.job, job)?;
            tracing::info!("recorded what was posted in {}", args.job.display());
        } else if args.profile.is_some() {
            tracing::info!("written with --profile, not each machine's own post: nothing recorded");
        }
    }
    Ok(())
}
