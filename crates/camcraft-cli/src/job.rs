//! `camcraft job`: a job file's setups run, checked and, asked, written.

use std::path::{Path, PathBuf};

use camcraft_job::{Job as JobSpec, NcProgram};
use camcraft_session::files::fs::job_dir;
use camcraft_session::posting::fingerprint::{known, standing_with};
use camcraft_session::posting::on_disk::{self, not_as_written};
use camcraft_session::runs::report::{self, Document, ResumedReport};
use camcraft_session::{
    InTheWay, Program, ResumeAt, SessionError, SetupRun, Store, expected_in_the_way, load_models,
    models_of, output_profile, plan_posting_with, resume, run_setups, write_job, write_posting,
    write_resumed,
};
use camcraft_toolpath::threads::Threads;

use crate::args::JobArgs;
use crate::{
    Fallible, check_gate, check_programs, explain, log_measures, log_notes, log_run,
    operation_named, read_job_saying, report_checks, report_program, setup_named,
};

/// Run the setups of the job `args` name, check each, and write its NC
/// programs where they ask.
pub fn job(args: JobArgs, threads: &Threads, doc: &mut Option<Document>) -> Fallible<usize> {
    let mut job = read_job_saying(&args.job)?;
    let job_dir = job_dir(&args.job);
    job.check_outputs()?;

    // The NC programs it keeps to.
    let outputs: Vec<&NcProgram> = match &args.output {
        Some(name) => vec![
            job.output(name)
                .ok_or_else(|| SessionError::NoOutput(name.clone()))?,
        ],
        None => job.outputs.iter().collect(),
    };
    let chosen: Vec<usize> = if !args.setups.is_empty() {
        args.setups
            .iter()
            .map(|name| setup_named(&job, Some(name)))
            .collect::<Result<_, _>>()?
    } else if args.output.is_some() {
        (0..job.setups.len())
            .filter(|&i| {
                job.setups
                    .get(i)
                    .is_some_and(|s| outputs.iter().any(|o| o.includes(&s.name)))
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
    for o in &outputs {
        for (path, now) in not_as_written(o, &job_dir) {
            tracing::warn!(
                "NC program '{}': {}. What is in its folder is not this job's program: post it again",
                o.name,
                on_disk::said(&path, &now)
            );
        }
    }
    // Each NC program kept to, with the names of the setups chosen it writes;
    // and what is written: each of them that writes one, kept to those.
    let kept: Vec<(NcProgram, Vec<String>)> = outputs
        .iter()
        .map(|o| {
            let names = o
                .setups
                .iter()
                .filter(|s| {
                    chosen
                        .iter()
                        .filter_map(|&i| job.setups.get(i))
                        .any(|x| x.name == s.name)
                })
                .map(|s| s.name.clone())
                .collect();
            ((*o).clone(), names)
        })
        .collect();
    let writing = args.post || args.out.is_some();
    let written: Vec<NcProgram> = kept
        .iter()
        .filter(|(_, names)| !names.is_empty())
        .map(|(o, names)| {
            let mut o = o.clone();
            o.setups.retain(|s| names.contains(&s.name));
            o
        })
        .collect();
    if writing && written.is_empty() && resuming.is_none() {
        return Err("no NC program writes the setups chosen: nothing to write".into());
    }

    // The machine profiles first, when writing: a wrong one should not cost a
    // whole run.
    if writing {
        for o in &written {
            output_profile(&job, o, &job_dir, args.profile.as_deref())?;
        }
    }
    // Nor should a file in the way of a program: one this job did not write,
    // found before the run where its name can be told.
    if args.post && !args.replace && resuming.is_none() {
        let refs: Vec<&NcProgram> = written.iter().collect();
        let found = expected_in_the_way(&job, &refs, &job_dir, args.profile.as_deref())?;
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

    // Each setup once for each machine among the NC programs kept to that
    // write it, or once for no machine where none does; each after every
    // setup it starts from, which runs too, but is written only if chosen.
    let machines = |i: usize| -> Vec<Option<String>> {
        let Some(name) = job.setups.get(i).map(|s| s.name.as_str()) else {
            return Vec::new();
        };
        let mut machines: Vec<Option<String>> = Vec::new();
        for o in outputs.iter().filter(|o| o.includes(name)) {
            let m = Some(o.machine.clone());
            if !machines.contains(&m) {
                machines.push(m);
            }
        }
        if machines.is_empty() {
            machines.push(None);
        }
        machines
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

    let mut programs: Vec<Program> = Vec::new();
    let mut removed: Vec<(String, PathBuf)> = Vec::new();
    let posted = if let Some(at) = resuming {
        resume_setup(&args, (&job, &job_dir), &runs, at, doc)
    } else if writing {
        write_programs(
            &args,
            (&mut job, &job_dir),
            (&written, &runs),
            &loaded,
            (&mut programs, &mut removed),
        )
    } else {
        Ok(())
    };
    if let Some(doc) = doc.as_mut() {
        let reason = |names: &[String]| match &posted {
            _ if names.is_empty() => Some("it writes none of the setups run".to_string()),
            Err(e) => Some(e.to_string()),
            Ok(()) if resuming.is_some() => Some(
                "--from-operation was given: one program resuming the setup is written in \
                 place of the NC programs"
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
        for (o, names) in &kept {
            let why = reason(names);
            let now = job.output(&o.name).unwrap_or(o);
            let stands = standing_with(&job, now, &job_dir, &mut known(&contents))
                .on_disk(not_as_written(now, &job_dir));
            doc.programs.push(report::program_report(
                &job,
                o,
                names.clone(),
                (&programs, &removed),
                &job_dir,
                why,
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

/// Why nothing is written while the files `found` are where programs go:
/// each file and what it is, and what to do about it.
fn in_the_way_said(found: &[InTheWay]) -> String {
    let (these, them) = match found {
        [_] => ("A file is", "it"),
        _ => ("Files are", "them"),
    };
    let files: String = found.iter().map(|f| format!("\n  {}.", f.said())).collect();
    format!(
        "nothing was written. {these} in the way of this job's programs:{files}\nGive the NC \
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
/// `runs` for the machine of the NC program it is of: `--output`, or the
/// first that writes the setup; none where none does. Refused where the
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
    let machine = match &args.output {
        Some(name) => job.output(name).map(|o| o.machine.clone()),
        None => job
            .outputs_of(&setup.name)
            .next()
            .map(|o| o.machine.clone()),
    };
    let ran = runs
        .iter()
        .find(|((i, m), _)| *i == index && *m == machine)
        .map(|(_, ran)| ran)
        .ok_or_else(|| {
            format!(
                "setup '{}' was not run for its NC program's machine",
                setup.name
            )
        })?;
    check_gate(
        ran,
        args.force,
        "open the job in the app, or draw it: camcraft picture JOB -o JOB.png",
    )?;
    let r = resume(
        (job, setup, ran),
        job_dir,
        (args.output.as_deref(), args.out.as_deref()),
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
            output: r.output.clone(),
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

/// Write the NC programs `written` of `job`, read from `job_dir`, from the
/// setups' `runs`, with the models as `loaded` to run them, as `args` say:
/// every setup written passes, or nothing is; each program written is added
/// to `programs`, and each file an earlier posting wrote that this one did
/// not, removed, to `removed` with its NC program's name; and with `--post`
/// what was written is recorded in the job file.
fn write_programs(
    args: &JobArgs,
    (job, job_dir): (&mut JobSpec, &Path),
    (written, runs): (&[NcProgram], &[SetupRun]),
    loaded: &camcraft_session::Loaded,
    (programs, removed): (&mut Vec<Program>, &mut Vec<(String, PathBuf)>),
) -> Fallible<()> {
    // Every setup written passes, or no program is written: half a job's
    // programs are a trap on the machine.
    for ((i, machine), ran) in runs {
        let Some(name) = job.setups.get(*i).map(|s| s.name.as_str()) else {
            continue;
        };
        if written
            .iter()
            .any(|o| o.includes(name) && Some(&o.machine) == machine.as_ref())
        {
            check_gate(
                ran,
                args.force,
                "open the job in the app, or draw it: camcraft picture JOB -o JOB.png",
            )?;
        }
    }
    // Everything is rendered before anything is written.
    let refs: Vec<&NcProgram> = written.iter().collect();
    let run_of = |i: usize, m: Option<&str>| {
        runs.iter()
            .find(|((j, n), _)| *j == i && n.as_deref() == m)
            .map(|(_, ran)| ran)
    };
    // What is recorded is of the models as they were loaded to run.
    let contents = loaded.contents(job, job_dir);
    let posting = plan_posting_with(
        job,
        &refs,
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
    for (output, path) in &done.removed {
        tracing::info!(
            "removed {}, which NC program '{output}' no longer writes",
            path.display()
        );
    }
    for warning in &done.warnings {
        tracing::warn!("{warning}");
    }
    removed.extend(done.removed);
    // What was written, recorded where it was the NC programs' own.
    if args.post {
        if posting.record(job) {
            write_job(&args.job, job)?;
            tracing::info!("recorded what was posted in {}", args.job.display());
        } else if args.profile.is_some() {
            tracing::info!(
                "written with --profile, not each NC program's machine's post: nothing recorded"
            );
        }
    }
    Ok(())
}
