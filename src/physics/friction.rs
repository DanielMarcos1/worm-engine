//! Translational Coulomb impulse, with no angular inertia or rolling model.

pub(super) fn valid(coefficient: f32) -> bool {
    coefficient.is_finite() && coefficient >= 0.0
}

/// Relative velocity change for a closing contact. The normal points away
/// from the other collider. Tangential change is capped by both Coulomb's
/// bound and the speed needed to stop sliding (never reverse sliding).
pub(super) fn combined_change(
    relative: [f64; 3],
    normal: [f64; 3],
    normal_speed: f64,
    normal_change: f64,
    coefficient: f32,
) -> [f64; 3] {
    let tangent: [f64; 3] = std::array::from_fn(|i| relative[i] - normal_speed * normal[i]);
    let speed = tangent.iter().map(|x| x * x).sum::<f64>().sqrt();
    let fraction = if speed > 0.0 {
        (f64::from(coefficient) * normal_change / speed).min(1.0)
    } else {
        0.0
    };
    std::array::from_fn(|i| normal[i] * normal_change - tangent[i] * fraction)
}
