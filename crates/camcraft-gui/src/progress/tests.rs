//! The strip's moments: it appears only once generating has gone on a
//! moment, stays a moment at full once what it showed is generated, and
//! goes at once where it was stopped or failed; and what it draws.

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
                    asked.extend(super::strip(ui, &strip, 400.0));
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
}
