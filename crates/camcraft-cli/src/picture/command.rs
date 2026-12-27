//! `camcraft picture`: a setup run and drawn as a PNG file.

use camcraft_job::{Job, Setup};
use camcraft_session::checks::chips;
use camcraft_session::files::fs::job_dir;
use camcraft_session::{Ran, Store, load_models, models_of, run_setups};
use camcraft_toolpath::load::{GrainReading, Grains};
use camcraft_toolpath::threads::Threads;

use crate::args::PictureArgs;
use crate::picture;
use crate::{
    Fallible, check_programs, explain, listed, log_run, operation_named, read_job_saying,
    report_checks, setup_named, writable, write_to,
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

/// How operations `drawn` of setup `spec` of `job`, as `ran` made them, meet
/// its stock's grain: refused where the stock gives none level in the setup.
fn grained(
    job: &Job,
    spec: &Setup,
    ran: &Ran,
    drawn: &[usize],
    threads: &Threads,
) -> Fallible<picture::Grained> {
    let result = &ran.result;
    let stock = chips::Stock::of(job, spec, &result.places, &result.stocks);
    let arrows = match &stock.grain {
        Grains::One(Some(g)) => vec![(None, *g)],
        Grains::One(None) => Vec::new(),
        Grains::ByBlock(blocks) => {
            // On the stock as it stood when the setup started.
            let top = result
                .standing_blocks()
                .iter()
                .map(|b| b.max.z)
                .fold(f64::NEG_INFINITY, f64::max);
            blocks
                .iter()
                .filter_map(|&(lo, hi, g)| Some((Some(((lo + hi) / 2.0).extend(top)), g?)))
                .collect()
        }
    };
    if arrows.is_empty() {
        return Err(
            "--color-by grain: the setup's stock gives no grain level in it: its \
                    material says none, it is a metal, or the setup looks at its side"
                .into(),
        );
    }
    let readings: Vec<Option<GrainReading>> = threads.install(|| {
        drawn
            .iter()
            .map(|&i| {
                let op = result.operations.get(i)?;
                chips::grain_of(op, i, &stock, &result.keyframes)
            })
            .collect()
    });
    let figures = drawn
        .iter()
        .zip(&readings)
        .filter_map(|(&i, r)| {
            let op = result.operations.get(i)?;
            Some((
                op.name.clone(),
                r.as_ref()?.figures,
                op.grain_eased,
                op.grain_ways,
            ))
        })
        .collect();
    let walls = drawn
        .iter()
        .filter_map(|&i| {
            let op = result.operations.get(i)?;
            Some((op.name.clone(), op.detail.walls()?))
        })
        .collect();
    // The feed a stretch eased is cut slower than: its operation's own.
    let eased_below = drawn
        .iter()
        .map(|&i| {
            let op = result.operations.get(i)?;
            op.grain_eased?;
            op.resolved.as_ref().map(|r| r.feeds.feed)
        })
        .collect();
    Ok(picture::Grained {
        readings,
        arrows,
        eased_below,
        figures,
        walls,
    })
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
    // Coloured by the grain, the run reads what each tool met, as the
    // surfaces each operation makes are read from it.
    let by_grain = args.color_by == picture::ColorBy::Grain;
    let mut runs = run_setups(
        &job,
        &[setup],
        &|_| vec![machine.clone()],
        &models,
        (threads, &|control| {
            if by_grain {
                control.read_chips();
            }
        }),
        &mut Store::default(),
        &mut log_run,
    )?;
    check_programs(&job, &job_dir, None, &mut runs);
    let ran = runs
        .iter()
        .find(|((i, _), _)| *i == setup)
        .map(|(_, ran)| ran)
        .ok_or("the setup did not run")?;
    report_checks(&format!("setup {}", spec.name), &ran.checks);
    // Cut tool by tool, the operation asked for is at its place in the
    // order cut, and the setup's operations are read in that order
    // (decision 0122).
    let upto = upto.map(|i| ran.result.place_of(i));
    let cut = ran.result.cut_setup(spec);
    let spec: &Setup = &cut;

    // The material after the operation asked for, or the last, and the
    // paths up to it.
    let operations = &ran.result.operations;
    let last = upto.unwrap_or(operations.len().saturating_sub(1));
    let material = ran
        .result
        .keyframes
        .get(last + 1)
        .or_else(|| ran.result.keyframes.last())
        .ok_or("the run left no stock")?
        .unpack()?;
    // The paths up to it; coloured by the grain, its own alone, or every
    // operation's where none is asked, as the surfaces an operation makes
    // are what the grain is read at, and an earlier one's are cut again;
    // by the order of the cuts, its own alone too, the order in it.
    let own = by_grain || args.color_by == picture::ColorBy::Order;
    let drawn: Vec<usize> = match (own, upto) {
        (true, Some(i)) => vec![i],
        _ => (0..=last).collect(),
    };
    let drawn: Vec<usize> = drawn
        .into_iter()
        .filter(|&i| operations.get(i).is_some_and(|o| o.made.has_paths()))
        .collect();
    let paths: Vec<&camcraft_toolpath::path::toolpath::Toolpath> = drawn
        .iter()
        .filter_map(|&i| operations.get(i))
        .map(|o| o.path.as_ref())
        .collect();
    let grained = if by_grain {
        Some(grained(&job, spec, ran, &drawn, threads)?)
    } else {
        None
    };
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
    // The stock as it stood when the setup started, as its heights and its
    // work zero are measured (decision 0108).
    let standing = ran.result.standing_blocks();
    let scene = picture::Scene {
        material: Some(&material),
        part: &ran.prepared.part,
        surface: &ran.result.part,
        budget: ran.result.verify_budget,
        leftover: ran.result.leftover_limit,
        openings: ran.result.openings.as_deref(),
        paths: &paths,
        stock_boxes: &standing,
        fixtures: &ran.prepared.fixtures,
        pins: ran.prepared.pins.as_ref(),
        caption: &caption,
        grain: grained.as_ref(),
    };
    // Stock and paths when nothing is asked for, and the fixtures where the
    // setup has some or dowel pins.
    let show = if args.show.is_empty() {
        let mut show = vec![picture::Show::Stock, picture::Show::Paths];
        if !ran.prepared.fixtures.is_empty() || ran.prepared.pins.is_some() {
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
        color_by: args.color_by,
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
