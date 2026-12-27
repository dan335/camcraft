//! The window a bit wants, against its charts and a metal's sources.

use super::*;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

/// The chart's rows are its own, a bit between two rows is between them,
/// and past the ends the chart goes on along its end rows, the least never
/// under the thinnest.
#[test]
fn the_window_is_the_charts() {
    for (d, least, most) in HARDWOOD {
        let w = Window::for_bit(MaterialKind::Hardwood, None, None, d).unwrap();
        assert!(close(w.least, least) && close(w.most, most), "{w:?}");
    }
    let w = Window::for_bit(MaterialKind::Hardwood, None, None, 8.0).unwrap();
    assert!(w.least > 0.13 && w.least < 0.15 && w.most > 0.18 && w.most < 0.20);
    let small = Window::for_bit(MaterialKind::Hardwood, None, None, 1.5875).unwrap();
    assert!(
        close(small.least, 0.055) && close(small.most, 0.105),
        "{small:?}"
    );
    // The chart's first two rows meet the thinnest at no diameter at all.
    assert!(close(
        Window::for_bit(MaterialKind::Hardwood, None, None, 0.0)
            .unwrap()
            .least,
        THINNEST
    ));
    assert_eq!(
        Window::for_bit(MaterialKind::Hardwood, None, None, -1.0)
            .unwrap()
            .least,
        THINNEST
    );
    let big = Window::for_bit(MaterialKind::Hardwood, None, None, 19.05).unwrap();
    assert!(close(big.least, 0.24) && close(big.most, 0.29), "{big:?}");
}

/// A metal's window expected at the charts' diameters: its kind, grade and
/// tool's material, and the least and most at 1/8, 1/4, 3/8 and 1/2 in.
type Expected = (
    MaterialKind,
    Option<Grade>,
    Option<ToolMaterial>,
    [f64; 4],
    [f64; 4],
);

/// A metal's window at the diameters its sources give: from the thinnest
/// chip any of them gives there, no thinner than an edge cuts, to the
/// thickest any gives, each thinned where its source cuts narrower than half
/// the diameter, and from the thinnest an edge cuts where one source alone
/// gives it; a steel that does not say is mild, a tool that does not say
/// carbide.
#[test]
fn metal_windows_at_the_charts_diameters() {
    use super::metal::THINNEST as EDGE;
    let near = |a: f64, b: f64| (a - b).abs() < 5e-6;
    let (steel, aluminium, brass) = (
        MaterialKind::Steel,
        MaterialKind::Aluminium,
        MaterialKind::Brass,
    );
    let (carbide, hss) = (Some(ToolMaterial::Carbide), Some(ToolMaterial::Hss));
    let one_source = [EDGE; 4];
    // (kind, grade, tool, least and most at 1/8, 1/4, 3/8 and 1/2 in)
    let windows: [Expected; 11] = [
        (
            steel,
            Some(Grade::Mild),
            carbide,
            [EDGE, 0.017_012, 0.035_269, 0.0515],
            [0.025, 0.051, 0.0635, 0.076],
        ),
        (
            steel,
            Some(Grade::Mild),
            hss,
            [EDGE, 0.016_102, 0.026_104, 0.042_18],
            [0.013, 0.025, 0.038, 0.051],
        ),
        (
            steel,
            Some(Grade::AlloyAnnealed),
            carbide,
            [EDGE, 0.017_012, 0.025, 0.025],
            [0.013, 0.025, 0.035_269, 0.0515],
        ),
        (
            steel,
            Some(Grade::AlloyAnnealed),
            hss,
            one_source,
            [EDGE, 0.014_85, 0.024_375, 0.036_33],
        ),
        (
            steel,
            Some(Grade::AlloyPreHardened),
            carbide,
            [EDGE, 0.017_012, 0.025, 0.025],
            [0.013, 0.025, 0.035_269, 0.0515],
        ),
        (
            steel,
            Some(Grade::AlloyPreHardened),
            hss,
            one_source,
            [EDGE, 0.010_47, 0.023_805, 0.029_85],
        ),
        (
            steel,
            Some(Grade::ToolAnnealed),
            carbide,
            [EDGE, 0.011_575, 0.025, 0.025],
            [0.013, 0.025, 0.025_863, 0.034_75],
        ),
        (
            steel,
            Some(Grade::ToolAnnealed),
            hss,
            one_source,
            [EDGE, 0.014_85, 0.024_375, 0.036_33],
        ),
        (
            aluminium,
            None,
            carbide,
            [0.025, 0.051, 0.076, 0.102],
            [0.038, 0.079_325, 0.127, 0.1653],
        ),
        (
            aluminium,
            None,
            hss,
            [EDGE, 0.012, 0.0288, 0.0336],
            [0.025, 0.038, 0.0445, 0.051],
        ),
        (
            brass,
            None,
            carbide,
            [0.021_808, 0.051, 0.0635, 0.071],
            [0.025, 0.055_462, 0.095_944, 0.135_75],
        ),
    ];
    for (kind, grade, tool, least, most) in windows {
        for (k, d) in [3.175, 6.35, 9.525, 12.7].into_iter().enumerate() {
            let w = Window::for_bit(kind, grade, tool, d).unwrap();
            assert!(
                near(w.least, least[k]) && near(w.most, most[k]),
                "{kind:?} {grade:?} {tool:?} {d}: {w:?}"
            );
            assert_eq!((w.kind, w.grade, w.tool), (kind, grade, tool));
        }
    }
    // Brass with HSS rests on one source.
    let brass_hss = Window::for_bit(brass, None, hss, 6.35).unwrap();
    assert!(
        near(brass_hss.least, EDGE) && near(brass_hss.most, 0.051),
        "{brass_hss:?}"
    );
    // Taken where not said: a steel as mild, a tool as carbide.
    let unsaid = Window::for_bit(steel, None, None, 6.35).unwrap();
    assert_eq!(
        unsaid,
        Window::for_bit(steel, Some(Grade::Mild), carbide, 6.35).unwrap()
    );
    assert_eq!(unsaid.material(), "mild steel");
    assert_eq!(
        Window::for_bit(aluminium, None, None, 6.35)
            .unwrap()
            .material(),
        "aluminium"
    );
    // A grade not of its kind is not read.
    assert_eq!(
        Window::for_bit(aluminium, Some(Grade::ToolAnnealed), None, 6.35),
        Window::for_bit(aluminium, None, None, 6.35)
    );
    // Past the sources' smallest rows the least holds at what an edge cuts,
    // and the most never under it.
    let tiny = Window::for_bit(steel, None, None, 1.0).unwrap();
    assert!(
        near(tiny.least, EDGE) && tiny.most >= tiny.least,
        "{tiny:?}"
    );
}

/// A steel's most holds to one and a half diameters deep, is half at three,
/// straight between, never under the least, as wood's; aluminium's from one;
/// a full-width cut may go one diameter deep in steel and brass, half of one
/// in aluminium, as in wood.
#[test]
fn a_metals_deeper_cut_and_slot() {
    let w = Window::for_bit(MaterialKind::Steel, None, None, 12.7).unwrap();
    assert!(close(w.most_at(12.7 * 1.5), 0.076));
    assert!(close(w.most_at(12.7 * 2.25), 0.076 * 0.75));
    assert!(close(w.most_at(12.7 * 3.0), w.least) && w.least > 0.038);
    let h = Window::for_bit(MaterialKind::Brass, None, Some(ToolMaterial::Hss), 6.35).unwrap();
    assert!(close(h.most_at(6.35 * 3.0), h.most * 0.5), "{h:?}");
    assert!(close(h.most_at(6.35 * 9.0), h.most * 0.5));
    let a = Window::for_bit(MaterialKind::Aluminium, None, None, 12.7).unwrap();
    assert!(close(a.most_at(12.7), a.most));
    assert!(close(a.most_at(12.7 * 2.0), a.most * 0.75));
    assert_eq!(slot_depth(MaterialKind::Steel), 1.0);
    assert_eq!(slot_depth(MaterialKind::Brass), 1.0);
    assert_eq!(slot_depth(MaterialKind::Aluminium), 0.5);
    assert_eq!(slot_depth(MaterialKind::Hardwood), SLOT_DEPTH);
    assert_eq!(SLOT_DEPTH, 0.5);
}
