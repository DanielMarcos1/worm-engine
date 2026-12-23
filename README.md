# Worm Engine

Current development preview: **0.28.0**.

[Live WebAssembly playground](https://worm-engine.daniel04pessoal.chatgpt.site/live.html) · [Build and test locally](playground/README.md). The new browser adapter runs the same Rust CPU solver, with interactive scenes, controls and fixed-tick stepping.

Worm is an experimental 3D physics engine in Rust. The current
preview focuses on **headless, translation-only sphere simulation**:
fixed timesteps, spheres and static infinite planes, adaptive-axis swept candidate filtering,
and continuous collision with impulse response. The CPU path does
not require a graphics adapter.

## Start here

Install current stable Rust, clone this repository, then run:

```sh
cargo run --locked
cargo test --locked --all-targets
cargo test --locked --doc
```

The demo sends a sphere at 600 m/s toward a static sphere over one 1/60 s
tick. The displacement is enough to cross it completely without CCD; the
swept solve detects impact and the sphere rebounds.

```text
Sphere CCD: impacts=1, x=-7.000 m, vx=-600.000 m/s
```

## Embed the simulator

```rust
use worm_engine::{Vector3d, World};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let zero = Vector3d::zero();
    let mut world = World::new(1.0 / 60.0, zero)?;
    let ball = world.insert_dynamic(Vector3d::new(-5.0, 0.0, 0.0), 0.5, 1.0, 1.0)?;
    world.insert_static(zero, 0.5, 1.0)?;
    world.set_velocity(ball, Vector3d::new(600.0, 0.0, 0.0))?;
    let result = world.step()?;
    assert_eq!(result.impacts, 1);
    assert!(!result.saturated);
    assert!(world.body(ball).unwrap().velocity.x < 0.0);
    Ok(())
}
```

Use `world.insert_plane(Vector3d::zero(), Vector3d::new(0., 1., 0.), 0.)?`
for a flat floor at Y = 0. The normal points toward the free side; the plane
is infinite, static, and one-sided. Try a ball falling onto it with
`cargo run --locked --example falling_ball`.

Use `world.apply_impulse(ball, impulse)?` to change a dynamic sphere's
velocity immediately by impulse × inverse mass. The impulse is measured in
kg·m/s; gravity can be changed between ticks using `world.set_gravity(...)?`.
Both reject invalid input without changing state. Read `world.timestep()`,
`world.gravity()` and the sphere's mass/restitution metadata without mutating it.

Use `world.apply_force(ball, force)?` to accumulate newtons for the next
successful tick, or `world.clear_force(ball)?` to cancel them. The
accumulator is read via `body.pending_force()` (f64 XYZ), consumed by the
initial full-tick kick even if the tick subsequently saturates, and retained
on numerical failure. This is a one-tick linear force, not constant force
integration between impacts.

Read `world.diagnostics()` to inspect dynamic mass, linear momentum,
kinetic energy, center of mass, and collider counts without changing state.
The f64 aggregates use stored inverse masses; static bodies and pending
forces do not contribute to the physical totals.

When the application cannot accept a partially advanced tick, call
`world.step_strict()` or `world.step_strict_with_events()`. A saturated
tick returns `PhysicsError::ImpactBudgetExhausted`, restores all committed
state including pending force, and returns no partial events. Retry with a
higher budget if appropriate; original `step()` behavior is unchanged.

For event-heavy loops, reuse a caller-owned `Vec<ImpactEvent>` with
`step_with_events_into`, `step_strict_with_events_into`,
`step_substeps_strict_with_events_into` or
`step_adaptive_strict_with_events_into`. Each call replaces the previous
log and retains the allocation; any error clears the log. A successful
non-strict saturated step still exposes its committed partial events.

Change the next fixed tick with `world.set_timestep(seconds)?` (positive
finite duration). `world.set_gravity_scale(ball, scale)?` controls gravity
per dynamic sphere: default 1, zero disables it, negative reverses it.
Neither setter advances simulation; applied forces and impulses are not
scaled by the gravity multiplier.

Use `CollisionGroups::new(membership, filter)` (u32 masks) with
`set_body_collision_groups` or `set_plane_collision_groups` to selectively
disable physical contacts. Both colliders must accept each other's membership;
all pairs are enabled by default. `CollisionGroups::NONE` disables physical
contact, not geometry visibility: scene queries remain independent.

Use `world.snapshot_bytes()` and `World::from_snapshot_bytes(&bytes)?`
to persist and restore exact committed CPU state, including pending forces,
groups and monotonic ID counters. Loading creates a separate world timeline;
do not mix handles allocated later on another timeline. Format v1 is
little-endian with checked lengths and state; it is not authenticated,
and same-build replay does not imply cross-platform determinism.

To apply collision groups to geometric queries explicitly, use
`QueryOptions { targets: QueryFilter::default(), groups: Some(groups) }`
with `raycast_with_options`, `sphere_cast_with_options`, or
`overlap_sphere_with_options`. Omit groups to inspect every matching
geometry, even physically non-colliding objects. Existing filtered APIs
keep their original behavior.

For snapshots from files or messages, set application-specific live collider
budgets using `World::from_snapshot_bytes_with_limits(&bytes, SnapshotLimits
{ max_bodies: 10_000, max_planes: 64 })`. Limits are checked before allocation;
also enforce a file-size bound before reading and an appropriate impact budget.

Edit scene geometry between ticks using `set_body_position` (static or
dynamic sphere) and `set_plane_geometry` (point and normal). Stable IDs,
materials, force and velocity are retained. These operations are instantaneous
teleports, not continuous collision sweeps; enabled overlaps at the destination
are handled by later steps.

For repeated checkpoints, `world.try_snapshot_into(&mut buffer)?` reuses a
caller-owned byte buffer without changing the snapshot format. Run
`cargo run --locked --example replay` for a strict same-build replay demo
with diagnostics.

Validated `set_body_mass`, `set_body_radius`, `set_body_restitution`, and
`set_plane_restitution` edit material/geometry without changing identity.
Mass changes preserve velocity, not momentum; force uses the new mass on the
next tick. Static bodies remain static. Radius edits are instantaneous.

Use `step_substeps_strict(count)` (or the logged variant) to split one full
configured tick into a power-of-two number of smaller kicks, 1–64. The
impact budget is per substep; pending force applies at every smaller kick
and is consumed only on full success. Events are timed from the full tick
start. Any substep failure rolls back all earlier substeps. Different
substep counts may produce different trajectories, especially with gravity.

`step_adaptive_strict(max_substeps)` (or its logged variant) starts at one
strict tick and doubles subdivision only after impact-budget exhaustion.
It returns the selected subdivision, attempt count and committed work.
Rejected attempts are rolled back, their events discarded; numerical
errors are not retried. The caller bounds attempts with a power-of-two cap
up to 64. This is not an automatic dense-contact convergence guarantee.

The sweep omits static-static pairs before interval inspection. Run
`cargo run --locked --release --example static_dense` for a deliberately
overlapping static-heavy scene; it is a workload diagnostic, not a
representative game benchmark. `sweep_overlaps` counts inspected
primary-axis overlaps excluding static-static pairs.

Units are metres, kilograms, seconds. Restitution is in `[0, 1]`; pairs
use the lower value. Drive the world from a fixed tick in your application,
not directly from render-frame deltas. IDs are local to the world. Remove
colliders with `world.remove_body(id)` or `world.remove_plane(id)`;
removed IDs never alias a new collider. Iterate current objects using
`world.bodies()` and `world.planes()`. Use `world.step_with_events()?` for
chronological resolved-pair IDs and elapsed times within the tick; this is
an event-solver log, not persistent contact start/end notifications.

Set finite nonnegative coefficients with `world.set_body_friction(id, mu)?`
and `world.set_plane_friction(id, mu)?`. Both colliders default to zero
(frictionless). A resolved closing contact uses the smaller coefficient and
limits tangential impulse by the normal impulse and the impulse needed to
stop sliding. This is a translation-only model, not rotational or rolling friction.

For stable low-speed contacts, optionally configure
`world.set_restitution_threshold(speed_m_s)?`. Closing normal speeds at or
below the threshold are inelastic; faster impacts keep material restitution.
The default threshold is zero. This is not a persistent-contact stack solver.

Use `world.raycast(origin, direction, distance_m)?` for read-only current
collider queries. Results identify the nearest sphere or plane, distance,
f64 hit position and outward normal. Direction need not be unit length.
Use `world.sphere_cast(origin, radius, direction, distance_m)?` for
a finite swept-sphere query; its position is the **swept center**, not the
surface contact point. Filtered variants accept a `QueryFilter` selecting
static/dynamic targets and an optional excluded ID (e.g., self).
Use `world.overlap_sphere(center, radius)?` to enumerate touching and
penetrating colliders with penetration depth and outward normals. Its
filtered variant accepts the same `QueryFilter`.
Queries ignore velocities and currently scan the live colliders linearly.

Optionally set `world.set_contact_tolerance(metres)?` to allow bounded
tiny drift in already touching inelastic slow contacts (default zero).
The allowed penetration is radius-capped, with a predicted-drift and
rounding check. A two-sphere vertical stack passes 1,000 ticks at 0.0001 m
tolerance; with a 1,024-impact budget an eight-sphere vertical stack
passes 100 ticks. Configure `world.set_impact_budget(limit)?` (1–4,096;
default 64). A larger budget trades runtime for convergence and does not
guarantee general stack stability. Opt in to
`world.set_fair_zero_time_order(true)` to cycle through zero-time ties;
with 4,096 events and the same tolerance a 16-sphere vertical column
advances 100 ticks in the regression suite. Simultaneous outcomes can
differ from the default ascending order. Run `cargo run --release --example stack
--locked` for a reproducible diagnostic.

## Scope and limits

- No angular motion, rolling friction, joints, sleeping, mesh collision, or
  general convex contact solver. Existing polygon utilities are experimental
  and are not used as colliders by the sphere world.
- Dense contacts are solved in a stable pair order, not as a single block.
  If the event budget is exhausted, `step` reports saturation and the
  simulated drift time; it does not drift unchecked through objects. Treat
  saturation as a quality signal: reduce the timestep or simplify the scene.
- Repeatability is tested on the same build. No cross-platform bitwise
  determinism, universal precision bounds, or performance guarantee.
- The standalone GPU experiment is opt-in:
  `cargo check --locked --features gpu-prototype`. It is not a GPU solver.

See [the design and evaluation notes](docs/physics.md) for the event loop,
test matrix, benchmarking method, and next milestones. [API docs](https://doc.rust-lang.org/cargo/commands/cargo-doc.html)
can be generated locally with `cargo doc --open --no-deps`.

See [the regression coverage matrix](docs/regression.md) for the release gate and limits.

See [the release handoff and roadmap](docs/release.md) for verification and publication steps.
