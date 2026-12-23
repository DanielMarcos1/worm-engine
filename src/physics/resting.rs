//! Conservative opt-in drift allowance for already touching inelastic contacts.

/// For linear translation, the contact's current supporting plane bounds
/// the closest separation from below throughout the drift (exact for a
/// plane, conservative for a sphere pair). Only allow tiny closing speeds
/// and predicted penetration within a radius-capped spatial tolerance.
pub(super) fn may_defer(
    gap: f64,
    normal_speed: f64,
    remaining: f64,
    radius: f32,
    tolerance: f32,
    effective_restitution: f32,
    rounding_margin: f64,
) -> bool {
    if tolerance <= 0.0 || effective_restitution != 0.0 || gap > 0.0 {
        return false;
    }
    let bound = f64::from(tolerance).min(f64::from(radius) * 0.001);
    // Keep meaningful impulses even if impact occurs at the tick endpoint.
    let closing_speed = (-normal_speed).max(0.0);
    if closing_speed > 0.01 {
        return false;
    }
    let penetration = -gap;
    penetration + closing_speed * remaining + rounding_margin <= bound
}

// A conservative component-wise f32 storage-rounding allowance over the
// whole linear drift, projected on the current contact normal.
pub(super) fn rounding_margin(
    center: crate::Vector3d,
    velocity: crate::Vector3d,
    remaining: f64,
    normal: [f64; 3],
) -> f64 {
    let p = [center.x, center.y, center.z];
    let v = [velocity.x, velocity.y, velocity.z];
    (0..3)
        .map(|i| {
            let start = f64::from(p[i]);
            let end = f64::from(v[i]).mul_add(remaining, start);
            let magnitude = start.abs().max(end.abs());
            normal[i].abs() * (magnitude * f64::from(f32::EPSILON) + f64::from(f32::from_bits(1)))
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vector3d as V;

    #[test]
    fn rounding_margin_prevents_unsafe_deferral_at_large_coordinates() {
        let n = [1., 0., 0.];
        let margin = rounding_margin(V::new(1e20, 0., 0.), V::zero(), 0.1, n);
        assert!(!may_defer(0., -0.001, 0.01, 1., 0.0001, 0., margin));
        let margin = rounding_margin(V::zero(), V::new(-0.001, 0., 0.), 0.01, n);
        assert!(may_defer(0., -0.001, 0.01, 1., 0.0001, 0., margin));
    }
}
