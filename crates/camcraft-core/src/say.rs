//! How a count is said in a sentence a person reads: the thing in the
//! singular for one and in the plural for more, so that no message says
//! "move(s)", with its thousands grouped.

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

#[cfg(test)]
mod tests {
    use super::*;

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
