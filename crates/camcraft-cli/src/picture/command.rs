//! `camcraft picture`: a setup run and drawn as a PNG file.

use camcraft_core::threads::Threads;
use camcraft_session::fs::job_dir;
use camcraft_session::{Store, load_models, models_of, run_setups};

use crate::args::PictureArgs;
use crate::picture;
use crate::{
    Fallible, explain, listed, log_run, operation_named, read_job_saying, report_checks,
    setup_named, writable, write_to,
};

/// A picture's size, `W` or `WxH`, in pixels.
fn size_of(text: &str) -> Fallible<(u32, Option<u32>)> {
    let bad =
        || format!("--size {text}: give a width in pixels, or a width and height as 1600x900");
    let number = |t: &str| -> Fallible<u32> {
        let n: u32 = t.trim().parse().map_err(|_| bad())?;
        if (64..=8192).contains(&n) {
            Ok(n)
        } else {
            Err(format!("--size {text}: each side from 64 to 8192 pixels").into())
        }
    };
    match text.split_once(['x', 'X']) {
        Some((w, h)) => {
            let (w, h) = (number(w)?, number(h)?);
            let least = picture::least_height(w);
            if h < least {
                return Err(format!(
                    "--size {text}: a picture {w} pixels wide is at least {least} high, \
                     the legend under it included"
                )
                .into());
            }
            Ok((w, Some(h)))
        }
        None => Ok((number(text)?, None)),
    }
}

/// Run the setup `args` name and draw it into the file they name.
pub fn picture(args: PictureArgs, threads: &Threads) -> Fallible<usize> {
    let (width, height) = size_of(&args.size)?;
    writable(&args.out)?;
    if args.below && !matches!(args.view, picture::View::Top | picture::View::Iso) {
        return Err(
            "--below goes with --view top or --view iso; a side is seen from the side".into(),
        );
    }
    let job = read_job_saying(&args.job)?;
    let job_dir = job_dir(&args.job);
    let setup = setup_named(&job, args.setup.as_deref())?;
    let spec = job.setups.get(setup).ok_or("the job has no setups")?;
    let upto = match &args.operation {
        Some(name) => Some(operation_named(spec, name)?),
        None => None,
    };
    let machine = match &args.machine {
        Some(name) if job.machines.contains_key(name) => Some(name.clone()),
        Some(name) => {
            return Err(format!(
                "the job has no machine called '{name}': its machines are {}",
                listed(job.machines.keys().map(String::as_str))
            )
            .into());
        }
        None => job.first_machine(setup).map(str::to_string),
    };

    // Its models and those of every setup it starts from, which run first.
    let needed = job.run_order(&[setup])?;
    let loaded = threads
        .install(|| load_models(&job, &job_dir, &needed))
        .map_err(explain)?;
    let models = models_of(&loaded);
    let runs = run_setups(
        &job,
        &[setup],
        &|_| vec![machine.clone()],
        &models,
        (threads, false),
        &mut Store::default(),
        &mut log_run,
    )?;
    let ran = runs
        .iter()
        .find(|((i, _), _)| *i == setup)
        .map(|(_, ran)| ran)
        .ok_or("the setup did not run")?;
    report_checks(&format!("setup {}", spec.name), &ran.checks);

    // The material after the operation asked for, or the last, and the
    // paths up to it.
    let operations = &ran.result.operations;
    let last = upto.unwrap_or(operations.len().saturating_sub(1));
    let material = ran
        .result
        .keyframes
        .get(last + 1)
        .or_else(|| ran.result.keyframes.last())
        .ok_or("the run left no material")?
        .unpack()?;
    let paths: Vec<&camcraft_core::path::toolpath::Toolpath> = operations
        .iter()
        .take(last + 1)
        .filter(|o| o.made.has_paths())
        .map(|o| o.path.as_ref())
        .collect();
    let after = match (upto, operations.get(last)) {
        (Some(_), Some(op)) => format!("after {}. {}", last + 1, op.name),
        _ => "the whole setup".to_string(),
    };
    let file = args
        .job
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let caption = match &machine {
        Some(m) => format!("{file} - setup {} on {m} - {after}", spec.name),
        None => format!("{file} - setup {} - {after}", spec.name),
    };
    let scene = picture::Scene {
        material: Some(&material),
        part: &ran.prepared.part,
        surface: &ran.result.part,
        budget: ran.result.verify_budget,
        leftover: ran.result.leftover_limit,
        paths: &paths,
        stock_box: camcraft_geom::mesh::Aabb::union_all(&ran.result.stocks),
        fixtures: &ran.prepared.fixtures,
        caption: &caption,
    };
    // Stock and paths when nothing is asked for, and the fixtures where the
    // setup has some.
    let show = if args.show.is_empty() {
        let mut show = vec![picture::Show::Stock, picture::Show::Paths];
        if !ran.prepared.fixtures.is_empty() {
            show.push(picture::Show::Fixtures);
        }
        show
    } else {
        args.show.clone()
    };
    let options = picture::Options {
        view: args.view,
        below: args.below,
        shown: picture::Shown::of(&show),
        width,
        height,
        fit: args.fit,
    };
    let canvas = picture::draw(&scene, &options)?;
    write_to(&args.out, picture::png(&canvas)?)?;
    tracing::info!(
        "drew {caption}, {} by {} pixels -> {}",
        canvas.width(),
        canvas.height(),
        args.out.display()
    );
    Ok(0)
}
