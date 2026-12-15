//! The strip's moments: it appears only once generating has gone on a
//! moment, stays a moment at full once what it showed is generated, and
//! goes at once where it was stopped or failed; and what it draws over the
//! view: its words, its height, its fading, and that it takes no drag.

use std::thread::sleep;

use super::*;
use crate::document::progress::Segment;

/// A run of setup `setup`, its one operation `done` of the way.
fn bar(setup: &str, done: f64) -> Bar {
    Bar {
        setup: setup.into(),
        machine: None,
        doing: Doing::Operations,
        since: Some(Instant::now()),
        ops: vec![
            Segment {
                index: 0,
                name: "rough".into(),
                part: Part::Made,
            },
            Segment {
                index: 1,
                name: "finish".into(),
                part: Part::Working {
                    work: OpWork::Cutting,
                    done,
                    since: Instant::now(),
                },
            },
        ],
    }
}

/// A little longer than `d`.
fn past(d: Duration) -> Duration {
    d + Duration::from_millis(60)
}

/// Generating that goes on shows after [`APPEAR`], as it is; over, it stays
/// [`LINGER`] at full, then goes.
#[test]
fn it_appears_after_a_moment_and_stays_a_moment_at_full() {
    let ctx = egui::Context::default();
    let running = |_: &str| Status::Running;
    assert_eq!(shown(&ctx, 1, vec![bar("top", 0.4)], running), None);
    sleep(past(APPEAR));
    let strip = shown(&ctx, 1, vec![bar("top", 0.4)], running).unwrap();
    assert!(!strip.lingering);
    assert_eq!(strip.bars[0].share(), Some(0.7));
    assert!(strip.since.is_some());

    let done = |_: &str| Status::Verified;
    let strip = shown(&ctx, 1, Vec::new(), done).unwrap();
    assert!(strip.lingering);
    assert_eq!(strip.bars.len(), 1);
    assert_eq!(strip.bars[0].share(), Some(1.0), "at full");
    sleep(past(LINGER));
    assert_eq!(shown(&ctx, 1, Vec::new(), done), None);
    assert_eq!(shown(&ctx, 1, Vec::new(), done), None, "and stays gone");
}

/// A run over before the moment is up never shows, then or after.
#[test]
fn a_run_over_at_once_never_shows() {
    let ctx = egui::Context::default();
    assert_eq!(
        shown(&ctx, 1, vec![bar("top", 0.0)], |_| Status::Running),
        None
    );
    assert_eq!(shown(&ctx, 1, Vec::new(), |_| Status::Verified), None);
    sleep(past(APPEAR));
    assert_eq!(shown(&ctx, 1, Vec::new(), |_| Status::Verified), None);
    // Generating again starts the moment again.
    assert_eq!(
        shown(&ctx, 1, vec![bar("top", 0.0)], |_| Status::Running),
        None
    );
}

/// A run stopped, or failed, goes at once; of two, the one generated stays
/// its moment, the other does not.
#[test]
fn stopped_or_failed_goes_at_once() {
    let ctx = egui::Context::default();
    let both = || vec![bar("top", 0.5), bar("bottom", 0.0)];
    shown(&ctx, 1, both(), |_| Status::Running);
    sleep(past(APPEAR));
    assert_eq!(
        shown(&ctx, 1, both(), |_| Status::Running)
            .unwrap()
            .bars
            .len(),
        2
    );
    let strip = shown(&ctx, 1, Vec::new(), |s| {
        if s == "top" {
            Status::Verified
        } else {
            Status::Failed
        }
    })
    .unwrap();
    assert_eq!(strip.bars.len(), 1);
    assert_eq!(strip.bars[0].setup, "top");

    let ctx = egui::Context::default();
    shown(&ctx, 1, both(), |_| Status::Running);
    sleep(past(APPEAR));
    shown(&ctx, 1, both(), |_| Status::Running).unwrap();
    assert_eq!(shown(&ctx, 1, Vec::new(), |_| Status::Stopped), None);
}

/// Each job has its own strip: one generating shows nothing for another.
#[test]
fn each_job_has_its_own() {
    let ctx = egui::Context::default();
    shown(&ctx, 1, vec![bar("top", 0.0)], |_| Status::Running);
    sleep(past(APPEAR));
    assert!(shown(&ctx, 1, vec![bar("top", 0.0)], |_| Status::Running).is_some());
    assert_eq!(
        shown(&ctx, 2, vec![bar("top", 0.0)], |_| Status::Running),
        None
    );
}

/// What a bar says is honest: a percent only where something measures it,
/// a share no more than whole.
#[test]
fn what_it_says_is_honest() {
    assert_eq!(percent(0.004), "0%");
    assert_eq!(percent(1.2), "100%");
    let mut laying = bar("top", 0.0);
    laying.doing = Doing::LayingOut;
    assert_eq!(laying.share(), None);
    assert_eq!(doing(&laying), "laying out the models and stock");
    assert_eq!(doing(&bar("top", 0.25)), "2. finish 25% · cutting");
}

/// The words under the bar say what is being done: the run in flight and
/// how many more, or, lingering, what was generated.
#[test]
fn the_words_say_what_is_being_done() {
    let one = Strip {
        bars: vec![bar("top", 0.25)],
        since: Some(Instant::now()),
        lingering: false,
    };
    assert_eq!(now_doing(&one), "Setup 'top': 2. finish 25% · cutting.");
    let mut waiting = bar("second", 0.0);
    waiting.since = None;
    let two = Strip {
        bars: vec![bar("top", 0.25), waiting],
        ..one.clone()
    };
    assert_eq!(
        now_doing(&two),
        "Setup 'top': 2. finish 25% · cutting. 1 more is waiting its turn."
    );
    let three = Strip {
        bars: vec![bar("top", 0.25), bar("side", 0.5), bar("bottom", 0.1)],
        ..one.clone()
    };
    assert_eq!(
        now_doing(&three),
        "Setup 'top': 2. finish 25% · cutting. 2 more are generating."
    );
    let done = Strip {
        lingering: true,
        ..one
    };
    assert_eq!(now_doing(&done), "Setup 'top' is generated.");
}

/// The overlay is never taller than four runs' rows and the line counting
/// the rest, in the app's spacing: 212 points, and less in a view too low
/// for four, which gets as many rows as half of it holds.
#[test]
fn the_overlay_has_a_greatest_height() {
    let ctx = egui::Context::default();
    // Each frame's font textures are let go of, as no painter takes them.
    let frame = |draw: &mut dyn FnMut(&mut egui::Ui)| {
        ctx.run_ui(egui::RawInput::default(), |ui| draw(ui))
            .textures_delta
            .clear();
    };
    frame(&mut |ui| theme::apply(ui.ctx()));
    frame(&mut |ui| {
        let most = most_height(ui);
        assert!((most - 212.0).abs() < 0.5, "{most}");
        assert!(height(ui, 0, false) < height(ui, 1, false));
        assert!(height(ui, ROWS_MOST, false) < most);
        println!("the overlay's greatest height: {most} points");
    });
}

/// A row shares what is left beside its button: the bar gives way first,
/// down to [`BAR_LEAST`], then the name, then the words, then the bar; a
/// column of words is drawn [`WORDS_LEAST`] wide or not at all; and the row
/// is never wider than its room.
#[test]
fn a_row_gives_way_bar_first_then_name() {
    let gap = 8.0;
    // Room for all: each column as it wants.
    let cols = Cols::of(800.0);
    let w = cols.share(730.0, gap);
    assert_eq!((w.names, w.doing), (cols.names, cols.doing));
    assert!((w.bar - (730.0 - cols.names - cols.doing - 2.0 * gap)).abs() < 1e-3);
    // Short of room: the bar at its least, the name shorter, the words kept.
    let cols = Cols::of(400.0);
    let w = cols.share(250.0, gap);
    assert!((w.bar - BAR_LEAST).abs() < 1e-3, "{w:?}");
    assert_eq!(w.doing, cols.doing);
    assert!((w.names - (250.0 - BAR_LEAST - cols.doing - 2.0 * gap)).abs() < 1e-3);
    assert!(w.names < cols.names);
    for room in 0..=900 {
        #[allow(clippy::cast_precision_loss)]
        let room = room as f32;
        let cols = Cols::of(room + 70.0);
        let w = cols.share(room, gap);
        let drawn = [w.names, w.doing].iter().filter(|c| **c > 0.0).count();
        #[allow(clippy::cast_precision_loss)]
        let used = w.names + w.bar + w.doing + drawn as f32 * gap;
        assert!(used <= room + 1e-3, "{room}: {w:?} takes {used}");
        for c in [w.names, w.doing] {
            assert!(c == 0.0 || c >= WORDS_LEAST, "{room}: {w:?}");
        }
        assert!(
            w.names <= cols.names && w.doing <= cols.doing,
            "{room}: {w:?}"
        );
        if w.names < cols.names {
            assert!(
                w.bar >= BAR_LEAST - 1e-3 || w.names == 0.0,
                "{room}: the name went before the bar: {w:?}"
            );
        }
        if w.doing < cols.doing {
            assert_eq!(
                w.names, 0.0,
                "{room}: the words went before the name: {w:?}"
            );
        }
        if w.bar < BAR_LEAST - 1e-3 {
            assert_eq!((w.names, w.doing), (0.0, 0.0), "{room}: {w:?}");
        }
    }
}

#[cfg(feature = "ui-snapshots")]
mod drawn {
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    use super::*;

    /// Three runs drawn `width` wide: every bar has its text beside it, and
    /// each run's Stop is reached by the keyboard, in turn. What was asked.
    fn drawn(width: f32) -> Harness<'static, Vec<String>> {
        let strip = Strip {
            bars: vec![bar("top", 0.4), bar("bottom", 0.0), bar("side", 0.9)],
            since: Some(Instant::now()),
            lingering: false,
        };
        let mut fonts = false;
        Harness::builder()
            .with_size(egui::vec2(width, 200.0))
            .build_ui_state(
                move |ui, asked: &mut Vec<String>| {
                    if !fonts {
                        theme::apply(ui.ctx());
                        fonts = true;
                        return;
                    }
                    let cols = Cols::of(ui.available_width());
                    asked.extend(super::runs(ui, &strip, 3, cols));
                },
                Vec::new(),
            )
    }

    /// Tab reaches each run's Stop, and Enter there stops that run.
    #[test]
    fn the_keyboard_reaches_each_stop() {
        let mut h = drawn(1200.0);
        h.run_steps(2);
        let stops = h
            .query_all_by(|n| {
                n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Stop")
            })
            .count();
        assert_eq!(stops, 3);
        let mut reached = Vec::new();
        for _ in 0..12 {
            h.key_press(egui::Key::Tab);
            h.run_steps(2);
            if let Some(n) = h.query_all_by(|n| n.is_focused()).next()
                && n.accesskit_node().role() == egui::accesskit::Role::Button
            {
                reached.push(n.rect().center().y);
            }
            if reached.len() == 3 {
                break;
            }
        }
        assert_eq!(reached.len(), 3, "Tab reached {reached:?}");
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert_eq!(h.state(), &vec!["side".to_string()]);
    }

    /// At the window's least width as at a wide one, no text of the strip
    /// is over another, and every bar has its percent beside it.
    #[test]
    fn nothing_is_over_anything_else() {
        for width in [1600.0, 900.0, 640.0] {
            let mut h = drawn(width);
            h.run_steps(2);
            let texts: Vec<(String, egui::Rect)> = h
                .query_all_by(|n| {
                    matches!(
                        n.role(),
                        egui::accesskit::Role::Label | egui::accesskit::Role::Button
                    )
                })
                .map(|n| {
                    let a = n.accesskit_node();
                    // A label's text is its value.
                    let text = a.label().or_else(|| a.value()).unwrap_or_default();
                    (text, n.rect())
                })
                .filter(|(l, r)| !l.is_empty() && r.width() > 0.0)
                .collect();
            for (i, (a, ra)) in texts.iter().enumerate() {
                for (b, rb) in texts.iter().skip(i + 1) {
                    assert!(
                        !ra.shrink(0.5).intersects(rb.shrink(0.5)),
                        "{width}: '{a}' {ra:?} over '{b}' {rb:?}"
                    );
                }
            }
            // Each run's share, beside its name.
            for p in ["70%", "50%", "95%"] {
                assert!(
                    texts.iter().any(|(l, _)| l == p),
                    "{width}: no {p} in {texts:?}"
                );
            }
        }
    }

    /// Four runs generating, one with a long name, over views from the
    /// least window's, 120 points, to a wide one's: each row's Stop is wholly inside the
    /// overlay, keeping its size, and every text drawn in the overlay is
    /// inside it and apart from every other.
    #[test]
    fn each_stop_is_inside_the_overlay() {
        let long = "second side, turned over with the clamps moved to the ends";
        let strip = Strip {
            bars: vec![
                bar("top", 0.4),
                bar(long, 0.1),
                bar("third", 0.0),
                bar("fourth", 0.0),
            ],
            since: Some(Instant::now()),
            lingering: false,
        };
        let mut sizes = Vec::new();
        // The harness's panel keeps 8 points each side: 136 gives a view
        // 120 points wide, as the least window's is beside the side panels
        // at their opening widths.
        for width in [136.0, 160.0, 240.0, 400.0, 900.0] {
            let strip = strip.clone();
            let mut fonts = false;
            let mut h = Harness::builder()
                .with_size(egui::vec2(width, 600.0))
                .build_ui(move |ui| {
                    if !fonts {
                        theme::apply(ui.ctx());
                        fonts = true;
                        return;
                    }
                    let view = ui.available_rect_before_wrap();
                    overlay(ui, view, Some(&strip), 7);
                });
            h.run_steps(3);
            let over = h
                .ctx
                .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("progress-overlay-rect")))
                .unwrap();
            let stops: Vec<egui::Rect> = h
                .query_all_by(|n| {
                    n.role() == egui::accesskit::Role::Button
                        && n.label().as_deref() == Some("Stop")
                })
                .map(|n| n.rect())
                .collect();
            assert_eq!(stops.len(), ROWS_MOST, "{width}: {stops:?}");
            for s in &stops {
                assert!(
                    over.contains_rect(*s),
                    "{width}: Stop {s:?} not inside {over:?}"
                );
            }
            sizes.extend(stops.iter().map(|s| s.size()));
            let texts: Vec<(String, egui::Rect)> = h
                .query_all_by(|n| {
                    matches!(
                        n.role(),
                        egui::accesskit::Role::Label | egui::accesskit::Role::Button
                    )
                })
                .map(|n| {
                    let a = n.accesskit_node();
                    (
                        a.label().or_else(|| a.value()).unwrap_or_default(),
                        n.rect(),
                    )
                })
                .filter(|(l, r)| !l.is_empty() && r.width() > 0.0)
                .collect();
            for (i, (a, ra)) in texts.iter().enumerate() {
                assert!(
                    over.expand(0.5).contains_rect(*ra),
                    "{width}: '{a}' {ra:?} outside {over:?}"
                );
                for (b, rb) in texts.iter().skip(i + 1) {
                    assert!(
                        !ra.shrink(0.5).intersects(rb.shrink(0.5)),
                        "{width}: '{a}' {ra:?} over '{b}' {rb:?}"
                    );
                }
            }
            println!("{width}: overlay {over:?}, Stops {stops:?}");
        }
        assert!(
            sizes.windows(2).all(|p| p[0] == p[1]),
            "a Stop changed its size: {sizes:?}"
        );
    }

    /// A drag that starts on the overlay's words turns what is under it, as
    /// one on the view turns the view: only its own controls take the
    /// pointer.
    #[test]
    fn a_drag_on_it_is_the_views() {
        let strip = Strip {
            bars: vec![bar("top", 0.4)],
            since: Some(Instant::now()),
            lingering: false,
        };
        let mut fonts = false;
        let mut h = Harness::builder()
            .with_size(egui::vec2(900.0, 500.0))
            .build_ui_state(
                move |ui, dragged: &mut f32| {
                    if !fonts {
                        theme::apply(ui.ctx());
                        fonts = true;
                        return;
                    }
                    let view = ui.available_rect_before_wrap();
                    let under = ui.allocate_rect(view, egui::Sense::click_and_drag());
                    *dragged += under.drag_delta().length();
                    overlay(ui, view, Some(&strip), 7);
                },
                0.0,
            );
        h.run_steps(3);
        let over = h
            .ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("progress-overlay-rect")))
            .unwrap();
        let at = egui::pos2(over.left() + PAD + 30.0, over.bottom() - PAD - WORDS / 2.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        let path = [at, at + egui::vec2(20.0, 0.0), at + egui::vec2(60.0, -10.0)];
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.step();
        h.input_mut().events.push(button(at, true));
        h.step();
        for p in &path[1..] {
            h.input_mut().events.push(egui::Event::PointerMoved(*p));
            h.step();
        }
        h.input_mut().events.push(button(path[2], false));
        h.step();
        assert!(
            *h.state() > 30.0,
            "the drag went to the view: {}",
            h.state()
        );
    }
}
