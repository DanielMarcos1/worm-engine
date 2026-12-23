//! Adaptive single-axis sweep-and-prune for swept bounds.
pub(super) type Bounds = [(f64, f64); 3];
pub(super) type SweepEntry = (usize, Bounds);

/// Prefer the axis with the greatest occupied span relative to the sum of
/// interval widths. This is a cheap heuristic, not an optimal pair-count
/// estimator. Use f64 so extremes of finite f32 bounds do not overflow.
fn choose_axis(entries: &[SweepEntry]) -> usize {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut widths = [0_f64; 3];
    for (_, bounds) in entries {
        for axis in 0..3 {
            let (lo, hi) = bounds[axis];
            min[axis] = min[axis].min(lo);
            max[axis] = max[axis].max(hi);
            widths[axis] += hi - lo;
        }
    }
    let mut best = 0;
    let mut best_score = -1.0;
    for axis in 0..3 {
        let span = (max[axis] - min[axis]).max(0.0);
        // Degenerate point intervals may have zero total width. If
        // separated, they make an excellent axis; coincident points don't.
        let score = if widths[axis] > 0.0 {
            span / widths[axis]
        } else if span > 0.0 {
            f64::INFINITY
        } else {
            0.0
        };
        if score > best_score {
            best = axis;
            best_score = score;
        }
    }
    best
}

/// Visit every overlapping pair with at least one dynamic body exactly once.
/// Static-static pairs are skipped without walking the static suffix.
/// Returns the count of interval-overlapping pairs examined on the sweep axis
/// (including pairs rejected along the other axes). Boundary touch is included.
pub(super) fn candidates<E>(
    entries: &mut [SweepEntry],
    is_dynamic: impl Fn(usize) -> bool,
    all_dynamic: bool,
    links: &mut Vec<usize>,
    mut visit: impl FnMut(usize, usize) -> Result<(), E>,
) -> Result<u64, E> {
    let axis = choose_axis(entries);
    entries.sort_unstable_by(|a, b| {
        a.1[axis]
            .0
            .total_cmp(&b.1[axis].0)
            .then_with(|| a.0.cmp(&b.0))
    });
    links.clear();
    let mut examined = 0;
    // Preserve the original compact contiguous path for all-dynamic scenes.
    if all_dynamic {
        for (idx, &(lhs, ab)) in entries.iter().enumerate() {
            for &(rhs, bb) in &entries[idx + 1..] {
                if bb[axis].0 > ab[axis].1 {
                    break;
                }
                examined += 1;
                if overlaps_other_axes(ab, bb, axis) {
                    visit(lhs.min(rhs), lhs.max(rhs))?;
                }
            }
        }
        return Ok(examined);
    }
    // Build links only for mixed/static scenes. A separate reusable scratch
    // array avoids widening every bounds entry or allocating in idle sweeps.
    let mut next = entries.len();
    links.resize(entries.len(), next);
    for (idx, entry) in entries.iter().enumerate().rev() {
        links[idx] = next;
        if is_dynamic(entry.0) {
            next = idx;
        }
    }
    for (idx, &(lhs, ab)) in entries.iter().enumerate() {
        let dynamic = is_dynamic(lhs);
        let mut j = if dynamic { idx + 1 } else { links[idx] };
        while let Some(&(rhs, bb)) = entries.get(j) {
            if bb[axis].0 > ab[axis].1 {
                break;
            }
            examined += 1;
            if overlaps_other_axes(ab, bb, axis) {
                visit(lhs.min(rhs), lhs.max(rhs))?;
            }
            j = if dynamic { j + 1 } else { links[j] };
        }
    }
    Ok(examined)
}

#[inline]
fn overlaps_other_axes(ab: Bounds, bb: Bounds, axis: usize) -> bool {
    !(0..3)
        .filter(|&d| d != axis)
        .any(|d| ab[d].0 > bb[d].1 || bb[d].0 > ab[d].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_sweep_matches_brute_force() {
        // Fixed seed, no dependency on RNG library or OS entropy.
        let mut seed = 0x632bd931_u32;
        let mut random = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            ((seed >> 16) % 101) as f64
        };
        for case in 0..200 {
            let mut entries: Vec<_> = (0..case % 80)
                .map(|id| {
                    let mut bounds = [(0., 0.); 3];
                    for (d, b) in bounds.iter_mut().enumerate() {
                        let lo = random() * if d == case % 3 { 4. } else { 1. };
                        *b = (lo, lo + random() * 0.2);
                    }
                    (id, bounds)
                })
                .collect();
            // Include exact touching and coincident degenerate intervals.
            entries.push((entries.len(), [(0., 1.), (0., 1.), (0., 1.)]));
            entries.push((entries.len(), [(1., 2.), (1., 2.), (1., 2.)]));
            entries.push((entries.len(), [(1., 1.); 3]));
            entries.push((entries.len(), [(1., 1.); 3]));
            let mut expected = Vec::new();
            for (idx, &(lhs, a)) in entries.iter().enumerate() {
                for &(rhs, b) in &entries[idx + 1..] {
                    if (0..3).all(|d| a[d].0 <= b[d].1 && b[d].0 <= a[d].1) {
                        expected.push((lhs, rhs));
                    }
                }
            }
            // Reverse order: output still canonical.
            entries.reverse();
            let mut actual = Vec::new();
            candidates(
                &mut entries,
                |_| true,
                true,
                &mut Vec::new(),
                |i, j| {
                    actual.push((i, j));
                    Ok::<_, ()>(())
                },
            )
            .unwrap();
            expected.sort_unstable();
            actual.sort_unstable();
            assert_eq!(actual, expected, "case {case}");
        }
    }

    #[test]
    fn mixed_static_dynamic_sweep_matches_brute_force() {
        let mut seed = 0x729ab56du32;
        let mut random = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 24) as f64 / 16.
        };
        for case in 0..200 {
            let mut entries: Vec<SweepEntry> = (0..80)
                .map(|id| {
                    let bounds = std::array::from_fn(|axis| {
                        let lo = random() * if axis == case % 3 { 4. } else { 1. };
                        (lo, lo + random())
                    });
                    (id, bounds)
                })
                .collect();
            let dynamic = |id: usize| (id + case) % 7 < case % 7;
            let mut expected = Vec::new();
            for (idx, &(a, ab)) in entries.iter().enumerate() {
                for &(b, bb) in &entries[idx + 1..] {
                    if (dynamic(a) || dynamic(b))
                        && (0..3).all(|d| ab[d].0 <= bb[d].1 && bb[d].0 <= ab[d].1)
                    {
                        expected.push((a, b));
                    }
                }
            }
            entries.reverse();
            let mut actual = Vec::new();
            candidates(&mut entries, dynamic, false, &mut Vec::new(), |a, b| {
                actual.push((a, b));
                Ok::<_, ()>(())
            })
            .unwrap();
            expected.sort_unstable();
            actual.sort_unstable();
            assert_eq!(actual, expected, "case {case}");
        }
    }
}
