//! Picks saved against a model's fitted topology, before it carried the
//! kernel's exact shapes, still find what they picked.
//!
//! Every face, every edge and every round edge's centre of each STEP fixture is
//! picked on the body as the fit alone gives it (the same mesh and faces, no
//! exact shapes, as a job saved before them was picked on), and found again on
//! the body as it now loads: by the same number, and the centre within the
//! tolerance a pick is found to.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use camcraft_core::job::{FeatureRef, PointRef, Snap};
use camcraft_core::setup::features::{FoundBy, find_edge, find_face, find_point, snap_point};
use camcraft_geom::topology::Body;
use camcraft_import::step::load_step;

use crate::test_support::fixture;

/// The job tolerance the picks are found to.
const TOLERANCE: f64 = 0.01;

/// `body` with its faces and no exact shapes: the topology the fit alone gave.
fn fitted(body: &Body) -> Body {
    let t = body.topology();
    let count = u32::try_from(t.faces().len()).unwrap();
    Body::with_faces(body.mesh().clone(), t.triangle_faces().to_vec(), count).unwrap()
}

#[test]
fn picks_made_on_the_fit_find_the_same_features() {
    let names = [
        "hinge_jig.step",
        "lego_4x2_01.step",
        "ops_block.step",
        "ops_2d.step",
        "ops_3d.step",
        "rail_guide.step",
        "round_edge_loose_fit.step",
    ];
    for name in names {
        let (body, _) = load_step(fixture(name), TOLERANCE).unwrap();
        assert!(body.exact().is_some(), "{name}");
        let old = fitted(&body);
        let (t, mesh) = (old.topology(), old.mesh());
        let tol = camcraft_core::setup::features::tolerance(TOLERANCE, &body);
        let model = "part".to_string();
        let mut gone = Vec::new();
        for (f, face) in t.faces().iter().enumerate() {
            let tri = mesh.triangle(face.triangles[0] as usize).unwrap();
            let at = ((tri[0] + tri[1] + tri[2]) / 3.0).to_array();
            let index = u32::try_from(f).unwrap();
            let pick = FeatureRef {
                model: model.clone(),
                index,
                at,
            };
            let found = find_face(&body, &pick, tol).unwrap();
            assert_eq!((found.index, found.by), (index, FoundBy::Index), "{name}");
        }
        for (e, _) in t.edges().iter().enumerate() {
            let index = u32::try_from(e).unwrap();
            let at = t.edge_points(mesh, index).next().unwrap().to_array();
            let pick = FeatureRef {
                model: model.clone(),
                index,
                at,
            };
            let found = find_edge(&body, &pick, tol).unwrap();
            assert_eq!((found.index, found.by), (index, FoundBy::Index), "{name}");
            let Some(centre) = snap_point(&old, Snap::CircleCenter, index) else {
                continue;
            };
            let pick = PointRef {
                model: model.clone(),
                snap: Snap::CircleCenter,
                index,
                at: centre.to_array(),
            };
            match find_point(&body, &pick, tol) {
                Ok((p, found)) => {
                    assert_eq!((found.index, found.by), (index, FoundBy::Index), "{name}");
                    assert!(p.distance(centre) < 1e-9, "{name}: edge {index}");
                }
                Err(_) => gone.push(index),
            }
        }
        // ops_3d's two arcs of an ellipse that a circle fits had a centre; now
        // they are ellipses, and a centre picked on one is gone, by name.
        let expected: &[u32] = if name == "ops_3d.step" {
            &[29, 32]
        } else {
            &[]
        };
        assert_eq!(gone, expected, "{name}: centres no longer found");
    }
}

/// `ops_3d`'s edges 29 and 32, where its drafted wall meets its floor's
/// round, are fitted as arcs of a circle 4.2785 mm in radius at 0.01 mm, but
/// are exactly arcs of an ellipse 4.14 by 4 mm: every reader of a round edge
/// now passes them by, and a picked one is followed as the ellipse.
#[test]
fn ops_3d_ellipses_are_not_circles() {
    use camcraft_geom::topology::{EdgeCurve, EdgeKind};
    let (body, _) = load_step(fixture("ops_3d.step"), TOLERANCE).unwrap();
    let t = body.topology();
    for e in [29, 32] {
        let edge = t.edge(e).unwrap();
        let EdgeKind::Circle(fit) = edge.kind else {
            panic!("edge {e} is fitted as {:?}", edge.kind);
        };
        assert!((fit.radius - 4.2785).abs() < 1e-4, "{}", fit.radius);
        let Some([EdgeCurve::Ellipse(el)]) = edge.curves.as_deref() else {
            panic!("edge {e} is exactly {:?}", edge.curves);
        };
        assert!((el.major - 4.1411).abs() < 1e-4 && (el.minor - 4.0).abs() < 1e-9);
        assert_eq!(edge.circle(), None);
        assert_eq!(
            fitted(&body).topology().edge(e).unwrap().circle(),
            Some(fit)
        );
    }
}
