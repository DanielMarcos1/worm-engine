use crate::geometry::vector::Vector3d;

/// Fraction of a timestep until two translating spheres touch.
/// Already touching or overlapping returns zero; invalid input returns `None`.
pub fn calculate_toi_sphere_sphere(
    p1: Vector3d,
    v1: Vector3d,
    r1: f32,
    p2: Vector3d,
    v2: Vector3d,
    r2: f32,
    dt: f32,
) -> Option<f32> {
    toi_f64(p1, v1, r1, p2, v2, r2, f64::from(dt)).map(|t| t as f32)
}

// Keep the internal event time in f64; the legacy public query returns f32.
pub(super) fn toi_f64(
    p1: Vector3d,
    v1: Vector3d,
    r1: f32,
    p2: Vector3d,
    v2: Vector3d,
    r2: f32,
    dt: f64,
) -> Option<f64> {
    let xyz = |v: Vector3d| [f64::from(v.x), f64::from(v.y), f64::from(v.z)];
    let (p1, p2, v1, v2) = (xyz(p1), xyz(p2), xyz(v1), xyz(v2));
    if [r1, r2].iter().any(|r| !r.is_finite() || *r <= 0.0)
        || !dt.is_finite()
        || dt < 0.0
        || [p1, p2, v1, v2].iter().flatten().any(|x| !x.is_finite())
    {
        return None;
    }
    let r = f64::from(r1) + f64::from(r2);
    let mut separation = [0.; 3];
    let mut sweep = [0.; 3];
    let mut a = 0.0;
    let mut b = 0.0;
    let mut c = -r * r;
    for i in 0..3 {
        let dp = p1[i] - p2[i];
        let dv = (v1[i] - v2[i]) * dt;
        separation[i] = dp;
        sweep[i] = dv;
        a += dv * dv;
        b += dp * dv;
        c += dp * dp;
    }
    if c <= 0.0 {
        return Some(0.0);
    }
    if a == 0.0 || b >= 0.0 {
        return None;
    }
    // Equivalent to b² − a·c. Taking the cross product avoids
    // subtracting two large squared longitudinal distances on long sweeps.
    let perpendicular_squared: f64 = (0..3)
        .map(|i| {
            let j = (i + 1) % 3;
            let k = (i + 2) % 3;
            let component = separation[j] * sweep[k] - separation[k] * sweep[j];
            component * component
        })
        .sum();
    let d = a * (r * r) - perpendicular_squared;
    if d < 0.0 {
        return None;
    }
    // Algebraically equivalent to (-b - sqrt(d)) / a, without subtracting
    // nearly equal numbers near contact.
    let t = c / (-b + d.sqrt());
    (0.0..=1.0).contains(&t).then_some(t)
}
