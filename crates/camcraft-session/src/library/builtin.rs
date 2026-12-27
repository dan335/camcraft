//! The machines and holders camcraft knows without being told ([decision 0021]):
//! a spindle that holds the bit in its own collet, with its nose measured from
//! the maker's drawing, and ATC spindles whose tools sit in holders of their
//! own; mills, one by name with its maker's figures and two kinds of mill to
//! start from; and holders from makers' tables.
//!
//! Only what has been measured or read off a maker's drawing or sheet is here,
//! and, in the two mills to start from, figures typical of their kind. A holder
//! whose flange is wider than its nose and whose flange length is not known
//! (BT30 ER16 and ER20, ISO20) is left out until it is, rather than drawn
//! smaller than it is; ISO30's flange is drawn, from a maker's drawing.
//!
//! [decision 0021]: ../../../../docs/decisions/0021-shank-and-holder.md

use camcraft_core::job::{Coolant, DEFAULT_POST, Holder, HolderSegment, Machine, Motion};

/// The built-in machines, by name: spindles that hold the bit in their own
/// collet, by diameter, then tool changers, by taper, then mills. Each
/// spindle is named for what it is, and its description gives the spindle its
/// figures are from as an example; a mill is named for the machine its
/// figures are from, or, where they are a kind's, for the kind, and says it is
/// a starting point. Each has a fixed id made from its name
/// ([`crate::library::system_id`]), so a job that took one follows it. Each
/// posts with [`DEFAULT_POST`] but the MR-1, which is sold with one control
/// and posts for it: a spindle, or a kind of mill, says nothing of the
/// controller that drives the machine, whose post it is, so a machine copied
/// out of one is given its own.
pub fn builtin_machines() -> Vec<(&'static str, Machine)> {
    let mut machines = spindles();
    machines.extend(mills());
    for (name, machine) in &mut machines {
        machine.id = Some(crate::library::system_id(name));
    }
    machines
}

/// The built-in machines, as [`builtin_machines`] has them, but for their
/// ids.
fn spindles() -> Vec<(&'static str, Machine)> {
    vec![
        (
            "80 mm ER20 spindle",
            Machine {
                id: None,
                description: "an 80 mm water-cooled ER20 spindle, its nut and body, such as \
                              the GDK80, from whose drawing these are"
                    .into(),
                // A spindle, not a machine: its controller is the machine's.
                post: DEFAULT_POST.into(),
                spindle: "ER20".into(),
                holders: false,
                // From the GDK80's drawing: the nut's face is 26 mm below the
                // spindle's boss. The nut is 19.5 of it; the 6.5 above, the
                // spindle's threaded nose, is narrower than the nut and taken
                // at its diameter.
                nose: vec![
                    HolderSegment::cylinder(35.0, 19.5),
                    HolderSegment::cylinder(35.0, 6.5),
                    HolderSegment::cylinder(78.0, 15.0),
                    HolderSegment::cylinder(80.0, 160.0),
                ],
                // A spindle, not a machine: how it moves is the machine's.
                motion: None,
                fastest_feed: None,
                ..Machine::default()
            },
        ),
        ("ISO20 ATC spindle", atc("ISO20")),
        ("ISO30 ATC spindle", atc("ISO30")),
        ("4 HP ISO30 ATC spindle", iso30_4hp()),
        ("BT30 ATC spindle", atc("BT30")),
    ]
}

/// A 4 HP (3 kW) fan-cooled tool-changing spindle taking ISO30 holders, its
/// body drawn above the holder's gauge line from the 3D model its seller
/// publishes of its AV40S ("AV40S_Spindle.STEP", Avid CNC; its spec sheet,
/// "av40s_spindle_specs.pdf", gives the ISO30 taper and 3.0 kW): the shaft's
/// end at the gauge line, the taper's bore opening there at 31.75 across, the
/// ISO30 gauge diameter. Each segment is the model's round parts there, at
/// their widest; where the body is not round, as wide as its furthest reach
/// from the axis, so nothing is drawn smaller than it is:
///
/// - 0 to 1.02: the shaft's end, chamfered from 37.96 to 40;
/// - 1.02 to 2.5: the turning sleeve's cone, 57.2 to 63.2;
/// - 2.5 to 4.32: the sleeve, 63.24, its chamfer inside it;
/// - 4.32 to 7.49: the front housing's 45° chamfer, 76.2 to 82.55;
/// - 7.49 to 53.15: the front housing, 82.55;
/// - 53.15 to 53.91: a chamfer, 82.55 to 95.25;
/// - 53.91 to 66.23: the bearing housing, 95.25, with features out to 106.4;
/// - 66.23 to 190: the body, a 133.35 circle cut flat to 101.6 by 114.4;
/// - 190 to 317: the body with a box on one side reaching 95.8 from the
///   axis (one on the other, from 202.8, reaches 76.2, and its fittings from
///   236 up 89), so 191.6 across;
/// - 317 to 326.58: the body again, 133.35;
/// - 326.58 to 348.8: its top cap, reaching 66.3 from the axis.
///
/// Not in the model and not published: how it is clamped to the machine, a
/// dust shoe, and the tool release's air parts; they are not drawn.
fn iso30_4hp() -> Machine {
    let taper = |lower: f64, upper: f64, length: f64| HolderSegment {
        length,
        lower_diameter: lower,
        upper_diameter: upper,
    };
    Machine {
        id: None,
        description: "a 4 HP fan-cooled tool changer taking ISO30 holders, its body drawn \
                      above the holder, such as Avid CNC's AV40S, from whose published \
                      model these are"
            .into(),
        post: DEFAULT_POST.into(),
        spindle: "ISO30".into(),
        holders: true,
        nose: vec![
            taper(37.96, 40.0, 1.02),
            taper(57.2, 63.2, 1.48),
            HolderSegment::cylinder(63.24, 1.82),
            taper(76.2, 82.55, 3.17),
            HolderSegment::cylinder(82.55, 45.66),
            taper(82.55, 95.25, 0.76),
            HolderSegment::cylinder(106.4, 12.32),
            HolderSegment::cylinder(133.35, 123.77),
            HolderSegment::cylinder(191.6, 127.0),
            HolderSegment::cylinder(133.35, 9.58),
            HolderSegment::cylinder(132.6, 22.22),
        ],
        // A spindle, not a machine: how it moves is the machine's.
        motion: None,
        fastest_feed: None,
        ..Machine::default()
    }
}

/// The built-in mills: what their spindles do, and how fast they feed where
/// that is published. None says how it moves: no acceleration is published
/// for any.
fn mills() -> Vec<(&'static str, Machine)> {
    vec![
        // A small gantry mill for steel, from its maker's brochure
        // (Langmuir Systems, "MR1_Brochure.pdf") and cutting guide
        // ("CuttingParameters-GettingStartedReferenceGuide"): a servo spindle
        // turning 0 to 8 000 rev/min under program control, 2.5 kW, 3.5 lb-ft
        // (4.7 N·m) at 500 rev/min and 2.2 lb-ft (3.0 N·m) at 8 000, so all
        // its power from 2.5 · 30 000 / (π · 4.745) = 5 030 rev/min; it
        // cannot turn backwards; ER20; flood coolant, on M8 and off M9. X and
        // Y feed to 100 in/min, 2 540 mm/min, and Z to 40, 1 016: with no
        // acceleration published they are no motion, and the fastest feed
        // asked of it is its X and Y's (Z's has nowhere to go). Its X and Y
        // are ball screws, the play at most 0.025 mm, and its maker's chart
        // roughs steel climbing, so it does not rough conventional. It is
        // sold with one control, so it posts for it: no tool change, a file
        // for each tool.
        (
            "Langmuir MR-1",
            Machine {
                description: "Langmuir Systems' MR-1, a small gantry mill for steel, its \
                              figures from its maker's brochure"
                    .into(),
                post: "cutcontrol".into(),
                spindle: "ER20".into(),
                fastest_feed: Some(2540.0),
                min_rpm: Some(0),
                max_rpm: Some(8000),
                power: Some(2.5),
                rated_rpm: Some(5030),
                reverses: Some(false),
                coolant: Some(vec![Coolant::Flood]),
                ..Machine::default()
            },
        ),
        // A benchtop mill converted to CNC: such mills turn about 80 to
        // 5 000 rev/min, and with play in their screws are roughed
        // conventional, climbing only on light finishing passes. Neither
        // their power nor whether they reverse is said of the kind.
        (
            "benchtop mill",
            Machine {
                description: "a starting point, not a machine: a benchtop mill converted to \
                              CNC, its screws with play. Put in your own machine's figures."
                    .into(),
                min_rpm: Some(80),
                max_rpm: Some(5000),
                rough_conventional: true,
                ..Machine::default()
            },
        ),
        // A small machining centre: a mill with a tool changer, its spindle
        // to 10 000 rev/min. Its torque, about 30 N·m, is said of the kind
        // without the speed it holds it to, so no power is given.
        (
            "machining centre",
            Machine {
                description: "a starting point, not a machine: a small machining centre, its \
                              tools in holders. Put in your own machine's figures."
                    .into(),
                holders: true,
                max_rpm: Some(10000),
                ..Machine::default()
            },
        ),
    ]
}

/// A spindle whose tools sit in holders of their own.
fn atc(spindle: &str) -> Machine {
    Machine {
        id: None,
        description: format!("an automatic tool changer taking {spindle} holders"),
        post: DEFAULT_POST.into(),
        spindle: spindle.into(),
        holders: true,
        nose: Vec::new(),
        motion: None,
        fastest_feed: None,
        ..Machine::default()
    }
}

/// A kind of machine, by how it is built and driven, with figures of how one
/// such machine moves: a start for a machine's motion, never a default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionKind {
    /// What kind of machine it is, in plain words, no two alike.
    pub name: &'static str,
    /// Machines of the kind: the one its figures are from, and others only
    /// where their maker's own page says they are built so.
    pub examples: &'static str,
    /// Where its figures come from, in a few words.
    pub source: &'static str,
    /// Its figures.
    pub motion: Motion,
}

/// Kinds of machine with figures of how such a machine moves, to start a
/// machine's motion from ([decision 0053]), lightest built first: each kind is
/// named for how it is built and driven, with the machine its figures are
/// from as an example, and other machines of the kind where their makers say
/// they are built so. Each is a start to replace with the machine's own, its
/// controller's settings or better a fit from a timed run, never a default.
/// Every kind is as quick in X as in Y.
///
/// [decision 0053]: ../../../../docs/decisions/0053-how-a-machine-moves.md
pub fn motion_kinds() -> Vec<MotionKind> {
    vec![
        MotionKind {
            // The settings a new X-Carve 500 mm reports, belts across and a
            // screw in Z, as an owner posted them on its maker's forum
            // (Inventables community, "X-carve Grbl Default Settings - 500mm",
            // $110 to $122 and $11). Inventables' "X-Carve vs X-Carve Pro"
            // gives its belts on X and Y; Carbide 3D's "Shapeoko 4" post gives
            // the Shapeoko 4's belts.
            name: "Light router driven by belts",
            examples: "Such as the X-Carve, whose figures these are, or the Shapeoko 4.",
            source: "The X-Carve's default controller settings, as posted on its maker's forum.",
            motion: Motion {
                top_speed: [8000.0, 8000.0, 500.0],
                acceleration: [500.0, 500.0, 50.0],
                junction_deviation: 0.02,
            },
        },
        MotionKind {
            // The maker's published default settings for the LongMill's
            // original controller (Sienci Labs, "EEPROM Settings - LongMill
            // CNC", $110 to $122 and $11). Sienci's LongMill MK3 page gives
            // its lead screws on all three axes.
            name: "Router driven by lead screws",
            examples: "Such as the LongMill, whose figures these are.",
            source: "The LongMill's original controller's defaults, as its maker publishes them.",
            motion: Motion {
                top_speed: [4000.0, 4000.0, 3000.0],
                acceleration: [750.0, 750.0, 500.0],
                junction_deviation: 0.01,
            },
        },
        MotionKind {
            // A Onefinity Elite's, fitted from timed runs of one ([decision
            // 0053]): its top speeds are its controller's, 600 in/min across
            // as its maker gives its rapids ("Onefinity Gen 2 Elite CNC
            // Router") and 300 down; its acceleration and junction deviation
            // fit its runs and are not what its controller is set to (every
            // axis 500 mm/s²). Its maker gives its ball screws on every axis
            // ("Introducing the all new Gen 2 Elite Series"); Carbide 3D's
            // "Introducing Shapeoko 5 Pro" and Sienci's AltMill page give
            // theirs.
            name: "Fast gantry router with ball screws",
            examples: "Such as the Onefinity Elite, whose figures these are, the Shapeoko 5 Pro \
                       or the AltMill.",
            source: "Fitted from timed runs of one Onefinity Elite, not its controller's settings.",
            motion: Motion {
                top_speed: [15240.0, 15240.0, 7620.0],
                acceleration: [700.0, 700.0, 700.0],
                junction_deviation: 0.006,
            },
        },
        MotionKind {
            // The maker's published kinematics of the Tormach 24R (Tormach
            // knowledge base, "Machine Kinematics"): 200 in/min on every axis,
            // 60 in/s² across and 15 in/s² in Z. Its page gives its ball
            // screws and cast-iron base, its specifications 900 lb. It
            // publishes no corner figure, so the junction deviation GRBL's
            // guide to its settings gives as usual, 0.01 mm ("Grbl v1.1
            // Configuration", $11).
            name: "Heavy cast-iron router with ball screws",
            examples: "Such as the Tormach 24R, whose figures these are.",
            source: "The Tormach 24R's speeds and accelerations, as its maker publishes them.",
            motion: Motion {
                top_speed: [5080.0, 5080.0, 5080.0],
                acceleration: [1524.0, 1524.0, 381.0],
                junction_deviation: 0.01,
            },
        },
    ]
}

/// The built-in machine called `name`.
pub fn builtin_machine(name: &str) -> Option<Machine> {
    builtin_machines()
        .into_iter()
        .find_map(|(n, m)| (n == name).then_some(m))
}

/// The built-in holders.
pub fn builtin_holders() -> Vec<Holder> {
    let one = |name: &str, d: f64, l: f64| Holder {
        name: name.into(),
        segments: vec![HolderSegment::cylinder(d, l)],
    };
    vec![
        // Collet nuts on their own, where a router's spindle or a holder
        // below the nut is not drawn: the standard nuts' outside, by size.
        one("ER11 nut", 19.0, 11.8),
        one("ER16 nut", 27.5, 18.0),
        one("ER20 nut", 35.0, 19.5),
        one("ER25 nut", 42.0, 20.5),
        one("ER32 nut", 50.0, 23.0),
        // Bilz's catalogue: nose diameter by gauge length, from the nut's
        // face to the gauge line. BT30's flange is 46 across: the ER25's
        // nose, 42, is drawn that wide, so the flange is inside it.
        one("BT30 ER25, 70 long", 46.0, 70.0),
        one("BT30 ER32, 70 long", 50.0, 70.0),
        one("ISO30 ER32, 50 long", 50.0, 50.0),
        // ISO30 (ISO 7388-1, DIN 69871) holders 70 long, gauge line to nut
        // face, after Kemmler's drawing of its SK30 ER16 (302.02.10): a flange
        // 50 across below the gauge line, about 19.5 long scaled off it and
        // taken as 20, the same on every SK30 shank; below it the nut, as wide
        // as anything there.
        iso30("ISO30 ER16, 70 long", 32.0),
        iso30("ISO30 ER20, 70 long", 35.0),
        iso30("ISO30 ER25, 70 long", 42.0),
        iso30("ISO30 ER32, 70 long", 50.0),
    ]
}

/// An ISO30 ER holder 70 long whose nut is `nut` across.
fn iso30(name: &str, nut: f64) -> Holder {
    Holder {
        name: name.into(),
        segments: vec![
            HolderSegment::cylinder(nut, 50.0),
            HolderSegment::cylinder(50.0, 20.0),
        ],
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    /// Every built-in machine is one a job takes, under a name of its own, and
    /// says nothing of how it moves, a spindle being no machine and no mill's
    /// acceleration published; every holder checks clean on a tool.
    #[test]
    fn every_built_in_checks_clean() {
        let machines = builtin_machines();
        for (name, machine) in &machines {
            assert_eq!(machine.fault(), None, "{name}");
            assert_eq!(builtin_machine(name).as_ref(), Some(machine));
            assert_eq!(machine.motion, None, "{name}");
            assert!(!machine.description.is_empty(), "{name}");
            let post = if *name == "Langmuir MR-1" {
                "cutcontrol"
            } else {
                DEFAULT_POST
            };
            assert_eq!(machine.post, post, "{name}");
            assert!(
                camcraft_post::profile::Profile::builtin_names().any(|p| p == machine.post),
                "{name} posts {}, which is no built-in profile",
                machine.post
            );
        }
        let names: std::collections::BTreeSet<_> = machines.iter().map(|(n, _)| *n).collect();
        assert_eq!(
            names.len(),
            machines.len(),
            "two built-in machines share a name"
        );
        for holder in builtin_holders() {
            let tool = camcraft_core::job::ToolSpec {
                holder: Some(holder.clone()),
                ..camcraft_core::job::ToolSpec::default()
            };
            assert!(tool.check().is_empty(), "{}", holder.name);
        }
    }

    /// Each kind of machine's figures are a motion a job takes, as quick in
    /// X as in Y, each kind named apart from the rest and with an example and
    /// a source; and they go from the lightest built to the heaviest.
    #[test]
    fn every_motion_kind_is_one_a_job_takes() {
        let kinds = motion_kinds();
        for kind in &kinds {
            assert_eq!(kind.motion.fault(), None, "{}", kind.name);
            let m = kind.motion;
            assert_eq!(m.top_speed[0], m.top_speed[1], "{}", kind.name);
            assert_eq!(m.acceleration[0], m.acceleration[1], "{}", kind.name);
            assert!(kind.examples.starts_with("Such as "), "{}", kind.name);
            assert!(
                kind.examples.contains("whose figures these are"),
                "{}",
                kind.name
            );
            assert!(!kind.source.is_empty(), "{}", kind.name);
            let machine = Machine {
                motion: Some(m),
                ..Machine::default()
            };
            assert_eq!(machine.fault(), None, "{}", kind.name);
        }
        let names: std::collections::BTreeSet<_> =
            kinds.iter().map(|k| k.name.to_lowercase()).collect();
        assert_eq!(names.len(), kinds.len(), "two kinds share a name");
        let examples: std::collections::BTreeSet<_> = kinds.iter().map(|k| k.examples).collect();
        assert_eq!(examples.len(), kinds.len());
        let named: Vec<&str> = kinds.iter().map(|k| k.name).collect();
        assert_eq!(
            named,
            [
                "Light router driven by belts",
                "Router driven by lead screws",
                "Fast gantry router with ball screws",
                "Heavy cast-iron router with ball screws",
            ],
            "lightest built first"
        );
    }

    /// The gantry mill has its maker's published figures, its torque at 500
    /// and 8 000 rev/min the brochure's 4.7 and 3.0 N·m; the two kinds of
    /// mill say they are starting points; and no spindle says anything of
    /// its own spindle's speeds, power, reversing or coolant.
    #[test]
    fn the_mills_have_their_figures() {
        let mill = builtin_machine("Langmuir MR-1").unwrap();
        assert_eq!((mill.min_rpm, mill.max_rpm), (Some(0), Some(8000)));
        assert_eq!(mill.power, Some(2.5));
        assert_eq!(format!("{:.1}", mill.torque_at(500.0).unwrap()), "4.7");
        assert_eq!(format!("{:.1}", mill.torque_at(8000.0).unwrap()), "3.0");
        assert_eq!(mill.reverses, Some(false));
        assert_eq!(mill.coolant, Some(vec![Coolant::Flood]));
        assert_eq!(mill.spindle, "ER20");
        assert_eq!(mill.fastest_feed, Some(2540.0));
        assert!(!mill.rough_conventional, "its maker roughs steel climbing");
        for kind in ["benchtop mill", "machining centre"] {
            let m = builtin_machine(kind).unwrap();
            assert!(m.description.starts_with("a starting point"), "{kind}");
            assert!(m.max_rpm.is_some(), "{kind}");
        }
        assert!(builtin_machine("benchtop mill").unwrap().rough_conventional);
        for (name, m) in spindles() {
            assert_eq!(
                (m.max_rpm, m.power, m.reverses, m.coolant),
                (None, None, None, None),
                "{name}"
            );
        }
    }

    /// A tool changer's body drawn from its model stands on a tool's holder,
    /// from the holder's gauge line up.
    #[test]
    fn the_4_hp_iso30_spindle_stands_on_its_holder() {
        let spindle = builtin_machine("4 HP ISO30 ATC spindle").unwrap();
        assert!(spindle.holders);
        let length: f64 = spindle.nose.iter().map(|s| s.length).sum();
        assert!((length - 348.8).abs() < 1e-9, "{length}");
        let holder = builtin_holders()
            .into_iter()
            .find(|h| h.name.starts_with("ISO30 ER32"))
            .unwrap();
        let tool = camcraft_core::job::ToolSpec {
            stickout: Some(25.0),
            holder: Some(holder.clone()),
            ..camcraft_core::job::ToolSpec::default()
        };
        let held = camcraft_core::cutter::assembly::Assembly::of(&tool, Some(&spindle));
        let holder_top: f64 = 25.0 + holder.segments.iter().map(|s| s.length).sum::<f64>();
        let body = held
            .pieces
            .iter()
            .find(|p| p.kind == camcraft_core::cutter::assembly::PieceKind::Nose)
            .unwrap();
        assert!((body.bottom - holder_top).abs() < 1e-9);
    }
}
