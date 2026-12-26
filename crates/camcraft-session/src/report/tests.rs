use std::collections::BTreeSet;
use std::path::Path;

use camcraft_core::job::{NumberFrom, ToolKind};
use camcraft_core::load::sense::KINDS;

use super::*;
use crate::test_support::run_small;

/// Every key path of `v`, an object's keys after a `.`, a list's elements
/// as `[]`.
fn keys(v: &serde_json::Value, at: &str, out: &mut BTreeSet<String>) {
    match v {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let path = if at.is_empty() {
                    k.clone()
                } else {
                    format!("{at}.{k}")
                };
                out.insert(path.clone());
                keys(v, &path, out);
            }
        }
        serde_json::Value::Array(items) => {
            for v in items {
                keys(v, &format!("{at}[]"), out);
            }
        }
        _ => {}
    }
}

fn point() -> Point {
    Point {
        x: 1.0,
        y: 2.0,
        z: 3.0,
    }
}

fn span() -> Span {
    Span {
        seconds: 1.0,
        mm: 2.0,
    }
}

fn feeds() -> EasedFeeds {
    EasedFeeds {
        asked_mm_min: 2000.0,
        share_mm_min: 1000.0,
        eased_mm_min: 1100.0,
    }
}

fn by_window() -> ByWindow {
    ByWindow {
        below: 1.0,
        inside: 2.0,
        above: 3.0,
    }
}

/// A document with every figure it can hold: each `null` a value, each list
/// one element.
/// A stage's timing with every key filled in.
fn stage() -> StageTiming {
    StageTiming {
        stage: "plan/passes".into(),
        wall_s: Some(1.0),
        count: 1,
        thread_s: Some(2.0),
        pieces: 3,
    }
}

fn full() -> Document {
    let time = Time {
        asked_s: 1.0,
        machine_s: Some(2.0),
    };
    let side = ComparedSide {
        moves: 1,
        arcs: 1,
        fed_mm: 1.0,
        rapid_mm: 1.0,
        feeding_s: 1.0,
        plunges: 1,
        lifts: 1,
        lowest_z_mm: 1.0,
        removed_mm3: 1.0,
        left_on_part_mm3: 1.0,
        gouged: 1,
        deepest_gouge_mm: 1.0,
        rapid_contacts: 1,
    };
    let operation = OperationReport {
        index: 0,
        name: "rough".into(),
        strategy: "adaptive".into(),
        made: MadeReport::Generated,
        tool: ToolReport {
            name: Some("flat-6".into()),
            kind: Some(ToolKind::Flat),
            diameter_mm: Some(6.0),
            number: 1,
            number_from: Some(NumberFrom::Table),
            rpm: 18000,
            comment: "6mm flat".into(),
        },
        passes: 1,
        moves: 1,
        fed_mm: 1.0,
        rapid_mm: 1.0,
        lifts: 1,
        entries: Entries::default(),
        lowest_z_mm: Some(1.0),
        clearance_z_mm: 1.0,
        time,
        removed_mm3: 1.0,
        rapid_contacts: 0,
        deepest_rapid_contact_mm: 0.0,
        steep_cut_descents: 0,
        deepest_cut_descent_mm: 0.0,
        links: LinksReport {
            stayed_down: 1,
            ramps: 1,
            helixes: 1,
            leads_off_the_part: 1,
            leads_without_room: 1,
        },
        warnings: vec!["a warning".into()],
        load: Some(Load {
            in_material_s: 1.0,
            in_air_s: 1.0,
            deepest_mm: Some(1.0),
            full_width_mm: 1.0,
            full_width_deepest_mm: 1.0,
            chips: Some(ChipsReport {
                material: "hardwood".into(),
                assumed: true,
                grade: None,
                grade_assumed: false,
                tool: None,
                tool_assumed: false,
                diameter_mm: 6.0,
                least_mm: 0.1,
                most_mm: 0.2,
                at_machine_speeds: true,
                seconds: by_window(),
                length_mm: by_window(),
                largest_mm: Some(0.3),
                largest_at: Some(point()),
                power: Some(PowerReport {
                    kc1: 1600.0,
                    mc: 0.23,
                    worked_s: 1.0,
                    not_worked_s: 1.0,
                    most_kw: Some(1.0),
                    most_at: Some(point()),
                    typical_kw: Some(0.5),
                    most_torque_nm: Some(1.0),
                    spindle_torque_nm: Some(3.0),
                    torque_share: Some(0.33),
                    over_spindle_s: Some(0.0),
                    most_bend_mm: Some(0.01),
                    most_bend_at: Some(point()),
                    bend_limit_mm: 0.025,
                    over_bend_s: 0.0,
                    stickout_mm: 18.0,
                    stickout_assumed: true,
                }),
            }),
            no_chips: Some("why".into()),
            sense: SenseReport {
                entries: 1,
                starved: 1,
                air: ByKind::of([span(); KINDS.len()]),
                above_s: 1.0,
                highest_above_mm: Some(1.0),
                lifts: 1,
                needless_lifts: 1,
                needless_s: 1.0,
                sides_s: Sides {
                    climb: 1.0,
                    conventional: 1.0,
                    both: 1.0,
                },
                sides_read: "surface",
                passes: 1,
                held: 1,
                against: 1,
                turns: ByKind::of([1; KINDS.len()]),
                sharpest_turn_deg: Some(1.0),
                slowing_s: Some(1.0),
                deeper_than_half: span(),
                deeper_than_bit: span(),
                deepest_finish_mm: Some(1.0),
                in_material_s: 1.0,
                entry_feed_s: 1.0,
            },
            grain: Some(GrainReport {
                in_material_mm: 6.0,
                with_mm: 1.0,
                neutral_mm: 2.0,
                against_mm: 3.0,
                against_conventional_mm: 1.0,
                against_climbing_mm: 1.0,
                against_across_mm: 1.0,
                eased: Some(EasedReport {
                    against_mm: 3.0,
                    eased_mm: 2.0,
                    held_by_floor_mm: 1.0,
                    floor_known: true,
                    mean: feeds(),
                    worst: Some(feeds()),
                    worst_at: Some(glam::DVec3::ONE.into()),
                    slowest_mm_min: Some(1000.0),
                    slowest_at: Some(glam::DVec3::ONE.into()),
                    longer_s: 1.0,
                }),
                walls: Some(WallsReport {
                    passes: 1,
                    corners: 4,
                    weak_corners: 2,
                    cut_first: 2,
                    no_room: 0,
                }),
                ways: Some(WaysReport {
                    conventional_mm: 10.0,
                    left_mm: 1.0,
                    rings_turned: 1,
                    passes_turned: 1,
                    stretches: 2,
                    stretches_mm: 8.0,
                    links_added: 4,
                    air_added_mm: 16.0,
                }),
            }),
        }),
    };
    let corners = CornersReport {
        smallest_radius_mm: Some(3.0),
        smallest_at: Some(glam::DVec3::ONE.into()),
        smallest_count: 4,
        round: 4,
        sharp: 1,
        sharp_at: Some(glam::DVec3::ONE.into()),
    };
    Document {
        format: FORMAT,
        camcraft: "0.0.0".into(),
        command: "job".into(),
        file: "job.camcraft".into(),
        passed: true,
        error: Some("an error".into()),
        models: vec![ModelReport {
            model: "part".into(),
            measures: Some(MeasuresReport {
                exact: true,
                wall_corners: corners,
                foot_corners: corners,
                hollows: CurvesReport {
                    smallest_radius_mm: Some(50.0),
                    smallest_at: Some(glam::DVec3::ONE.into()),
                    count: 1,
                },
                holes: HolesReport {
                    smallest_diameter_mm: Some(6.0),
                    smallest_at: Some(glam::DVec3::ONE.into()),
                    smallest_through: Some(false),
                    count: 1,
                    through: 0,
                },
                pockets: PocketsReport {
                    deepest_mm: Some(10.0),
                    width_mm: Some(20.0),
                    deepest_at: Some(glam::DVec3::ONE.into()),
                    count: 1,
                    pitch_mm: 0.25,
                },
                below_top_mm: 10.0,
            }),
        }],
        setups: vec![SetupReport {
            setup: "top".into(),
            machine: Some("router".into()),
            asked: true,
            passed: true,
            started_from: vec!["other".into()],
            stock: Some(Bounds {
                min: point(),
                max: point(),
            }),
            verified: Verified {
                columns: 1,
                gouged: 0,
                deepest_gouge_mm: 0.0,
                budget_mm: 0.05,
                leftover: 0,
                tallest_leftover_mm: 0.0,
            },
            time,
            counts: Counts::default(),
            checks: vec![Check {
                code: "CC101".into(),
                level: CheckLevel::Pass,
                message: "a message".into(),
                detail: Some("a detail".into()),
                line: "CC101 top: a message (a detail)".into(),
                operation: Some("rough".into()),
                operation_index: Some(0),
                at_move: Some(1),
                at: Some(point()),
            }],
            warnings: vec!["a warning".into()],
            notes: vec!["a note".into()],
            threads: 1,
            timings: Timings {
                run: vec![stage()],
                operations: vec![OperationTimings {
                    index: 0,
                    name: "rough".into(),
                    stages: vec![stage()],
                }],
            },
            operations: vec![operation],
        }],
        programs: vec![ProgramReport {
            name: "masso".into(),
            post: "masso".into(),
            machine: Some("router".into()),
            setups: vec!["top".into()],
            written: true,
            reason: Some("why".into()),
            files: vec![FileReport {
                path: "top.nc".into(),
                setup: "top".into(),
                operations: vec!["rough".into()],
                profile: "masso".into(),
                lines: 1,
                motion_blocks: 1,
            }],
            removed: vec!["top-02-T2.nc".into()],
            standing: Some(Stands::NotAsPosted),
            not_as_posted: vec![FileStanding {
                path: "top.nc".into(),
                state: FileState::Changed,
            }],
        }],
        compared: vec![ComparedReport {
            setup: "top".into(),
            operation: "rough".into(),
            tolerance_mm: 0.05,
            camcraft: side,
            other: side,
            pitch_mm: 0.1,
            columns_cut: 1,
            alike: 1,
            camcraft_lower: 0,
            camcraft_lower_most_mm: 0.0,
            other_lower: 0,
            other_lower_most_mm: 0.0,
            difference_mm: [0.0; 4],
            map: vec![" . ".into()],
        }],
        resumed: Some(ResumedReport {
            setup: "top".into(),
            output: Some("masso".into()),
            operation: "rough".into(),
            operation_number: 1,
            asked_move: 12,
            from_move: 10,
            path: "top-from-01-10.nc".into(),
            resumes: "top.nc".into(),
            then: vec!["top-02-T2.nc".into()],
            lines: 1,
        }),
    }
}

/// A model's measures are reported as they were worked out.
#[test]
fn a_models_measures_are_reported() {
    let path = crate::test_support::fixture("ops_block.step");
    let model = crate::model::load_model(&path, None, None, 0.05).unwrap();
    let report = model_report("block", &model);
    assert_eq!(report.model, "block");
    let m = model.measures().unwrap();
    let r = report.measures.unwrap();
    assert_eq!(
        r.wall_corners.smallest_radius_mm,
        m.walls.smallest.map(|c| c.radius)
    );
    assert_eq!(r.wall_corners.round, 4);
    assert_eq!(r.holes.count, 3);
    assert_eq!(r.pockets.deepest_mm, m.deepest.map(|p| p.depth));
    assert_eq!(r.below_top_mm.to_bits(), m.below_top.to_bits());
}

/// The document's keys, every one it can hold, are those `keys.txt` lists:
/// a key added, taken away or renamed is a decision, made by writing the
/// list anew (the failure prints it) and saying so in docs/command-line.md.
#[test]
fn the_documents_keys_are_held() {
    let value: serde_json::Value = serde_json::from_str(&full().to_json().unwrap()).unwrap();
    let mut found = BTreeSet::new();
    keys(&value, "", &mut found);
    let found: Vec<String> = found.into_iter().collect();
    let held: Vec<&str> = include_str!("keys.txt").lines().collect();
    assert_eq!(
        found,
        held,
        "the document's keys changed; if that is meant, keys.txt becomes:\n{}",
        found.join("\n")
    );
}

/// A run's document holds every finding of its checks, with its level, and
/// counts each level as the checks do; what the tool met is in it where the
/// run read it; it reads back as JSON.
#[test]
fn a_runs_document_holds_every_check() {
    let ran = run_small();
    let job = crate::test_support::small_job();
    let setup = setup_report(&job, 0, &ran, true);
    let findings: Vec<&checks::Finding> =
        ran.checks.groups.iter().flat_map(|g| &g.findings).collect();
    assert_eq!(setup.checks.len(), findings.len());
    let count = |l: Level| findings.iter().filter(|f| f.level == l).count();
    assert_eq!(setup.counts.fail, count(Level::Fail));
    assert_eq!(setup.counts.warning, count(Level::Warn));
    assert_eq!(setup.counts.note, count(Level::Note));
    assert_eq!(setup.counts.pass, count(Level::Pass));
    for (c, f) in setup.checks.iter().zip(&findings) {
        assert_eq!(c.code, f.code);
        assert_eq!(c.message, f.message);
    }
    assert_eq!(setup.passed, ran.passed());
    let op = &setup.operations[0];
    assert_eq!(op.moves, ran.result.operations[0].path.len());
    assert!(op.fed_mm > 0.0 && op.time.asked_s > 0.0, "{op:?}");
    // No machine says how it moves.
    assert_eq!(op.time.machine_s, None);
    let load = op.load.as_ref().unwrap();
    assert!(load.in_material_s > 0.0, "{load:?}");
    assert!(load.in_material_s + load.in_air_s <= op.time.asked_s * (1.0 + 1e-9));

    let mut doc = Document::new("job", Path::new("small.camcraft"));
    doc.setups.push(setup);
    doc.close(None);
    assert_eq!(doc.passed, ran.passed());
    let back: serde_json::Value = serde_json::from_str(&doc.to_json().unwrap()).unwrap();
    assert_eq!(back["format"], FORMAT);
    assert_eq!(
        back["setups"][0]["checks"].as_array().unwrap().len(),
        findings.len()
    );
}

/// A file inside the job's folder is named from it, with `/` between its
/// folders; one outside, as given.
#[test]
fn a_path_is_named_from_the_jobs_folder() {
    let dir = Path::new("jobs").join("a");
    assert_eq!(shown(&dir.join("nc").join("top.nc"), &dir), "nc/top.nc");
    assert_eq!(shown(Path::new("out/top.nc"), &dir), "out/top.nc");
    assert_eq!(shown(Path::new("top.nc"), Path::new(".")), "top.nc");
    assert_eq!(shown(Path::new("./nc/top.nc"), Path::new(".")), "nc/top.nc");
}
