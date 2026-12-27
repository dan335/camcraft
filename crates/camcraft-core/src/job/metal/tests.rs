//! The table against decision 0083's figures.

use super::*;

/// Each metal's drill figures are those decision 0083's stage 7 gives: the
/// least and most surface speed, and the least feed a revolution at 3, 6,
/// 10 and 12 mm, read from the sources straight between their rows.
#[test]
fn the_drill_table_is_the_decisions() {
    use ToolMaterial::{Carbide, Hss};
    let g = |grade| (MaterialKind::Steel, Some(grade));
    let aluminium = (MaterialKind::Aluminium, None);
    let brass = (MaterialKind::Brass, None);
    // (metal, tool, speeds, least at 3, 6, 10, 12 mm)
    let rows = [
        (
            g(Grade::Mild),
            Hss,
            (15.2, 44.0),
            [0.06, 0.11399, 0.16, 0.17333],
        ),
        (
            g(Grade::Mild),
            Carbide,
            (80.0, 120.0),
            [0.06, 0.11667, 0.175, 0.2],
        ),
        (
            g(Grade::AlloyAnnealed),
            Hss,
            (12.2, 35.0),
            [0.058, 0.10636, 0.145, 0.163],
        ),
        (
            g(Grade::AlloyAnnealed),
            Carbide,
            (70.0, 110.0),
            [0.06, 0.11667, 0.175, 0.2],
        ),
        (
            g(Grade::AlloyPreHardened),
            Hss,
            (9.1, 30.0),
            [0.02, 0.04, 0.08, 0.10667],
        ),
        (
            g(Grade::AlloyPreHardened),
            Carbide,
            (45.7, 100.0),
            [0.04, 0.11667, 0.15, 0.17],
        ),
        (
            g(Grade::ToolAnnealed),
            Hss,
            (9.1, 20.0),
            [0.053, 0.0924, 0.127, 0.145],
        ),
        (
            g(Grade::ToolAnnealed),
            Carbide,
            (60.0, 80.0),
            [0.04, 0.11667, 0.15, 0.17],
        ),
        (aluminium, Hss, (25.3, 93.0), [0.051, 0.10667, 0.145, 0.168]),
        (
            aluminium,
            Carbide,
            (70.0, 300.0),
            [0.06667, 0.11286, 0.16444, 0.18222],
        ),
        (brass, Hss, (24.4, 80.0), [0.051, 0.10667, 0.145, 0.168]),
        (
            brass,
            Carbide,
            (70.0, 300.0),
            [0.03667, 0.08667, 0.15, 0.18],
        ),
    ];
    for ((kind, grade), tool, speed, least) in rows {
        let drill = Metal::of(kind, grade).unwrap().drill(tool);
        let what = format!("{kind:?} {grade:?} {tool:?}");
        assert_eq!(drill.speed, speed, "{what}");
        for (d, want) in [3.0, 6.0, 10.0, 12.0].into_iter().zip(least) {
            let got = drill.least(d).unwrap();
            assert!((got - want).abs() < 1e-5, "{what} at {d} mm: {got}");
        }
    }
}

/// Each metal's figures are those decision 0083 gives: its surface speeds,
/// its sources' chip charts row by row, its cutting force, its steepest ramp
/// and its coolant.
#[test]
fn the_metal_table_is_the_decisions() {
    let metal = |kind, grade| Metal::of(kind, grade).unwrap();
    let steel = |grade| metal(MaterialKind::Steel, Some(grade));
    // (grade, carbide's speeds, HSS's, kc1, mc)
    let steels = [
        (Grade::Mild, (30.0, 168.0), (30.0, 37.0), 1600.0, 0.23),
        (
            Grade::AlloyAnnealed,
            (15.0, 168.0),
            (27.0, 32.0),
            1775.0,
            0.24,
        ),
        (
            Grade::AlloyPreHardened,
            (15.0, 117.0),
            (14.0, 15.0),
            1800.0,
            0.24,
        ),
        (
            Grade::ToolAnnealed,
            (15.0, 76.0),
            (27.0, 32.0),
            2450.0,
            0.23,
        ),
    ];
    for (grade, carbide, hss, kc1, mc) in steels {
        let m = steel(grade);
        assert_eq!(
            (m.carbide.speed, m.hss.speed, m.kc1, m.mc, m.ramp),
            (Some(carbide), Some(hss), kc1, mc, 3.0),
            "{grade:?}"
        );
        assert_eq!(
            (m.carbide.coolant, m.hss.coolant),
            (Some(Wants::DryOrAir), None)
        );
    }
    // A steel that does not say is mild.
    assert_eq!(
        Metal::of(MaterialKind::Steel, None),
        Some(steel(Grade::Mild))
    );
    let aluminium = metal(MaterialKind::Aluminium, None);
    assert_eq!(
        (
            aluminium.carbide.speed,
            aluminium.hss.speed,
            aluminium.kc1,
            aluminium.mc,
            aluminium.ramp
        ),
        (Some((101.0, 701.0)), Some((76.0, 111.0)), 800.0, 0.25, 10.0)
    );
    assert_eq!(
        (aluminium.carbide.coolant, aluminium.hss.coolant),
        (Some(Wants::MistOrFlood), Some(Wants::Flood))
    );
    let brass = metal(MaterialKind::Brass, None);
    assert_eq!(
        (
            brass.carbide.speed,
            brass.hss.speed,
            brass.kc1,
            brass.mc,
            brass.ramp
        ),
        (Some((91.0, 457.0)), Some((45.0, 80.0)), 740.0, 0.26, 10.0)
    );
    assert_eq!(
        (brass.carbide.coolant, brass.hss.coolant),
        (Some(Wants::Any), Some(Wants::Any))
    );
    assert_eq!(Metal::of(MaterialKind::Hardwood, None), None);
    assert_eq!(Metal::of(MaterialKind::Aluminium, Some(Grade::Mild)), None);

    // The sources' rows, as the decision lists them: (diameter, chip load,
    // width cut where it is under half the diameter).
    type Rows = Vec<(f64, f64, Option<f64>)>;
    let rows_of = |sources: &[&[Row]]| -> Vec<Rows> {
        sources
            .iter()
            .map(|rows| rows.iter().map(|r| (r.diameter, r.fz, r.width)).collect())
            .collect()
    };
    let inch = [3.175, 6.35, 9.525, 12.7];
    let mm = [3.0, 6.0, 10.0, 12.0];
    let at = |ds: &[f64], fz: &[f64]| -> Rows {
        ds.iter().zip(fz).map(|(&d, &f)| (d, f, None)).collect()
    };
    let tenth = |ds: &[f64], fz: &[f64]| -> Rows {
        ds.iter()
            .zip(fz)
            .map(|(&d, &f)| (d, f, Some(d / 10.0)))
            .collect()
    };
    let guide = [3.175, 6.35, 12.7];
    let tough = at(&inch, &[0.013, 0.025, 0.025, 0.025]);
    let builder = at(&mm, &[0.005, 0.015, 0.038, 0.048]);
    let cobalt_annealed = tenth(&mm[1..], &[0.023, 0.043, 0.056]);
    let expected: [(Grade, Vec<Rows>, Vec<Rows>); 4] = [
        (
            Grade::Mild,
            vec![
                at(&inch, &[0.013, 0.038, 0.051, 0.076]),
                builder.clone(),
                at(&guide, &[0.025, 0.051, 0.076]),
            ],
            vec![
                tenth(&mm[1..], &[0.025, 0.046, 0.064]),
                at(&guide, &[0.013, 0.025, 0.051]),
            ],
        ),
        (
            Grade::AlloyAnnealed,
            vec![tough.clone(), builder.clone()],
            vec![cobalt_annealed.clone()],
        ),
        (
            Grade::AlloyPreHardened,
            vec![tough.clone(), builder],
            vec![tenth(&mm[1..], &[0.015, 0.043, 0.048])],
        ),
        (
            Grade::ToolAnnealed,
            vec![tough, at(&mm, &[0.0025, 0.010, 0.028, 0.033])],
            vec![cobalt_annealed],
        ),
    ];
    for (grade, carbide, hss) in expected {
        let m = steel(grade);
        assert_eq!(rows_of(m.carbide.sources), carbide, "{grade:?}");
        assert_eq!(rows_of(m.hss.sources), hss, "{grade:?}");
    }
    assert_eq!(
        rows_of(aluminium.carbide.sources),
        [
            at(&mm, &[0.036, 0.061, 0.107, 0.132]),
            at(&mm, &[0.025, 0.076, 0.114, 0.152]),
            at(&inch, &[0.025, 0.051, 0.076, 0.102]),
            at(&inch, &[0.038, 0.076, 0.127, 0.152]),
            at(&guide, &[0.025, 0.051, 0.102]),
        ]
    );
    assert_eq!(
        rows_of(aluminium.hss.sources),
        [
            tenth(&inch[1..], &[0.020, 0.048, 0.056]),
            at(&guide, &[0.025, 0.038, 0.051]),
        ]
    );
    let brass_guide = at(&guide, &[0.025, 0.051, 0.076]);
    assert_eq!(
        rows_of(brass.carbide.sources),
        [
            at(&mm, &[0.020, 0.051, 0.102, 0.127]),
            at(&inch, &[0.025, 0.051, 0.064, 0.076]),
            at(&inch, &[0.025, 0.051, 0.066, 0.071]),
            brass_guide.clone(),
        ]
    );
    assert_eq!(rows_of(brass.hss.sources), [brass_guide]);
}
