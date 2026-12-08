use camcraft_core::job::{Operation, StrategySpec};

use super::*;

/// An operation is found by its name, and a name two operations of the
/// setup share is refused, naming their places, as one none has is,
/// naming those it has.
#[test]
fn an_operation_is_named_once_or_refused() {
    let mut setup = Setup::new("top");
    let face = StrategySpec::named("face").unwrap();
    for name in ["face", "rough", "finish", "rough"] {
        setup.operations.push(Operation::new(name, face.clone()));
    }
    assert_eq!(operation_named(&setup, "finish").unwrap(), 2);
    let two = operation_named(&setup, "rough").unwrap_err().to_string();
    assert_eq!(
        two,
        "setup 'top' has 2 operations called 'rough', the 2nd and the 4th: rename one \
         to choose it"
    );
    let none = operation_named(&setup, "drill").unwrap_err().to_string();
    assert!(
        none.ends_with("its operations are 'face', 'rough', 'finish', 'rough'"),
        "{none}"
    );
    assert_eq!(
        [1, 2, 3, 4, 11, 12, 13, 21, 22, 101, 111].map(ordinal),
        [
            "1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "101st", "111th"
        ]
    );
}
