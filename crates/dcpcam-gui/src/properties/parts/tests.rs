//! A model's turn and scale on its panel: the quarter turns, and the words a
//! layout's part says of them.

use glam::{DQuat, DVec3, EulerRot};

use super::*;

/// The turn three angles come to, as a model reads them.
fn turn([x, y, z]: [f64; 3]) -> DQuat {
    DQuat::from_euler(
        EulerRot::ZYX,
        z.to_radians(),
        y.to_radians(),
        x.to_radians(),
    )
}

/// Whether two turns are the same, either sign of the quaternion.
fn same(a: DQuat, b: DQuat) -> bool {
    a.dot(b).abs() > 1.0 - 1e-12
}

/// A quarter turn is about the axis as the model now stands: after one about
/// X, one about Z turns the model about the machine's Z, not about its own
/// turned Z. Four about one axis come back to nothing, exactly.
#[test]
#[allow(clippy::float_cmp)] // rounded to a millionth: exactly these
fn a_quarter_turn_is_about_the_axis_as_the_model_stands() {
    let x = quarter_turn([0.0; 3], DVec3::X);
    assert_eq!(x, [90.0, 0.0, 0.0]);
    let xz = quarter_turn(x, DVec3::Z);
    let want = DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2)
        * DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2);
    assert!(same(turn(xz), want), "{xz:?}");
    for about in [DVec3::X, DVec3::Y, DVec3::Z] {
        let mut r = [0.0; 3];
        for _ in 0..4 {
            r = quarter_turn(r, about);
            for a in r {
                assert!((-180.0..=180.0).contains(&a), "{about}: {r:?}");
            }
        }
        assert_eq!(r, [0.0; 3], "{about}");
    }
    // From a turn that is not a quarter, the turn is kept, a quarter more.
    let odd = [10.0, 20.0, 30.0];
    let more = quarter_turn(odd, DVec3::Y);
    let want = DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2) * turn(odd);
    assert!(same(turn(more), want), "{more:?}");
}

/// A model read as drawn says nothing to its parts; one turned or scaled
/// says how, in the words the owner chose.
#[test]
fn a_part_says_how_its_model_is_already_turned() {
    let mut def = ModelDef {
        name: "m".into(),
        path: "m.step".into(),
        box_size: None,
        shape: None,
        body: None,
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
        expressions: BTreeMap::new(),
    };
    assert_eq!(already_turned(&def), None);
    def.rotation = [90.0, 0.0, 0.0];
    assert_eq!(already_turned(&def).as_deref(), Some("turned 90° about X"));
    def.scale = 2.0;
    assert_eq!(
        already_turned(&def).as_deref(),
        Some("turned 90° about X and scaled 2×")
    );
    def.rotation = [90.0, -45.5, 180.0];
    def.scale = 0.5;
    assert_eq!(
        already_turned(&def).as_deref(),
        Some("turned 90° about X, -45.5° about Y and 180° about Z, and scaled 0.5×")
    );
    def.rotation = [0.0; 3];
    assert_eq!(already_turned(&def).as_deref(), Some("scaled 0.5×"));
}
