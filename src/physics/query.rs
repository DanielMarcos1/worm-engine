//! Read-only queries against the current sphere and half-space geometry.
use crate::{BodyId, CollisionGroups, PhysicsError, PlaneId, Vector3d as Vec3, World};

/// Stable collider identity. Bodies precede planes when distances tie.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ColliderId {
    Body(BodyId),
    Plane(PlaneId),
}

/// Select query targets without changing the world. Planes count as static.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryFilter {
    pub include_static: bool,
    pub include_dynamic: bool,
    pub exclude: Option<ColliderId>,
}

impl Default for QueryFilter {
    fn default() -> Self {
        Self {
            include_static: true,
            include_dynamic: true,
            exclude: None,
        }
    }
}

impl QueryFilter {
    fn allows(self, collider: ColliderId, is_static: bool) -> bool {
        self.exclude != Some(collider)
            && if is_static {
                self.include_static
            } else {
                self.include_dynamic
            }
    }
}

/// Composable query options. By default contact masks are ignored, as
/// geometric queries can intentionally inspect non-colliding objects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QueryOptions {
    pub targets: QueryFilter,
    /// When Some, require mutual acceptance with the target's contact masks.
    pub groups: Option<CollisionGroups>,
}

impl QueryOptions {
    fn allows(self, collider: ColliderId, is_static: bool, groups: CollisionGroups) -> bool {
        self.targets.allows(collider, is_static)
            && self.groups.is_none_or(|query| query.interacts_with(groups))
    }
}

/// Nearest hit along a finite cast. The ray point or swept sphere center
/// is kept in f64 world units,
/// the normal points out of the collider, and distance is in metres.
#[derive(Clone, Copy, Debug)]
pub struct CastHit {
    pub collider: ColliderId,
    pub distance: f64,
    pub position: [f64; 3],
    pub normal: Vec3,
}

/// One current-scene overlap of a query sphere. Penetration is nonnegative
/// (touching returns zero). The normal points toward the query sphere's
/// free side; coincident sphere centers use +X as a deterministic fallback.
#[derive(Clone, Copy, Debug)]
pub struct OverlapHit {
    pub collider: ColliderId,
    pub penetration: f64,
    pub normal: Vec3,
}

impl World {
    /// Collect all colliders intersecting a finite nonnegative-radius
    /// query sphere, in body-ID then plane-ID order. Radius zero is a point.
    /// Touching counts as overlap. This does not change the world.
    pub fn overlap_sphere(
        &self,
        center: Vec3,
        radius: f32,
    ) -> Result<Vec<OverlapHit>, PhysicsError> {
        self.overlap_sphere_filtered(center, radius, QueryFilter::default())
    }

    /// Overlap query with an explicit target filter.
    pub fn overlap_sphere_filtered(
        &self,
        center: Vec3,
        radius: f32,
        filter: QueryFilter,
    ) -> Result<Vec<OverlapHit>, PhysicsError> {
        self.overlap_sphere_with_options(
            center,
            radius,
            QueryOptions {
                targets: filter,
                groups: None,
            },
        )
    }

    /// Overlap query with optional mutual collision masks and target filter.
    pub fn overlap_sphere_with_options(
        &self,
        center: Vec3,
        radius: f32,
        options: QueryOptions,
    ) -> Result<Vec<OverlapHit>, PhysicsError> {
        let center = xyz(center);
        if !center.iter().all(|v| v.is_finite()) || !radius.is_finite() || radius < 0.0 {
            return Err(PhysicsError::InvalidQuery);
        }
        let radius = f64::from(radius);
        let mut hits = Vec::new();
        for (id, sphere) in self.bodies() {
            let collider = ColliderId::Body(id);
            if !options.allows(collider, sphere.is_static(), sphere.collision_groups()) {
                continue;
            }
            let offset: [f64; 3] = std::array::from_fn(|i| center[i] - xyz(sphere.center)[i]);
            let distance = dot(offset, offset).sqrt();
            let penetration = radius + f64::from(sphere.radius) - distance;
            if penetration >= 0.0 {
                let n = unit(offset).unwrap_or([1., 0., 0.]);
                hits.push(OverlapHit {
                    collider,
                    penetration,
                    normal: Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32),
                });
            }
        }
        for (id, plane) in self.planes() {
            let collider = ColliderId::Plane(id);
            if !options.allows(collider, true, plane.collision_groups()) {
                continue;
            }
            let penetration = radius - plane.signed_distance(center);
            if penetration >= 0.0 {
                hits.push(OverlapHit {
                    collider,
                    penetration,
                    normal: plane.normal(),
                });
            }
        }
        Ok(hits)
    }

    /// Cast a finite ray against all live spheres and static planes in their
    /// current configuration (velocities are ignored). A non-unit direction
    /// is normalized. A ray starting in/on a collider hits at distance zero,
    /// even when pointing outward; at a sphere's center the normal is -dir.
    /// Exact equal distances prefer body IDs, then plane IDs, in ascending order.
    pub fn raycast(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
    ) -> Result<Option<CastHit>, PhysicsError> {
        self.raycast_filtered(origin, direction, max_distance, QueryFilter::default())
    }

    /// Raycast with an explicit target filter.
    pub fn raycast_filtered(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
        filter: QueryFilter,
    ) -> Result<Option<CastHit>, PhysicsError> {
        self.sphere_cast_filtered(origin, 0.0, direction, max_distance, filter)
    }

    /// Sweep the center of a sphere of finite nonnegative radius along a
    /// finite straight path against current collider geometry. Radius zero
    /// is a ray. Returned position is the swept center, not the contact point.
    /// Collider velocities are ignored. Initial overlap hits at distance zero.
    pub fn sphere_cast(
        &self,
        origin: Vec3,
        radius: f32,
        direction: Vec3,
        max_distance: f32,
    ) -> Result<Option<CastHit>, PhysicsError> {
        self.sphere_cast_filtered(
            origin,
            radius,
            direction,
            max_distance,
            QueryFilter::default(),
        )
    }

    /// Sphere cast with an explicit target filter.
    pub fn sphere_cast_filtered(
        &self,
        origin: Vec3,
        radius: f32,
        direction: Vec3,
        max_distance: f32,
        filter: QueryFilter,
    ) -> Result<Option<CastHit>, PhysicsError> {
        self.sphere_cast_with_options(
            origin,
            radius,
            direction,
            max_distance,
            QueryOptions {
                targets: filter,
                groups: None,
            },
        )
    }

    /// Raycast with optional mutual collision masks and target filter.
    pub fn raycast_with_options(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
        options: QueryOptions,
    ) -> Result<Option<CastHit>, PhysicsError> {
        self.sphere_cast_with_options(origin, 0., direction, max_distance, options)
    }

    /// Sphere cast with optional mutual collision masks and target filter.
    pub fn sphere_cast_with_options(
        &self,
        origin: Vec3,
        radius: f32,
        direction: Vec3,
        max_distance: f32,
        options: QueryOptions,
    ) -> Result<Option<CastHit>, PhysicsError> {
        let origin = xyz(origin);
        let direction = xyz(direction);
        if !origin.iter().chain(&direction).all(|x| x.is_finite())
            || !radius.is_finite()
            || radius < 0.0
            || !max_distance.is_finite()
            || max_distance < 0.0
        {
            return Err(PhysicsError::InvalidQuery);
        }
        let dir = unit(direction).ok_or(PhysicsError::InvalidQuery)?;
        let max = f64::from(max_distance);
        let radius = f64::from(radius);
        let mut best = None;
        for (id, sphere) in self.bodies() {
            let collider = ColliderId::Body(id);
            if !options.allows(collider, sphere.is_static(), sphere.collision_groups()) {
                continue;
            }
            if let Some((distance, normal)) = ray_sphere(
                origin,
                dir,
                xyz(sphere.center),
                f64::from(sphere.radius) + radius,
                max,
            ) {
                consider(
                    &mut best,
                    ColliderId::Body(id),
                    origin,
                    dir,
                    distance,
                    normal,
                );
            }
        }
        for (id, plane) in self.planes() {
            let collider = ColliderId::Plane(id);
            if !options.allows(collider, true, plane.collision_groups()) {
                continue;
            }
            let gap = plane.signed_distance(origin) - radius;
            let normal = plane.normal_wide();
            let speed = dot(dir, normal);
            let distance = if gap <= 0.0 {
                0.0
            } else if speed < 0.0 {
                gap / -speed
            } else {
                continue;
            };
            if distance <= max {
                consider(
                    &mut best,
                    ColliderId::Plane(id),
                    origin,
                    dir,
                    distance,
                    normal,
                );
            }
        }
        Ok(best)
    }
}

fn ray_sphere(
    origin: [f64; 3],
    dir: [f64; 3],
    center: [f64; 3],
    radius: f64,
    max: f64,
) -> Option<(f64, [f64; 3])> {
    let offset: [f64; 3] = std::array::from_fn(|i| origin[i] - center[i]);
    let r2 = radius * radius;
    let c = dot(offset, offset) - r2;
    if c <= 0.0 {
        return Some((0.0, unit(offset).unwrap_or_else(|| dir.map(|v| -v))));
    }
    let along = -dot(offset, dir);
    if along <= 0.0 {
        return None;
    }
    let cross = [
        offset[1] * dir[2] - offset[2] * dir[1],
        offset[2] * dir[0] - offset[0] * dir[2],
        offset[0] * dir[1] - offset[1] * dir[0],
    ];
    let discriminant = r2 - dot(cross, cross);
    if discriminant < 0.0 {
        return None;
    }
    // Equivalent to along - sqrt(discriminant), without subtracting
    // nearly equal values for a ray starting close to the surface.
    let distance = c / (along + discriminant.sqrt());
    if distance > max {
        return None;
    }
    let local_hit = advance(offset, dir, distance);
    Some((distance, unit(local_hit).unwrap_or_else(|| dir.map(|v| -v))))
}

fn consider(
    best: &mut Option<CastHit>,
    collider: ColliderId,
    origin: [f64; 3],
    dir: [f64; 3],
    distance: f64,
    normal: [f64; 3],
) {
    if best
        .as_ref()
        .is_none_or(|old| (distance, collider) < (old.distance, old.collider))
    {
        *best = Some(CastHit {
            collider,
            distance,
            position: advance(origin, dir, distance),
            normal: Vec3::new(normal[0] as f32, normal[1] as f32, normal[2] as f32),
        });
    }
}

fn xyz(v: Vec3) -> [f64; 3] {
    [f64::from(v.x), f64::from(v.y), f64::from(v.z)]
}

fn dot([x, y, z]: [f64; 3], [a, b, c]: [f64; 3]) -> f64 {
    x * a + y * b + z * c
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = dot(v, v).sqrt();
    (len > 0.0).then(|| v.map(|x| x / len))
}

fn advance(origin: [f64; 3], dir: [f64; 3], distance: f64) -> [f64; 3] {
    std::array::from_fn(|i| dir[i].mul_add(distance, origin[i]))
}
