//! A setup that starts from what another left: the key, its checks, the
//! order setups run in, and the key following a setup renamed or removed.

use super::*;

/// A job of setups `setups`, each `(name, starts_from)`, in that order, every
/// one holding layout `block`, the part in a block, with one operation; and
/// a layout `plank` of the part in another block.
fn job_of(setups: &[(&str, Option<&str>)]) -> Job {
    let mut text = String::from(
        r#"
version = 5

[tools.t]
kind = "flat"
diameter = 6.0

[[model]]
name = "part"
path = "part.step"

[[layout]]
name = "block"

[[layout.part]]
model = "part"

[[layout.stock]]
name = "block"
kind = "around-models"

[[layout]]
name = "plank"

[[layout.part]]
model = "part"

[[layout.stock]]
name = "plank"
kind = "around-models"
"#,
    );
    for (name, from) in setups {
        text += &format!("\n[[setup]]\nname = \"{name}\"\n");
        if let Some(from) = from {
            text += &format!("starts_from = \"{from}\"\n");
        }
        text += "\n[[setup.place]]\nlayout = \"block\"\n";
        text += "\n[[setup.operation]]\nname = \"finish\"\nstrategy = \"parallel\"\ntool = \"t\"\n";
    }
    toml::from_str(&text).unwrap()
}

fn names(job: &Job, order: &[usize]) -> Vec<String> {
    order.iter().map(|&i| job.setups[i].name.clone()).collect()
}

/// Left out, a setup starts from fresh blocks; given, it names the setup it
/// starts from, and a job of the two is valid.
#[test]
fn the_key_is_read_and_left_out_by_default() {
    let j = job_of(&[("top", None), ("bottom", Some("top"))]);
    assert_eq!(j.setups[0].starts_from, None);
    assert_eq!(j.setups[1].starts_from.as_deref(), Some("top"));
    j.validate().unwrap();
    let text = toml::to_string(&j).unwrap();
    assert_eq!(text.matches("starts_from").count(), 1, "{text}");
    assert_eq!(toml::from_str::<Job>(&text).unwrap(), j);
}

/// Each way a start can be wrong is refused on its own terms, saying what to
/// do about it.
#[test]
fn a_start_that_cannot_be_is_refused() {
    let unknown = job_of(&[("top", None), ("bottom", Some("upper"))]);
    let err = unknown.validate().unwrap_err();
    assert_eq!(
        err,
        JobError::UnknownStart {
            setup: "bottom".into(),
            from: "upper".into()
        }
    );
    assert_eq!(
        err.to_string(),
        "setup 'bottom' starts from setup 'upper', which is not in the job: name one of the \
         job's setups, or start it from fresh blocks"
    );

    let itself = job_of(&[("top", Some("top"))]);
    let err = itself.validate().unwrap_err();
    assert_eq!(
        err,
        JobError::StartLoop {
            setups: vec!["top".into(), "top".into()]
        }
    );
    assert_eq!(
        err.to_string(),
        "setup 'top' starts from itself, so it has no material to start from; start it from \
         fresh blocks"
    );

    // A loop of three, and a setup outside it that starts from it: the loop
    // is named from where the chain came into it.
    let round = job_of(&[
        ("a", Some("b")),
        ("b", Some("c")),
        ("c", Some("a")),
        ("d", Some("b")),
    ]);
    let err = round.check_setup(3).unwrap_err();
    assert_eq!(
        err,
        JobError::StartLoop {
            setups: vec!["b".into(), "c".into(), "a".into(), "b".into()]
        }
    );
    assert_eq!(
        err.to_string(),
        "setup 'b' starts from 'c', which starts from 'a', which starts from 'b': they start \
         from each other round a loop, so none of them has material to start from; start one \
         of them from fresh blocks"
    );

    let mut other = job_of(&[("top", None), ("bottom", Some("top"))]);
    other.setups[1].places[0].layout = "plank".into();
    let err = other.validate().unwrap_err();
    assert_eq!(
        err,
        JobError::StartOtherLayout {
            setup: "bottom".into(),
            from: "top".into()
        }
    );
    assert_eq!(
        err.to_string(),
        "setup 'bottom' starts from what setup 'top' left, and the two do not hold the same \
         layouts, each as many times: a setup can start only from what was cut out of its own \
         layouts' blocks, each place from the place of the same layout; give them the same \
         places, or start 'bottom' from fresh blocks"
    );
    // The same layout, but twice where the earlier holds it once: refused.
    other.setups[1].places[0].layout = "block".into();
    let mut again = other.setups[1].places[0].clone();
    again.position = [200.0, 0.0, 0.0];
    other.setups[1].places.push(again.clone());
    assert!(matches!(
        other.validate(),
        Err(JobError::StartOtherLayout { .. })
    ));
    // Twice in both: taken.
    other.setups[0].places.push(again);
    other.validate().unwrap();
    other.setups[0].places.pop();
    other.setups[1].places.pop();
    // The same layout turned another way up is the same layout, and what it
    // machines may differ.
    other.setups[1].places[0].layout = "block".into();
    other.setups[1].places[0].orientation = crate::setup::frame::Orientation::default().flipped();
    other.setups[1].models = vec!["part".into()];
    other.validate().unwrap();

    // Further down a chain: the pair that differ is named.
    let mut chain = job_of(&[("a", None), ("b", Some("a")), ("c", Some("b"))]);
    chain.setups[0].places[0].layout = "plank".into();
    assert_eq!(
        chain.check_setup(2).unwrap_err(),
        JobError::StartOtherLayout {
            setup: "b".into(),
            from: "a".into()
        }
    );
}

/// A setup that starts from one with no operation turned on cannot be
/// generated, saying why, and further down a chain too; the job itself
/// stands, and the setup it starts from can be generated.
#[test]
fn a_start_from_a_setup_with_nothing_to_generate_cannot_be_generated() {
    let mut j = job_of(&[("a", None), ("b", Some("a")), ("c", Some("b"))]);
    j.setups[0].operations[0].enabled = false;
    j.validate().unwrap();
    j.check_starts_generate(0).unwrap();
    let err = j.check_starts_generate(1).unwrap_err();
    assert_eq!(
        err,
        JobError::StartHasNothing {
            setup: "b".into(),
            from: "a".into()
        }
    );
    assert_eq!(
        err.to_string(),
        "setup 'b' starts from what setup 'a' left, but 'a' has nothing to generate, as none \
         of its operations is turned on, so there is nothing to start from; turn one of them \
         on, or start 'b' from fresh blocks"
    );
    assert_eq!(
        j.check_starts_generate(2).unwrap_err(),
        JobError::StartHasNothing {
            setup: "c".into(),
            from: "a".into()
        }
    );
    j.setups[0].operations[0].enabled = true;
    j.check_starts_generate(2).unwrap();
}

/// Setups run in the file's order, but each after the one it starts from,
/// and a setup wanted brings every setup it starts from with it.
#[test]
fn setups_run_after_what_they_start_from() {
    let none = job_of(&[("a", None), ("b", None), ("c", None)]);
    assert_eq!(
        names(&none, &none.run_order(&[0, 1, 2]).unwrap()),
        ["a", "b", "c"]
    );
    assert_eq!(names(&none, &none.run_order(&[2, 0]).unwrap()), ["a", "c"]);
    assert_eq!(none.starts(1).unwrap(), Vec::<usize>::new());

    // A pair listed bottom first.
    let pair = job_of(&[("bottom", Some("top")), ("top", None)]);
    assert_eq!(
        names(&pair, &pair.run_order(&[0, 1]).unwrap()),
        ["top", "bottom"]
    );
    assert_eq!(
        names(&pair, &pair.run_order(&[0]).unwrap()),
        ["top", "bottom"]
    );
    assert_eq!(pair.starts(0).unwrap(), [1]);

    // A chain of three listed backwards, with a setup of its own between:
    // it keeps its place in the file's order.
    let chain = job_of(&[
        ("c", Some("b")),
        ("side", None),
        ("b", Some("a")),
        ("a", None),
    ]);
    assert_eq!(names(&chain, &chain.starts(0).unwrap()), ["a", "b"]);
    assert_eq!(
        names(&chain, &chain.run_order(&[0, 1, 2, 3]).unwrap()),
        ["side", "a", "b", "c"]
    );
    // A wanted setup whose start is not wanted: its start runs too, first.
    assert_eq!(
        names(&chain, &chain.run_order(&[0]).unwrap()),
        ["a", "b", "c"]
    );
    assert_eq!(
        names(&chain, &chain.run_order(&[2, 1]).unwrap()),
        ["side", "a", "b"]
    );

    // A loop cannot be ordered.
    let round = job_of(&[("a", Some("b")), ("b", Some("a")), ("c", None)]);
    assert_eq!(
        round.run_order(&[2, 0]),
        Err(JobError::StartLoop {
            setups: vec!["a".into(), "b".into(), "a".into()]
        })
    );
    assert_eq!(names(&round, &round.run_order(&[2]).unwrap()), ["c"]);
    assert_eq!(round.run_order(&[3]), Err(JobError::NoSetups));
}

/// A setup renamed is renamed wherever a setup starts from it; removed, the
/// setups that started from it start from fresh blocks, and are named.
#[test]
fn a_start_follows_its_setup() {
    let mut j = job_of(&[
        ("top", None),
        ("bottom", Some("top")),
        ("side", Some("top")),
    ]);
    j.rename_setup_refs("top", "upper");
    j.setups[0].name = "upper".into();
    assert_eq!(j.setups[1].starts_from.as_deref(), Some("upper"));
    assert_eq!(j.setups[2].starts_from.as_deref(), Some("upper"));
    j.validate().unwrap();

    assert_eq!(
        j.remove_setup("upper"),
        Some(vec!["bottom".to_string(), "side".to_string()])
    );
    assert!(j.setups.iter().all(|s| s.starts_from.is_none()));
    j.validate().unwrap();
}
