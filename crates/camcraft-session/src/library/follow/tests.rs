use super::*;
use crate::library::system::add_system;
use camcraft_core::job::{Motion, ToolKind};

fn flat(id: Option<&str>, diameter: f64, stickout: f64) -> ToolSpec {
    ToolSpec {
        id: id.map(str::to_string),
        kind: ToolKind::Flat,
        diameter,
        stickout: Some(stickout),
        ..ToolSpec::default()
    }
}

/// A library of the person's tools, in two folders, the System library
/// beside them.
fn library() -> Folder {
    let mut root = Folder::default();
    let m = root.create(&[], "machine_01").unwrap();
    root.at_mut(&m)
        .unwrap()
        .tools
        .insert("flat-6".into(), flat(Some("t6"), 6.0, 30.0));
    root.tools
        .insert("flat-3".into(), flat(Some("t3"), 3.0, 20.0));
    add_system(&mut root);
    root
}

fn libs<'a>(
    tools: Option<&'a Folder>,
    machines: Option<&'a BTreeMap<String, Machine>>,
    system: &'a [(&'static str, Machine)],
) -> Libraries<'a> {
    Libraries {
        tools,
        machines,
        system_machines: system,
    }
}

/// A job's tool of a library tool is made equal to it, every field, and what
/// changed is said; one whose tool is gone stays; with the library not read,
/// nothing follows.
#[test]
fn a_tool_follows_its_library() {
    let root = library();
    let none = BTreeMap::new();
    let mut job = Job::default();
    job.tools.insert("mine".into(), flat(Some("t6"), 6.0, 25.0));
    job.tools.insert("gone".into(), flat(Some("x9"), 4.0, 25.0));
    job.tools.insert("own".into(), flat(None, 5.0, 25.0));
    let before = job.clone();

    let read = libs(Some(&root), Some(&none), &[]);
    let followed = follow(&mut job, &read);
    assert_eq!(
        followed,
        [Followed {
            what: "tool",
            name: "mine".into(),
            changes: vec![
                "library_name none → \"flat-6\"".into(),
                "stickout 25.0 → 30.0".into()
            ],
        }]
    );
    assert_eq!(
        followed[0].line(),
        "tool 'mine' follows the tool library: library_name none → \"flat-6\", stickout 25.0 → 30.0"
    );
    let there = ToolSpec {
        library_name: Some("flat-6".into()),
        ..flat(Some("t6"), 6.0, 30.0)
    };
    assert_eq!(job.tools["mine"], there, "and what the library calls it");
    assert_eq!(
        job.tools["gone"], before.tools["gone"],
        "not in the library"
    );
    assert_eq!(job.tools["own"], before.tools["own"], "of no library tool");
    assert!(follow(&mut job, &read).is_empty(), "the same now");
    assert_eq!(
        read.tool_standing(&job.tools["mine"]),
        Standing::Follows(Place::Tool(vec!["machine_01".into()], "flat-6".into()))
    );
    assert_eq!(
        read.tool_standing(&job.tools["gone"]),
        Standing::NotInLibrary
    );
    assert_eq!(read.tool_standing(&job.tools["own"]), Standing::NotLinked);

    let mut unread = before.clone();
    let not_read = libs(None, Some(&none), &[]);
    assert!(follow(&mut unread, &not_read).is_empty());
    assert_eq!(unread, before);
    assert_eq!(
        not_read.tool_standing(&unread.tools["mine"]),
        Standing::NotRead
    );
}

/// A library tool renamed, or moved to another folder, is the same tool: its
/// copy still follows it.
#[test]
fn a_tool_renamed_or_moved_is_still_followed() {
    let mut root = library();
    let tool = root
        .at_mut(&["machine_01".into()])
        .unwrap()
        .tools
        .remove("flat-6")
        .unwrap();
    let other = root.create(&[], "machine_02").unwrap();
    root.at_mut(&other)
        .unwrap()
        .tools
        .insert("six".into(), ToolSpec { rpm: 9000, ..tool });
    let none = BTreeMap::new();
    let read = libs(Some(&root), Some(&none), &[]);
    let mut job = Job::default();
    job.tools.insert("mine".into(), flat(Some("t6"), 6.0, 30.0));
    let followed = follow(&mut job, &read);
    assert_eq!(
        followed[0].changes,
        ["library_name none → \"six\"", "rpm 18000 → 9000"]
    );
    assert_eq!(job.tools["mine"].library_name.as_deref(), Some("six"));
    assert!(follow(&mut job, &read).is_empty(), "followed once");
    assert_eq!(
        read.tool_standing(&job.tools["mine"]),
        Standing::Follows(Place::Tool(vec!["machine_02".into()], "six".into()))
    );
}

/// A machine follows the person's machine, or a built-in one, as a tool
/// does.
#[test]
fn a_machine_follows_its_library() {
    let motion = Motion {
        top_speed: [8000.0, 8000.0, 500.0],
        acceleration: [500.0, 500.0, 50.0],
        junction_deviation: 0.02,
    };
    let mut machines = BTreeMap::new();
    machines.insert(
        "router".to_string(),
        Machine {
            id: Some("m1".into()),
            motion: Some(motion),
            ..Machine::default()
        },
    );
    let system = crate::builtin_machines();
    let read = libs(None, Some(&machines), &system);
    let mut job = Job::default();
    job.machines.insert(
        "mine".into(),
        Machine {
            id: Some("m1".into()),
            ..Machine::default()
        },
    );
    let (name, builtin) = system[0].clone();
    job.machines.insert(
        "spindle".into(),
        Machine {
            description: "changed by hand".into(),
            ..builtin.clone()
        },
    );
    let followed = follow(&mut job, &read);
    assert_eq!(followed.len(), 2);
    assert_eq!(job.machines["mine"].motion, Some(motion));
    assert_eq!(job.machines["spindle"], builtin);
    assert_eq!(
        read.machine_standing(&job.machines["spindle"]),
        Standing::Follows(Place::SystemMachine(name.into()))
    );
    let unread = libs(None, None, &system);
    assert_eq!(
        unread.machine_standing(&job.machines["spindle"]),
        Standing::NotRead
    );
}

/// A job made before ids is linked by name: to the one tool of its name;
/// among several, to the one with its shape; to none where none, or more
/// than one, has it; the person's library before the System one.
#[test]
fn a_job_made_before_ids_is_linked_by_name() {
    let mut root = library();
    // A second flat-6, a 1/4" one, in another folder.
    let other = root.create(&[], "machine_02").unwrap();
    root.at_mut(&other)
        .unwrap()
        .tools
        .insert("flat-6".into(), flat(None, 6.35, 30.0));
    let none = BTreeMap::new();
    let read = libs(Some(&root), Some(&none), &[]);
    let mut job = Job::default();
    job.tools.insert("flat-3".into(), flat(None, 3.2, 20.0));
    job.tools.insert("flat-6".into(), flat(None, 6.35, 25.0));
    job.tools.insert("1/4 upcut".into(), flat(None, 6.35, 25.0));
    job.tools.insert("nowhere".into(), flat(None, 6.0, 25.0));
    job.tools
        .insert("linked".into(), flat(Some("t3"), 3.0, 20.0));
    let links: BTreeMap<String, Result<(Place, Option<String>), String>> =
        links_by_name(&job, &read)
            .into_iter()
            .map(|l| (l.name, l.to))
            .collect();
    assert_eq!(links.len(), 4, "the linked one is not looked at");
    assert_eq!(
        links["flat-3"],
        Ok((Place::Tool(Vec::new(), "flat-3".into()), Some("t3".into()))),
        "the one of its name, whatever its shape"
    );
    assert_eq!(
        links["flat-6"],
        Ok((
            Place::Tool(vec!["machine_02".into()], "flat-6".into()),
            None
        )),
        "of two, the one of its shape, which has no id yet"
    );
    assert_eq!(
        links["1/4 upcut"],
        Ok((
            Place::Tool(vec![SYSTEM.into(), "End mills".into()], "1/4 upcut".into()),
            Some(crate::library::system_id("1/4 upcut"))
        )),
        "the System library's, where the person has none of its name"
    );
    assert_eq!(
        links["nowhere"],
        Err("no tool in the tool library is called 'nowhere'".into())
    );

    // Two of its name and its shape: none, and said.
    let mut twins = root.clone();
    twins.tools.insert("flat-6".into(), flat(None, 6.35, 40.0));
    let read = libs(Some(&twins), Some(&none), &[]);
    let link = links_by_name(&job, &read)
        .into_iter()
        .find(|l| l.name == "flat-6")
        .unwrap();
    assert_eq!(
        link.to,
        Err("3 tools in the tool library are called 'flat-6', and 2 of them have its shape".into())
    );

    // The library not read: nothing is linked.
    assert!(links_by_name(&job, &libs(None, None, &[])).is_empty());
}

/// A machine made before ids is linked to the person's of its name, or the
/// built-in one.
#[test]
fn a_machine_made_before_ids_is_linked_by_name() {
    let mut machines = BTreeMap::new();
    machines.insert("router".to_string(), Machine::default());
    let system = crate::builtin_machines();
    let (spindle, builtin) = system[0].clone();
    let mut job = Job::default();
    job.machines.insert("router".into(), Machine::default());
    job.machines.insert(spindle.into(), Machine::default());
    job.machines.insert("other".into(), Machine::default());
    // Given its post by a format-2 job's step to format 3, which the library's
    // of its name does not have (decision 0081).
    job.machines.insert("grbl".into(), Machine::posting("grbl"));
    machines.insert("grbl".to_string(), Machine::default());
    let read = libs(None, Some(&machines), &system);
    let links: BTreeMap<String, Result<(Place, Option<String>), String>> =
        links_by_name(&job, &read)
            .into_iter()
            .map(|l| (l.name, l.to))
            .collect();
    assert_eq!(links["router"], Ok((Place::Machine("router".into()), None)));
    assert_eq!(
        links[spindle],
        Ok((Place::SystemMachine(spindle.into()), builtin.id))
    );
    assert!(links["other"].is_err());
    assert_eq!(
        links["grbl"],
        Err("the machine library's 'grbl' posts with 'masso', and the job's with 'grbl'".into()),
        "never linked to one that posts otherwise"
    );
}

/// A tool followed from its library leaves the job's formulas and variables
/// as they are: what reads the tool is worked out again from the tool as it
/// now is, and what reads a variable as before.
#[test]
fn a_tool_followed_leaves_formulas_alone() {
    use camcraft_core::job::{LengthUnit, Operation, Setup, StrategySpec, Variable};
    let root = library();
    let none = BTreeMap::new();
    let mut job = Job {
        unit: LengthUnit::Inch,
        ..Job::default()
    };
    job.variables
        .insert("depth".into(), Variable::Formula("0.25 / 2".into()));
    job.tools.insert("mine".into(), flat(Some("t6"), 4.0, 30.0));
    let mut op = Operation::new("rough", StrategySpec::named("adaptive").unwrap());
    op.tool = Some("mine".into());
    op.expressions
        .insert("passes.stepover".into(), "tool_diameter * 0.4".into());
    op.expressions
        .insert("passes.stepdown".into(), "depth".into());
    job.setups.push(Setup {
        operations: vec![op],
        ..Setup::new("s")
    });
    assert!(job.work_out_expressions().is_empty());
    let before = job.clone();

    let followed = follow(&mut job, &libs(Some(&root), Some(&none), &[]));
    assert_eq!(followed.len(), 1);
    assert_eq!(job.variables, before.variables);
    let (now, was) = (
        &job.setups[0].operations[0],
        &before.setups[0].operations[0],
    );
    assert_eq!(now.expressions, was.expressions);
    assert!(job.work_out_expressions().is_empty());
    let op = &job.setups[0].operations[0];
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(near(op.passes.stepover, 6.0 * 0.4), "the tool as it now is");
    assert!(
        op.passes.stepdown.is_some_and(|d| near(d, 0.125 * 25.4)),
        "the variable, in inches"
    );
}

/// A job's machine takes its library machine's tool table, and keeps the
/// numbers typed for the job and those it was given. Each tool in the table
/// is said as the tool library has it now, by its id; one gone from there, or
/// a tool library not read, as the table has it. A table changed changes the
/// job's; nothing a job does changes the library's.
#[test]
fn a_machines_tool_table_follows() {
    let mut root = library();
    let held =
        |name: &str, id: &str, diameter: f64| TableTool::of(name, &flat(Some(id), diameter, 30.0));
    let mut machines = BTreeMap::new();
    machines.insert(
        "router".to_string(),
        Machine {
            id: Some("m1".into()),
            tool_table: BTreeMap::from([
                (3, held("flat-6", "t6", 6.0)),
                (4, held("sold", "x9", 4.0)),
            ]),
            ..Machine::default()
        },
    );
    let library = machines.clone();
    let mut job = Job::default();
    let ours = Machine {
        id: Some("m1".into()),
        tool_numbers: BTreeMap::from([("a".into(), 5)]),
        given_numbers: BTreeMap::from([("b".into(), 6)]),
        ..Machine::default()
    };
    job.machines.insert("mine".into(), ours.clone());

    let followed = follow(&mut job, &libs(Some(&root), Some(&machines), &[]));
    assert_eq!(followed.len(), 1);
    assert_eq!(
        job.machines["mine"].tool_table,
        library["router"].tool_table
    );
    assert_eq!(job.machines["mine"].tool_numbers, ours.tool_numbers);
    assert_eq!(job.machines["mine"].given_numbers, ours.given_numbers);
    assert!(follow(&mut job, &libs(Some(&root), Some(&machines), &[])).is_empty());

    // The tool renamed and ground down in the library: the same tool.
    let m = root.at_mut(&["machine_01".into()]).unwrap();
    let mut six = m.tools.remove("flat-6").unwrap();
    six.diameter = 5.9;
    m.tools.insert("reground".into(), six);
    follow(&mut job, &libs(Some(&root), Some(&machines), &[]));
    assert_eq!(
        job.machines["mine"].tool_table,
        BTreeMap::from([
            (3, held("reground", "t6", 5.9)),
            (4, held("sold", "x9", 4.0))
        ])
    );
    let unread = libs(None, Some(&machines), &[]);
    assert_eq!(
        unread.tool_table(&library["router"]),
        library["router"].tool_table
    );

    // Another tool loaded as T3 in the library.
    let router = machines.get_mut("router").unwrap();
    router.tool_table.insert(3, held("flat-3", "t3", 3.0));
    follow(&mut job, &libs(Some(&root), Some(&machines), &[]));
    assert_eq!(
        job.machines["mine"].tool_table[&3],
        held("flat-3", "t3", 3.0)
    );
}
