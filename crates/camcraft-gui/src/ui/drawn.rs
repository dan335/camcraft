//! What a piece of the interface puts on the screen, for a test: drawn in a
//! context of its own with no window, as the app draws it.

use eframe::egui;

/// Every piece of text `draw` puts on the screen, each on a line of its
/// own, on the second of two frames drawn in one context with the app's
/// fonts and colours: the first lets what is kept between frames settle.
/// `prepare` is given the context before each frame.
pub fn drawn_with(
    mut prepare: impl FnMut(&egui::Context),
    mut draw: impl FnMut(&mut egui::Ui),
) -> String {
    fn texts(shape: &egui::Shape, out: &mut String) {
        match shape {
            egui::Shape::Text(t) => {
                out.push_str(t.galley.text());
                out.push('\n');
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    super::theme::apply(&ctx);
    let mut out = String::new();
    for frame in 0..2 {
        prepare(&ctx);
        let mut full = ctx.run_ui(egui::RawInput::default(), |ui| draw(ui));
        // The fonts it laid out, which no renderer is here to take.
        full.textures_delta.clear();
        if frame == 1 {
            for s in &full.shapes {
                texts(&s.shape, &mut out);
            }
        }
    }
    out
}

/// As [`drawn_with`], with nothing prepared.
pub fn drawn(draw: impl FnMut(&mut egui::Ui)) -> String {
    drawn_with(|_| {}, draw)
}
