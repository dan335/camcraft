use glam::{DVec2, DVec3, dvec2, dvec3};

use super::*;
use crate::path::toolpath::{Facts, MoveRole};

const NUMBERS: FeedNumbers = FeedNumbers {
    cut: 1500.0,
    finishing: 1100.0,
    plunge: 310.0,
    retract: 2300.0,
    ramp: 870.0,
    speeds: Some(Speeds {
        top: [15240.0, 9000.0, 1200.0],
        limit: 4100.0,
    }),
};

/// Moves that go every way a move can: across, up, down, a hair, nowhere.
fn ends() -> Vec<(DVec3, DVec3)> {
    let from = dvec3(3.7, -11.3, 2.9);
    [
        dvec3(1.0, 0.0, 0.0),
        dvec3(0.31, -0.77, 0.0),
        dvec3(-2.3, 0.4, -0.05),
        dvec3(0.1, 0.1, -3.0),
        dvec3(0.0, 0.0, -1.7),
        dvec3(0.2, 0.0, 1.3),
        dvec3(1e-10, 0.0, 0.0),
        DVec3::ZERO,
    ]
    .into_iter()
    .map(|d| (from, from + d))
    .collect()
}

/// Every feed an operation gives is written as it is, whichever way the move
/// goes and whatever the machine.
#[test]
fn a_set_feed_is_written_as_it_is() {
    let still = FeedNumbers {
        speeds: None,
        ..NUMBERS
    };
    for ends in ends() {
        for n in [&NUMBERS, &still] {
            assert_eq!(mm_per_min(Rate::CUT, ends, n), 1500.0);
            assert_eq!(mm_per_min(Rate::FINISHING, ends, n), 1100.0);
            assert_eq!(mm_per_min(Rate::PLUNGE, ends, n), 310.0);
            assert_eq!(mm_per_min(Rate::RETRACT, ends, n), 2300.0);
            assert_eq!(mm_per_min(Rate::RAMP, ends, n), 870.0);
            for found in [Found::Unread, Found::NothingAhead] {
                assert_eq!(mm_per_min(Rate::found(found), ends, n), 1500.0);
            }
        }
    }
}

/// What each of a clearing's moves was fed at when its own path held the
/// number, worked out then as it was written: the same to the last bit.
#[test]
fn a_clearings_moves_are_fed_to_the_bit_as_when_its_paths_held_numbers() {
    let numbers = [
        NUMBERS,
        // The machine as slow as the feed set, and slower.
        FeedNumbers {
            cut: 4100.0,
            ..NUMBERS
        },
        FeedNumbers {
            cut: 5000.0,
            ..NUMBERS
        },
    ];
    let bits = |rate: Rate, ends, n: &FeedNumbers, was: f64| {
        let now = mm_per_min(rate, ends, n);
        assert_eq!(
            now.to_bits(),
            was.to_bits(),
            "{rate:?} {ends:?}: {now} {was}"
        );
    };
    for n in &numbers {
        let (set, speeds) = (n.cut, n.speeds.unwrap());
        for (a, b) in ends() {
            for k in 1..40 {
                let lead = f64::from(k) * 0.0311;
                let load = 0.7312;
                // Level, as every cut of a clearing is.
                let to = b.truncate().extend(a.z);
                let raised = feed_from_cut(set, load, lead);
                let top = speeds.along(to - a);
                let was = if raised <= set {
                    set
                } else {
                    let held = if raised > top { top } else { raised };
                    if held <= set { set } else { held }
                };
                let from = a.truncate();
                bits(
                    Rate::found(Found::Chip { load, lead, from }),
                    (a, to),
                    n,
                    was,
                );

                let width = 0.6 + lead;
                bits(
                    Rate::found(Found::Wide { load: 0.6, width }),
                    (a, b),
                    n,
                    set * 0.6 / width,
                );
            }
            let to = b.truncate().extend(a.z);
            let top = speeds.along(to - a);
            let was = if top <= set || a.distance(to) <= 1e-9 {
                set
            } else {
                top
            };
            let from = a.truncate();
            bits(Rate::found(Found::Air { from }), (a, to), n, was);

            let (run, down) = (a.distance(b), (a.z - b.z).max(0.0));
            let was = if down <= 1e-12 || run <= 1e-12 {
                set
            } else {
                set.min(n.plunge * run / down)
            };
            bits(Rate::found(Found::Down), (a, b), n, was);
        }
    }
}

/// A move is held along the way from where it was found to start, not from
/// where the path ends a rounding short of it.
#[test]
fn a_move_is_held_along_the_way_it_was_found_on() {
    let found = dvec2(0.0, 0.0);
    let path_ends = dvec3(0.0, 9e-10, 5.0);
    let to = dvec3(1e-3, 1e-3, 5.0);
    let speeds = Some(Speeds {
        top: [4000.0, 3000.0, 1200.0],
        limit: 1e6,
    });
    let n = FeedNumbers { speeds, ..NUMBERS };
    let along = |from: DVec2| n.fastest((from.extend(5.0), to)).unwrap();
    assert_ne!(along(found), along(path_ends.truncate()));
    for rate in [
        Found::Air { from: found },
        Found::Chip {
            load: 0.7,
            lead: 1e-3,
            from: found,
        },
    ] {
        assert_eq!(
            mm_per_min(Rate::found(rate), (path_ends, to), &n),
            along(found)
        );
    }
}

/// A thin cut is held to the machine's fastest feed, and never fed slower
/// than set; with no machine to say, it goes as set.
#[test]
fn a_thin_cut_is_held_to_the_machine() {
    let ends = (DVec3::ZERO, dvec3(10.0, 0.0, 0.0));
    let thin = |lead| {
        Rate::found(Found::Chip {
            load: 0.6,
            lead,
            from: DVec2::ZERO,
        })
    };
    assert_eq!(mm_per_min(thin(0.3), ends, &NUMBERS), 3000.0);
    assert_eq!(mm_per_min(thin(0.1), ends, &NUMBERS), 4100.0);
    let unheld = mm_per_min(thin(0.1), ends, &NUMBERS.unheld());
    assert!((unheld - 9000.0).abs() < 1e-9, "{unheld}");
    assert_eq!(mm_per_min(thin(0.6), ends, &NUMBERS), 1500.0);
    let still = FeedNumbers {
        speeds: None,
        ..NUMBERS
    };
    assert_eq!(mm_per_min(thin(0.1), ends, &still), 1500.0);
}

/// Writing a path's feeds changes nothing else of it: the same moves, the
/// same passes told the same; and a feed no machine can be told is refused.
#[test]
fn writing_the_feeds_changes_nothing_else() {
    let mut laid = RatedPath::new();
    let facts = Facts {
        closed: Some(true),
        ..Facts::none()
    };
    laid.link_to(DVec3::ZERO, Rate::CUT, facts).unwrap();
    laid.feed_to(dvec3(0.0, 0.0, -1.0), MoveRole::Plunge, Rate::PLUNGE)
        .unwrap();
    laid.feed_to(dvec3(9.0, 0.0, -1.0), MoveRole::Cut, Rate::FINISHING)
        .unwrap();
    laid.rapid_to(dvec3(9.0, 0.0, 5.0)).unwrap();
    let written = laid.written(&NUMBERS).unwrap();
    written.check().unwrap();
    assert_eq!(written.spans(), laid.spans());
    for (w, l) in written.moves().iter().zip(laid.moves()) {
        assert_eq!((w.to, w.kind, w.role), (l.to, l.kind, l.role));
    }
    assert_eq!(written.len(), laid.len());
    let feeds: Vec<_> = written.moves().iter().map(|m| m.feed).collect();
    assert_eq!(feeds, [Some(1500.0), Some(310.0), Some(1100.0), None]);

    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let n = FeedNumbers {
            plunge: bad,
            ..NUMBERS
        };
        assert!(
            matches!(laid.written(&n), Err(ToolpathError::BadFeed(f)) if f.to_bits() == bad.to_bits()),
            "{bad}"
        );
    }
}

/// The crates a rate, a path or an operation passes through, each with a file
/// known to be in it: with its folder gone or empty, nothing found in it would
/// pass for nothing wrong.
const SCANNED: [(&str, &str); 4] = [
    ("camcraft-job", "lib.rs"),
    ("camcraft-toolpath", "path/rate.rs"),
    ("camcraft-strategy", "adaptive/feed.rs"),
    ("camcraft-engine", "run/operation.rs"),
];

/// Every source file of the [`SCANNED`] crates but their tests, by its crate
/// and its path under the crate's `src`, its comments left out.
fn sources() -> Vec<(String, String)> {
    fn under(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() && !name.starts_with("tests") {
                under(&path, out);
            } else if name.ends_with(".rs") && !name.starts_with("tests") {
                out.push(path);
            }
        }
    }
    let mut sources = Vec::new();
    for (of, known) in SCANNED {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../{of}/src"));
        let mut files = Vec::new();
        under(&src, &mut files);
        files.sort();
        assert!(files.contains(&src.join(known)), "{of} has no {known}");
        sources.extend(files.iter().map(|path| {
            let code = std::fs::read_to_string(path)
                .unwrap()
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            let name = path.strip_prefix(&src).unwrap().to_string_lossy();
            (format!("{of}/{}", name.replace('\\', "/")), code)
        }));
    }
    sources
}

/// A rate is made a number in one place, and no strategy holds a feed. The
/// types hold most of it: a strategy's path is a [`RatedPath`], which takes
/// no number. This holds what they do not: who asks [`mm_per_min`] and who
/// says the numbers it is given, and that no strategy's settings hold a feed
/// in mm/min for it to work with.
#[test]
fn a_rate_is_made_a_number_in_one_place() {
    let sources = sources();
    let naming = |what: &str| -> Vec<&str> {
        sources
            .iter()
            .filter(|(_, code)| code.contains(what))
            .map(|(name, _)| name.as_str())
            .collect()
    };
    // The clearing's report asks again what a move would be fed at were no
    // machine to hold it, to count those that were: it writes no move.
    assert_eq!(
        naming("mm_per_min("),
        [
            "camcraft-toolpath/path/rate.rs",
            "camcraft-strategy/adaptive/feed.rs"
        ]
    );
    assert_eq!(
        naming("FeedNumbers {"),
        [
            "camcraft-toolpath/path/rate.rs",
            "camcraft-engine/run/operation.rs"
        ]
    );
    let strategies: Vec<&str> = naming("feed: f64")
        .into_iter()
        .filter(|name| {
            name.starts_with("camcraft-strategy/") || *name == "camcraft-toolpath/path/drilling.rs"
        })
        .collect();
    // The drilling's report, told its feed once the feeds are written, and
    // what the scorecard judges a clearing by once it has run.
    assert_eq!(
        strategies,
        [
            "camcraft-toolpath/path/drilling.rs",
            "camcraft-strategy/score.rs"
        ]
    );
}
