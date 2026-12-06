//! A picture drawn in software: a colour and a depth for every pixel, and
//! triangles, lines and rectangles drawn into it, nearest first wins.
//!
//! Everything is drawn in the order it is given, on one thread, with
//! arithmetic that rounds the same way on every computer (no sine, cosine or
//! power of a float), so the same scene gives the same bytes wherever and on
//! however many threads the run that made it worked.

// Pixel arithmetic: coordinates are rounded to whole pixels inside a picture
// at most a few thousand across, so every conversion is in range.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap
)]

/// A colour.
pub type Rgb = [u8; 3];

/// A point on the picture: across and down, in pixels, and how far it is from
/// the eye along the way it looks, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    /// Across, from the left edge.
    pub x: f64,
    /// Down, from the top edge.
    pub y: f64,
    /// Depth: the smaller the nearer.
    pub z: f64,
}

/// How a line is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pen {
    /// Its colour.
    pub color: Rgb,
    /// How wide, in pixels.
    pub width: u32,
    /// Hidden where something drawn is nearer than it by more than this, in
    /// millimetres; `None` drawn over everything.
    pub hidden: Option<f64>,
    /// Drawn in dashes this many pixels long, with gaps as long; `None`
    /// drawn whole.
    pub dash: Option<f64>,
}

/// The picture being drawn.
#[derive(Debug, Clone)]
pub struct Canvas {
    width: u32,
    height: u32,
    color: Vec<Rgb>,
    depth: Vec<f64>,
}

impl Canvas {
    /// A picture `width` by `height` pixels of `background`, nothing drawn.
    pub fn new(width: u32, height: u32, background: Rgb) -> Self {
        let n = width as usize * height as usize;
        Self {
            width,
            height,
            color: vec![background; n],
            depth: vec![f64::INFINITY; n],
        }
    }

    /// Its width, in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Its height, in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The colour of pixel `(x, y)`.
    #[cfg(test)]
    pub fn pixel(&self, x: u32, y: u32) -> Option<Rgb> {
        (x < self.width && y < self.height)
            .then(|| {
                self.color
                    .get(y as usize * self.width as usize + x as usize)
            })
            .flatten()
            .copied()
    }

    /// Every pixel, row by row from the top, three bytes each.
    pub fn bytes(&self) -> Vec<u8> {
        self.color.iter().flatten().copied().collect()
    }

    fn at(&self, x: i64, y: i64) -> Option<usize> {
        (x >= 0 && y >= 0 && x < i64::from(self.width) && y < i64::from(self.height))
            .then(|| y as usize * self.width as usize + x as usize)
    }

    /// Pixel `(x, y)` set to `color` at depth `z` where nothing nearer is
    /// drawn there.
    fn surface(&mut self, x: i64, y: i64, z: f64, color: Rgb) {
        if let Some(i) = self.at(x, y)
            && let (Some(d), Some(c)) = (self.depth.get(i).copied(), self.color.get_mut(i))
            && z < d
        {
            *c = color;
            if let Some(d) = self.depth.get_mut(i) {
                *d = z;
            }
        }
    }

    /// Triangle `t` filled with `color`, pixel by pixel where its middle
    /// is inside it and nothing nearer is drawn.
    pub fn triangle(&mut self, t: [Screen; 3], color: Rgb) {
        let [a, mut b, mut c] = t;
        let edge = |p: Screen, q: Screen, x: f64, y: f64| {
            (q.x - p.x) * (y - p.y) - (q.y - p.y) * (x - p.x)
        };
        let mut area = edge(a, b, c.x, c.y);
        if area < 0.0 {
            std::mem::swap(&mut b, &mut c);
            area = -area;
        }
        if area.is_nan() || area <= 1.0e-12 {
            return;
        }
        let x0 = a.x.min(b.x).min(c.x).floor().max(0.0);
        let x1 =
            a.x.max(b.x)
                .max(c.x)
                .ceil()
                .min(f64::from(self.width) - 1.0);
        let y0 = a.y.min(b.y).min(c.y).floor().max(0.0);
        let y1 =
            a.y.max(b.y)
                .max(c.y)
                .ceil()
                .min(f64::from(self.height) - 1.0);
        if x0 > x1 || y0 > y1 {
            return;
        }
        for py in y0 as i64..=y1 as i64 {
            let y = py as f64 + 0.5;
            for px in x0 as i64..=x1 as i64 {
                let x = px as f64 + 0.5;
                let (wa, wb, wc) = (edge(b, c, x, y), edge(c, a, x, y), edge(a, b, x, y));
                if wa >= 0.0 && wb >= 0.0 && wc >= 0.0 {
                    let z = (wa * a.z + wb * b.z + wc * c.z) / area;
                    self.surface(px, py, z, color);
                }
            }
        }
    }

    /// A line from `a` to `b` drawn with `pen`, `along` pixels of dashes
    /// already drawn before it. Returns how far along the dashes it ends.
    pub fn line(&mut self, a: Screen, b: Screen, pen: Pen, along: f64) -> f64 {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = (dx * dx + dy * dy).sqrt();
        let steps = (length * 2.0).ceil().max(1.0) as i64;
        let half = i64::from(pen.width.saturating_sub(1) / 2);
        let wide = i64::from(pen.width.max(1));
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            if let Some(dash) = pen.dash
                && ((along + t * length) / dash).floor() as i64 % 2 == 1
            {
                continue;
            }
            let (x, y, z) = (a.x + dx * t, a.y + dy * t, a.z + (b.z - a.z) * t);
            let (cx, cy) = (x.floor() as i64 - half, y.floor() as i64 - half);
            for oy in 0..wide {
                for ox in 0..wide {
                    self.ink(cx + ox, cy + oy, z, pen);
                }
            }
        }
        along + length
    }

    /// Pixel `(x, y)` set to `pen`'s colour where what is drawn there is not
    /// nearer than depth `z` by more than the pen lets it; its depth kept.
    fn ink(&mut self, x: i64, y: i64, z: f64, pen: Pen) {
        let Some(i) = self.at(x, y) else { return };
        let depth = self.depth.get(i).copied().unwrap_or(f64::INFINITY);
        if pen.hidden.is_some_and(|bias| depth < z - bias) {
            return;
        }
        if let Some(c) = self.color.get_mut(i) {
            *c = pen.color;
        }
    }

    /// Each pixel drawn whose depth steps away from the pixel's right or
    /// below it, or from nothing drawn there, by more than `jump`
    /// millimetres, made `dark` times as bright: the edges of what is seen.
    pub fn edges(&mut self, jump: f64, dark: f64) {
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        let depth = |x: i64, y: i64| -> f64 {
            self.at(x, y)
                .and_then(|i| self.depth.get(i).copied())
                .unwrap_or(f64::INFINITY)
        };
        let mut marked = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let here = depth(x, y);
                if !here.is_finite() {
                    continue;
                }
                let steps = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .into_iter()
                    .any(|(dx, dy)| depth(x + dx, y + dy) - here > jump);
                if steps && let Some(i) = self.at(x, y) {
                    marked.push(i);
                }
            }
        }
        for i in marked {
            if let Some(c) = self.color.get_mut(i) {
                *c = c.map(|v| (f64::from(v) * dark).round() as u8);
            }
        }
    }

    /// The rectangle from `(x, y)`, `w` by `h` pixels, filled with `color`
    /// over everything.
    pub fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, color: Rgb) {
        for py in y..y + h {
            for px in x..x + w {
                if let Some(i) = self.at(px, py)
                    && let Some(c) = self.color.get_mut(i)
                {
                    *c = color;
                }
            }
        }
    }
}
