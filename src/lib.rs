#![doc = include_str!("../README.md")]
pub mod geometry;
pub mod physics;
pub use geometry::vector::Vector3d;
pub use physics::groups::CollisionGroups;
pub use physics::plane::Plane;
pub use physics::query::{CastHit, ColliderId, OverlapHit, QueryFilter, QueryOptions};
pub use physics::world::{
    AdaptiveStepStats, BodyId, ImpactEvent, ImpactPair, PhysicsError, PlaneId, SnapshotError,
    SnapshotLimits, Sphere, StepStats, World, WorldDiagnostics,
};
