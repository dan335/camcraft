//! Formulas made at random, the same every run, from every part of the
//! language: units, names, text, functions right and wrong. For tests.

/// A small generator of numbers, enough to write formulas at random the
/// same every run.
pub(crate) struct Random(pub(crate) u64);

/// The names [`Random::expression`] reads: a tool's, the tolerance, one
/// that is nothing, and the language's own words.
const NAMES: [&str; 9] = [
    "tool_diameter",
    "tool_fluteLength",
    "tool_cornerRadius",
    "tolerance",
    "tool_type",
    "nonsense",
    "true",
    "false",
    "Math.PI",
];

impl Random {
    pub(crate) fn next(&mut self, below: usize) -> usize {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let n = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        usize::try_from(n >> 33).unwrap_or_default() % below.max(1)
    }

    pub(crate) fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        let i = self.next(from.len());
        from.get(i).copied().unwrap_or_default()
    }

    /// A formula, nested no deeper than `depth`, reading [`NAMES`].
    pub(crate) fn expression(&mut self, depth: u32) -> String {
        self.expression_reading(depth, &NAMES)
    }

    /// A formula, nested no deeper than `depth`, reading `names`.
    pub(crate) fn expression_reading(&mut self, depth: u32, names: &[&str]) -> String {
        let leaf = depth == 0 || self.next(3) == 0;
        if leaf {
            return match self.next(4) {
                0 | 1 => {
                    let n =
                        self.pick(&["0", "1", "2", "0.5", "3.175", "1e-3", "25.4", "0.001", "7"]);
                    let unit = self.pick(&["", "", "", "mm", "in", " in", "cm", "ft"]);
                    format!("{n}{unit}")
                }
                2 => self.pick(names).to_string(),
                _ => self.pick(&["'ball end mill'", "'x'", "''"]).to_string(),
            };
        }
        let d = depth - 1;
        match self.next(6) {
            0 => format!(
                "{}{}",
                self.pick(&["-", "!", "+"]),
                self.expression_reading(d, names)
            ),
            1 | 2 => {
                let op = self.pick(&[
                    "+", "-", "*", "/", "^", "==", "!=", "<", "<=", ">", ">=", "&&", "||",
                ]);
                format!(
                    "{} {op} {}",
                    self.expression_reading(d, names),
                    self.expression_reading(d, names)
                )
            }
            3 => format!(
                "{} ? {} : {}",
                self.expression_reading(d, names),
                self.expression_reading(d, names),
                self.expression_reading(d, names)
            ),
            4 => {
                let f = self.pick(&[
                    "min", "max", "abs", "sqrt", "floor", "ceil", "round", "floorto", "ceilto",
                    "roundto", "sin", "cos", "tan", "asin", "acos", "atan", "pow", "nope",
                    "minimum",
                ]);
                let n = self.next(4);
                let sep = self.pick(&["; ", ", "]);
                let args: Vec<String> = (0..n).map(|_| self.expression_reading(d, names)).collect();
                format!("Math.{f}({})", args.join(sep))
            }
            _ => format!("({})", self.expression_reading(d, names)),
        }
    }
}
