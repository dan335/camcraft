//! CC254: a tool's coolant that is not what the stock's metal wants for a
//! tool made of what it is ([`Wants`], [decision 0083]): a note, as the
//! program runs as written, saying why. Only in a metal, and only where a
//! source said what the tool wants: high-speed steel in steel has none, so
//! it is not checked. A tool that does not say what it is made of is taken
//! as carbide, and the note says so.
//!
//! Air blast is not a coolant a tool asks for: no built-in post knows its
//! controller's code for it. Where the metal wants dry or air, dry is what
//! is asked for.
//!
//! [decision 0083]: ../../../../docs/decisions/0083-metals.md

use camcraft_core::job::{Coolant, ToolMaterial, ToolSpec};
use camcraft_core::load::metal::{Metal, Wants};

use crate::checks::{Finding, Level};

/// CC254 of an operation cutting `metal` with `tool`, whose coolant is
/// `asked`: none where it is what the metal wants, or nothing is known of
/// what it wants.
pub(crate) fn finding(metal: &Metal, tool: &ToolSpec, asked: Coolant) -> Option<Finding> {
    let made_of = ToolMaterial::taken(tool.material);
    let wants = metal.for_tool(made_of).coolant?;
    let (wanted, why, change) = match (wants, asked) {
        (Wants::DryOrAir, Coolant::Flood | Coolant::Mist) => (
            "none, or an air blast to clear the chips",
            "Water on a hot edge that cuts on and off cracks it.",
            "Turn the tool's coolant off, and blow the chips clear where the machine can.",
        ),
        (Wants::MistOrFlood, Coolant::Off) => (
            "mist or flood",
            "Without a fluid the metal smears on the edge and clogs it.",
            "Give the tool mist or flood coolant.",
        ),
        (Wants::Flood, Coolant::Off | Coolant::Mist) => (
            "flood",
            "Without a flood the metal smears on the edge and clogs it.",
            "Give the tool flood coolant.",
        ),
        _ => return None,
    };
    let assumed = if tool.material.is_none() {
        " (taken as carbide, as the tool does not say what it is made of)"
    } else {
        ""
    };
    Some(Finding {
        level: Level::Note,
        code: "CC254",
        message: format!(
            "The {} tool{assumed} asks for {}, but in {} it wants {wanted}. {why}",
            made_of.name(),
            asked_as(asked),
            camcraft_core::job::named(metal.kind, metal.grade),
        ),
        detail: format!("The program runs as written. {change}"),
        at_move: None,
    })
}

/// What a tool asks for, as the note says it.
fn asked_as(coolant: Coolant) -> &'static str {
    match coolant {
        Coolant::Off => "no coolant",
        Coolant::Flood => "flood coolant",
        Coolant::Mist => "mist coolant",
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::test_support::{recheck_job, run_small, small_job};
    use camcraft_core::job::{Material, MaterialKind};

    /// What a tool made of `made_of` asking for `asked` is noted for in
    /// `kind`: its level, where noted.
    fn noted(kind: MaterialKind, made_of: Option<ToolMaterial>, asked: Coolant) -> Option<Finding> {
        let metal = Metal::of(kind, None).unwrap();
        let tool = ToolSpec {
            material: made_of,
            ..ToolSpec::default()
        };
        finding(metal, &tool, asked)
    }

    /// Flood or mist on carbide in steel is noted, saying why, and that a
    /// tool that does not say is taken as carbide; dry is not. Aluminium
    /// cut dry is noted, and with HSS, mist; brass takes anything; and HSS
    /// in steel, for which no source said, is not checked.
    #[test]
    fn coolant_the_metal_does_not_want_is_noted() {
        use Coolant::{Flood, Mist, Off};
        use MaterialKind::{Aluminium, Brass, Steel};
        use ToolMaterial::{Carbide, Hss};
        let flood = noted(Steel, None, Flood).unwrap();
        assert_eq!((flood.code, flood.level), ("CC254", Level::Note));
        assert_eq!(
            flood.message,
            "The carbide tool (taken as carbide, as the tool does not say what it is made of) \
             asks for flood coolant, but in mild steel it wants none, or an air blast to clear \
             the chips. Water on a hot edge that cuts on and off cracks it."
        );
        assert!(flood.detail.contains("Turn the tool's coolant off"));
        assert!(noted(Steel, Some(Carbide), Mist).is_some());
        assert!(noted(Steel, Some(Carbide), Off).is_none());
        assert!(noted(Steel, Some(Hss), Flood).is_none());
        let dry = noted(Aluminium, Some(Carbide), Off).unwrap();
        assert!(
            dry.message
                .starts_with("The carbide tool asks for no coolant")
        );
        assert!(dry.message.contains("it wants mist or flood"));
        assert!(noted(Aluminium, Some(Carbide), Mist).is_none());
        assert!(noted(Aluminium, Some(Hss), Mist).is_some());
        assert!(noted(Aluminium, Some(Hss), Flood).is_none());
        for asked in [Off, Flood, Mist] {
            assert!(noted(Brass, Some(Carbide), asked).is_none());
        }
    }

    /// The checks of a run read the stock's metal: the small job's tool,
    /// asking for flood, is noted in steel, and in wood or a stock that
    /// does not say, it is not.
    #[test]
    fn the_checks_read_the_stocks_metal() {
        let codes = |kind: Option<MaterialKind>| {
            let mut job = small_job();
            job.layouts[0].stocks[0].material = kind.map(Material::of);
            for t in job.tools.values_mut() {
                t.coolant = Coolant::Flood;
            }
            let mut ran = run_small();
            for op in &mut ran.result.operations {
                op.coolant = Coolant::Flood;
            }
            recheck_job(&job, &ran, |_| {})
                .groups
                .iter()
                .flat_map(|g| &g.findings)
                .filter(|f| f.code == "CC254")
                .count()
        };
        assert_eq!(codes(Some(MaterialKind::Steel)), 1);
        assert_eq!(codes(Some(MaterialKind::Hardwood)), 0);
        assert_eq!(codes(None), 0);
    }
}
