/// Fixed-step 3D translational sphere and plane simulation.
mod snapshot;
pub use snapshot::{SnapshotError, SnapshotLimits};

use crate::geometry::vector::Vector3d as Vec3;
use crate::physics::{ccd::toi_f64, friction, groups::CollisionGroups, plane::Plane};

/// A stable identifier within this world. IDs are not reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BodyId(usize);

/// A stable plane identifier within this world. IDs are not reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlaneId(usize);

/// State of a sphere, in metres and seconds. Only the world mutates this state.
#[derive(Clone, Copy, Debug)]
pub struct Sphere {
    pub center: Vec3,
    pub velocity: Vec3,
    pub radius: f32,
    inv_mass: f32,
    restitution: f32,
    friction: f32,
    pending_force: [f64; 3],
    gravity_scale: f32,
    groups: CollisionGroups,
}

impl Sphere {
    /// Inverse mass in 1/kg. Zero identifies a static body.
    pub fn inverse_mass(&self) -> f32 {
        self.inv_mass
    }

    pub fn is_static(&self) -> bool {
        self.inv_mass == 0.0
    }

    pub fn restitution(&self) -> f32 {
        self.restitution
    }

    /// Physical contact masks. Scene queries are independent of these masks.
    pub fn collision_groups(&self) -> CollisionGroups {
        self.groups
    }

    /// Dimensionless multiplier for the world gravity acceleration.
    pub fn gravity_scale(&self) -> f32 {
        self.gravity_scale
    }

    /// Accumulated one-tick linear force in newtons, in X/Y/Z order.
    pub fn pending_force(&self) -> [f64; 3] {
        self.pending_force
    }

    /// Nonnegative translational friction coefficient. Default is zero.
    pub fn friction(&self) -> f32 {
        self.friction
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhysicsError {
    InvalidStep,
    InvalidSubstepCount,
    InvalidQuery,
    InvalidGravity,
    InvalidGravityScale,
    InvalidSphere,
    InvalidPlane,
    UnknownBody,
    UnknownPlane,
    InvalidFriction,
    InvalidRestitutionThreshold,
    InvalidContactTolerance,
    InvalidImpactBudget,
    ImpactBudgetExhausted,
    IdentifierExhausted,
    StaticBody,
    NumericalOverflow,
}

impl std::fmt::Display for PhysicsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for PhysicsError {}

/// A pair resolved by the event solver. Sphere IDs use ascending order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImpactPair {
    Spheres(BodyId, BodyId),
    SpherePlane(BodyId, PlaneId),
}

/// One successful resolution during a tick, including overlap-only correction.
/// This is not a persistent contact or start/end-of-contact notification.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImpactEvent {
    pub pair: ImpactPair,
    /// Elapsed seconds from the start of this tick (not absolute time).
    pub time_seconds: f64,
}

/// Work performed during one tick. A saturated tick stops at the last safe
/// event rather than advancing unchecked; check `advanced_seconds` this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepStats {
    pub impacts: usize,
    /// Number of sphere–sphere narrow-phase tests (excludes plane tests).
    pub candidate_tests: usize,
    /// Primary-axis interval overlaps inspected across all sweeps, excluding static-static pairs.
    pub sweep_overlaps: u64,
    pub saturated: bool,
    pub advanced_seconds: f32,
}

/// Outcome of a bounded adaptive full-tick attempt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdaptiveStepStats {
    /// Number of strict substeps in the successfully committed attempt.
    pub substeps: usize,
    /// Number of attempted subdivisions (includes rejected attempts).
    pub attempts: usize,
    /// Work in the committed attempt only; failed-attempt work is excluded.
    pub committed: StepStats,
}

/// Read-only aggregate translational quantities of the dynamic bodies.
/// Static bodies and pending forces are excluded. Values are accumulated in
/// f64 from stored f32 state and inverse masses.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldDiagnostics {
    pub dynamic_bodies: usize,
    pub static_bodies: usize,
    pub planes: usize,
    /// Kilograms.
    pub mass: f64,
    /// kg·m/s, in XYZ order.
    pub linear_momentum: [f64; 3],
    /// Joules; no angular kinetic energy is represented.
    pub kinetic_energy: f64,
    /// Metres, or None when there are no dynamic bodies.
    pub center_of_mass: Option<[f64; 3]>,
}

use super::sweep::{self as broad_phase, Bounds, SweepEntry};

fn finite(v: Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

fn drift_axis(position: f32, velocity: f32, dt: f64) -> f64 {
    // Zero motion does not need a fused operation. In particular, the
    // sparse/idle workload should not pay for six emulated FMAs per body.
    if velocity == 0.0 {
        f64::from(position)
    } else {
        f64::from(velocity).mul_add(dt, f64::from(position))
    }
}

fn bounds(s: Sphere, dt: f64) -> Option<Bounds> {
    let axis = |position: f32, velocity: f32| {
        let start = f64::from(position);
        let end = drift_axis(position, velocity, dt);
        let radius = f64::from(s.radius);
        // Round both operations outward to keep broad-phase bounds conservative
        // even when a tiny radius or motion is below a representable ULP.
        let lo = (start.min(end.next_down()) - radius).next_down();
        let hi = (start.max(end.next_up()) + radius).next_up();
        // This is a hypothetical unimpeded endpoint: an earlier collision
        // may keep the actual trajectory representable. Validate positions
        // only when drift is actually committed to the working state.
        (start.is_finite() && end.is_finite() && lo.is_finite() && hi.is_finite())
            .then_some((lo, hi))
    };
    Some([
        axis(s.center.x, s.velocity.x)?,
        axis(s.center.y, s.velocity.y)?,
        axis(s.center.z, s.velocity.z)?,
    ])
}

#[derive(Clone, Debug)]
pub struct World {
    // Dense state in ascending ID order; IDs never depend on vector indices.
    bodies: Vec<Sphere>,
    body_ids: Vec<BodyId>,
    next_body_id: usize,
    planes: Vec<Plane>,
    plane_ids: Vec<PlaneId>,
    next_plane_id: usize,
    gravity: Vec3,
    dt: f32,
    restitution_threshold: f32,
    contact_tolerance: f32,
    impact_budget: usize,
    fair_zero_time_order: bool,
    // Empty between ticks; retain capacities for transactional working state.
    scratch_bodies: Vec<Sphere>,
    scratch_sweep: Vec<SweepEntry>,
    scratch_dynamic_links: Vec<usize>,
}

impl World {
    /// Default per-tick impact limit, retained for compatibility.
    pub const MAX_IMPACTS: usize = 64;
    /// Maximum configurable limit to keep the solver's work bounded.
    pub const MAX_CONFIGURABLE_IMPACTS: usize = 4096;

    pub fn new(dt: f32, gravity: Vec3) -> Result<Self, PhysicsError> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err(PhysicsError::InvalidStep);
        }
        if !finite(gravity) {
            return Err(PhysicsError::InvalidGravity);
        }
        Ok(Self {
            bodies: Vec::new(),
            body_ids: Vec::new(),
            next_body_id: 0,
            planes: Vec::new(),
            plane_ids: Vec::new(),
            next_plane_id: 0,
            gravity,
            dt,
            restitution_threshold: 0.0,
            contact_tolerance: 0.0,
            impact_budget: Self::MAX_IMPACTS,
            fair_zero_time_order: false,
            scratch_bodies: Vec::new(),
            scratch_sweep: Vec::new(),
            scratch_dynamic_links: Vec::new(),
        })
    }

    /// Duration of one fixed tick in seconds.
    pub fn timestep(&self) -> f32 {
        self.dt
    }

    /// Change the duration of subsequent fixed ticks without simulating.
    /// Invalid durations leave the existing timestep unchanged.
    pub fn set_timestep(&mut self, dt: f32) -> Result<(), PhysicsError> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err(PhysicsError::InvalidStep);
        }
        self.dt = dt;
        Ok(())
    }

    pub fn gravity(&self) -> Vec3 {
        self.gravity
    }

    /// Replace gravity for subsequent ticks. Invalid input leaves it unchanged.
    pub fn set_gravity(&mut self, gravity: Vec3) -> Result<(), PhysicsError> {
        if !finite(gravity) {
            return Err(PhysicsError::InvalidGravity);
        }
        self.gravity = gravity;
        Ok(())
    }

    /// Impacts at or below this closing normal speed (m/s) are inelastic.
    /// The default zero preserves the material's restitution for closing impacts.
    pub fn restitution_threshold(&self) -> f32 {
        self.restitution_threshold
    }

    /// Set a finite nonnegative low-speed bounce suppression threshold.
    pub fn set_restitution_threshold(&mut self, speed: f32) -> Result<(), PhysicsError> {
        if !speed.is_finite() || speed < 0.0 {
            return Err(PhysicsError::InvalidRestitutionThreshold);
        }
        self.restitution_threshold = speed;
        Ok(())
    }

    /// Optional allowed penetration (metres) for already touching,
    /// slow inelastic contacts. Default 0 keeps strict chronological solving.
    pub fn contact_tolerance(&self) -> f32 {
        self.contact_tolerance
    }

    /// Set a finite nonnegative tolerance, capped per contact at 0.1% of
    /// the smaller participating radius. This is not a stack solver.
    pub fn set_contact_tolerance(&mut self, tolerance: f32) -> Result<(), PhysicsError> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(PhysicsError::InvalidContactTolerance);
        }
        self.contact_tolerance = tolerance;
        Ok(())
    }

    /// Current maximum number of contact resolutions per tick.
    pub fn impact_budget(&self) -> usize {
        self.impact_budget
    }

    /// Configure the event cap. When the cap is reached and another impact
    /// remains pending, the tick reports saturation instead of drifting
    /// through unresolved impacts. Increasing this limit can be expensive.
    pub fn set_impact_budget(&mut self, limit: usize) -> Result<(), PhysicsError> {
        if !(1..=Self::MAX_CONFIGURABLE_IMPACTS).contains(&limit) {
            return Err(PhysicsError::InvalidImpactBudget);
        }
        self.impact_budget = limit;
        Ok(())
    }

    /// Whether equal zero-time contacts use cyclic ordering within a tick.
    /// Default false retains ascending pair priority.
    pub fn fair_zero_time_order(&self) -> bool {
        self.fair_zero_time_order
    }

    /// Opt in to a deterministic cyclic tie-break for zero-time impacts.
    /// Chronology of positive-time impacts is unchanged. Simultaneous
    /// collision outcomes may differ; this is not a block contact solver.
    pub fn set_fair_zero_time_order(&mut self, enabled: bool) {
        self.fair_zero_time_order = enabled;
    }

    pub fn insert_dynamic(
        &mut self,
        center: Vec3,
        radius: f32,
        mass: f32,
        restitution: f32,
    ) -> Result<BodyId, PhysicsError> {
        let inv_mass = mass.recip();
        if !inv_mass.is_finite() || inv_mass <= 0.0 || !mass.is_finite() {
            return Err(PhysicsError::InvalidSphere);
        }
        self.insert(center, radius, inv_mass, restitution)
    }

    pub fn insert_static(
        &mut self,
        center: Vec3,
        radius: f32,
        restitution: f32,
    ) -> Result<BodyId, PhysicsError> {
        self.insert(center, radius, 0.0, restitution)
    }

    /// Insert a static infinite half-space boundary through `point`.
    ///
    /// The normal may be non-unit; it must be finite and nonzero and must
    /// point into free space. Dynamic spheres on the solid side are pushed
    /// out; static spheres do not interact with planes.
    pub fn insert_plane(
        &mut self,
        point: Vec3,
        normal: Vec3,
        restitution: f32,
    ) -> Result<PlaneId, PhysicsError> {
        let plane = Plane::new(point, normal, restitution).ok_or(PhysicsError::InvalidPlane)?;
        let id = PlaneId(self.next_plane_id);
        self.next_plane_id = self
            .next_plane_id
            .checked_add(1)
            .ok_or(PhysicsError::IdentifierExhausted)?;
        self.plane_ids.push(id);
        self.planes.push(plane);
        Ok(id)
    }

    pub fn plane(&self, id: PlaneId) -> Option<&Plane> {
        self.plane_ids
            .binary_search(&id)
            .ok()
            .map(|i| &self.planes[i])
    }

    /// Iterate live planes in ascending stable ID order.
    pub fn planes(&self) -> impl ExactSizeIterator<Item = (PlaneId, &Plane)> {
        self.plane_ids.iter().copied().zip(&self.planes)
    }

    /// Remove a plane and return its last state. A removed ID is never reused.
    pub fn remove_plane(&mut self, id: PlaneId) -> Option<Plane> {
        let i = self.plane_ids.binary_search(&id).ok()?;
        self.plane_ids.remove(i);
        Some(self.planes.remove(i))
    }

    fn insert(
        &mut self,
        center: Vec3,
        radius: f32,
        inv_mass: f32,
        restitution: f32,
    ) -> Result<BodyId, PhysicsError> {
        let sphere = Sphere {
            center,
            radius,
            inv_mass,
            restitution,
            friction: 0.0,
            pending_force: [0.; 3],
            gravity_scale: 1.0,
            groups: CollisionGroups::ALL,
            velocity: Vec3::zero(),
        };
        if !finite(center)
            || !radius.is_finite()
            || radius <= 0.0
            || !(0.0..=1.0).contains(&restitution)
            || bounds(sphere, 0.0).is_none()
        {
            return Err(PhysicsError::InvalidSphere);
        }
        let id = BodyId(self.next_body_id);
        self.next_body_id = self
            .next_body_id
            .checked_add(1)
            .ok_or(PhysicsError::IdentifierExhausted)?;
        self.body_ids.push(id);
        self.bodies.push(sphere);
        Ok(id)
    }

    pub fn body(&self, id: BodyId) -> Option<&Sphere> {
        self.body_ids
            .binary_search(&id)
            .ok()
            .map(|i| &self.bodies[i])
    }

    /// Remove a sphere and return its last state. No other ID changes or is
    /// reused. Dense storage is compacted in O(n) time, preserving tie order.
    pub fn remove_body(&mut self, id: BodyId) -> Option<Sphere> {
        let i = self.body_ids.binary_search(&id).ok()?;
        self.body_ids.remove(i);
        Some(self.bodies.remove(i))
    }

    pub fn bodies(&self) -> impl ExactSizeIterator<Item = (BodyId, &Sphere)> {
        self.body_ids.iter().copied().zip(&self.bodies)
    }

    /// Compute dynamic mass, momentum, kinetic energy and center of mass
    /// at the currently committed state. O(n), no allocation or mutation.
    /// These quantities need not be conserved with gravity, pending kicks,
    /// static colliders or inelastic contacts.
    pub fn diagnostics(&self) -> WorldDiagnostics {
        let mut d = WorldDiagnostics {
            planes: self.planes.len(),
            ..WorldDiagnostics::default()
        };
        let mut weighted_center = [0.; 3];
        for b in &self.bodies {
            if b.is_static() {
                d.static_bodies += 1;
                continue;
            }
            d.dynamic_bodies += 1;
            let m = f64::from(b.inv_mass).recip();
            d.mass += m;
            let v = [b.velocity.x, b.velocity.y, b.velocity.z].map(f64::from);
            let p = [b.center.x, b.center.y, b.center.z].map(f64::from);
            for i in 0..3 {
                d.linear_momentum[i] += m * v[i];
                weighted_center[i] += m * p[i];
            }
            d.kinetic_energy += 0.5 * m * dot64(v, v);
        }
        if d.dynamic_bodies != 0 {
            d.center_of_mass = Some(weighted_center.map(|p| p / d.mass));
        }
        d
    }

    /// Set a sphere's contact masks; does not affect geometric scene queries.
    pub fn set_body_collision_groups(
        &mut self,
        id: BodyId,
        groups: CollisionGroups,
    ) -> Result<(), PhysicsError> {
        let i = self
            .body_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownBody)?;
        self.bodies[i].groups = groups;
        Ok(())
    }

    /// Set a plane's contact masks; does not affect geometric scene queries.
    pub fn set_plane_collision_groups(
        &mut self,
        id: PlaneId,
        groups: CollisionGroups,
    ) -> Result<(), PhysicsError> {
        let i = self
            .plane_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownPlane)?;
        self.planes[i].set_collision_groups(groups);
        Ok(())
    }

    /// Set finite nonnegative translational friction for a sphere (static
    /// or dynamic). The smaller coefficient of the pair is used on impact.
    pub fn set_body_friction(&mut self, id: BodyId, coefficient: f32) -> Result<(), PhysicsError> {
        let i = self
            .body_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownBody)?;
        if !friction::valid(coefficient) {
            return Err(PhysicsError::InvalidFriction);
        }
        self.bodies[i].friction = coefficient;
        Ok(())
    }

    /// Set finite nonnegative translational friction for a static plane.
    pub fn set_plane_friction(
        &mut self,
        id: PlaneId,
        coefficient: f32,
    ) -> Result<(), PhysicsError> {
        let i = self
            .plane_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownPlane)?;
        if !friction::valid(coefficient) {
            return Err(PhysicsError::InvalidFriction);
        }
        self.planes[i].set_friction(coefficient);
        Ok(())
    }

    /// Set a positive finite sphere radius. Existing position, velocity,
    /// mass and ID are unchanged; newly overlapping contacts are handled
    /// on the next tick.
    pub fn set_body_radius(&mut self, id: BodyId, radius: f32) -> Result<(), PhysicsError> {
        let i = self
            .body_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownBody)?;
        if !radius.is_finite() || radius <= 0. {
            return Err(PhysicsError::InvalidSphere);
        }
        self.bodies[i].radius = radius;
        Ok(())
    }

    /// Change dynamic mass in kg without changing velocity or pending force.
    /// Momentum is not conserved by this explicit edit; static bodies remain static.
    pub fn set_body_mass(&mut self, id: BodyId, mass: f32) -> Result<(), PhysicsError> {
        let i = self
            .body_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownBody)?;
        let body = &mut self.bodies[i];
        if body.is_static() {
            return Err(PhysicsError::StaticBody);
        }
        let inverse = mass.recip();
        if !mass.is_finite() || !inverse.is_finite() || inverse <= 0. {
            return Err(PhysicsError::InvalidSphere);
        }
        body.inv_mass = inverse;
        Ok(())
    }

    /// Set a sphere's restitution in [0,1].
    pub fn set_body_restitution(
        &mut self,
        id: BodyId,
        restitution: f32,
    ) -> Result<(), PhysicsError> {
        let i = self
            .body_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownBody)?;
        if !(0.0..=1.0).contains(&restitution) {
            return Err(PhysicsError::InvalidSphere);
        }
        self.bodies[i].restitution = restitution;
        Ok(())
    }

    /// Set a plane's restitution in [0,1].
    pub fn set_plane_restitution(
        &mut self,
        id: PlaneId,
        restitution: f32,
    ) -> Result<(), PhysicsError> {
        let i = self
            .plane_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownPlane)?;
        if !(0.0..=1.0).contains(&restitution) {
            return Err(PhysicsError::InvalidPlane);
        }
        self.planes[i].set_restitution(restitution);
        Ok(())
    }

    /// Instantaneously relocate a sphere, retaining its ID, velocity and
    /// material. Both dynamic and static bodies can be moved. This is not
    /// a swept movement: overlaps at the new location are handled on the
    /// next tick if the participating pair is enabled for contact.
    pub fn set_body_position(&mut self, id: BodyId, center: Vec3) -> Result<(), PhysicsError> {
        let i = self
            .body_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownBody)?;
        if !finite(center) {
            return Err(PhysicsError::InvalidSphere);
        }
        self.bodies[i].center = center;
        Ok(())
    }

    /// Replace a plane's point and normal while preserving its ID, material
    /// and collision groups. The normal is normalized as on insertion.
    /// No continuous motion between old and new planes is simulated.
    pub fn set_plane_geometry(
        &mut self,
        id: PlaneId,
        point: Vec3,
        normal: Vec3,
    ) -> Result<(), PhysicsError> {
        let i = self
            .plane_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownPlane)?;
        let old = self.planes[i];
        let mut plane =
            Plane::new(point, normal, old.restitution()).ok_or(PhysicsError::InvalidPlane)?;
        plane.set_friction(old.friction());
        plane.set_collision_groups(old.collision_groups());
        self.planes[i] = plane;
        Ok(())
    }

    pub fn set_velocity(&mut self, id: BodyId, velocity: Vec3) -> Result<(), PhysicsError> {
        let i = self
            .body_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownBody)?;
        let body = &mut self.bodies[i];
        if body.inv_mass == 0.0 {
            return Err(PhysicsError::StaticBody);
        }
        if !finite(velocity) {
            return Err(PhysicsError::NumericalOverflow);
        }
        body.velocity = velocity;
        Ok(())
    }

    /// Apply a linear impulse (kg·m/s) to a dynamic sphere.
    ///
    /// Velocity changes immediately by impulse × inverse mass. The operation
    /// is atomic: invalid impulses and unrepresentable resulting velocities
    /// leave the body untouched. Position, mass and restitution are unchanged.
    pub fn apply_impulse(&mut self, id: BodyId, impulse: Vec3) -> Result<(), PhysicsError> {
        let i = self
            .body_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownBody)?;
        let body = &mut self.bodies[i];
        if body.is_static() {
            return Err(PhysicsError::StaticBody);
        }
        if !finite(impulse) {
            return Err(PhysicsError::NumericalOverflow);
        }
        let inv_mass = f64::from(body.inv_mass);
        let component =
            |v: f32, impulse: f32| f64::from(impulse).mul_add(inv_mass, f64::from(v)) as f32;
        let velocity = Vec3::new(
            component(body.velocity.x, impulse.x),
            component(body.velocity.y, impulse.y),
            component(body.velocity.z, impulse.z),
        );
        if !finite(velocity) {
            return Err(PhysicsError::NumericalOverflow);
        }
        body.velocity = velocity;
        Ok(())
    }

    /// Set a finite per-body gravity multiplier. Zero disables gravity,
    /// negative values reverse it. Pending forces and impulses are unaffected.
    /// Static and removed bodies cannot be configured.
    pub fn set_gravity_scale(&mut self, id: BodyId, scale: f32) -> Result<(), PhysicsError> {
        let i = self
            .body_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownBody)?;
        let body = &mut self.bodies[i];
        if body.is_static() {
            return Err(PhysicsError::StaticBody);
        }
        if !scale.is_finite() {
            return Err(PhysicsError::InvalidGravityScale);
        }
        body.gravity_scale = scale;
        Ok(())
    }

    /// Accumulate a linear force (newtons) for the next successful tick.
    /// Forces are additive and do not immediately change velocity. They
    /// act through the full initial kick, including on saturated ticks.
    /// Failed ticks retain the accumulator. Static or stale IDs are rejected.
    pub fn apply_force(&mut self, id: BodyId, force: Vec3) -> Result<(), PhysicsError> {
        let i = self
            .body_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownBody)?;
        let body = &mut self.bodies[i];
        if body.is_static() {
            return Err(PhysicsError::StaticBody);
        }
        if !finite(force) {
            return Err(PhysicsError::NumericalOverflow);
        }
        let mut pending = body.pending_force;
        for (total, component) in pending.iter_mut().zip([force.x, force.y, force.z]) {
            *total += f64::from(component);
        }
        if pending.iter().any(|x| !x.is_finite()) {
            return Err(PhysicsError::NumericalOverflow);
        }
        body.pending_force = pending;
        Ok(())
    }

    /// Discard a dynamic body's accumulated force without changing velocity.
    pub fn clear_force(&mut self, id: BodyId) -> Result<(), PhysicsError> {
        let i = self
            .body_ids
            .binary_search(&id)
            .map_err(|_| PhysicsError::UnknownBody)?;
        let body = &mut self.bodies[i];
        if body.is_static() {
            return Err(PhysicsError::StaticBody);
        }
        body.pending_force = [0.; 3];
        Ok(())
    }

    /// Simulates one fixed tick. Numerical failure leaves the world unchanged.
    pub fn step(&mut self) -> Result<StepStats, PhysicsError> {
        self.step_impl(None, false)
    }

    /// Simulate one tick and return a chronological resolution log. There is
    /// one event per counted impact, including position-only corrections.
    ///
    /// On saturation, the log describes only the committed partial tick.
    /// On numerical failure, neither state nor events are returned/committed.
    pub fn step_with_events(&mut self) -> Result<(StepStats, Vec<ImpactEvent>), PhysicsError> {
        let mut events = Vec::new();
        let stats = self.step_with_events_into(&mut events)?;
        Ok((stats, events))
    }

    /// Reuse a caller-owned event vector. Previous contents are discarded;
    /// success leaves only this tick's events (including a partial saturated
    /// tick), and any error leaves the vector empty. Capacity is retained.
    pub fn step_with_events_into(
        &mut self,
        events: &mut Vec<ImpactEvent>,
    ) -> Result<StepStats, PhysicsError> {
        replacing_events(events, |log| self.step_impl(Some(log), false))
    }

    /// Complete a full fixed tick or leave the committed state unchanged.
    /// Unlike `step`, saturation returns ImpactBudgetExhausted and retains
    /// pending forces, allowing retry after adjusting the impact budget.
    pub fn step_strict(&mut self) -> Result<StepStats, PhysicsError> {
        self.step_impl(None, true)
    }

    /// Strict tick with chronological events; no partial events are returned
    /// on saturation or numerical failure.
    pub fn step_strict_with_events(
        &mut self,
    ) -> Result<(StepStats, Vec<ImpactEvent>), PhysicsError> {
        let mut events = Vec::new();
        let stats = self.step_strict_with_events_into(&mut events)?;
        Ok((stats, events))
    }

    /// Reusable strict event log. Replaces previous contents on success;
    /// leaves the vector empty on error, retaining capacity.
    pub fn step_strict_with_events_into(
        &mut self,
        events: &mut Vec<ImpactEvent>,
    ) -> Result<StepStats, PhysicsError> {
        replacing_events(events, |log| self.step_impl(Some(log), true))
    }

    /// Divide one configured tick into 1,2,4,...,64 equal strict substeps.
    /// Gravity and the same pending force are applied at each smaller kick;
    /// the force is consumed once on successful completion of the whole tick.
    /// The impact budget applies to each substep. Any failure commits nothing.
    pub fn step_substeps_strict(&mut self, count: usize) -> Result<StepStats, PhysicsError> {
        self.step_substeps_impl(count, None)
    }

    /// Strict substeps plus chronological events timed from the start of the
    /// full configured tick. No partial event log is returned on failure.
    pub fn step_substeps_strict_with_events(
        &mut self,
        count: usize,
    ) -> Result<(StepStats, Vec<ImpactEvent>), PhysicsError> {
        let mut events = Vec::new();
        let stats = self.step_substeps_strict_with_events_into(count, &mut events)?;
        Ok((stats, events))
    }

    /// Reusable strict substep event log, with whole-tick timestamps.
    /// Replaces previous contents; leaves the vector empty on error.
    pub fn step_substeps_strict_with_events_into(
        &mut self,
        count: usize,
        events: &mut Vec<ImpactEvent>,
    ) -> Result<StepStats, PhysicsError> {
        replacing_events(events, |log| self.step_substeps_impl(count, Some(log)))
    }

    /// Start with one strict tick and retry with twice as many equal substeps
    /// only on impact-budget exhaustion, up to max_substeps (power of two,
    /// 1–64). Every rejected attempt rolls back; other errors return immediately.
    /// Substep refinement changes numerical trajectories and does not guarantee
    /// convergence for dense contact configurations.
    pub fn step_adaptive_strict(
        &mut self,
        max_substeps: usize,
    ) -> Result<AdaptiveStepStats, PhysicsError> {
        self.step_adaptive_impl(max_substeps, None)
    }

    /// Adaptive strict tick with only the committed attempt's events.
    pub fn step_adaptive_strict_with_events(
        &mut self,
        max_substeps: usize,
    ) -> Result<(AdaptiveStepStats, Vec<ImpactEvent>), PhysicsError> {
        let mut events = Vec::new();
        let stats = self.step_adaptive_strict_with_events_into(max_substeps, &mut events)?;
        Ok((stats, events))
    }

    /// Reusable adaptive event log. Only the committed attempt's events
    /// replace previous contents; all errors leave the vector empty.
    /// Failed attempts may grow the vector but cannot expose partial events.
    pub fn step_adaptive_strict_with_events_into(
        &mut self,
        max_substeps: usize,
        events: &mut Vec<ImpactEvent>,
    ) -> Result<AdaptiveStepStats, PhysicsError> {
        replacing_events(events, |log| {
            self.step_adaptive_impl(max_substeps, Some(log))
        })
    }

    fn step_adaptive_impl(
        &mut self,
        max_substeps: usize,
        mut events: Option<&mut Vec<ImpactEvent>>,
    ) -> Result<AdaptiveStepStats, PhysicsError> {
        if !max_substeps.is_power_of_two() || max_substeps > 64 {
            return Err(PhysicsError::InvalidSubstepCount);
        }
        let mut count = 1;
        let mut attempts = 0;
        loop {
            attempts += 1;
            if let Some(log) = events.as_deref_mut() {
                log.clear();
            }
            match self.step_substeps_impl(count, events.as_deref_mut()) {
                Ok(committed) => {
                    return Ok(AdaptiveStepStats {
                        substeps: count,
                        attempts,
                        committed,
                    })
                }
                Err(PhysicsError::ImpactBudgetExhausted) if count < max_substeps => count *= 2,
                Err(error) => return Err(error),
            }
        }
    }

    fn step_substeps_impl(
        &mut self,
        count: usize,
        mut events: Option<&mut Vec<ImpactEvent>>,
    ) -> Result<StepStats, PhysicsError> {
        if !count.is_power_of_two() || count > 64 {
            return Err(PhysicsError::InvalidSubstepCount);
        }
        if count == 1 {
            return self.step_impl(events, true);
        }
        let sub_dt = self.dt / count as f32;
        if sub_dt <= 0. || f64::from(sub_dt) * count as f64 != f64::from(self.dt) {
            return Err(PhysicsError::InvalidStep);
        }
        let mut next = std::mem::take(&mut self.scratch_bodies);
        let mut sweep = std::mem::take(&mut self.scratch_sweep);
        let mut links = std::mem::take(&mut self.scratch_dynamic_links);
        next.clone_from(&self.bodies);
        let result = (|| {
            let mut total = StepStats::default();
            for index in 0..count {
                // simulate consumes its force accumulator. Reinstall the original
                // full-tick force for each smaller kick, not an additional impulse.
                for (body, original) in next.iter_mut().zip(&self.bodies) {
                    body.pending_force = original.pending_force;
                }
                let start = events.as_ref().map_or(0, |log| log.len());
                let stats = self.simulate(
                    &mut next,
                    &mut sweep,
                    &mut links,
                    sub_dt,
                    events.as_deref_mut(),
                )?;
                if stats.saturated {
                    return Err(PhysicsError::ImpactBudgetExhausted);
                }
                if let Some(log) = events.as_deref_mut() {
                    let offset = index as f64 * f64::from(sub_dt);
                    for ev in &mut log[start..] {
                        ev.time_seconds += offset;
                    }
                }
                total.impacts = total
                    .impacts
                    .checked_add(stats.impacts)
                    .ok_or(PhysicsError::NumericalOverflow)?;
                total.candidate_tests = total
                    .candidate_tests
                    .checked_add(stats.candidate_tests)
                    .ok_or(PhysicsError::NumericalOverflow)?;
                total.sweep_overlaps = total
                    .sweep_overlaps
                    .checked_add(stats.sweep_overlaps)
                    .ok_or(PhysicsError::NumericalOverflow)?;
            }
            total.advanced_seconds = self.dt;
            Ok(total)
        })();
        if result.is_ok() {
            std::mem::swap(&mut self.bodies, &mut next);
        }
        next.clear();
        sweep.clear();
        self.scratch_bodies = next;
        self.scratch_sweep = sweep;
        links.clear();
        self.scratch_dynamic_links = links;
        result
    }

    fn step_impl(
        &mut self,
        events: Option<&mut Vec<ImpactEvent>>,
        strict: bool,
    ) -> Result<StepStats, PhysicsError> {
        // Keep the committed state separate from the transactional working
        // copy. Retain both buffers on either success or numerical failure.
        let mut next = std::mem::take(&mut self.scratch_bodies);
        let mut sweep = std::mem::take(&mut self.scratch_sweep);
        let mut links = std::mem::take(&mut self.scratch_dynamic_links);
        next.clone_from(&self.bodies);
        let result = self
            .simulate(&mut next, &mut sweep, &mut links, self.dt, events)
            .and_then(|stats| {
                if strict && stats.saturated {
                    Err(PhysicsError::ImpactBudgetExhausted)
                } else {
                    Ok(stats)
                }
            });
        if result.is_ok() {
            std::mem::swap(&mut self.bodies, &mut next);
        }
        next.clear();
        sweep.clear();
        self.scratch_bodies = next;
        self.scratch_sweep = sweep;
        links.clear();
        self.scratch_dynamic_links = links;
        result
    }

    fn simulate(
        &self,
        next: &mut [Sphere],
        sweep: &mut Vec<SweepEntry>,
        links: &mut Vec<usize>,
        duration: f32,
        mut events: Option<&mut Vec<ImpactEvent>>,
    ) -> Result<StepStats, PhysicsError> {
        let dt = f64::from(duration);
        // Keep the acceleration product wide until the final velocity is
        // stored: the product alone can overflow f32 even when cancellation
        // with the original velocity gives a representable result.
        let kick = [self.gravity.x, self.gravity.y, self.gravity.z].map(|g| f64::from(g) * dt);
        for b in next.iter_mut().filter(|b| b.inv_mass > 0.0) {
            let mass_dt = f64::from(b.inv_mass) * dt;
            let component = |v: f32, axis: usize| {
                // Combine kick contributions before adding velocity, so
                // opposing forces and gravity can cancel in wide precision.
                let g = kick[axis] * f64::from(b.gravity_scale);
                let force = b.pending_force[axis];
                let delta = if force == 0.0 {
                    g
                } else {
                    force.mul_add(mass_dt, g)
                };
                (f64::from(v) + delta) as f32
            };
            b.velocity = Vec3::new(
                component(b.velocity.x, 0),
                component(b.velocity.y, 1),
                component(b.velocity.z, 2),
            );
            b.pending_force = [0.; 3];
            if !finite(b.velocity) {
                return Err(PhysicsError::NumericalOverflow);
            }
        }
        let mut remaining = f64::from(duration);
        let mut stats = StepStats::default();
        let mut cursor = None;
        sweep.reserve(next.len());
        // Include zero-duration queries after an end-of-tick impact so
        // other contacts at that endpoint aren't deferred until after gravity.
        loop {
            let spheres = earliest(
                next,
                remaining,
                sweep,
                links,
                &mut stats,
                ContactPolicy {
                    tolerance: self.contact_tolerance,
                    threshold: self.restitution_threshold,
                    cursor,
                },
            )?
            .map(|(t, i, j)| (t, Hit::Spheres(i, j)));
            let planes = earliest_plane(
                next,
                &self.planes,
                remaining,
                self.contact_tolerance,
                self.restitution_threshold,
                cursor,
            );
            let Some((toi, hit)) = [spheres, planes]
                .into_iter()
                .flatten()
                .min_by(|a, b| hit_order(*a, *b, cursor))
            else {
                drift(next, remaining)?;
                remaining = 0.0;
                break;
            };
            if stats.impacts == self.impact_budget {
                stats.saturated = true;
                break;
            }
            let elapsed = remaining * toi;
            drift(next, elapsed)?;
            remaining -= elapsed;
            match hit {
                Hit::Spheres(i, j) => resolve(next, i, j, self.restitution_threshold)?,
                Hit::Plane(i, p) => {
                    let restitution = next[i].restitution;
                    self.planes[p].resolve(&mut next[i], restitution, self.restitution_threshold);
                }
            }
            stats.impacts += 1;
            cursor = self.fair_zero_time_order.then_some(hit);
            if let Some(log) = events.as_deref_mut() {
                let pair = match hit {
                    Hit::Spheres(i, j) => ImpactPair::Spheres(self.body_ids[i], self.body_ids[j]),
                    Hit::Plane(i, p) => {
                        ImpactPair::SpherePlane(self.body_ids[i], self.plane_ids[p])
                    }
                };
                log.push(ImpactEvent {
                    pair,
                    time_seconds: f64::from(duration) - remaining,
                });
            }
        }
        if next
            .iter()
            .any(|b| !finite(b.center) || !finite(b.velocity))
        {
            return Err(PhysicsError::NumericalOverflow);
        }
        stats.advanced_seconds = (f64::from(duration) - remaining) as f32;
        Ok(stats)
    }
}

// Reuse allocations without exposing stale or rejected-attempt events.
fn replacing_events<T>(
    events: &mut Vec<ImpactEvent>,
    step: impl FnOnce(&mut Vec<ImpactEvent>) -> Result<T, PhysicsError>,
) -> Result<T, PhysicsError> {
    events.clear();
    let result = step(events);
    if result.is_err() {
        events.clear();
    }
    result
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Hit {
    Spheres(usize, usize),
    Plane(usize, usize),
}

/// Chronology first. For exact zero-time ties only, continue after the
/// previous pair in sorted order, wrapping when necessary.
fn hit_order(a: (f64, Hit), b: (f64, Hit), cursor: Option<Hit>) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0).then_with(|| {
        if a.0 == 0.0 {
            if let Some(last) = cursor {
                return (a.1 <= last, a.1).cmp(&(b.1 <= last, b.1));
            }
        }
        a.1.cmp(&b.1)
    })
}

fn earliest_plane(
    bodies: &[Sphere],
    planes: &[Plane],
    dt: f64,
    tolerance: f32,
    threshold: f32,
    cursor: Option<Hit>,
) -> Option<(f64, Hit)> {
    let mut best = None;
    for (p, plane) in planes.iter().enumerate() {
        for (i, sphere) in bodies.iter().copied().enumerate() {
            if sphere.inv_mass == 0.0 || !sphere.groups.interacts_with(plane.collision_groups()) {
                continue;
            }
            if let Some(t) = plane.toi(sphere, dt, tolerance, threshold) {
                let candidate = (t, Hit::Plane(i, p));
                if best.is_none_or(|other| hit_order(candidate, other, cursor).is_lt()) {
                    best = Some(candidate);
                }
            }
        }
    }
    best
}

fn drift(bodies: &mut [Sphere], dt: f64) -> Result<(), PhysicsError> {
    // A zero-time impact never changes position through drift. In dense
    // contact scenes this avoids walking the whole body array for no motion.
    if dt == 0.0 {
        return Ok(());
    }
    for s in bodies.iter_mut().filter(|s| s.inv_mass > 0.0) {
        if s.velocity.x == 0.0 && s.velocity.y == 0.0 && s.velocity.z == 0.0 {
            continue;
        }
        s.center = Vec3::new(
            drift_axis(s.center.x, s.velocity.x, dt) as f32,
            drift_axis(s.center.y, s.velocity.y, dt) as f32,
            drift_axis(s.center.z, s.velocity.z, dt) as f32,
        );
        if !finite(s.center) {
            return Err(PhysicsError::NumericalOverflow);
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct ContactPolicy {
    tolerance: f32,
    threshold: f32,
    cursor: Option<Hit>,
}

// Initial overlaps only need another solve when closing or meaningfully penetrating.
fn earliest(
    bodies: &[Sphere],
    dt: f64,
    sweep: &mut Vec<SweepEntry>,
    links: &mut Vec<usize>,
    stats: &mut StepStats,
    policy: ContactPolicy,
) -> Result<Option<(f64, usize, usize)>, PhysicsError> {
    let ContactPolicy {
        tolerance,
        threshold,
        cursor,
    } = policy;
    sweep.clear();
    let mut all_dynamic = true;
    for (i, b) in bodies.iter().copied().enumerate() {
        all_dynamic &= !b.is_static();
        sweep.push((i, bounds(b, dt).ok_or(PhysicsError::NumericalOverflow)?));
    }
    let mut best: Option<(f64, usize, usize)> = None;
    let examined = broad_phase::candidates(
        sweep,
        |i| !bodies[i].is_static(),
        all_dynamic,
        links,
        |i, j| {
            let (a, b) = (bodies[i], bodies[j]);
            if (a.inv_mass == 0.0 && b.inv_mass == 0.0) || !a.groups.interacts_with(b.groups) {
                return Ok(());
            }
            stats.candidate_tests += 1;
            if let Some(t) = toi_f64(
                a.center, a.velocity, a.radius, b.center, b.velocity, b.radius, dt,
            ) {
                if t == 0.0 {
                    let (n, depth) = contact(a, b)?;
                    let normal_speed = dot64(delta64(b.velocity, a.velocity), n);
                    if depth <= slop(a, b) && normal_speed >= 0.0 {
                        return Ok(());
                    }
                    let effective_restitution = if -normal_speed <= f64::from(threshold) {
                        0.0
                    } else {
                        a.restitution.min(b.restitution)
                    };
                    if tolerance > 0.0
                        && super::resting::may_defer(
                            -depth,
                            normal_speed,
                            dt,
                            a.radius.min(b.radius),
                            tolerance,
                            effective_restitution,
                            super::resting::rounding_margin(a.center, a.velocity, dt, n)
                                + super::resting::rounding_margin(b.center, b.velocity, dt, n),
                        )
                    {
                        return Ok(());
                    }
                }
                let hit = (t, i, j);
                if best.is_none_or(|(ot, oi, oj)| {
                    hit_order((t, Hit::Spheres(i, j)), (ot, Hit::Spheres(oi, oj)), cursor).is_lt()
                }) {
                    best = Some(hit);
                }
            }
            Ok::<_, PhysicsError>(())
        },
    )?;
    stats.sweep_overlaps += examined;
    Ok(best)
}

fn slop(a: Sphere, b: Sphere) -> f64 {
    2e-6 * f64::from(a.radius.max(b.radius))
}

fn delta64(a: Vec3, b: Vec3) -> [f64; 3] {
    [
        f64::from(a.x) - f64::from(b.x),
        f64::from(a.y) - f64::from(b.y),
        f64::from(a.z) - f64::from(b.z),
    ]
}

fn dot64([x, y, z]: [f64; 3], [a, b, c]: [f64; 3]) -> f64 {
    x * a + y * b + z * c
}

fn norm64(v: [f64; 3]) -> f64 {
    dot64(v, v).sqrt()
}

fn shift64(v: Vec3, [x, y, z]: [f64; 3], amount: f64) -> Vec3 {
    Vec3::new(
        x.mul_add(amount, f64::from(v.x)) as f32,
        y.mul_add(amount, f64::from(v.y)) as f32,
        z.mul_add(amount, f64::from(v.z)) as f32,
    )
}

fn contact(a: Sphere, b: Sphere) -> Result<([f64; 3], f64), PhysicsError> {
    let offset = delta64(b.center, a.center);
    let dist = norm64(offset);
    let radius = f64::from(a.radius) + f64::from(b.radius);
    if !dist.is_finite() || !radius.is_finite() {
        return Err(PhysicsError::NumericalOverflow);
    }
    let n = if dist > 0.0 {
        offset.map(|v| v / dist)
    } else {
        let rel = delta64(a.velocity, b.velocity);
        let len = norm64(rel);
        if !len.is_finite() {
            return Err(PhysicsError::NumericalOverflow);
        }
        if len > 0.0 {
            rel.map(|v| v / len)
        } else {
            [1.0, 0.0, 0.0]
        }
    };
    Ok((n, radius - dist))
}

fn resolve(bodies: &mut [Sphere], i: usize, j: usize, threshold: f32) -> Result<(), PhysicsError> {
    let (lo, hi) = bodies.split_at_mut(j);
    let (a, b) = (&mut lo[i], &mut hi[0]);
    let (normal, depth) = contact(*a, *b)?;
    let sum = f64::from(a.inv_mass) + f64::from(b.inv_mass);
    let wa = f64::from(a.inv_mass) / sum;
    let wb = f64::from(b.inv_mass) / sum;
    if depth > slop(*a, *b) {
        a.center = shift64(a.center, normal, -depth * wa);
        b.center = shift64(b.center, normal, depth * wb);
    }
    let relative_vector = delta64(b.velocity, a.velocity);
    let relative = dot64(relative_vector, normal);
    if !relative.is_finite() {
        return Err(PhysicsError::NumericalOverflow);
    }
    if relative < 0.0 {
        let restitution = if -relative <= f64::from(threshold) {
            0.0
        } else {
            a.restitution.min(b.restitution)
        };
        let change = -relative * (1.0 + f64::from(restitution));
        let coefficient = a.friction.min(b.friction);
        if coefficient > 0.0 {
            let delta =
                friction::combined_change(relative_vector, normal, relative, change, coefficient);
            a.velocity = shift64(a.velocity, delta, -wa);
            b.velocity = shift64(b.velocity, delta, wb);
        } else {
            a.velocity = shift64(a.velocity, normal, -change * wa);
            b.velocity = shift64(b.velocity, normal, change * wb);
        }
    }
    if !finite(a.center) || !finite(b.center) || !finite(a.velocity) || !finite(b.velocity) {
        return Err(PhysicsError::NumericalOverflow);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fair_ties_cycle_only_at_zero_time() {
        let a = Hit::Spheres(0, 1);
        let b = Hit::Spheres(1, 2);
        let p = Hit::Plane(0, 0);
        assert!(hit_order((0., a), (0., b), None).is_lt());
        assert!(hit_order((0., b), (0., a), Some(a)).is_lt());
        assert!(hit_order((0., p), (0., b), Some(b)).is_lt());
        assert!(hit_order((0., a), (0., b), Some(p)).is_lt());
        assert!(hit_order((0.1, a), (0.1, b), Some(a)).is_lt());
        assert!(hit_order((0.1, p), (0.2, a), Some(p)).is_lt());
    }

    #[test]
    fn transactional_buffers_are_reused_across_success_and_error() {
        let mut w = World::new(2., Vec3::zero()).unwrap();
        let id = w.insert_dynamic(Vec3::zero(), 0.5, 1., 1.).unwrap();
        w.step().unwrap();
        let live = w.bodies.as_ptr();
        let work = w.scratch_bodies.as_ptr();
        let sweep = w.scratch_sweep.as_ptr();
        assert_ne!(live, work);
        assert!(w.scratch_bodies.is_empty());
        assert!(w.scratch_sweep.is_empty());
        w.step().unwrap();
        assert_eq!(w.bodies.as_ptr(), work);
        assert_eq!(w.scratch_bodies.as_ptr(), live);
        assert_eq!(w.scratch_sweep.as_ptr(), sweep);
        w.set_velocity(id, Vec3::new(f32::MAX, 0., 0.)).unwrap();
        assert_eq!(w.step(), Err(PhysicsError::NumericalOverflow));
        assert_eq!(w.bodies.as_ptr(), work);
        assert_eq!(w.scratch_bodies.as_ptr(), live);
        assert_eq!(w.scratch_sweep.as_ptr(), sweep);
        assert_eq!(w.body(id).unwrap().center.x, 0.);
        w.set_velocity(id, Vec3::zero()).unwrap();
        w.step().unwrap();
        assert_eq!(w.bodies.as_ptr(), live);
        assert_eq!(w.scratch_bodies.as_ptr(), work);
        assert_eq!(w.scratch_sweep.as_ptr(), sweep);
    }

    #[test]
    fn exhausted_identifier_counters_do_not_mutate_world() {
        let mut w = World::new(0.1, Vec3::zero()).unwrap();
        w.next_body_id = usize::MAX;
        w.next_plane_id = usize::MAX;
        assert_eq!(
            w.insert_static(Vec3::zero(), 1., 0.),
            Err(PhysicsError::IdentifierExhausted)
        );
        assert_eq!(
            w.insert_plane(Vec3::zero(), Vec3::new(1., 0., 0.), 0.),
            Err(PhysicsError::IdentifierExhausted)
        );
        assert_eq!(w.bodies().len(), 0);
        assert_eq!(w.planes().len(), 0);
    }

    #[test]
    fn dynamic_link_scratch_is_lazy_and_reused_after_mixed_ticks() {
        let mut w = World::new(1., Vec3::zero()).unwrap();
        let a = w.insert_dynamic(Vec3::zero(), 0.5, 1., 0.).unwrap();
        w.step_strict().unwrap();
        assert_eq!(w.scratch_dynamic_links.capacity(), 0);
        let b = w.insert_static(Vec3::new(10., 0., 0.), 0.5, 0.).unwrap();
        w.step_strict().unwrap();
        assert!(w.scratch_dynamic_links.capacity() >= 2);
        let ptr = w.scratch_dynamic_links.as_ptr();
        w.step_substeps_strict(2).unwrap();
        assert_eq!(w.scratch_dynamic_links.as_ptr(), ptr);
        assert!(w.scratch_dynamic_links.is_empty());
        w.apply_force(a, Vec3::new(f32::MAX, 0., 0.)).unwrap();
        w.set_velocity(a, Vec3::new(f32::MAX, 0., 0.)).unwrap();
        assert_eq!(w.step_strict(), Err(PhysicsError::NumericalOverflow));
        assert_eq!(w.scratch_dynamic_links.as_ptr(), ptr);
        assert!(w.scratch_dynamic_links.is_empty());
        w.clear_force(a).unwrap();
        w.set_velocity(a, Vec3::zero()).unwrap();
        w.remove_body(b).unwrap();
        assert!(!w.step_strict().unwrap().saturated);
        assert!(w.scratch_dynamic_links.is_empty());
    }
}
