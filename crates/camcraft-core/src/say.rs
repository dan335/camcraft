//! How what the job, a run and the checks report is said in a sentence a
//! person reads: a count, the thing in the singular for one and in the plural
//! for more, so that no message says "move(s)", with its thousands grouped; a
//! length in the job's unit; a point; the speeds a spindle turns at and those
//! a figure is worked out at; and what a stock is made of.

/// `n` with its thousands grouped by commas: `18,000`.
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `n` and the thing counted, `one` of it or `more`: "1 move", "1,204 moves".
pub fn many(n: impl TryInto<u64>, one: &str, more: &str) -> String {
    let n = n.try_into().unwrap_or(u64::MAX);
    format!("{} {}", thousands(n), if n == 1 { one } else { more })
}

/// How often, `n` times: "once", "twice", "3 times".
pub fn times(n: impl TryInto<u64>) -> String {
    match n.try_into().unwrap_or(u64::MAX) {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{} times", thousands(n)),
    }
}

/// `v` to `places` places, or, where they are all noughts and `v` is not
/// nought, to its first two figures: "0.2", "0.04", "0.0012".
fn some(v: f64, places: usize) -> String {
    let text = format!("{v:.places$}");
    if v == 0.0 || !v.is_finite() || text.contains(|c: char| ('1'..='9').contains(&c)) {
        return text;
    }
    // A whole number from 0 to a few hundred: `v` is finite and not nought.
    #[allow(clippy::cast_possible_truncation)]
    let places = (1.0 - v.abs().log10().floor()).max(0.0) as usize;
    format!("{v:.places$}").trim_end_matches('0').to_string()
}

/// How a message writes a length, an area, a volume, a feed or a point: in
/// the job's unit, `.0`. In millimetres each is written to the places the
/// message asks; in inches to more, as an inch is 25.4 mm: one more for a
/// length or a feed, three more for an area and four for a volume, so a
/// length asked to 3 places is 0.001 mm or 0.0001 in, as the app's fields
/// round them. A point is `X… Y… Z…`, to 3 places in millimetres and 4 in
/// inches, with no unit after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lengths(pub crate::job::LengthUnit);

impl Lengths {
    /// In millimetres, as a message says them where it is given no job.
    pub const MM: Self = Self(crate::job::LengthUnit::Mm);

    fn inch(self) -> bool {
        self.0 == crate::job::LengthUnit::Inch
    }

    /// `mm` as a number in the unit, `places` places in millimetres.
    pub fn number(self, mm: f64, places: usize) -> String {
        if self.inch() {
            let places = places + 1;
            format!(
                "{:.places$}",
                mm / crate::job::LengthUnit::Inch.millimetres()
            )
        } else {
            format!("{mm:.places$}")
        }
    }

    /// The unit's name after a length: "mm" or "in".
    pub fn unit(self) -> &'static str {
        if self.inch() { "in" } else { "mm" }
    }

    /// A length, `mm`, with its unit: "0.412 mm", "0.0162 in".
    pub fn len(self, mm: f64, places: usize) -> String {
        format!("{} {}", self.number(mm, places), self.unit())
    }

    /// A length as [`Self::len`] writes it, with its trailing noughts
    /// dropped: "2.5 mm", "3 mm", "0.1 in".
    pub fn trimmed(self, mm: f64, places: usize) -> String {
        let text = self.number(mm, places);
        let text = if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.')
        } else {
            &text
        };
        format!("{text} {}", self.unit())
    }

    /// An area, `mm2` square millimetres: "285.1 mm²", "0.4419 in²".
    pub fn area(self, mm2: f64, places: usize) -> String {
        if self.inch() {
            let places = places + 3;
            let inch = crate::job::LengthUnit::Inch.millimetres();
            format!("{:.places$} in²", mm2 / (inch * inch))
        } else {
            format!("{mm2:.places$} mm²")
        }
    }

    /// A volume, `mm3` cubic millimetres: "22 mm³", "0.0013 in³".
    pub fn volume(self, mm3: f64, places: usize) -> String {
        if self.inch() {
            let places = places + 4;
            let inch = crate::job::LengthUnit::Inch.millimetres();
            format!("{:.places$} in³", mm3 / (inch * inch * inch))
        } else {
            format!("{mm3:.places$} mm³")
        }
    }

    /// An area there is some of, `mm2`, as [`Self::area`] writes it, but
    /// where that would say there is none, to its first two figures: "0.04
    /// mm²", not "0.0 mm²".
    pub fn some_area(self, mm2: f64, places: usize) -> String {
        let inch = crate::job::LengthUnit::Inch.millimetres();
        if self.inch() {
            format!("{} in²", some(mm2 / (inch * inch), places + 3))
        } else {
            format!("{} mm²", some(mm2, places))
        }
    }

    /// A volume there is some of, `mm3`, as [`Self::volume`] writes it, but
    /// where that would say there is none, to its first two figures: "0.3
    /// mm³", not "0 mm³".
    pub fn some_volume(self, mm3: f64, places: usize) -> String {
        let inch = crate::job::LengthUnit::Inch.millimetres();
        if self.inch() {
            format!("{} in³", some(mm3 / (inch * inch * inch), places + 4))
        } else {
            format!("{} mm³", some(mm3, places))
        }
    }

    /// A feed, `mm_per_min`: "2000 mm/min", "78.7 in/min".
    pub fn feed(self, mm_per_min: f64, places: usize) -> String {
        format!("{} {}/min", self.number(mm_per_min, places), self.unit())
    }

    /// A surface speed, `m_per_min` metres a minute at the tool's edge: "301
    /// m/min", or in feet a minute in a job in inches, "988 ft/min", as the
    /// app's fields show it.
    pub fn surface(self, m_per_min: f64, places: usize) -> String {
        let unit = if self.inch() { "ft/min" } else { "m/min" };
        format!("{} {unit}", self.surface_number(m_per_min, places))
    }

    /// A surface speed as [`Self::surface`] writes it, without its unit: the
    /// first of a range.
    pub fn surface_number(self, m_per_min: f64, places: usize) -> String {
        if self.inch() {
            let feet = m_per_min * 1000.0 / (12.0 * crate::job::LengthUnit::Inch.millimetres());
            format!("{feet:.places$}")
        } else {
            format!("{m_per_min:.places$}")
        }
    }

    /// A point: "X12.000 Y40.000 Z-3.000", or in inches "X0.4724 Y1.5748
    /// Z-0.1181".
    pub fn xyz(self, p: glam::DVec3) -> String {
        format!(
            "X{} Y{} Z{}",
            self.number(p.x, 3),
            self.number(p.y, 3),
            self.number(p.z, 3)
        )
    }

    /// A point on the plan: "X12.000 Y40.000".
    pub fn xy(self, x: f64, y: f64) -> String {
        format!("X{} Y{}", self.number(x, 3), self.number(y, 3))
    }
}

/// A point: `X… Y… Z…`, each to a thousandth of a millimetre.
pub fn xyz(p: glam::DVec3) -> String {
    format!("X{:.3} Y{:.3} Z{:.3}", p.x, p.y, p.z)
}

/// `v` to `places` places with its trailing noughts dropped, and its point
/// where nothing is left after it: 2.50 is "2.5", 3.00 is "3".
pub fn trimmed(v: f64, places: usize) -> String {
    let text = format!("{v:.places$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// `s` with its first letter a capital, to begin a sentence.
pub fn capitalised(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// The speeds machine `def`'s spindle turns at, where it says them.
pub fn turns(def: &crate::job::Machine) -> String {
    match (def.min_rpm, def.max_rpm) {
        (Some(least), Some(most)) => format!("{least} to {most} rev/min"),
        (None, Some(most)) => format!("{most} rev/min at most"),
        (Some(least), None) => format!("{least} rev/min at least"),
        (None, None) => String::new(),
    }
}

/// At what speeds figures are worked out: those `reached` on machine
/// `machine`, where there is one that says how it moves, else the feeds
/// asked.
pub fn speeds(reached: bool, machine: Option<&str>) -> String {
    match machine {
        Some(name) if reached => format!("at the speeds reached on machine '{name}'"),
        _ => "at the feeds asked".into(),
    }
}

/// What a stock is made of, `name`, saying where it was taken as the stock
/// does not say what it is made of (`kind_taken`) or its grade
/// (`grade_taken`).
pub fn made_of(name: &str, kind_taken: bool, grade_taken: bool) -> String {
    if kind_taken {
        format!("{name}, taken as the stock does not say what it is made of")
    } else if grade_taken {
        format!("{name}, taken as the stock does not say its grade")
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_figure_is_said_without_its_trailing_noughts() {
        assert_eq!(trimmed(2.5, 2), "2.5");
        assert_eq!(trimmed(3.0, 3), "3");
        assert_eq!(trimmed(10.0, 0), "10");
        assert_eq!(trimmed(0.0126, 3), "0.013");
    }

    #[test]
    fn a_length_is_said_in_the_jobs_unit() {
        let (mm, inch) = (Lengths::MM, Lengths(crate::job::LengthUnit::Inch));
        assert_eq!(mm.len(0.412, 3), "0.412 mm");
        assert_eq!(inch.len(0.412, 3), "0.0162 in");
        assert_eq!(mm.len(25.4, 2), "25.40 mm");
        assert_eq!(inch.len(25.4, 2), "1.000 in");
        assert_eq!(mm.trimmed(2.5, 2), "2.5 mm");
        assert_eq!(inch.trimmed(25.4, 2), "1 in");
        assert_eq!(mm.area(285.1, 1), "285.1 mm²");
        assert_eq!(inch.area(645.16, 1), "1.0000 in²");
        assert_eq!(mm.volume(22.0, 0), "22 mm³");
        assert_eq!(inch.volume(16_387.064, 0), "1.0000 in³");
        assert_eq!(mm.feed(2000.0, 0), "2000 mm/min");
        assert_eq!(inch.feed(2000.0, 0), "78.7 in/min");
        assert_eq!(mm.surface(301.6, 0), "302 m/min");
        assert_eq!(inch.surface(304.8, 0), "1000 ft/min");
        let p = glam::DVec3::new(12.0, 40.0, -3.0);
        assert_eq!(mm.xyz(p), "X12.000 Y40.000 Z-3.000");
        assert_eq!(inch.xyz(p), "X0.4724 Y1.5748 Z-0.1181");
        assert_eq!(inch.xy(25.4, 50.8), "X1.0000 Y2.0000");
    }

    /// What there is some of is never said to be none, however little; none
    /// is, and what the places show is written as it always was.
    #[test]
    fn a_little_is_not_said_to_be_none() {
        let (mm, inch) = (Lengths::MM, Lengths(crate::job::LengthUnit::Inch));
        assert_eq!(mm.some_area(0.04, 1), "0.04 mm²");
        assert_eq!(mm.some_area(0.001_234, 1), "0.0012 mm²");
        assert_eq!(mm.some_area(0.000_996, 1), "0.001 mm²");
        assert_eq!(mm.some_area(0.06, 1), "0.1 mm²");
        assert_eq!(mm.some_area(75.14, 1), "75.1 mm²");
        assert_eq!(mm.some_area(0.0, 1), "0.0 mm²");
        assert_eq!(mm.some_volume(0.3, 0), "0.3 mm³");
        assert_eq!(mm.some_volume(0.021, 0), "0.021 mm³");
        assert_eq!(mm.some_volume(337.8, 0), "338 mm³");
        assert_eq!(inch.some_area(0.02, 1), "0.000031 in²");
        assert_eq!(inch.some_volume(0.3, 0), "0.000018 in³");
    }

    #[test]
    fn a_count_is_said_in_the_singular_or_the_plural() {
        assert_eq!(many(1_u64, "move", "moves"), "1 move");
        assert_eq!(many(0_usize, "move", "moves"), "0 moves");
        assert_eq!(many(18_000_u32, "move", "moves"), "18,000 moves");
        assert_eq!(times(1_u64), "once");
        assert_eq!(times(2_u64), "twice");
        assert_eq!(times(1_204_u64), "1,204 times");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000_000), "1,000,000");
    }
}
