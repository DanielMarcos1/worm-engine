//! Versioned little-endian representation of committed CPU world state.
use super::*;

const MAGIC: &[u8; 8] = b"WORM\x01\0\0\0";
const HEADER_BYTES: usize = 73;
const BODY_BYTES: usize = 84;
const PLANE_BYTES: usize = 72;

/// Snapshot decoding failure. Invalid input never mutates an existing world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotError {
    InvalidFormat,
    InvalidState,
    TooLarge,
}

impl std::fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for SnapshotError {}

/// Application-defined resource limits, enforced before allocating collider arrays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotLimits {
    pub max_bodies: usize,
    pub max_planes: usize,
}

impl SnapshotLimits {
    pub const UNLIMITED: Self = Self {
        max_bodies: usize::MAX,
        max_planes: usize::MAX,
    };
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], SnapshotError> {
        let (head, tail) = self
            .0
            .split_at_checked(N)
            .ok_or(SnapshotError::InvalidFormat)?;
        self.0 = tail;
        head.try_into().map_err(|_| SnapshotError::InvalidFormat)
    }
    fn u64(&mut self) -> Result<u64, SnapshotError> {
        Ok(u64::from_le_bytes(self.take()?))
    }
    fn usize(&mut self) -> Result<usize, SnapshotError> {
        usize::try_from(self.u64()?).map_err(|_| SnapshotError::TooLarge)
    }
    fn f32(&mut self) -> Result<f32, SnapshotError> {
        Ok(f32::from_le_bytes(self.take()?))
    }
    fn f64(&mut self) -> Result<f64, SnapshotError> {
        Ok(f64::from_le_bytes(self.take()?))
    }
    fn xyz32(&mut self) -> Result<Vec3, SnapshotError> {
        Ok(Vec3::new(self.f32()?, self.f32()?, self.f32()?))
    }
    fn xyz64(&mut self) -> Result<[f64; 3], SnapshotError> {
        Ok([self.f64()?, self.f64()?, self.f64()?])
    }
    fn groups(&mut self) -> Result<CollisionGroups, SnapshotError> {
        Ok(CollisionGroups::new(
            u32::from_le_bytes(self.take()?),
            u32::from_le_bytes(self.take()?),
        ))
    }
}

fn put_usize(out: &mut Vec<u8>, n: usize) {
    out.extend_from_slice(&(n as u64).to_le_bytes());
}
fn put_f32(out: &mut Vec<u8>, values: &[f32]) {
    for n in values {
        out.extend_from_slice(&n.to_le_bytes());
    }
}
fn put_f64(out: &mut Vec<u8>, values: &[f64]) {
    for n in values {
        out.extend_from_slice(&n.to_le_bytes());
    }
}
fn put_vec(out: &mut Vec<u8>, v: Vec3) {
    put_f32(out, &[v.x, v.y, v.z]);
}
fn put_groups(out: &mut Vec<u8>, groups: CollisionGroups) {
    out.extend_from_slice(&groups.membership.to_le_bytes());
    out.extend_from_slice(&groups.filter.to_le_bytes());
}

impl World {
    /// Serialize committed state, including allocation counters and pending
    /// forces. Scratch capacity is not serialized. Exact bits, little-endian,
    /// format version 1. This is not a checksum or authentication mechanism.
    pub fn snapshot_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.try_snapshot_into(&mut out)
            .expect("snapshot size or allocation failure");
        out
    }

    /// Overwrite a caller-owned buffer with the canonical snapshot, reusing
    /// its capacity between ticks. A size or reserve failure leaves the
    /// previous buffer contents unchanged. No partial frame is returned.
    pub fn try_snapshot_into(&self, out: &mut Vec<u8>) -> Result<(), SnapshotError> {
        let size = self
            .bodies
            .len()
            .checked_mul(BODY_BYTES)
            .and_then(|n| {
                self.planes
                    .len()
                    .checked_mul(PLANE_BYTES)
                    .and_then(|p| n.checked_add(p))
            })
            .and_then(|n| n.checked_add(HEADER_BYTES))
            .ok_or(SnapshotError::TooLarge)?;
        out.try_reserve_exact(size.saturating_sub(out.len()))
            .map_err(|_| SnapshotError::TooLarge)?;
        out.clear();
        out.extend_from_slice(MAGIC);
        put_f32(out, &[self.dt]);
        put_vec(out, self.gravity);
        put_f32(out, &[self.restitution_threshold, self.contact_tolerance]);
        put_usize(out, self.impact_budget);
        out.push(u8::from(self.fair_zero_time_order));
        for n in [
            self.next_body_id,
            self.next_plane_id,
            self.bodies.len(),
            self.planes.len(),
        ] {
            put_usize(out, n);
        }
        for (id, b) in self.bodies() {
            put_usize(out, id.0);
            put_vec(out, b.center);
            put_vec(out, b.velocity);
            put_f32(
                out,
                &[
                    b.radius,
                    b.inv_mass,
                    b.restitution,
                    b.friction,
                    b.gravity_scale,
                ],
            );
            put_f64(out, &b.pending_force);
            put_groups(out, b.groups);
        }
        for (id, plane) in self.planes() {
            put_usize(out, id.0);
            put_f64(out, &plane.point_wide());
            put_f64(out, &plane.normal_wide());
            put_f32(out, &[plane.restitution(), plane.friction()]);
            put_groups(out, plane.collision_groups());
        }
        debug_assert_eq!(out.len(), size);
        Ok(())
    }

    /// Construct a separate world from a version-1 snapshot. Live handles and
    /// high-water counters are preserved for *that timeline*. Do not mix
    /// handles allocated on a different timeline after the checkpoint.
    /// Unknown versions, trailing bytes, malformed lengths and invalid
    /// physics state are rejected before returning a world.
    pub fn from_snapshot_bytes(bytes: &[u8]) -> Result<Self, SnapshotError> {
        Self::from_snapshot_bytes_with_limits(bytes, SnapshotLimits::UNLIMITED)
    }

    /// Decode with explicit upper bounds on live bodies and planes.
    /// This is not a file-size bound (the byte slice already exists), nor
    /// a bound on future simulation work. The caller controls both separately.
    pub fn from_snapshot_bytes_with_limits(
        bytes: &[u8],
        limits: SnapshotLimits,
    ) -> Result<Self, SnapshotError> {
        let mut r = Reader(bytes);
        if &r.take::<8>()? != MAGIC {
            return Err(SnapshotError::InvalidFormat);
        }
        let dt = r.f32()?;
        let gravity = r.xyz32()?;
        let threshold = r.f32()?;
        let tolerance = r.f32()?;
        let budget = r.usize()?;
        let fair = match r.take::<1>()?[0] {
            0 => false,
            1 => true,
            _ => return Err(SnapshotError::InvalidFormat),
        };
        let next_body = r.usize()?;
        let next_plane = r.usize()?;
        let nb = r.usize()?;
        let np = r.usize()?;
        let size = nb
            .checked_mul(BODY_BYTES)
            .and_then(|n| np.checked_mul(PLANE_BYTES).and_then(|p| n.checked_add(p)))
            .ok_or(SnapshotError::TooLarge)?;
        if size != r.0.len() {
            return Err(SnapshotError::InvalidFormat);
        }
        if nb > next_body || np > next_plane {
            return Err(SnapshotError::InvalidState);
        }
        if nb > limits.max_bodies || np > limits.max_planes {
            return Err(SnapshotError::TooLarge);
        }
        let state = |_| SnapshotError::InvalidState;
        let mut w = World::new(dt, gravity).map_err(state)?;
        w.set_restitution_threshold(threshold).map_err(state)?;
        w.set_contact_tolerance(tolerance).map_err(state)?;
        w.set_impact_budget(budget).map_err(state)?;
        w.fair_zero_time_order = fair;
        w.next_body_id = next_body;
        w.next_plane_id = next_plane;
        w.bodies
            .try_reserve_exact(nb)
            .map_err(|_| SnapshotError::TooLarge)?;
        w.body_ids
            .try_reserve_exact(nb)
            .map_err(|_| SnapshotError::TooLarge)?;
        w.planes
            .try_reserve_exact(np)
            .map_err(|_| SnapshotError::TooLarge)?;
        w.plane_ids
            .try_reserve_exact(np)
            .map_err(|_| SnapshotError::TooLarge)?;
        for _ in 0..nb {
            let id = BodyId(r.usize()?);
            let b = Sphere {
                center: r.xyz32()?,
                velocity: r.xyz32()?,
                radius: r.f32()?,
                inv_mass: r.f32()?,
                restitution: r.f32()?,
                friction: r.f32()?,
                gravity_scale: r.f32()?,
                pending_force: r.xyz64()?,
                groups: r.groups()?,
            };
            if id.0 >= next_body
                || w.body_ids.last().is_some_and(|&prev| prev >= id)
                || !finite(b.center)
                || !finite(b.velocity)
                || !b.radius.is_finite()
                || b.radius <= 0.
                || !b.inv_mass.is_finite()
                || b.inv_mass < 0.
                || !(0.0..=1.0).contains(&b.restitution)
                || !friction::valid(b.friction)
                || !b.gravity_scale.is_finite()
                || b.pending_force.iter().any(|v| !v.is_finite())
                || (b.is_static()
                    && (b.velocity.x != 0.
                        || b.velocity.y != 0.
                        || b.velocity.z != 0.
                        || b.pending_force != [0.; 3]
                        || b.gravity_scale != 1.))
            {
                return Err(SnapshotError::InvalidState);
            }
            w.body_ids.push(id);
            w.bodies.push(b);
        }
        for _ in 0..np {
            let id = PlaneId(r.usize()?);
            let point = r.xyz64()?;
            let normal = r.xyz64()?;
            let restitution = r.f32()?;
            let friction = r.f32()?;
            let groups = r.groups()?;
            if id.0 >= next_plane || w.plane_ids.last().is_some_and(|&prev| prev >= id) {
                return Err(SnapshotError::InvalidState);
            }
            let p = Plane::from_snapshot_parts(point, normal, restitution, friction, groups)
                .ok_or(SnapshotError::InvalidState)?;
            w.plane_ids.push(id);
            w.planes.push(p);
        }
        debug_assert!(r.0.is_empty());
        Ok(w)
    }
}
