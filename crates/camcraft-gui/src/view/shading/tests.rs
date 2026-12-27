use super::*;
use crate::view::scene::{Cut, OpSpan};
use camcraft_toolpath::path::toolpath::{MoveKind, MoveRole};
use glam::DVec3;

/// A cutting move at `feed`, with `cut` what the tool did on it.
fn seg(feed: Option<f64>, cut: Cut) -> Segment {
    Segment {
        a: DVec3::ZERO,
        b: DVec3::X,
        kind: MoveKind::Linear,
        role: if feed.is_some() {
            MoveRole::Cut
        } else {
            MoveRole::Rapid
        },
        op: 0,
        feed,
        ends_at: 0.0,
        paused: 0.0,
        cut,
    }
}

/// In material, its chip known, most of its time in `state`'s place.
fn chipped(by_state: [f32; 3]) -> Cut {
    Cut {
        contact: Contact::Material,
        chip: Some(0.1),
        by_state,
        ..Cut::default()
    }
}

/// A move's chip class is where most of its time in material falls; in air
/// is in air under every measure; one whose chips are not known, or that the
/// run did not read, is not known.
#[test]
fn a_moves_chip_is_where_most_of_its_time_falls() {
    let feed = Some(1000.0);
    let shade = |cut| ColorBy::Chip.shade(&seg(feed, cut), 6.0);
    assert_eq!(shade(chipped([1.0, 0.2, 0.0])), 2);
    assert_eq!(shade(chipped([0.1, 0.2, 0.0])), 3);
    assert_eq!(shade(chipped([0.0, 0.2, 0.3])), 4);
    let air = Cut {
        contact: Contact::Air,
        ..Cut::default()
    };
    for by in MEASURES {
        assert_eq!(by.shade(&seg(feed, air), 6.0), IN_AIR, "{by:?}");
    }
    let unknown = Cut {
        contact: Contact::Material,
        ..Cut::default()
    };
    assert_eq!(shade(unknown), UNKNOWN);
    assert_eq!(shade(Cut::default()), UNKNOWN, "not read");
    assert_eq!(
        ColorBy::Kind.shade(&seg(feed, chipped([1.0, 0.0, 0.0])), 6.0),
        IN_AIR,
        "the kind of move colours by role"
    );
}

/// The speed reached against the set feed: at it from 95%, slowed down to
/// half, and under half; not known where no machine says; a rapid in air,
/// read or not.
#[test]
fn a_moves_speed_is_what_it_reaches_of_its_feed() {
    let at = |reached: Option<f32>| {
        let cut = Cut {
            contact: Contact::Material,
            reached,
            ..Cut::default()
        };
        ColorBy::Speed.shade(&seg(Some(1000.0), cut), 6.0)
    };
    assert_eq!(at(Some(1000.0)), 2);
    assert_eq!(at(Some(950.0)), 2);
    assert_eq!(at(Some(949.0)), 3);
    assert_eq!(at(Some(500.0)), 3);
    assert_eq!(at(Some(499.0)), 4);
    assert_eq!(at(None), UNKNOWN);
    let rapid = seg(None, Cut::default());
    assert_eq!(ColorBy::Speed.shade(&rapid, 6.0), IN_AIR);
}

/// How deep the material stood, against the bit's diameter: a quarter,
/// half and one diameter part the classes.
#[test]
fn a_moves_depth_is_against_its_bits_diameter() {
    let at = |depth: f32, diameter: f64| {
        let cut = Cut {
            contact: Contact::Material,
            depth,
            ..Cut::default()
        };
        ColorBy::Depth.shade(&seg(Some(1000.0), cut), diameter)
    };
    assert_eq!(at(1.5, 6.0), 2);
    assert_eq!(at(1.6, 6.0), 3);
    assert_eq!(at(3.0, 6.0), 3);
    assert_eq!(at(5.9, 6.0), 4);
    assert_eq!(at(6.0, 6.0), 4);
    assert_eq!(at(6.1, 6.0), 5);
    assert_eq!(at(1.0, 0.0), UNKNOWN, "no bit to measure against");
}

/// A move's grain class is how most of it meets the grain: with, neither,
/// against climbing or across, and against conventional, which is drawn
/// wide; one the reading did not cover, a roughing's, is not read; and the
/// picker offers the grain only where the stock gives one.
#[test]
fn a_moves_grain_class_is_how_most_of_it_meets_the_grain() {
    use camcraft_toolpath::load::{Band, Meeting, Travel};
    let met = |band, travel| Cut {
        contact: Contact::Material,
        grain: Some(Meeting::new(band, travel, 0.5)),
        ..Cut::default()
    };
    let shade = |cut| ColorBy::Grain.shade(&seg(Some(1000.0), cut), 6.0);
    assert_eq!(shade(met(Band::Neutral, Travel::Conventional)), 2);
    assert_eq!(shade(met(Band::With, Travel::Conventional)), 3);
    assert_eq!(shade(met(Band::Against, Travel::Climbing)), 4);
    assert_eq!(shade(met(Band::Against, Travel::Across)), 4);
    assert_eq!(shade(met(Band::Against, Travel::Conventional)), 5);
    assert_eq!(shade(chipped([1.0, 0.0, 0.0])), UNKNOWN, "a roughing's");
    assert!(ColorBy::Grain.wide(5) && !ColorBy::Grain.wide(4) && !ColorBy::Grain.wide(3));
    let mut scene = Scene::default();
    assert!(!ColorBy::offered(&scene).contains(&ColorBy::Grain));
    scene.grained = true;
    assert_eq!(ColorBy::offered(&scene), ColorBy::ALL.to_vec());
}

/// Each class has a name, and the ones to look at first are drawn wide;
/// a move's classes are packed four bits each, in the measures' order, and
/// counted by class.
#[test]
fn classes_are_named_packed_and_counted() {
    for by in MEASURES {
        assert!(by.shade_name(IN_AIR).is_some() && by.shade_name(UNKNOWN).is_some());
        assert!(!by.wide(IN_AIR) && !by.wide(UNKNOWN), "{by:?}");
    }
    assert!(ColorBy::Chip.wide(2) && !ColorBy::Chip.wide(3) && ColorBy::Chip.wide(4));
    assert!(ColorBy::Speed.wide(4) && !ColorBy::Speed.wide(2));
    assert!(ColorBy::Depth.wide(5) && !ColorBy::Depth.wide(4));
    assert_eq!(ColorBy::Depth.shade_name(6), None);
    let cut = Cut {
        reached: Some(400.0),
        depth: 7.0,
        ..chipped([0.0, 0.0, 1.0])
    };
    let s = seg(Some(1000.0), cut);
    // Its grain not read: a roughing's.
    assert_eq!(
        packed(&s, 6.0),
        4 | (4 << 4) | (5 << 8) | (u32::from(UNKNOWN) << 12)
    );
    let scene = Scene {
        segments: vec![s, seg(None, Cut::default()), s],
        ops: vec![OpSpan {
            name: "rough".into(),
            tool: None,
            first: 0,
            count: 3,
            cutter: Vec::new(),
            asked: None,
            diameter: 6.0,
            chips: None,
            power: None,
            sense: None,
            grain: None,
            eased: None,
            walls: None,
            ways: None,
        }],
        ..Scene::default()
    };
    let counts = counts(&scene);
    assert_eq!(counts[0][4], 2);
    assert_eq!(counts[0][UNKNOWN as usize], 1, "not read");
    assert_eq!(counts[1][IN_AIR as usize], 1, "a rapid");
    assert_eq!(counts[2][5], 2);
    for c in counts {
        assert_eq!(c.iter().sum::<usize>(), 3);
    }
}

/// Every class is told from the others: no two of a measure share a colour,
/// on a dark palette and a light; and a light palette deepens them, so they
/// stand off its background.
#[test]
fn every_class_has_its_own_colour_in_every_palette() {
    let light = camcraft_ui::desktop::palette_of(
        camcraft_ui::themes::BUNDLED
            .iter()
            .find(|(n, _)| *n == "white")
            .unwrap()
            .1,
        false,
    )
    .unwrap();
    assert!(!light.dark);
    for palette in [theme::Palette::CAMCRAFT, light] {
        for by in MEASURES {
            let c: Vec<[u8; 3]> = (0..SHADES)
                .filter_map(|s| {
                    let s = u8::try_from(s).unwrap();
                    by.shade_name(s).map(|_| by.shade_srgb_in(s, &palette))
                })
                .collect();
            let mut seen = c.clone();
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(seen.len(), c.len(), "{by:?} on {palette:?}");
            // Each class but in air stands off the background by a contrast
            // of at least 1.5, as a line a pixel and more wide must.
            for (s, colour) in c.iter().enumerate().skip(1) {
                let k = contrast(*colour, palette.bg);
                assert!(k >= 1.5, "{by:?} class {s} on {palette:?}: {k:.2}");
            }
        }
    }
}

/// The contrast between two colours, as WCAG works it out from their
/// relative luminance.
fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let luminance = |c: [u8; 3]| {
        let [r, g, b] = theme::linear(c).map(f64::from);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
