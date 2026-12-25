//! Where a level's passes start: the lines it opens with, their places put
//! on the stock itself, and which of them is taken.

use super::super::tests::{R, clear_level, params, rect};
use super::*;
use glam::dvec2;

/// The stock's own place that a place near it is moved to, by the flat side
/// and the corner of a block 20 mm square, from further off and from nearer.
#[test]
fn a_place_near_the_stock_is_moved_to_touch_it() {
    let level = LevelParams::new(&params(), R);
    let block = rect(0.0, 0.0, 20.0, 20.0);
    let stock = level_stock(&block, &rect(-20.0, -20.0, 40.0, 40.0), &level).unwrap();
    let (near, reach) = (level.arc, 3.0 * level.coarse + level.sliver);
    let place = |q: DVec2, toward: DVec2| placed(&stock, q, toward, R, (near, reach));
    let slant = DVec2::from_angle(0.5);
    let corner = DVec2::from_angle(0.7);
    // Off the stock, on it, and with the tool over it.
    for off in [0.0, 0.004, 0.03, 0.8 * reach, -0.004, -0.03] {
        let side = dvec2(-R - off, 10.0);
        for (what, q, toward) in [
            ("a side", side, DVec2::X),
            ("a side at a slant", side, slant),
            ("a corner", -corner * (R + off), corner),
        ] {
            let p = place(q, toward).unwrap_or_else(|| panic!("{what}, {off} off: nowhere"));
            // How far the tool's edge then stands off the block.
            let stands = p.distance(p.clamp(DVec2::ZERO, DVec2::splat(20.0))) - R;
            assert!(stands.abs() <= near + 1e-6, "{what}, {off} off: {stands}");
            assert!((p - q).perp_dot(toward).abs() < 1e-9, "{what}, {off} off");
        }
    }
    // Nothing within reach.
    assert_eq!(place(dvec2(-R - 1.1 * reach, 10.0), DVec2::X), None);
}

/// Stock only on the far side of a line, the side its passes would not have
/// it on: a place that stands off the stock, or whose tool is over it, is
/// moved nowhere, and one that touches it already stays where it is and no
/// pass starts there. With the stock on its own side, one does.
#[test]
fn no_pass_starts_by_stock_on_the_far_side_of_its_line() {
    let level = LevelParams::new(&params(), R);
    let block = rect(0.0, 0.0, 20.0, 20.0);
    let allowed = rect(-20.0, -20.0, 40.0, 40.0);
    let reach = 3.0 * level.coarse + level.sliver;
    for off in [0.0, 0.03, -0.03] {
        // Up beside the block's left side: the stock is on the right.
        let points = vec![dvec2(-R - off, 8.0), dvec2(-R - off, 12.0)];
        let stock = level_stock(&block, &allowed, &level).unwrap();
        let far = placed(&stock, points[0], -DVec2::X, R, (level.arc, reach));
        let touches = off == 0.0;
        assert_eq!(far, touches.then_some(points[0]), "{off} off");
        for (side, starts) in [(Side::Right, true), (Side::Left, false)] {
            let mut c = Clearing::new(
                -6.0,
                &allowed,
                level_stock(&block, &allowed, &level).unwrap(),
                &level,
            )
            .unwrap();
            c.curves = vec![Curve::new(points.clone(), side, reach)];
            let start = c.next_start(None, &|_| true);
            assert_eq!(start.is_some(), starts, "{off} off, {side:?}: {start:?}");
        }
    }
}

/// Two round rooms, one the lower left of the other, where the tool's middle
/// may be 6 mm from the middle of each, the stock a ring round each room's
/// wall it touches from 5 mm out: a level up a drafted wall, as it is risen
/// to.
fn rooms(p: &LevelParams) -> (Region, Region) {
    let ring = |c: DVec2, r: f64| disc(c, r, p.arc).unwrap();
    let mut stock = Vec::new();
    let mut allowed = Vec::new();
    for c in ROOMS {
        let mut hole = ring(c, 5.0 + R).points().to_vec();
        hole.reverse();
        stock.extend([ring(c, 6.0 + R), Contour::new(hole).unwrap()]);
        allowed.push(ring(c, 6.0));
    }
    (Region::new(allowed), Region::new(stock))
}

const ROOMS: [DVec2; 2] = [dvec2(16.0, 16.0), dvec2(44.0, 20.0)];

/// The level of [`rooms`], ready to clear.
fn clearing<'a>(allowed: &'a Region, stock: &Region, p: &'a LevelParams) -> Clearing<'a> {
    let exact = level_stock(stock, allowed, p).unwrap();
    Clearing::new(-6.0, allowed, exact, p).unwrap()
}

/// A level is started in the room the tool is in, by the stock nearest it,
/// and risen to from there, however finely the regions its first lines come
/// from are drawn: every place along those lines is put on the stock itself.
/// Asked where the regions had them, few or none touched it, and which did,
/// by a few thousandths, said which room came first.
#[test]
fn a_level_starts_by_the_tool_however_its_regions_are_drawn() {
    let shipped = LevelParams::new(&params(), R);
    for trace in [shipped.trace, shipped.swept_arc, shipped.arc] {
        let mut p = shipped.clone();
        p.trace = trace;
        let (allowed, stock) = rooms(&p);
        for (room, c) in ROOMS.into_iter().enumerate() {
            let from = c + DVec2::from_angle(1.0) * 4.0;
            let what = format!("drawn to {trace}, in room {room}");
            let mut level = clearing(&allowed, &stock, &p);
            level.open(Some(from)).unwrap();
            assert_eq!(level.curves.len(), 2, "{what}");
            for line in &level.curves {
                for (k, &q) in line.points.iter().enumerate() {
                    let toward = -line.side.away(line.heading(k).unwrap());
                    let at = placed(&level.stock, q, toward, R, (p.arc, line.loose));
                    assert!(at.is_some(), "{what}: {q} touches nothing");
                }
            }
            let start = level.next_start(Some(from), &|_| true).unwrap();
            // The stock is a millimetre from it, and a line is asked at its
            // corners and a quarter of the tool's radius apart.
            let most = 1.0f64.hypot(0.5 * R * ASKED_RADII) + 0.05;
            assert!(start.at.distance(from) < most, "{what}: {start:?}");

            let approach = Approach {
                arrivals: vec![Arrival {
                    at: from,
                    after: (0, 0),
                }],
                areas: None,
                level: 1,
            };
            let mut level = clearing(&allowed, &stock, &p);
            level.run(Some(from), approach).unwrap();
            let first = level.passes.first().unwrap();
            assert!(
                matches!(first.arrive, Arrive::Rise { .. }),
                "{what}: {:?}",
                first.arrive
            );
        }
    }
}

/// Where nothing says where the tool is, a level is started nearest its
/// room's lower left corner: a line that touches all the way round is opened
/// there, and it is the place taken, whichever line is asked first.
#[test]
fn a_level_come_to_from_nowhere_starts_by_its_lower_left_corner() {
    let p = LevelParams::new(&params(), R);
    let (allowed, stock) = rooms(&p);
    let corner = allowed.bounds().unwrap().0;
    let starts = [false, true].map(|turned| {
        let mut level = clearing(&allowed, &stock, &p);
        level.open(None).unwrap();
        assert_eq!(level.curves.len(), 2);
        if turned {
            level.curves.reverse();
        }
        level.next_start(None, &|_| true).unwrap()
    });
    assert_eq!(starts[0], starts[1]);
    // The place on the stock's rings nearest the corner.
    let nearest = ROOMS[0] + (corner - ROOMS[0]).normalize() * 5.0;
    let off = starts[0].at.distance(nearest);
    assert!(off < 0.5 * R * ASKED_RADII + 0.05, "{off}: {starts:?}");
}

/// A pass that comes at a slant to the edge of where the tool may be, stock
/// on its inner side, turns and goes on along the edge, though each way away
/// from the stock leaves the room: it takes more there than the load, and
/// less than the limit.
#[test]
fn a_pass_that_meets_the_edge_of_its_room_goes_on_along_it() {
    let level = LevelParams::new(&params(), R);
    let (load, limit) = (level.band().0, level.wide(level.limit));
    let slant = 20f64.to_radians();
    // The tool's middle stays at or above y = 0. The stock's lower side comes
    // down at a slant, a load over the way to the origin, then lies level,
    // where the tool on the room's edge cuts half as much again.
    let low = R - 1.5 * load;
    let side = |x: f64| (R - load) / slant.cos() + x * slant.tan();
    let kink = (low - side(0.0)) / slant.tan();
    let stock = Region::union_of(&[Contour::new(vec![
        dvec2(-30.0, low),
        dvec2(kink, low),
        dvec2(14.0, side(14.0)),
        dvec2(14.0, 25.0),
        dvec2(-30.0, 25.0),
    ])
    .unwrap()])
    .unwrap();
    let allowed = rect(-40.0, 0.0, 40.0, 40.0);
    let mut c = clearing(&allowed, &stock, &level);
    let heading = -DVec2::from_angle(slant);
    let start = -heading * 12.0;
    let (points, _, _) = c.pass(&[], start, heading, Side::Right, false).unwrap();
    // From where it meets the edge, near the origin, to near the stock's end.
    let along: Vec<f64> = points
        .iter()
        .take_while(|q| q.y < 5.0)
        .filter(|q| q.y < 0.05)
        .map(|q| q.x)
        .collect();
    let (from, to) = (along[0], along[along.len() - 1]);
    eprintln!(
        "along the edge from {from:.2} to {to:.2}, by {} points",
        along.len()
    );
    assert!(from.abs() < 3.0, "it came to the edge at {from}");
    assert!(
        to < -20.0,
        "it left the edge at {to}, the stock going on to -30"
    );
    assert!(
        along.windows(2).all(|w| w[0] - w[1] < 3.0 && w[0] >= w[1]),
        "it went along it off and on"
    );
    assert!(points.iter().all(|q| q.y >= -1e-9), "it left its room");
    assert!(1.5 * load < limit);
}

/// A line that touches one block and then another offers where each begins,
/// not the first alone: the nearer to the tool is the start, and the line
/// behind it is what the tool has stood clear along, no further back.
#[test]
fn every_stretch_of_stock_along_a_line_offers_its_beginning() {
    let p = LevelParams::new(&params(), R);
    let allowed = rect(-10.0, 0.0, 50.0, 10.0);
    let stock = rect(2.0, -R - 2.0, 8.0, 0.4 - R)
        .union(&rect(22.0, -R - 2.0, 30.0, 0.4 - R))
        .unwrap();
    let mut level = clearing(&allowed, &stock, &p);
    let line = asked_along(&[dvec2(-8.0, 0.0), dvec2(48.0, 0.0)], 0.25 * R);
    level.curves = vec![Curve::new(line, Side::Right, 0.0)];
    let mut nearest = |x: f64| level.next_start(Some(dvec2(x, 0.0)), &|_| true).unwrap();
    let (first, second) = (nearest(0.0), nearest(19.0));
    assert!((first.at.x - 2.0).abs() < R, "{first:?}");
    assert!((second.at.x - 22.0).abs() < R, "{second:?}");
    assert!(second.back.iter().all(|b| b.x > 8.0), "{second:?}");
    assert!(second.back.len() > 3);
}

/// A start that cut nothing is known again where the tool stands by it,
/// touching the same stock; not on the other wall of a channel little wider than
/// the tool, nor on the other side of a thin ridge.
#[test]
fn a_dead_start_hides_only_itself() {
    let dead = Dead::new(DVec2::ZERO, DVec2::X, Side::Right);
    let step = LevelParams::new(&params(), R).shortest;
    let is = |p: DVec2, h: DVec2| dead.is(p, h, Side::Right, R, step);
    assert!(is(
        dvec2(0.6, 0.2) * step,
        dvec2(1.0, 0.1 * step / R).normalize()
    ));
    assert!(!is(dvec2(-1.5, 0.0) * step, DVec2::X));
    assert!(!is(dvec2(0.0, 0.3), -DVec2::X));
    assert!(!is(dvec2(0.0, -2.0 * R - 0.2), -DVec2::X));
}

/// Where the first place along a line touching stock is a start that cut nothing,
/// the next place asked along it is a start of its own, though it touches the same
/// stock.
#[test]
fn a_dead_start_hides_no_other_along_its_line() {
    let p = LevelParams::new(&params(), R);
    let allowed = rect(-20.0, -20.0, 20.0, 20.0);
    let stock = rect(0.0, -10.0, 10.0, 0.0);
    let mut level = clearing(&allowed, &stock, &p);
    // Along the block's upper edge, touching it all the way.
    let line = asked_along(&[dvec2(1.0, R - 0.1), dvec2(9.0, R - 0.1)], ASKED_RADII * R);
    level.curves = vec![Curve::new(line, Side::Right, 0.0)];
    let first = level.next_start(None, &|_| true).unwrap();
    level
        .dead
        .push(Dead::new(first.at, first.heading, first.side));
    let next = level.next_start(None, &|_| true).unwrap();
    let apart = next.at.distance(first.at);
    assert!(
        apart > p.shortest && apart < 1.01 * ASKED_RADII * R,
        "{first:?} {next:?}"
    );
}

/// How many points the level's lines forget for the moves since they were last
/// asked: the same ones as where every one of those moves is asked of every
/// point.
fn forgotten(c: &Clearing<'_>) -> usize {
    let mut stock = c.stock.clone();
    let Some(new) = stock.new_moves() else {
        return 0;
    };
    let mut count = 0;
    for line in c.curves.iter().filter(|line| !line.done()) {
        let (line, before) = (line.clone(), line.kept.clone());
        line.forget(&stock, &new, c.within());
        for ((p, was), now) in line.points.iter().zip(&before).zip(&line.kept) {
            let (was, now) = (was.get(), now.get());
            let kept = (was == Found::Clear && line.loose <= 0.0)
                || !stock.swept_near_by_all(&new, *p, line.reach(c.within()));
            assert_eq!(now, if kept { was } else { Found::Unasked }, "{p}");
            count += usize::from(was != now);
        }
    }
    count
}

/// What is kept of what a line's points were found to be changes no start: each
/// is the same to the bit as where every point is asked again, from the lines a
/// level opens with to its last pass, some of them come to by a place found by the
/// stock and some gone round and round.
#[test]
fn what_is_kept_of_the_lines_changes_no_start() {
    let mut p = params();
    p.optimal_load = 1.5;
    let p = LevelParams::new(&p, R);
    let (mut starts, mut forgot) = (0, 0);
    for posts in [2, 3] {
        let (allowed, block) = posts_and_block(posts);
        let mut c = clearing(&allowed, &block, &p);
        c.open(None).unwrap();
        let mut at = None;
        loop {
            forgot += forgotten(&c);
            let kept = c.next_start(at, &|_| true);
            for curve in &c.curves {
                for k in &curve.kept {
                    k.set(Found::Unasked);
                }
            }
            let asked = c.next_start(at, &|_| true);
            assert_eq!(format!("{kept:?}"), format!("{asked:?}"));
            let Some(found) = asked else { break };
            starts += 1;
            let start = c.comes_to(&found);
            let points = start.as_ref().map(|s| {
                let pass = c.pass(&[], s.at, s.heading, s.side, false);
                pass.unwrap().0
            });
            match points {
                Some(points) if points.len() > 1 => {
                    at = c.keep(Pass::unread(Arrive::Link, points, Side::Right));
                }
                _ => c.dead.push(Dead::new(found.at, found.heading, found.side)),
            }
        }
    }
    assert!(starts > 40 && forgot > 1000, "{starts} {forgot}");
}

/// Stock put back after the lines were asked with it gone is found again: every
/// start from there on is as if they had never been asked, though more moves have
/// been swept since than were put back.
#[test]
fn stock_put_back_is_found_again() {
    let p = LevelParams::new(&params(), R);
    let (allowed, block) = posts_and_block(2);
    // Every start a level then finds, each called dead once found.
    let starts = |c: &mut Clearing<'_>| {
        let mut all = Vec::new();
        while let Some(s) = c.next_start(None, &|_| true) {
            all.push(format!("{s:?}"));
            c.dead.push(Dead::new(s.at, s.heading, s.side));
        }
        c.dead.clear();
        all
    };
    let level = || {
        let mut c = clearing(&allowed, &block, &p);
        c.open(None).unwrap();
        c
    };
    // Down the block's left side, and further in each time.
    let lane = |c: &mut Clearing<'_>, k: i32| {
        let x = 4.0 * f64::from(k) - 6.0;
        c.stock.sweep(dvec2(x, -8.0), dvec2(x, 23.0), R);
    };
    // Up its right side, in many short moves.
    let other = |c: &mut Clearing<'_>| {
        for k in 0..20 {
            let y = f64::from(k) - 6.0;
            c.stock.sweep(dvec2(21.0, y), dvec2(21.0, y + 1.0), R);
        }
    };
    let mut fresh = level();
    other(&mut fresh);
    let asked = starts(&mut fresh);
    let mut c = level();
    let before = c.stock.hold();
    lane(&mut c, 0);
    assert!(c.next_start(None, &|_| true).is_some());
    lane(&mut c, 1);
    let forgot = forgotten(&c);
    assert!(forgot > 10, "{forgot}");
    assert!(!starts(&mut c).is_empty());
    (2..8).for_each(|k| lane(&mut c, k));
    assert!(starts(&mut c).is_empty());
    // Nothing is kept of a line asked to its end, but its points.
    assert!(
        c.curves
            .iter()
            .all(|line| line.done() && line.kept.is_empty())
    );
    c.stock.rewind(before);
    other(&mut c);
    assert_eq!(starts(&mut c), asked);
    assert!(asked.len() > 5, "{}", asked.len());
    // Eight moves were put back.
    assert!(c.stock.hold() > before + 8);
}

/// Asking the stock about every place along the lines a level opens with,
/// before each pass, changes no pass: they are the same to the bit as where
/// nobody asked.
#[test]
fn asking_the_stock_changes_no_pass() {
    let p = LevelParams::new(&params(), R);
    let allowed = rect(-8.0, -8.0, 28.0, 22.0);
    let stock = rect(0.0, 0.0, 20.0, 14.0)
        .difference(&Region::new(vec![
            disc(dvec2(13.0, 6.0), 4.0, p.arc).unwrap(),
        ]))
        .unwrap();
    let passes = |ask: bool| {
        let mut level = clearing(&allowed, &stock, &p);
        level.open(None).unwrap();
        let places: Vec<DVec2> = level
            .curves
            .iter()
            .flat_map(|c| c.points.iter().copied())
            .collect();
        let (mut at, mut out) = (None, Vec::new());
        while let Some(start) = level.next_start(at, &|_| true)
            && out.len() < 40
        {
            if ask {
                for &q in &places {
                    for toward in [DVec2::X, DVec2::Y] {
                        placed(&level.stock, q, toward, R, (p.arc, R));
                    }
                    level
                        .stock
                        .touching(q, R, (p.sliver, 3.0 * p.sliver), p.sliver);
                }
            }
            let (points, _, _) = level
                .pass(&[], start.at, start.heading, start.side, false)
                .unwrap();
            level.offer(&points);
            at = points.last().copied().or(at);
            if points.is_empty() {
                level
                    .dead
                    .push(Dead::new(start.at, start.heading, start.side));
            }
            out.push(points);
        }
        out
    };
    let (never, asked) = (passes(false), passes(true));
    assert!(never.iter().map(Vec::len).sum::<usize>() > 500);
    assert_eq!(never.len(), asked.len());
    for (n, (a, b)) in never.iter().zip(&asked).enumerate() {
        assert_eq!(a, b, "pass {n}");
    }
}

/// Stock that touches a ring all round begins nowhere along it: a pass starts
/// nearest where the tool is, wherever the ring's own first point lies, and
/// though it only touches the block's corners in passing them. Once
/// a place along it is clear, it starts where the stock then begins.
#[test]
fn a_ring_that_touches_all_round_is_begun_nearest_the_tool() {
    let level = LevelParams::new(&params(), R);
    let (allowed, block) = (
        rect(-40.0, -40.0, 40.0, 40.0),
        rect(-10.0, -10.0, 10.0, 10.0),
    );
    // Round the block, the block on its right going its way: clockwise, from
    // a corner of its left side.
    let off = 10.0 + R;
    let ring = |first: usize| {
        let c = [(-off, -8.0), (-off, 8.0), (-8.0, off), (8.0, off)];
        let d = [(off, 8.0), (off, -8.0), (8.0, -off), (-8.0, -off)];
        // Round each corner of the block the tool turns about the corner.
        let arc = |k: usize| {
            let a = [2.0, 1.0, 0.0, -1.0][k] * std::f64::consts::FRAC_PI_2;
            let corner = [(-10.0, 10.0), (10.0, 10.0), (10.0, -10.0), (-10.0, -10.0)][k];
            (0..=8)
                .map(move |i| {
                    let t = a - f64::from(i) / 8.0 * std::f64::consts::FRAC_PI_2;
                    dvec2(corner.0, corner.1) + DVec2::from_angle(t) * R
                })
                .collect::<Vec<_>>()
        };
        let side = |k: usize| {
            let e = [c[0], c[1], c[2], c[3], d[0], d[1], d[2], d[3]];
            vec![
                dvec2(e[2 * k].0, e[2 * k].1),
                dvec2(e[2 * k + 1].0, e[2 * k + 1].1),
            ]
        };
        let mut points: Vec<DVec2> = (0..4).flat_map(|k| [side(k), arc(k)].concat()).collect();
        points.rotate_left(first);
        points.push(points[0]);
        asked_along(&points, ASKED_RADII * R)
    };
    let mut clear = clearing(&allowed, &block, &level);
    for first in [0, 11, 22, 33] {
        for tool in [dvec2(20.0, 0.0), dvec2(-20.0, 1.0), dvec2(0.0, -20.0)] {
            clear.curves = vec![Curve::new(ring(first), Side::Right, 0.0)];
            let at = clear.next_start(Some(tool), &|_| true).unwrap().at;
            assert!(
                at.distance(tool) < 7.0 + 0.5,
                "from {first}: {at} for {tool}"
            );
        }
    }
    // The left side cut away: the stock begins past it, whatever is nearest.
    clear
        .stock
        .sweep(dvec2(-off + 1.5, -30.0), dvec2(-off + 1.5, 30.0), R);
    for first in [0, 11, 22, 33] {
        clear.curves = vec![Curve::new(ring(first), Side::Right, 0.0)];
        let at = clear
            .next_start(Some(dvec2(0.0, -20.0)), &|_| true)
            .unwrap()
            .at;
        assert!(at.x < -7.0 && at.y > 12.0, "from {first}: {at}");
    }
}

/// Where the channel of [`finds_its_way_out`] ends.
const CHANNEL_END: DVec2 = dvec2(-1.41, 0.17);

/// A pass cuts a channel the tool's own width into a block, on a slant so
/// that no place of the lattice lies along its middle, and on by `after`. From
/// its end the tool goes back along it and round the block to the next,
/// never lifting, and every leg passes the exact test; with a clearance asked
/// for, all but the way back up the channel keeps it.
fn finds_its_way_out(after: &[DVec2]) {
    let allowed = rect(-60.0, -40.0, 60.0, 60.0);
    let block = rect(-15.0, -10.0, 15.0, 15.0);
    let mouth = dvec2(2.13, 25.0);
    let to = dvec2(-15.0 - R - 1.0, 3.0);
    for clearance in [0.0, 0.4] {
        let mut p = params();
        p.stay_down_clearance = clearance;
        p.stay_down = 80.0;
        let level = LevelParams::new(&p, R);
        let (off, keep) = (R - level.sliver, R - level.sliver + clearance);
        let mut c = clearing(&allowed, &block, &level);
        let pass = asked_along(&[&[mouth, CHANNEL_END], after].concat(), 0.6);
        let end = *pass.last().unwrap();
        for w in pass.windows(2) {
            c.stock.sweep(w[0], w[1], R);
        }
        // Without the pass it is walled in.
        assert_eq!(c.stay_route(end, to, (&[], &[])).unwrap(), None);
        assert_eq!(c.stay_route(to, end, (&[], &[])).unwrap(), None);
        let via = c.stay_route(end, to, (&pass, &[])).unwrap().unwrap();
        // And to a pass that starts there, along the line it was found on.
        let on: Vec<DVec2> = pass.iter().rev().skip(1).copied().collect();
        let mut back = c.stay_route(to, end, (&[], &on)).unwrap().unwrap();
        back.reverse();
        // So where the pass is no more than its last bites, the tool having
        // come down the channel to them.
        let (came, bites) = pass.split_at(pass.len() - 3);
        let arrive = Arrive::Stay { via: came.to_vec() };
        let late = Pass::unread(arrive, bites.to_vec(), Side::Right);
        assert_eq!(c.stay_route(end, to, (bites, &[])).unwrap(), None);
        let out = c.stay_route(end, to, (&been_along(&late), &[])).unwrap();
        assert_eq!(out.as_ref(), Some(&via));
        // And to a start further on, standing in the stock deeper than a link
        // may elsewhere: no deeper than it starts.
        if after.is_empty() {
            let on: Vec<DVec2> = pass.iter().rev().copied().collect();
            let ahead = (end - pass[pass.len() - 2]).normalize() * (2.0 * level.sliver);
            assert!(c.stock.nearest(end + ahead, end + ahead, R, 0.0) < off);
            let there = c.stay_route(to, end + ahead, (&[], &on)).unwrap();
            assert!(there.is_some());
        }
        let near = |a: DVec2, b: DVec2| c.stock.nearest(a, b, 2.0 * keep, 0.0);
        let lengths = [via, back].map(|via| {
            let way = [vec![end], via, vec![to]].concat();
            let mut out = false;
            for w in way.windows(2) {
                assert!(allowed.contains(w[0]) && allowed.contains(w[1]));
                assert!(
                    near(w[0], w[1]) >= off - 1e-9,
                    "{w:?} by {}",
                    near(w[0], w[1])
                );
                // Past the mouth of the channel and the tool's reach of it.
                if out {
                    assert!(
                        near(w[0], w[1]) >= keep - 1e-9,
                        "{w:?} by {}",
                        near(w[0], w[1])
                    );
                }
                out |= w[1].y > 15.0 + 2.0 * R;
            }
            let length = camcraft_geom::contour::polyline_length(&way);
            assert!(length <= 80.0, "{length}");
            length
        });
        // As short either way, but that each turns at places of the lattice.
        let step = R / WAY_STEPS;
        assert!((lengths[0] - lengths[1]).abs() < 2.0 * step, "{lengths:?}");
    }
}

/// There is no place of the lattice beside the channel's end.
#[test]
fn the_tool_finds_its_way_out_of_a_channel_its_own_width() {
    finds_its_way_out(&[]);
}

/// The pass went round a little at the channel's end: there are places beside
/// it there, and none of them leads out.
#[test]
fn the_tool_finds_its_way_out_of_room_only_a_channel_its_own_width_leads_from() {
    let round = [(1.2, 0.0), (1.2, 1.2), (0.0, 1.2), (0.3, 0.3)];
    finds_its_way_out(&round.map(|(x, y)| CHANNEL_END + dvec2(x, y)));
}

/// A pass went through a wall into room larger than a way may be long, all of
/// it clear, with no other way out so near: the tool comes back through the
/// wall as it went.
#[test]
fn the_tool_comes_back_the_way_it_went_where_every_other_way_is_too_long() {
    let mut p = params();
    p.stay_down = 30.0;
    let p = LevelParams::new(&p, R);
    let allowed = rect(-80.0, -40.0, 80.0, 90.0);
    let wall = rect(-50.0, 0.0, 50.0, 80.0)
        .difference(&rect(-44.0, 6.0, 44.0, 74.0))
        .unwrap();
    let mut c = clearing(&allowed, &wall, &p);
    let pass = asked_along(&[dvec2(0.13, -4.0), dvec2(0.21, 10.0)], 0.6);
    for leg in pass.windows(2) {
        c.stock.sweep(leg[0], leg[1], R);
    }
    let (end, to) = (dvec2(0.21, 10.0), dvec2(8.0, -R - 1.0));
    let via = c.stay_route(end, to, (&pass, &[])).unwrap().unwrap();
    let way = [vec![end], via, vec![to]].concat();
    let length = camcraft_geom::contour::polyline_length(&way);
    assert!(length <= 30.0, "{length}: {way:?}");
    for leg in way.windows(2) {
        let near = c.stock.nearest(leg[0], leg[1], R, 0.0);
        assert!(near >= R - p.sliver - 1e-9, "{leg:?} by {near}");
    }
}

/// A strip that only the edge of where the tool may be reaches is taken along
/// that edge, whichever way it runs: every place of the way is one the tool
/// may be at, so a link can start and end there.
#[test]
fn a_way_along_the_edge_of_the_tools_room_stays_in_it() {
    let p = LevelParams::new(&params(), R);
    for turn in 0..40 {
        let along = DVec2::from_angle(0.013 + 0.157 * f64::from(turn));
        let block = |x0: f64, y0: f64, x1: f64, y1: f64| {
            let at = |x: f64, y: f64| along * x + along.perp() * y;
            Region::new(vec![
                Contour::new(vec![at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)]).unwrap(),
            ])
        };
        let allowed = block(-10.0, -10.0, 10.0, 0.0);
        let strip = block(-6.0, R - 0.4, 6.0, R + 1.0);
        let level = clearing(&allowed, &strip, &p);
        let ways = level.ways_round(&strip, R - 0.2, Side::Right).unwrap();
        assert!(!ways.is_empty(), "turned {along}");
        for leg in ways.iter().flat_map(|way| way.windows(2)) {
            assert!(
                allowed.contains_segment(leg[0], leg[1]),
                "turned {along}: {leg:?}"
            );
        }
    }
}

/// What a pass took out of the stock its path cuts, to where it ends: a strip
/// that ends between two of its points, a move past it taking nothing where
/// it stops, is cut to its end, not left standing and told as gone.
#[test]
fn a_pass_keeps_the_move_that_takes_the_last_of_the_stock_between_its_ends() {
    let p = LevelParams::new(&params(), R);
    let allowed = rect(-10.0, -10.0, 40.0, 10.0);
    // Narrower than the load, along the tool's right side.
    let deep = 0.4;
    for long in [10.0, 10.1, 10.2, 10.3, 10.4, 10.5] {
        let strip = rect(0.0, -R, long, deep - R);
        let mut level = clearing(&allowed, &strip, &p);
        let start = dvec2(-(R * R - (R - deep).powi(2)).sqrt(), 0.0);
        let (points, _, _) = level
            .pass(&[], start, DVec2::X, Side::Right, false)
            .unwrap();
        assert!(points.len() > 2, "{long} long: {points:?}");
        let swept = Region::around_polylines(&[points], R, 1e-4);
        let left = strip.difference(&swept).unwrap().area();
        let told = level.stock().unwrap().area();
        assert!(
            left <= told + p.sliver * p.longest,
            "{long} long: {left} mm2 left, {told} told"
        );
    }
}

/// A pass the tool is lifted to is come down to where nothing of the stock
/// stands under the tool: a third of the tool to the side where that is
/// clear, else at its start itself, and else nowhere.
#[test]
fn the_tool_comes_down_only_where_nothing_stands_under_it() {
    let p = LevelParams::new(&params(), R);
    let allowed = rect(-30.0, -30.0, 30.0, 30.0);
    // Stock along the right of the way, up, and what stands on the left of it.
    let right = rect(R, -5.0, 10.0, 5.0);
    let left = |x: f64| rect(-10.0, -5.0, x, 5.0);
    let start = DVec2::ZERO;
    let down = |stock: &Region| {
        let c = clearing(&allowed, stock, &p);
        let down = c.come_down(start, -DVec2::X);
        down.inspect(|&at| assert!(c.nothing_under(at), "{at}"))
    };
    let both = |x: f64| right.union(&left(x)).unwrap();
    // Nothing on the left.
    assert_eq!(down(&right), Some(start - DVec2::X * (R / 3.0)));
    // Something there, which a step to the side would come down into.
    assert_eq!(down(&both(-R - 0.5)), Some(start));
    // The tool stands in the stock at the start, a little: just off it, the
    // other stock too near for a step to the side.
    let by = down(
        &rect(R - 1e-3, -5.0, 10.0, 5.0)
            .union(&left(-R - 0.5))
            .unwrap(),
    )
    .unwrap();
    assert!((by + DVec2::X * 1e-3).length() < 1e-5, "{by}");
    // Where the other stock stands as far in the tool as may be with none told
    // under it, just where the way in from the side begins.
    let two = rect(R - 1e-3, -5.0, 10.0, 5.0)
        .union(&left(-R - 2e-3))
        .unwrap();
    let c = clearing(&allowed, &two, &p);
    let start = DVec2::X * 0.9e-6;
    let from = start - DVec2::X * (2.0 * c.stands_in(start));
    let least = c.stock.nearest(from, from, R, 0.0);
    assert!(c.nothing_under(from) && least < R - 0.8e-6, "{least}");
    let by = c.come_down(start, -DVec2::X).unwrap();
    assert!(c.nothing_under(by), "{by}: {}", c.stands_in(by));
    // The tool stands in the stock on both sides.
    assert_eq!(down(&both(0.2 - R)), None);
}

/// A pass starts where its first bite does: its shortest move from there takes
/// more than a sliver's width over its length, and the one before it no more,
/// from however far short of there the place it was found is. What thin stock
/// it goes over on the way stands under the tool there, no more of it than a
/// sliver's width over the tool's radius. It starts nowhere, where the way there
/// is longer than that radius.
#[test]
fn a_pass_starts_where_it_first_bites() {
    let p = LevelParams::new(&params(), R);
    // Along the edge of the tool's room, the strip along it on the right, the
    // start of it a film that is no bite, `film` long.
    let allowed = rect(-10.0, 0.0, 40.0, 10.0);
    let deep: f64 = 0.4;
    for film in [0.0, 0.5, 2.0] {
        let strip = rect(film, -R, 20.0, deep - R)
            .union(&rect(0.0, -R, 20.0, 0.8 * p.sliver - R))
            .unwrap();
        let c = clearing(&allowed, &strip, &p);
        let meets = film - (R * R - (R - deep).powi(2)).sqrt();
        let from = |c: &Clearing<'_>, x: f64| {
            c.comes_to(&Start {
                at: dvec2(x, 0.0),
                heading: DVec2::X,
                side: Side::Right,
                back: Vec::new(),
            })
        };
        assert!(from(&c, meets - 1.5 * R).is_none(), "{film}");
        for short in [0.0, 1e-5, 0.03, 0.7, 2.0] {
            let start = from(&c, meets - short).unwrap().at;
            let step = DVec2::X * p.shortest;
            let bites = |a: DVec2, b: DVec2| c.area_along(a, b) > p.sliver * p.shortest;
            assert!(bites(start, start + step), "{film} {short}: {start}");
            assert!(!bites(start - step, start), "{film} {short}: {start}");
            let tool = Region::around_polylines(&[vec![start, start + DVec2::X * 1e-6]], R, 1e-5);
            let under = strip.intersection(&tool).unwrap().area();
            assert!(under <= p.sliver * R, "{film} {short}: {under} mm2");
        }
    }
}

/// Lifted from where a pass ends, the tool steps to the side only where that
/// brings it into no stock.
#[test]
fn the_tool_steps_off_the_end_of_a_pass_only_into_clear_space() {
    let p = LevelParams::new(&params(), R);
    let allowed = rect(-30.0, -30.0, 30.0, 30.0);
    let way = [dvec2(0.0, -8.0), DVec2::ZERO];
    let right = rect(R, -5.0, 10.0, 5.0);
    let up = |stock: &Region| clearing(&allowed, stock, &p).go_up(&way, Side::Right);
    assert_eq!(up(&right), Some(dvec2(-R / 3.0, 0.0)));
    let left = rect(-10.0, -5.0, -R - 0.5, 5.0);
    assert_eq!(up(&right.union(&left).unwrap()), None);
}

/// A strip the tool can only be fed straight down onto, as it stands within the
/// tool's reach everywhere the tool may be: it is left, and told, not gone
/// down into.
#[test]
fn a_strip_with_nowhere_to_come_down_by_it_is_left() {
    let p = LevelParams::new(&params(), R);
    // The room is a line's breadth, and the strip stands along all of it.
    let allowed = rect(-10.0, 0.0, 10.0, 0.2);
    let strip = rect(-14.0, R - 0.4, 14.0, R + 0.3);
    let cut = clear_level(-6.0, &allowed, &strip, &p).unwrap();
    assert!(cut.passes.is_empty(), "{:?}", cut.passes);
    assert!(cut.guards.count(Guard::NoWayDown) > 0);
    let left = cut.leftovers.as_slice();
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0].why, LeftWhy::NoRoom);
    // Told as wide as what of it the tool can reach, up to 3.2, stands: 0.6.
    assert!((left[0].width - 0.6).abs() < p.tolerance, "{left:?}");
}

/// A way along thin stock is begun where the tool stands as clear of it as any
/// pass is: with no more of it under the tool than a sliver's width over the tool's
/// radius, and come to by no move that takes more than a sliver's width over its
/// length; also where the room is so narrow that there is no place clear of the
/// stock beside the way, and the tool can only come at it along the room.
#[test]
fn a_way_along_thin_stock_is_come_to_clear_of_it() {
    let p = LevelParams::new(&params(), R);
    for wide in [0.05, 0.3, 1.0, 8.0] {
        let allowed = rect(-20.0, 0.0, 20.0, wide);
        let strip = rect(-2.0, R - 0.5, 2.0, R + 0.2);
        let mut c = clearing(&allowed, &strip, &p);
        let mut stock = level_stock(&strip, &allowed, &p).unwrap();
        let mut at = Some(dvec2(-15.0, 0.02));
        let (passes, _) = c.take_small(dvec2(0.0, R - 0.2), at, Side::Right).unwrap();
        assert!(!passes.is_empty(), "{wide}");
        for pass in passes {
            let first = pass.points[0];
            let way = way_there(&pass.arrive, at, pass.down, first);
            for leg in asked_along(&way, p.longest).windows(2) {
                let took = stock.area_along(leg[0], leg[1], R, p.longest);
                let most = p.sliver * leg[0].distance(leg[1]);
                assert!(took <= most, "{wide}: {leg:?} took {took}");
            }
            let tool = Region::around_polylines(&[vec![first, first + DVec2::X * 1e-6]], R, 1e-4);
            let under = stock.region(1e-4).unwrap().intersection(&tool).unwrap();
            assert!(under.area() <= p.sliver * R, "{wide}: {}", under.area());
            for leg in way.windows(2).chain(pass.points.windows(2)) {
                stock.sweep(leg[0], leg[1], R);
            }
            at = pass.points.last().copied();
        }
    }
}

/// A crumb thick enough to be told of but too small for a whole step over it to
/// have bitten, as three passes left between them: gone over in steps its own size
/// it is taken, and nothing is left to tell.
#[test]
fn a_crumb_shorter_than_a_step_is_taken() {
    let p = LevelParams::new(&params(), R);
    let allowed = rect(-20.0, -20.0, 20.0, 20.0);
    // A level counts what is left by a sliver, and what it draws to, on each side.
    let least = p.sliver + p.coarse;
    let (wide, high) = (3.5 * least, 6.0 * least);
    // The first step comes in from about a radius off: all of the crumb is less
    // than it has to take to bite.
    assert!(wide * high < p.sliver * R);
    let mut c = clearing(&allowed, &rect(0.0, 0.0, wide, high), &p);
    c.run(None, Approach::default()).unwrap();
    assert!(!c.passes.is_empty());
    assert!(c.leftovers.is_empty(), "{:?}", c.leftovers);
}

/// A crumb wider than what may be left, but smaller than any way round it cuts
/// worth a pass along: no way is made of moves none of which bite, the crumb is
/// gone to once and no more, and it is told, all of it.
#[test]
fn a_crumb_no_way_round_bites_is_left_once_and_told() {
    let p = LevelParams::new(&params(), R);
    let allowed = rect(-20.0, -20.0, 20.0, 20.0);
    let side = 3.0 * (p.sliver + p.coarse);
    let crumb = rect(0.0, 0.0, side, side);
    let cut = clear_level(-6.0, &allowed, &crumb, &p).unwrap();
    assert!(cut.passes.is_empty(), "{:?}", cut.passes);
    assert_eq!(cut.guards.count(Guard::NarrowLeft), 1);
    assert!(cut.guards.count(Guard::SmallTakesNone) >= 1);
    let &[left] = cut.leftovers.as_slice() else {
        panic!("{:?}", cut.leftovers);
    };
    assert_eq!(left.why, LeftWhy::NoWayAlong);
    assert!((left.width - side).abs() < p.tolerance, "{left:?}");
}

/// What is left is told by how much stands, not by what of it is worth a pass:
/// a post three passes leave between them, hardly wider than what is worth
/// one, is told within a twentieth of its area as counted from the three
/// alone; and of two crumbs a film joins, each has its share, the film told once.
#[test]
fn what_is_left_is_told_by_the_stock_that_stands() {
    let p = LevelParams::new(&params(), R);
    let allowed = rect(-20.0, -20.0, 20.0, 20.0);
    let told = |stock: &Region| {
        let mut c = clearing(&allowed, stock, &p);
        c.tell_left(None, None).unwrap();
        let area: f64 = c.leftovers.iter().map(|l| l.area).sum();
        assert!((area - c.left).abs() < 1e-12, "{:?}", c.leftovers);
        area
    };
    // The post: the passes come to `half` of its middle, from three sides.
    let half = 1.1 * (p.sliver + p.coarse);
    let passes =
        [0.0, 1.0, 2.0].map(|k| DVec2::from_angle(k * std::f64::consts::TAU / 3.0) * (R + half));
    let post = passes.iter().fold(rect(-0.5, -0.5, 0.5, 0.5), |left, &c| {
        left.difference(&Region::new(vec![disc(c, R, 1e-5).unwrap()]))
            .unwrap()
    });
    let post = post.pieces().into_iter().find(|q| q.contains(DVec2::ZERO));
    let post = post.unwrap();
    // Counted at points, those beyond the tips of the post left out.
    let (pitch, n) = (half / 100.0, 400);
    let tip = post.rings()[0].points().iter().map(|q| q.length());
    let tip = tip.fold(0.0, f64::max);
    let stands = |i: i32, j: i32| {
        let q = dvec2(f64::from(i), f64::from(j)) * pitch;
        q.length() <= tip && passes.iter().all(|c| c.distance(q) > R)
    };
    let count = (-n..=n).flat_map(|i| (-n..=n).map(move |j| (i, j)));
    let count = count.filter(|&(i, j)| stands(i, j)).map(|_| 1.0);
    let area = count.sum::<f64>() * pitch * pitch;
    let found = told(&post);
    assert!((found - area).abs() < 0.05 * area, "{found} of {area}");

    let side = 4.0 * (p.sliver + p.coarse);
    let film = rect(0.0, 0.0, 5.0, p.sliver);
    let two = rect(0.0, 0.0, side, side)
        .union(&rect(5.0, 0.0, 5.0 + side, side))
        .and_then(|two| two.union(&film))
        .unwrap();
    assert_eq!(two.pieces().len(), 1);
    let (found, area) = (told(&two), two.area());
    assert!((found - area).abs() < 0.05 * area, "{found} of {area}");
}

/// What is left in a sharp corner of the tool's room, a crescent about where
/// the tool stands in the corner, is met whole by any move into the corner, far
/// wider than the load is let be: it is left, and told as left for that. With a
/// crumb standing elsewhere, left for another reason, each is told with its own.
#[test]
fn a_crescent_in_a_corner_is_left_for_the_limit_and_told_so() {
    // How far off a wall it was when it came along the other.
    const WALL: f64 = 0.12;
    let mut light = params();
    light.optimal_load = 0.15;
    let p = LevelParams::new(&light, R);
    let allowed = rect(0.0, 0.0, 40.0, 40.0);
    // What the tool leaves of the disc it stands over in the corner, having come
    // along each wall to WALL off the other.
    let swept = |a: DVec2, b: DVec2| Region::around_polylines(&[vec![a, b]], R, 1e-4);
    let corner = swept(DVec2::ZERO, DVec2::X * 1e-6);
    let along = swept(DVec2::X * WALL, DVec2::X * 30.0)
        .union(&swept(DVec2::Y * WALL, DVec2::Y * 30.0))
        .unwrap();
    let crescent = corner.difference(&along).unwrap();
    // How thick it is where it is thickest, half way between the walls.
    let half = WALL * std::f64::consts::FRAC_1_SQRT_2;
    let thick = R + half - (R * R - half * half).sqrt();
    let cut = clear_level(-6.0, &allowed, &crescent, &p).unwrap();
    assert!(cut.guards.count(Guard::SmallOverLimit) > 0);
    let &[left] = cut.leftovers.as_slice() else {
        panic!("{:?}", cut.leftovers);
    };
    assert_eq!(left.why, LeftWhy::OverLimit);
    assert!((left.width - thick).abs() < p.tolerance, "{left:?}");

    let side = 3.0 * (p.sliver + p.coarse);
    let crumb = rect(20.0, 20.0, 20.0 + side, 20.0 + side);
    let told = |stock: &Region| {
        let cut = clear_level(-6.0, &allowed, stock, &p).unwrap();
        let each = cut.leftovers.iter().map(|l| (l.at.x > 10.0, l.why.says()));
        let mut each: Vec<_> = each.collect();
        each.sort_unstable();
        each
    };
    let alone = told(&crumb);
    assert_eq!(alone.len(), 1);
    assert_ne!(alone[0].1, LeftWhy::OverLimit.says());
    assert_eq!(
        told(&crescent.union(&crumb).unwrap()),
        [(false, LeftWhy::OverLimit.says()), alone[0]]
    );
}

/// A strip that thins to a film: the pass along it ends where it only rubs
/// that, and keeps every move that took the strip itself, the last of them too.
#[test]
fn a_pass_that_ends_rubbing_keeps_the_last_move_that_took_stock() {
    let p = LevelParams::new(&params(), R);
    // Held off the stock by the edge of the tool's room, it cannot turn in.
    let allowed = rect(-10.0, 0.0, 60.0, 10.0);
    let (deep, film) = (0.4, 0.2 * p.sliver);
    for tenth in 0..30 {
        let long = 10.0 + 0.1 * f64::from(tenth);
        let strip = rect(0.0, -R, long, deep - R);
        let stock = strip.union(&rect(0.0, -R, 50.0, film - R)).unwrap();
        let mut level = clearing(&allowed, &stock, &p);
        let start = dvec2(-(R * R - (R - deep).powi(2)).sqrt(), 0.0);
        let (points, _, _) = level
            .pass(&[], start, DVec2::X, Side::Right, false)
            .unwrap();
        // It ends on the film, not at its end.
        assert!(points.last().unwrap().x < long + R, "{long}: {points:?}");
        let swept = Region::around_polylines(&[points], R, 1e-4);
        let left = strip.difference(&swept).unwrap().area();
        assert!(left <= p.sliver * p.longest, "{long} long: {left} mm2 left");
    }
}

/// A pass that runs out over a film too thin to be worth a pass, and too thick
/// to be air, has ended as any does: it is counted, no check tells of it, and
/// the film it went over and does not keep still stands.
#[test]
fn a_pass_that_ends_over_a_film_is_counted_and_not_told() {
    let p = LevelParams::new(&params(), R);
    let allowed = rect(-10.0, 0.0, 60.0, 10.0);
    let (deep, film) = (0.4, 0.6 * p.sliver);
    assert!(film > p.wide(p.air));
    let stock = rect(0.0, -R, 10.0, deep - R)
        .union(&rect(0.0, -R, 50.0, film - R))
        .unwrap();
    let mut level = clearing(&allowed, &stock, &p);
    let start = dvec2(-(R * R - (R - deep).powi(2)).sqrt(), 0.0);
    let (points, _, _) = level
        .pass(&[], start, DVec2::X, Side::Right, false)
        .unwrap();
    let guards = level.guards.get();
    assert_eq!(guards.count(Guard::IdleEnds), 1);
    assert_eq!(guards.count(Guard::AirEnds), 0);
    let told: Vec<_> = guards
        .counts()
        .filter(|&(g, n)| g.tells() && n > 0)
        .map(|(g, _)| g.says())
        .collect();
    assert!(told.is_empty(), "{told:?}");
    let end = points.last().unwrap().x;
    let stands =
        level
            .stock
            .area_along(dvec2(end + R, 0.0), dvec2(end + 2.0 * R, 0.0), R, p.longest);
    assert!((stands - film * R).abs() < 0.05 * film * R, "{stands} mm2");
}

/// A few good bites and then a film: the pass is what it keeps, the bites, and
/// is not given up for how far it then only rubbed the film.
#[test]
fn a_pass_is_weighed_by_what_it_keeps() {
    let p = LevelParams::new(&params(), R);
    let allowed = rect(-10.0, 0.0, 60.0, 10.0);
    let deep = 0.12;
    let stock = rect(0.0, -R, 4.0 * p.sliver * R / deep / 2.0, deep - R)
        .union(&rect(0.0, -R, 50.0, 0.2 * p.sliver - R))
        .unwrap();
    let mut level = clearing(&allowed, &stock, &p);
    let start = dvec2(-(R * R - (R - deep).powi(2)).sqrt(), 0.0);
    let (points, _, _) = level
        .pass(&[], start, DVec2::X, Side::Right, false)
        .unwrap();
    let swept = Region::around_polylines(&[points], R, 1e-4);
    let took = stock.intersection(&swept).unwrap().area();
    assert!(took > p.sliver * R, "{took} mm2");
}

/// The room and the block of a level between posts, `n` rows of `n`.
fn posts_and_block(n: i32) -> (Region, Region) {
    let posts: Vec<Region> = (0..n * n)
        .map(|k| {
            let (x, y) = (11.0 * f64::from(k % n), 11.0 * f64::from(k / n));
            rect(x, y, x + 4.0, y + 4.0)
        })
        .collect();
    let posts = Region::union_all(&posts).unwrap();
    let wide = 11.0 * f64::from(n);
    let allowed = rect(-12.0, -12.0, wide + 5.0, wide + 5.0)
        .difference(&posts.offset(R, 1e-3))
        .unwrap();
    (allowed, rect(-6.0, -6.0, wide - 1.0, wide - 1.0))
}

/// A level between posts, whose corners leave stock the tool only comes to
/// further on, cleared: its room, its block, and the level.
fn between_posts(p: &LevelParams, each: impl FnOnce(&Region, Clearing<'_>)) {
    let (allowed, block) = posts_and_block(3);
    let mut c = clearing(&allowed, &block, p);
    c.run(None, Approach::default()).unwrap();
    assert!(c.passes.len() > 20 && c.helixes.is_empty());
    each(&block, c);
}

/// What a level counts as cut is what its passes and the ways between them cut,
/// to the cell: not what a pass went over and gave up, past where it ends or as
/// one that is no pass. Between posts, where many are cut back and some dropped.
#[test]
fn a_level_counts_as_cut_only_what_its_passes_cut() {
    let mut p = params();
    p.optimal_load = 1.5;
    let p = LevelParams::new(&p, R);
    between_posts(&p, |block, c| {
        let mut cut = level_stock(block, c.allowed, &p).unwrap();
        let mut at = None;
        for pass in &c.passes {
            // Where it came down beside its start is its first point, and
            // where it steps off its end its last: neither is the pass.
            let lifted = !matches!(pass.arrive, Arrive::Stay { .. });
            let down = pass.down.filter(|_| lifted);
            let skip = usize::from(down.is_some_and(|d| d == pass.points[0]));
            let up = usize::from(pass.up.is_some() && pass.points.last().copied() == pass.up);
            let points = &pass.points[skip..pass.points.len() - up];
            for leg in way_there(&pass.arrive, at, down, points[0]).windows(2) {
                cut.sweep(leg[0], leg[1], R);
            }
            cut.sweep(points[0], points[0], R);
            for leg in points.windows(2) {
                cut.sweep(leg[0], leg[1], R);
            }
            at = points.last().copied();
        }
        assert_eq!(c.stock.cells(), cut.cells());
        // The same moves in the same order: the same outline, to the bit.
        let (told, left) = (c.stock().unwrap(), cut.region(p.trace).unwrap());
        let apart = told.difference(&left).unwrap().area() + left.difference(&told).unwrap().area();
        assert!(apart <= 0.0, "{apart} mm2 apart");
    });
}

/// A pass is from its first move that cuts stock worth one, more than a
/// sliver's width over its length, to its last: none begins or ends with a move
/// that takes less, and no way to one takes more.
#[test]
fn a_pass_is_from_its_first_bite_to_its_last() {
    let mut p = params();
    p.optimal_load = 1.5;
    let p = LevelParams::new(&p, R);
    between_posts(&p, |block, c| {
        let mut stock = level_stock(block, c.allowed, &p).unwrap();
        let (mut at, mut thin) = (None, Vec::new());
        for (k, pass) in c.passes.iter().enumerate() {
            for leg in way_there(&pass.arrive, at, None, pass.points[0]).windows(2) {
                let took = stock.area_along(leg[0], leg[1], R, p.longest);
                assert!(
                    took <= p.sliver * leg[0].distance(leg[1]),
                    "{k}: {leg:?} {took}"
                );
                stock.sweep(leg[0], leg[1], R);
            }
            // But for the step beside the start the tool comes down at, and
            // the one off the end it lifts from.
            let lifts = |k: usize| {
                let pass = c.passes.get(k);
                pass.is_none_or(|p| !matches!(p.arrive, Arrive::Stay { .. }))
            };
            let first = usize::from(lifts(k) && pass.down.is_some_and(|d| d == pass.points[0]));
            let last = pass.points.len() - 1 - usize::from(lifts(k + 1) && pass.up.is_some());
            stock.sweep(pass.points[0], pass.points[first], R);
            for (i, leg) in pass.points.windows(2).enumerate().skip(first) {
                let width =
                    stock.area_along(leg[0], leg[1], R, p.longest) / leg[0].distance(leg[1]);
                stock.sweep(leg[0], leg[1], R);
                if (i == first || i + 1 == last) && width <= p.sliver {
                    thin.push((k, i, leg[0], width));
                }
            }
            at = pass.points.last().copied();
        }
        assert!(
            thin.is_empty(),
            "{} of {}: {thin:?}",
            thin.len(),
            c.passes.len()
        );
    });
}

/// A pass along the edge of its room, where it can turn no way but into the
/// stock, comes to where the stock steps out to more than the limit: it ends
/// there, and no move of it takes more than the limit, counted from the
/// stock's own regions and not by the steering.
#[test]
fn a_pass_ends_where_going_on_would_take_more_than_the_limit() {
    let p = LevelParams::new(&params(), R);
    let limit = p.wide(p.limit);
    let allowed = rect(-60.0, 0.0, 40.0, 40.0);
    // As much of the tool is in stock as each part of it comes down below
    // the top of the tool: three quarters of the limit, then a fifth over it.
    let stock = rect(-20.0, R - 0.75 * limit, 10.0, 25.0)
        .union(&rect(-50.0, R - 1.2 * limit, -20.0, 25.0))
        .unwrap();
    let mut c = clearing(&allowed, &stock, &p);
    let start = dvec2(14.0, 0.0);
    let (points, _, _) = c.pass(&[], start, -DVec2::X, Side::Right, false).unwrap();
    assert!(points.len() > 2, "it took nothing");
    let mut left = stock.clone();
    let mut most = (0.0_f64, DVec2::ZERO);
    for m in points.windows(2) {
        let swept = Region::around_polylines(&[m.to_vec()], R, 1e-5);
        let took = left.intersection(&swept).unwrap().area();
        left = left.difference(&swept).unwrap();
        let wide = took / m[0].distance(m[1]);
        if wide > most.0 {
            most = (wide, m[1]);
        }
    }
    let end = points[points.len() - 1];
    assert!(most.0 <= limit * 1.001, "{most:?} over {limit}");
    assert!(end.x < 9.0 && end.x > -20.0 - R, "it ended at {end:?}");
}
