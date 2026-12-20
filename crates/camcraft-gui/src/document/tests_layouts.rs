//! The document's tests of layouts at work ([decision 0091], stage 4): a
//! setup's places added, copied, moved and removed, layouts made, copied
//! and removed, a model a part of two layouts, and what the view shows.
//!
//! [decision 0091]: ../../../../docs/decisions/0091-layouts.md

use camcraft_core::job::starting;

/// The gap a place added stands at, in a job in millimetres.
const PLACE_GAP: f64 = starting::GAP.mm;
use super::*;
use crate::document::with_plate;
use crate::view::viewport::{Outline, OutlineKind};

/// A plate job whose one layout is "Layout 1", whose setup is returned.
fn plate() -> (Document, String) {
    with_plate()
}

/// The box round each place's blocks of the first setup.
fn boxes(doc: &Document) -> Vec<camcraft_geom::mesh::Aabb> {
    doc.place_boxes(0).into_iter().map(Option::unwrap).collect()
}

/// Added, a place is the last one's layout the same way up, moved along X
/// so that its block stands a whole millimetre or so more than the gap
/// clear of every block, and stands at a whole millimetre; a copy of the
/// first goes after the last, clear of all; removing one keeps the rest,
/// never the last; and each is one step to undo and to redo.
#[test]
fn places_are_added_copied_and_removed() {
    let (mut doc, setup) = plate();
    doc.job.setups[0].places[0].orientation = doc.job.setups[0].places[0].orientation.flipped();
    doc.checkpoint();

    assert_eq!(doc.add_place(&setup), Some(1));
    let places = &doc.job.setups[0].places;
    assert_eq!(places[1].layout, places[0].layout);
    assert_eq!(places[1].orientation, places[0].orientation);
    assert_eq!(places[1].position[0].fract(), 0.0, "a whole millimetre");
    let b = boxes(&doc);
    let gap = b[1].min.x - b[0].max.x;
    assert!(
        (PLACE_GAP..PLACE_GAP + 1.0).contains(&gap),
        "the blocks stand {gap} mm apart"
    );
    assert_eq!(b[1].min.y, b[0].min.y, "moved along X only");
    doc.checkpoint();

    assert_eq!(doc.duplicate_place(&setup, 0), Some(2));
    let b = boxes(&doc);
    assert!(
        b[2].min.x - b[1].max.x >= PLACE_GAP,
        "clear of the last too"
    );
    doc.checkpoint();

    // A place moved by hand stays where it is put.
    doc.job.setups[0].places[1].position[1] = 50.0;
    doc.checkpoint();

    assert!(doc.remove_place(&setup, 0));
    assert_eq!(doc.job.setups[0].places.len(), 2);
    assert_eq!(doc.job.setups[0].places[0].position[1], 50.0);
    assert!(doc.remove_place(&setup, 0));
    assert!(!doc.remove_place(&setup, 0), "never the last");
    assert_eq!(doc.job.setups[0].places.len(), 1);
    doc.checkpoint();

    let count = |doc: &Document| doc.job.setups[0].places.len();
    let moved = |doc: &Document| doc.job.setups[0].places[1].position[1];
    doc.undo();
    assert_eq!((count(&doc), moved(&doc)), (3, 50.0), "the removals undone");
    doc.undo();
    assert_eq!((count(&doc), moved(&doc)), (3, 0.0), "the move undone");
    doc.undo();
    assert_eq!(count(&doc), 2, "the copy undone");
    doc.redo();
    doc.redo();
    assert_eq!((count(&doc), moved(&doc)), (3, 50.0));
}

/// A new job has no model, so its setup cannot be laid out: Models is
/// selected, whose panel offers to add them, and the view says nothing,
/// not that something is to be put right.
#[test]
fn a_new_job_opens_on_models() {
    let mut doc = Document::untitled(1, camcraft_core::job::LengthUnit::Mm);
    assert_eq!(
        doc.selection,
        Selection::Models,
        "where adding one is offered"
    );
    doc.refresh_ready("Setup 1");
    let state = &doc.setups["Setup 1"];
    let ready = state.ready.as_ref().unwrap();
    assert!(ready.prepared.is_err());
    assert!(ready.no_model && !ready.overlap);
    let content = crate::playback::content(state, None, false);
    assert_eq!(content.empty, "");
}

/// A model given another file, by Browse on its panel or found elsewhere,
/// is read again: what was loaded was of the old file, and everything laid
/// out and worked out from it is held to what it was loaded from.
#[test]
fn a_model_given_another_file_is_read_again() {
    let (mut doc, _) = plate();
    assert!(doc.wanted_loads().is_empty(), "loaded as the job has it");
    doc.locate_model("p", std::path::Path::new("other.stl"));
    assert!(doc.job.models[0].path.ends_with("other.stl"));
    let loads = doc.wanted_loads();
    assert_eq!(loads.len(), 1);
    assert!(matches!(&loads[0].what, SlotOf::Model(n) if n == "p"));
    assert!(matches!(loads[0].how, Wanted::Read));
    assert!(loads[0].key.path.ends_with("other.stl"));
}

/// Two places whose blocks overlap from above are not laid out, and the
/// setup made ready says so, for its panel to say under its places: moved
/// clear, as Add place puts them, it is laid out again.
#[test]
fn places_that_overlap_are_said_to() {
    let (mut doc, setup) = plate();
    let first = doc.job.setups[0].places[0].clone();
    doc.job.setups[0].places.push(first);
    doc.refresh_ready(&setup);
    let ready = doc.setups[&setup].ready.as_ref().unwrap();
    assert!(ready.overlap);
    let why = ready.prepared.as_ref().unwrap_err();
    assert!(why.contains("overlap"), "{why}");
    assert!(why.contains("place 1") && why.contains("place 2"), "{why}");

    doc.remove_place(&setup, 1);
    doc.add_place(&setup);
    doc.refresh_ready(&setup);
    let ready = doc.setups[&setup].ready.as_ref().unwrap();
    assert!(!ready.overlap);
    assert_eq!(ready.prepared.as_ref().unwrap().places.len(), 2);
}

/// A place given another layout takes the setup's narrowing and picks out
/// of the models no place holds now, and keeps those another place holds.
#[test]
fn a_place_that_changes_layout_keeps_only_what_is_held() {
    let (mut doc, setup) = plate();
    let other = doc.add_layout();
    doc.add_part(&other, "p");
    doc.job.models.push(ModelDef {
        name: "q".into(),
        ..doc.job.models[0].clone()
    });
    doc.add_part("Layout 1", "q");
    doc.job.setups[0].models = vec!["p".into(), "q".into()];
    doc.job.setups[0].places.push(LayoutPlace::of("Layout 1"));
    doc.job.setups[0].places[0].layout = other.clone();
    doc.keep_to_places(&setup);
    assert_eq!(doc.job.setups[0].models, ["p", "q"], "place 2 holds both");

    doc.job.setups[0].places[1].layout = other;
    doc.keep_to_places(&setup);
    assert_eq!(doc.job.setups[0].models, ["p"], "no place holds q now");
    assert_eq!(doc.setup_parts(&setup), ["p"]);
}

/// A new layout is "Layout n" with one stock, chosen; a copy has the
/// original's stocks and parts, each where it places it, under a name no
/// layout has, its parts placed as the original's are; and either is one
/// step to undo.
#[test]
fn layouts_are_made_and_copied() {
    let (mut doc, _) = plate();
    doc.job.layouts[0].parts[0].transform.position = [5.0, 0.0, 0.0];
    load_all(&mut doc);
    doc.checkpoint();

    let new = doc.add_layout();
    assert_eq!(new, "Layout 2");
    assert_eq!(doc.selection, Selection::Layout(new.clone()));
    assert_eq!(doc.job.layout(&new).unwrap().stocks.len(), 1);
    doc.checkpoint();

    let copy = doc.duplicate_layout("Layout 1").unwrap();
    assert_eq!(copy, "Layout 1 copy");
    assert_eq!(doc.job.layouts[1].name, copy, "after the original");
    let (a, b) = (
        doc.job.layout("Layout 1").unwrap(),
        doc.job.layout(&copy).unwrap(),
    );
    assert_eq!(a.parts, b.parts);
    assert_eq!(a.stocks, b.stocks);
    assert!(
        matches!(
            doc.part_slot(&copy, 0, &b.parts[0]),
            Some(ModelSlot::Ready(..))
        ),
        "placed as the original's is, not placed again"
    );
    doc.checkpoint();
    assert_eq!(doc.duplicate_layout("Layout 1").unwrap(), "Layout 1 copy 2");
    doc.checkpoint();
    assert_eq!(doc.job.layouts.len(), 4);

    doc.undo();
    assert_eq!(doc.job.layouts.len(), 3);
    doc.undo();
    assert_eq!(doc.job.layouts.len(), 2);
    doc.undo();
    assert_eq!(doc.job.layouts.len(), 1);
    doc.redo();
    assert_eq!(doc.job.layouts.len(), 2);
}

/// A layout that a setup holds alone is not removed, and why is said; one
/// that a setup holds beside another is, its places going from the setup,
/// which stops naming what no place holds now, and the log says which
/// setups lost places; one undo puts it all back.
#[test]
fn a_layout_is_removed_unless_a_setup_holds_no_other() {
    let (mut doc, setup) = plate();
    let why = doc.layout_kept("Layout 1").unwrap();
    assert!(why.contains(&format!("setup '{setup}'")), "{why}");
    assert_eq!(doc.remove_layout("Layout 1"), Err(why));

    let other = doc.duplicate_layout("Layout 1").unwrap();
    doc.job.models.push(ModelDef {
        name: "q".into(),
        ..doc.job.models[0].clone()
    });
    doc.add_part(&other, "q");
    doc.job.setups[0].places.push(LayoutPlace::of(&other));
    doc.job.setups[0].models = vec!["p".into(), "q".into()];
    doc.checkpoint();
    assert_eq!(doc.layout_kept(&other), None);
    doc.remove_layout(&other).unwrap();
    assert!(doc.job.layout(&other).is_none());
    assert_eq!(doc.job.setups[0].places.len(), 1);
    assert_eq!(doc.job.setups[0].models, ["p"]);
    assert_eq!(doc.selection, Selection::Layouts);
    let said = &doc.log.last().unwrap().1;
    assert!(said.contains(&format!("setup '{setup}'")), "{said}");
    doc.checkpoint();
    doc.undo();
    assert!(doc.job.layout(&other).is_some());
    assert_eq!(doc.job.setups[0].places.len(), 2);
    assert_eq!(doc.job.setups[0].models, ["p", "q"]);
}

/// A model already in the job is made a part of a second layout without
/// being read again, with a transform of its own there; its panel's line
/// names both layouts; taken out of the second, the model stays, a part of
/// the first; and removing the model says both layouts lose a part.
#[test]
fn a_model_is_a_part_of_two_layouts() {
    let (mut doc, _) = plate();
    let other = doc.add_layout();
    assert!(doc.add_part(&other, "p"));
    assert!(!doc.add_part(&other, "nothing"), "no such model");
    assert_eq!(doc.selection, Selection::Part(other.clone(), 0));
    assert!(doc.wanted_loads().is_empty(), "nothing read again");
    doc.job.layout_mut(&other).unwrap().parts[0]
        .transform
        .position = [0.0, 30.0, 0.0];
    load_all(&mut doc);
    let moved = doc.part_model(&other, 0).unwrap().bounds;
    let as_drawn = doc.part_model("Layout 1", 0).unwrap().bounds;
    assert!(
        (moved.min.y - as_drawn.min.y - 30.0).abs() < 1e-6,
        "its own place"
    );
    let holding: Vec<&str> = doc
        .job
        .layouts
        .iter()
        .filter(|l| l.holds("p"))
        .map(|l| l.name.as_str())
        .collect();
    assert_eq!(holding, ["Layout 1", other.as_str()]);

    doc.checkpoint();
    assert!(doc.remove_part(&other, 0));
    assert!(doc.job.model("p").is_some(), "the model stays");
    assert!(doc.job.layout("Layout 1").unwrap().holds("p"));
    assert!(!doc.job.layout(&other).unwrap().holds("p"));
    assert!(!doc.parts.contains_key(&(other.clone(), 0)));
    // Taking it out is one step to undo, and adding it one more.
    doc.checkpoint();
    doc.undo();
    assert!(doc.job.layout(&other).unwrap().holds("p"));
    doc.redo();
    assert!(!doc.job.layout(&other).unwrap().holds("p"));
    assert!(doc.add_part(&other, "p"));
    doc.checkpoint();
    doc.undo();
    assert!(!doc.job.layout(&other).unwrap().holds("p"));
    doc.redo();
    assert!(doc.job.layout(&other).unwrap().holds("p"));

    doc.checkpoint();
    doc.remove_model("p");
    let said = &doc.log.last().unwrap().1;
    assert!(said.contains("layouts 'Layout 1' and 'Layout 2'"), "{said}");
}

/// A model added while a layout is chosen goes into that layout, and while
/// a setup is chosen into its first place's.
#[test]
fn a_model_added_goes_into_the_layout_in_hand() {
    let (mut doc, setup) = plate();
    let other = doc.add_layout();
    doc.job.setups[0].places.push(LayoutPlace::of(&other));
    doc.select(Selection::Layout(other.clone()));
    let b = doc.add_box();
    assert!(doc.job.layout(&other).unwrap().holds(&b));
    assert!(!doc.job.layout("Layout 1").unwrap().holds(&b));
    doc.select(Selection::Setup(setup));
    let c = doc.add_box();
    assert!(doc.job.layout("Layout 1").unwrap().holds(&c));
}

/// What the view shows: a setup with every place; a layout chosen, or its
/// stock or part, alone in its own coordinates, its blocks and parts; a
/// model chosen, alone as its file has it, no block drawn.
#[test]
fn the_view_shows_a_setup_a_layout_or_a_model() {
    let (mut doc, setup) = plate();
    let file = doc.models["p"].model().unwrap().bounds.center().x;
    doc.job.layouts[0].parts[0].transform.position = [100.0, 0.0, 0.0];
    load_all(&mut doc);
    for _ in 0..3 {
        doc.add_place(&setup);
    }
    doc.refresh_ready(&setup);
    doc.select(Selection::Setup(setup.clone()));
    doc.refresh_alone();
    assert_eq!(doc.showing(), Some(Showing::Setup(setup.clone())));
    assert!(doc.alone.is_none());
    let state = doc.shown_state().unwrap();
    let laid = state.ready.as_ref().unwrap().prepared.as_ref().unwrap();
    assert_eq!(laid.places.len(), 4);
    assert_eq!(laid.stocks.len(), 4, "a block at each place");

    doc.select(Selection::Part("Layout 1".into(), 0));
    doc.refresh_alone();
    assert_eq!(doc.showing(), Some(Showing::Layout("Layout 1".into())));
    let ready = doc.shown_state().unwrap().ready.as_ref().unwrap();
    let laid = ready.prepared.as_ref().unwrap();
    assert_eq!(laid.places.len(), 1);
    assert_eq!(laid.stocks.len(), 1);
    // In the layout's own coordinates: the part where it places it.
    assert!((laid.model_bounds.center().x - file - 100.0).abs() < 1e-6);
    assert!(ready.outline.iter().any(|o| o.kind == OutlineKind::Stock));
    let key = ready.key;
    doc.refresh_alone();
    let again = doc.shown_state().unwrap().ready.as_ref().unwrap().key;
    assert_eq!(again, key, "laid out once until something changes");

    doc.select(Selection::Model("p".into()));
    doc.refresh_alone();
    assert_eq!(doc.showing(), Some(Showing::Model("p".into())));
    let ready = doc.shown_state().unwrap().ready.as_ref().unwrap();
    let laid = ready.prepared.as_ref().unwrap();
    // As its file has it, not where the layout places it.
    assert!((laid.model_bounds.center().x - file).abs() < 1e-6);
    assert!(!ready.outline.iter().any(|o| o.kind == OutlineKind::Stock));

    // A group selected changes the panel and leaves the view on the model;
    // the setup selected shows it again ([decision 0093]).
    doc.select(Selection::Setups);
    doc.refresh_alone();
    assert_eq!(doc.showing(), Some(Showing::Model("p".into())));
    assert!(doc.alone.is_some());
    doc.select(Selection::Setup(setup.clone()));
    doc.refresh_alone();
    assert_eq!(doc.showing(), Some(Showing::Setup(setup)));
    assert!(doc.alone.is_none());
}

/// One model laid twice in one layout (decision 0114): Duplicate, and Add
/// model of a model the layout lays already, each add another, clear of
/// every other by the gap at a whole millimetre, named in the tree by its
/// number; taking out the first brings the others forward with what was
/// placed for them, so nothing is placed again; each is a step to undo, and
/// the setup lays out every one.
#[test]
fn a_model_is_laid_twice_in_one_layout() {
    let (mut doc, _) = plate();
    load_all(&mut doc);
    doc.checkpoint();
    assert_eq!(doc.duplicate_part("Layout 1", 0), Some(1));
    assert_eq!(doc.selection, Selection::Part("Layout 1".into(), 1));
    assert_eq!(doc.part_name("Layout 1", 1).as_deref(), Some("p (2)"));
    let parts = &doc.job.layouts[0].parts;
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[1].model, "p");
    assert_eq!(
        parts[1].transform.position[0].fract(),
        0.0,
        "a whole millimetre"
    );
    doc.checkpoint();
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("add model p to layout Layout 1")
    );
    load_all(&mut doc);
    let at = |doc: &Document, i| doc.part_model("Layout 1", i).unwrap().bounds;
    let gap = at(&doc, 1).min.x - at(&doc, 0).max.x;
    assert!((PLACE_GAP..PLACE_GAP + 1.0).contains(&gap), "{gap}");

    // Added again, it goes clear of both.
    assert!(doc.add_part("Layout 1", "p"));
    doc.checkpoint();
    assert_eq!(doc.selection, Selection::Part("Layout 1".into(), 2));
    load_all(&mut doc);
    assert!(at(&doc, 2).min.x - at(&doc, 1).max.x >= PLACE_GAP);
    let bodies = doc.bodies_of_setup(0);
    let p = camcraft_core::setup::prepare(&doc.job, 0, &bodies).unwrap();
    assert_eq!(p.pieces.len(), 3);
    let third = at(&doc, 2);

    // The first taken out: the others come forward, placed as they were.
    assert!(doc.remove_part("Layout 1", 0));
    doc.checkpoint();
    assert_eq!(doc.job.layouts[0].parts.len(), 2);
    assert!(doc.wanted_loads().is_empty(), "nothing placed again");
    assert_eq!(at(&doc, 1), third);
    assert_eq!(doc.part_name("Layout 1", 1).as_deref(), Some("p (2)"));
    doc.undo();
    assert_eq!(doc.job.layouts[0].parts.len(), 3);
    assert!(doc.wanted_loads().is_empty(), "nothing placed again");
    assert_eq!(at(&doc, 2), third);

    // Two over one another are refused, naming both.
    doc.job.layouts[0].parts[2].transform.position = doc.job.layouts[0].parts[1].transform.position;
    doc.checkpoint();
    load_all(&mut doc);
    let bodies = doc.bodies_of_setup(0);
    let e = camcraft_core::setup::prepare(&doc.job, 0, &bodies).unwrap_err();
    assert!(e.to_string().contains("'p (2)' and 'p (3)'"), "{e}");
}

/// A model repeated in a row (decision 0114) stands a copy at each place of
/// the row, as the setup lays it out; duplicated, the new part goes clear of
/// the whole row; and put on a sheet, its row goes, the sheet laying its
/// copies.
#[test]
fn a_model_repeated_in_a_row() {
    let (mut doc, _) = plate();
    load_all(&mut doc);
    doc.job.layouts[0].parts[0].repeat = camcraft_core::job::Repeat {
        across: 3,
        down: 1,
        gap: 5.0,
    };
    doc.checkpoint();
    let one = doc.part_model("Layout 1", 0).unwrap().bounds;
    let bodies = doc.bodies_of_setup(0);
    let copies = bodies.part("Layout 1", 0, "p").unwrap();
    assert_eq!(copies.stands.len(), 3);
    let p = camcraft_core::setup::prepare(&doc.job, 0, &bodies).unwrap();
    assert_eq!(p.pieces.len(), 3);
    let row_end = one.max.x + 2.0 * (one.extent().x + 5.0);

    assert_eq!(doc.duplicate_part("Layout 1", 0), Some(1));
    doc.checkpoint();
    load_all(&mut doc);
    let next = doc.part_model("Layout 1", 1).unwrap().bounds;
    assert!(
        next.min.x - row_end >= PLACE_GAP - 1e-9,
        "{next:?} {row_end}"
    );
    assert_eq!(doc.job.layouts[0].parts[1].repeat.across, 3, "a copy of it");

    let p = &mut doc.job.layouts[0].parts[0];
    p.expressions.insert("repeat.gap".into(), "2 * 3".into());
    crate::document::put_on_sheet(p, "Stock 1");
    assert_eq!(p.repeat, camcraft_core::job::Repeat::default());
    assert!(p.expressions.is_empty());
}

/// A layout's tabs are drawn with its setup's stock once the part's shadow
/// they are placed round is cast, standing on the block's bottom, their
/// height tall; and with the layout shown alone, whose shadow is then cast
/// for them alone, and kept for no setup. Without tabs, the layout alone
/// asks for no shadow.
#[test]
fn a_layouts_tabs_are_drawn_once_its_parts_shadow_is_cast() {
    let (mut doc, setup) = plate();
    load_all(&mut doc);
    let tabs = camcraft_core::job::Tabs::starting(doc.job.unit);
    doc.job.layouts[0].tabs = Some(tabs);
    let tab_lines = |ready: &crate::document::Ready| -> Vec<Outline> {
        ready
            .outline
            .iter()
            .filter(|o| o.kind == OutlineKind::Tab)
            .cloned()
            .collect()
    };
    let cast_wanted = |doc: &mut Document| {
        let wanted = doc.shadows_wanted();
        assert_eq!(wanted.len(), 1, "one shadow to cast");
        let (key, prepared) = wanted.into_iter().next().unwrap();
        doc.casting(key);
        prepared.shadow().unwrap();
        doc.cast(key, Ok(Arc::new(prepared.turned_shadow().unwrap())));
    };
    // The bottom of the stock drawn, and each tab standing on it.
    let stands = |ready: &crate::document::Ready, lines: &[Outline]| {
        let bottom = ready
            .outline
            .iter()
            .filter(|o| o.kind == OutlineKind::Stock)
            .map(|o| o.a.z.min(o.b.z))
            .fold(f64::INFINITY, f64::min);
        assert!(
            lines.len() >= 24 && lines.len().is_multiple_of(12),
            "{}",
            lines.len()
        );
        for o in lines {
            for z in [o.a.z, o.b.z] {
                let up = z - bottom;
                assert!(up.abs() < 1e-9 || (up - tabs.height).abs() < 1e-9, "{z}");
            }
        }
    };

    doc.refresh_ready(&setup);
    let ready = |doc: &Document| doc.setups[&setup].ready.clone().unwrap();
    assert!(tab_lines(&ready(&doc)).is_empty(), "waits for the shadow");
    cast_wanted(&mut doc);
    let laid = ready(&doc);
    stands(&laid, &tab_lines(&laid));
    let kept = doc.turned_shadows.len();

    doc.select(Selection::Part("Layout 1".into(), 0));
    doc.refresh_alone();
    let alone = |doc: &Document| doc.shown_state().unwrap().ready.clone().unwrap();
    assert!(tab_lines(&alone(&doc)).is_empty());
    cast_wanted(&mut doc);
    let shown = alone(&doc);
    stands(&shown, &tab_lines(&shown));
    assert_eq!(doc.turned_shadows.len(), kept, "kept for no setup");

    doc.job.layouts[0].tabs = None;
    doc.refresh_alone();
    assert!(doc.shadows_wanted().is_empty());
    assert!(tab_lines(&alone(&doc)).is_empty());
}
