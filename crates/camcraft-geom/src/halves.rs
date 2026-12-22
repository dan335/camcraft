//! The half-edges of a mesh's faces by the vertex they run from, so that the
//! one between two vertices is found without hashing the pair.

/// Half-edge `3f + k` runs from corner `k` of face `f` to corner `k + 1`,
/// round from 0. Those from a vertex lie together, in order of the vertex each
/// runs to and, of two that run to one, of their numbers.
#[derive(Debug)]
pub(crate) struct Halves {
    /// Where each vertex's begin among `out`, and where the last's end.
    first: Vec<u32>,
    /// The vertex each runs to, and its number.
    out: Vec<(u32, u32)>,
}

impl Halves {
    /// The half-edges of `faces` over vertices numbered below `vertices`; one
    /// with an end not below it is left out.
    pub fn of(vertices: usize, faces: &[[u32; 3]]) -> Self {
        let sides = || {
            faces
                .iter()
                .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
                .zip(0u32..)
                .filter(|&((a, b), _)| (a.max(b) as usize) < vertices)
        };
        // How many run from each, then where each vertex's begin.
        let mut first = vec![0u32; vertices + 1];
        for ((a, _), _) in sides() {
            if let Some(n) = first.get_mut(a as usize) {
                *n += 1;
            }
        }
        let mut before = 0;
        for n in &mut first {
            before += std::mem::replace(n, before);
        }
        // Each put at the next free place of its vertex's.
        let mut free = first.clone();
        let mut out = vec![(0, 0); before as usize];
        for ((a, b), h) in sides() {
            if let Some(at) = free.get_mut(a as usize) {
                if let Some(slot) = out.get_mut(*at as usize) {
                    *slot = (b, h);
                }
                *at += 1;
            }
        }
        for ends in first.windows(2) {
            if let &[from, to] = ends
                && let Some(own) = out.get_mut(from as usize..to as usize)
            {
                own.sort_unstable();
            }
        }
        Self { first, out }
    }

    /// Those from vertex `a`: the vertex each runs to, and its number.
    pub fn from(&self, a: u32) -> &[(u32, u32)] {
        let a = a as usize;
        self.first
            .get(a)
            .zip(self.first.get(a + 1))
            .and_then(|(&from, &to)| self.out.get(from as usize..to as usize))
            .unwrap_or_default()
    }

    /// The half-edge from `a` to `b`, the least numbered where there are more.
    pub fn between(&self, a: u32, b: u32) -> Option<u32> {
        let own = self.from(a);
        own.get(own.partition_point(|&(to, _)| to < b))
            .filter(|&&(to, _)| to == b)
            .map(|&(_, h)| h)
    }

    /// The least numbered half-edge that runs between the same two vertices the
    /// same way as one numbered below it.
    pub fn doubled(&self) -> Option<u32> {
        self.first
            .windows(2)
            .filter_map(|ends| match *ends {
                [from, to] => self.out.get(from as usize..to as usize),
                _ => None,
            })
            .flat_map(|own| own.windows(2))
            .filter_map(|pair| match *pair {
                [(a, _), (b, h)] if a == b => Some(h),
                _ => None,
            })
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// What is found of the half-edges is what a map of them by their two ends
    /// gives, over faces that name vertices past the count, run twice the same
    /// way and close on one vertex.
    #[test]
    fn half_edges_are_found_as_in_a_map() {
        let mut seed = 7u32;
        let mut any = |most: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % most
        };
        for (count, faces) in [(0, 0), (1, 1), (5, 3), (40, 30), (40, 400), (900, 500)] {
            let faces: Vec<[u32; 3]> = (0..faces)
                .map(|_| [any(count + 2), any(count + 2), any(count + 2)])
                .collect();
            let halves = Halves::of(count as usize, &faces);
            let mut map: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
            let mut doubled = None;
            for ((a, b), h) in faces
                .iter()
                .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
                .zip(0u32..)
                .filter(|&((a, b), _)| a < count && b < count)
            {
                let own = map.entry((a, b)).or_default();
                if !own.is_empty() {
                    doubled = doubled.or(Some(h));
                }
                own.push(h);
            }
            assert_eq!(halves.doubled(), doubled);
            for a in 0..count + 2 {
                let mut own = Vec::new();
                for b in 0..count + 2 {
                    let at = map.get(&(a, b));
                    assert_eq!(halves.between(a, b), at.and_then(|h| h.first().copied()));
                    own.extend(at.into_iter().flatten().map(|&h| (b, h)));
                }
                assert_eq!(halves.from(a), own);
            }
        }
    }
}
