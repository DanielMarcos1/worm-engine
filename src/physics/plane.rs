use crate::geometry::vector::Vector3d as Vec3;
use crate::physics::{friction, groups::CollisionGroups, world::Sphere};

/// A static, one-sided infinite plane. Its normal points into the free space.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    normal: [f64; 3],
    point: [f64; 3],
    restitution: f32,
    friction: f32,
    groups: CollisionGroups,
}

impl Plane {
    pub(super) fn new(point: Vec3, normal: Vec3, restitution: f32) -> Option<Self> {
        let point = components(point);
        let mut normal = components(normal);
        if !point.iter().chain(&normal).all(|v| v.is_finite())
            || !(0.0..=1.0).contains(&restitution)
        {
            return None;
        }
        let length = dot(normal, normal).sqrt();
        if length == 0.0 {
            return None;
        }
        for component in &mut normal {
            *component /= length;
        }
        Some(Self {
            normal,
            point,
            restitution,
            friction: 0.0,
            groups: CollisionGroups::ALL,
        })
    }

    pub(super) fn point_wide(&self) -> [f64; 3] {
        self.point
    }

    // The stored unit normal is not renormalized: this preserves exact
    // replay geometry instead of rounding through a second normalization.
    pub(super) fn from_snapshot_parts(
        point: [f64; 3],
        normal: [f64; 3],
        restitution: f32,
        friction: f32,
        groups: CollisionGroups,
    ) -> Option<Self> {
        if !point
            .iter()
            .all(|&x| x.is_finite() && f64::from(x as f32) == x)
            || !normal.iter().all(|x| x.is_finite())
            || (dot(normal, normal) - 1.0).abs() > 1e-12
            || !(0.0..=1.0).contains(&restitution)
            || !friction::valid(friction)
        {
            return None;
        }
        Some(Self {
            point,
            normal,
            restitution,
            friction,
            groups,
        })
    }

    /// Unit normal pointing toward the free side.
    pub fn normal(&self) -> Vec3 {
        let [x, y, z] = self.normal;
        Vec3::new(x as f32, y as f32, z as f32)
    }

    pub fn collision_groups(&self) -> CollisionGroups {
        self.groups
    }

    pub(super) fn set_collision_groups(&mut self, groups: CollisionGroups) {
        self.groups = groups;
    }

    pub fn restitution(&self) -> f32 {
        self.restitution
    }

    pub(super) fn set_restitution(&mut self, restitution: f32) {
        self.restitution = restitution;
    }

    pub fn friction(&self) -> f32 {
        self.friction
    }

    pub(super) fn set_friction(&mut self, coefficient: f32) {
        self.friction = coefficient;
    }

    pub(super) fn normal_wide(&self) -> [f64; 3] {
        self.normal
    }

    pub(super) fn signed_distance(&self, center: [f64; 3]) -> f64 {
        // Subtract the shared world translation before projecting. Computing
        // dot(center,n) - dot(point,n) would discard small local clearance.
        let relative = std::array::from_fn(|i| center[i] - self.point[i]);
        dot(relative, self.normal)
    }

    fn gap(&self, sphere: Sphere) -> f64 {
        self.signed_distance(components(sphere.center)) - f64::from(sphere.radius)
    }

    pub(super) fn toi(
        &self,
        sphere: Sphere,
        dt: f64,
        tolerance: f32,
        threshold: f32,
    ) -> Option<f64> {
        let gap = self.gap(sphere);
        let speed = dot(components(sphere.velocity), self.normal);
        if gap <= 0.0 {
            let effective_restitution = if -speed <= f64::from(threshold) {
                0.0
            } else {
                sphere.restitution().min(self.restitution)
            };
            if tolerance > 0.0
                && super::resting::may_defer(
                    gap,
                    speed,
                    dt,
                    sphere.radius,
                    tolerance,
                    effective_restitution,
                    super::resting::rounding_margin(
                        sphere.center,
                        sphere.velocity,
                        dt,
                        self.normal,
                    ),
                )
            {
                return None;
            }
            let penetration_slop = 2e-6 * f64::from(sphere.radius);
            return (gap < -penetration_slop || speed < 0.0).then_some(0.0);
        }
        if dt == 0.0 || speed >= 0.0 {
            return None;
        }
        let fraction = gap / (-speed * dt);
        (fraction <= 1.0).then_some(fraction)
    }

    pub(super) fn resolve(&self, sphere: &mut Sphere, restitution: f32, threshold: f32) {
        let gap = self.gap(*sphere);
        if gap < -2e-6 * f64::from(sphere.radius) {
            sphere.center = shift(sphere.center, self.normal, -gap);
            let residual = self.gap(*sphere);
            if residual < -2e-6 * f64::from(sphere.radius) {
                round_outward(&mut sphere.center, self.normal, residual);
            }
        }
        let speed = dot(components(sphere.velocity), self.normal);
        if speed < 0.0 {
            let bounce = if -speed <= f64::from(threshold) {
                0.0
            } else {
                f64::from(restitution.min(self.restitution))
            };
            let change = -(1.0 + bounce) * speed;
            let coefficient = sphere.friction().min(self.friction);
            if coefficient > 0.0 {
                let delta = friction::combined_change(
                    components(sphere.velocity),
                    self.normal,
                    speed,
                    change,
                    coefficient,
                );
                sphere.velocity = shift(sphere.velocity, delta, 1.0);
            } else {
                sphere.velocity = shift(sphere.velocity, self.normal, change);
            }
            // Rounding the three components to f32 may leave a tiny inward
            // speed, which could repeatedly trigger the same zero-time hit.
            let residual = dot(components(sphere.velocity), self.normal);
            if residual < 0.0 {
                round_outward(&mut sphere.velocity, self.normal, residual);
            }
        }
    }
}

fn round_outward(value: &mut Vec3, normal: [f64; 3], residual: f64) {
    let [x, y, z] = normal;
    let (component, axis) = if x.abs() >= y.abs().max(z.abs()) {
        (&mut value.x, x)
    } else if y.abs() >= z.abs() {
        (&mut value.y, y)
    } else {
        (&mut value.z, z)
    };
    // Solve using the rounded other components, then round away
    // from the plane if necessary.
    let target = f64::from(*component) - residual / axis;
    let rounded = target as f32;
    *component = if axis > 0.0 && f64::from(rounded) < target {
        rounded.next_up()
    } else if axis < 0.0 && f64::from(rounded) > target {
        rounded.next_down()
    } else {
        rounded
    };
}

fn components(v: Vec3) -> [f64; 3] {
    [f64::from(v.x), f64::from(v.y), f64::from(v.z)]
}
fn dot([x, y, z]: [f64; 3], [a, b, c]: [f64; 3]) -> f64 {
    x * a + y * b + z * c
}
fn shift(v: Vec3, [x, y, z]: [f64; 3], amount: f64) -> Vec3 {
    Vec3::new(
        (f64::from(v.x) + amount * x) as f32,
        (f64::from(v.y) + amount * y) as f32,
        (f64::from(v.z) + amount * z) as f32,
    )
}
