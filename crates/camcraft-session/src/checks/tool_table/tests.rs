use super::*;
use crate::posting::post::tests::example;
use camcraft_core::job::{Files, Machine, TableTool, ToolSpec};

/// The example's rough and finish, T1 and T2 where nothing numbers them, on
/// its machine as `edit` leaves it, and what CC264 says of them.
fn said_with(uses_numbers: bool, edit: impl Fn(&mut Job, &mut Machine)) -> Vec<String> {
    let (mut job, _, mut ran) = example();
    let name = job.outputs[0].machine.clone();
    let mut machine = job.machines[&name].clone();
    edit(&mut job, &mut machine);
    job.machines.insert(name, machine);
    check_programs(&mut ran, &job, 0, uses_numbers);
    assert!(ran.checks.passed(), "a warning, never a failure");
    let said = |ran: &Ran| -> Vec<String> {
        ran.checks
            .groups
            .iter()
            .flat_map(|g| g.findings.iter().map(move |f| (g, f)))
            .filter(|(_, f)| f.code == "CC264")
            .map(|(g, f)| {
                assert_eq!((g.op, f.level), (None, Level::Warn));
                f.message.clone()
            })
            .collect()
    };
    let once = said(&ran);
    check_programs(&mut ran, &job, 0, uses_numbers);
    assert_eq!(said(&ran), once, "said again, in place of the last");
    once
}

fn load(job: &Job, machine: &mut Machine, number: u32, tool: &str) {
    let held = TableTool::of(tool, &job.tools[tool]);
    machine.tool_table.insert(number, held);
}

/// Another cutter, one no tool of the job is.
fn upcut() -> TableTool {
    let other = ToolSpec {
        diameter: 6.35,
        ..ToolSpec::default()
    };
    TableTool::of("1/4 upcut", &other)
}

/// Each way a tool can be other than as the machine has it loaded, in the
/// words a person reads; nothing where every tool is as loaded.
#[test]
fn a_tool_not_as_loaded_is_said() {
    let none: [String; 0] = [];
    let as_loaded = |job: &mut Job, m: &mut Machine| {
        load(job, m, 3, "rough-6-flat");
        load(job, m, 4, "finish-6-ball");
    };
    assert_eq!(said_with(true, as_loaded), none);

    // T3 is another cutter there, as the number typed for the job has it.
    let another = said_with(true, |job, m| {
        load(job, m, 4, "finish-6-ball");
        m.tool_table.insert(3, upcut());
        m.tool_numbers.insert("rough-6-flat".into(), 3);
    });
    assert_eq!(
        another,
        [
            "T3 is the 1/4 upcut on router. This job uses T3 for the rough-6-flat: load it \
             before running."
        ]
    );

    // The table has neither the tool nor its number.
    let missing = said_with(true, |job, m| load(job, m, 4, "finish-6-ball"));
    assert_eq!(
        missing,
        [
            "Router does not have the rough-6-flat in its tool table. This job uses T5 for it: \
             load it as T5 before running."
        ]
    );

    // It has the tool under another number than the one typed.
    let moved = said_with(true, |job, m| {
        as_loaded(job, m);
        m.tool_numbers.insert("rough-6-flat".into(), 9);
    });
    assert_eq!(
        moved,
        [
            "The rough-6-flat is T3 on router. This job uses T9 for it: load it as T9 before \
             running."
        ]
    );
}

/// Nothing is said where the table is empty, where the post has no use of
/// numbers, or of a tool the NC programs do not write.
#[test]
fn nothing_is_said_where_no_table_or_number_is_used() {
    let none: [String; 0] = [];
    assert_eq!(said_with(true, |_, _| {}), none, "no table");
    let other = |_: &mut Job, m: &mut Machine| {
        m.tool_table.insert(1, upcut());
    };
    assert_eq!(said_with(true, other).len(), 2);
    assert_eq!(said_with(false, other), none, "no use of numbers");
    let one = said_with(true, |job, m| {
        other(job, m);
        job.outputs[0].setups[0].operations = Some(vec!["finish".into()]);
    });
    assert_eq!(one.len(), 1, "{one:?}");
    assert!(one[0].contains("finish-6-ball"), "{one:?}");
}

/// Two operations with one tool: said once.
#[test]
fn a_tool_is_said_once() {
    let said = said_with(true, |job, m| {
        m.tool_table.insert(1, upcut());
        job.setups[0].operations[1].tool = Some("rough-6-flat".into());
        job.outputs[0].files = Files::PerTool;
    });
    assert_eq!(said.len(), 1, "{said:?}");
}
