//! What a toolpath's moves are for, as the view shows them: the order, the
//! colour and the name of each role.

use camcraft_toolpath::path::toolpath::MoveRole;

use camcraft_ui::theme;

/// Every role, in the order the controls list them.
pub const ROLES: [MoveRole; 8] = [
    MoveRole::Cut,
    MoveRole::Rapid,
    MoveRole::Plunge,
    MoveRole::Retract,
    MoveRole::Lead,
    MoveRole::Ramp,
    MoveRole::Transition,
    MoveRole::Link,
];

/// A role's colour, as the design system gives it.
pub fn role_srgb(role: MoveRole) -> [u8; 3] {
    match role {
        MoveRole::Cut => theme::PATH_CUT,
        MoveRole::Rapid => theme::PATH_RAPID,
        MoveRole::Plunge => theme::PATH_PLUNGE,
        // Leads, ramps and transitions share one colour.
        MoveRole::Lead | MoveRole::Ramp | MoveRole::Transition => theme::PATH_LEAD,
        MoveRole::Retract => theme::GRAY_7,
        MoveRole::Link => theme::GRAY_10,
    }
}

/// A role's name, as a person would say it.
pub fn role_name(role: MoveRole) -> &'static str {
    match role {
        MoveRole::Cut => "cut",
        MoveRole::Rapid => "rapid",
        MoveRole::Plunge => "plunge",
        MoveRole::Retract => "retract",
        MoveRole::Lead => "lead",
        MoveRole::Ramp => "ramp",
        MoveRole::Transition => "transition",
        MoveRole::Link => "link",
    }
}

/// The role's bit in a visibility mask, and its index in [`ROLES`].
pub fn role_index(role: MoveRole) -> u32 {
    match role {
        MoveRole::Cut => 0,
        MoveRole::Rapid => 1,
        MoveRole::Plunge => 2,
        MoveRole::Retract => 3,
        MoveRole::Lead => 4,
        MoveRole::Ramp => 5,
        MoveRole::Transition => 6,
        MoveRole::Link => 7,
    }
}
