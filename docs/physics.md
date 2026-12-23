# Physics design and evaluation

## Tick

1. Apply the gravity kick to dynamic velocities. Motion during the ensuing
   drift is linear; TOI is not an exact acceleration-aware sweep.
2. Build swept AABBs over the remaining drift using outward-rounded f64
   endpoints and radii. Choose the primary axis by
   occupied span divided by total interval width (ties prefer X, then Y).
   Sort by minimum endpoint on that axis, break on separation, then reject
   non-overlap on the other two axes. Pair IDs and impact ties are unchanged.
3. Solve the relative-motion quadratic for each sphere pair. For planes,
   solve the linear equation `dot(n, p + v*t) - offset = radius`, where
   `n` points into free space. An already penetrating sphere can be corrected
   at time zero. Both queries and internal event times use f64; public body state and
   the standalone sphere TOI query remain f32. Drift uses f64 fused
   multiply-add before rounding back to f32 to avoid large cancellation.
4. Advance the system to the earliest impact, regardless of collider type.
   At equal fractions, sphere pairs precede plane contacts, then stable IDs
   break ties. Correct significant penetration and apply a normal impulse.
   Sphere pairs split the velocity change by inverse mass; a plane never
   moves. Rebuild queries after impacts, including simultaneous contacts at
   the end of the tick. Optional translational friction is applied at
   closing impacts; both materials must have nonzero coefficients.
5. Consume the remainder only if no earlier collision remains. After
   the configured impact budget (default 64, range 1–4,096), a pending
   impact causes a saturated result. The full gravity
   kick was already applied; partial drift time is diagnostic, not a
   suggested delta for a second gravity kick. Numerical failure rolls back
   the entire tick, including velocities.

This reduces unnecessary pair work in sparse scenes separated along any axis;
dense cases still have quadratic candidate work per sweep, and sweeps recur
after impacts. Engine state uses contiguous body storage; the preview does not
claim to be a multithreaded ECS or production broad phase. Infinite planes
are checked against every dynamic sphere per sweep; `candidate_tests`
counts sphere-pair narrow-phase checks only; `sweep_overlaps` counts primary
axis-overlapping pairs before filtering other axes (including static pairs),
summed across the tick. Axis selection is a heuristic, not a proof of the
optimal axis; dense scenes still require a different broad phase.

## Evaluation protocol

- Run `cargo test --locked --all-targets` and `cargo test --locked --doc`.
  Key checks cover tunnelling along Z, mass-weighted bounce, gravity,
  coincident centers, invalid input rollback, sparse filtering and saturation,
  plus angled plane impacts, 1,000 ticks of floor contact, and two contacts
  at the same tick endpoint.
- Run `cargo run --locked`; the demo should report one impact, position
  -7 m, and velocity -600 m/s.
- Run `cargo run --locked --example falling_ball`; the radius-0.5 m sphere
  should stop with its center at Y = 0.500 m.
- Run `cargo run --locked --release --example sparse`. The benchmark uses three scenes of 10,000
  stationary dynamic spheres laid out separately on X, Y and Z for 120 ticks
  each. All should report zero primary-axis overlaps and zero narrow-phase
  tests out of 49,995,000 possible pairs per tick. The previous fixed-X
  sweep inspected all 49,995,000 axis-overlapping pairs per tick in Y/Z
  layouts before secondary-axis rejection.
  Timing includes copying working state, bounds construction, sorting,
  and integration. For any reported wall-time result, record commit, hardware,
  OS, compiler and settings; repeat at least five runs and report the median
  and range. This scene does not model performance of dense contact or compare
  Worm to another engine.
- `cargo check --locked --features gpu-prototype` verifies compilation only.
  The shader and its adapter behavior are not validated by that command.

## Follow-up work

1. Expand the corpus to randomized brute-force sweep comparisons, grazing and
   dense/adversarial contact scenes, and platform-specific replay checks.
2. Add a measured dense broad phase and persistent contact manifold before
   pursuing wide SIMD or parallel scheduling.
3. Add robust convex queries and a contact solver with angular inertia, warm
   starting, friction, and stack benchmarks before extending public claims.

References for the next milestones: [Ericson, *Real-Time Collision Detection*](https://realtimecollisiondetection.net/),
[Baraff, *An Introduction to Physically Based Modeling: Rigid Body Simulation*](https://www.cs.cmu.edu/~baraff/sigcourse/),
and [Catto, *Solver2D*](https://box2d.org/posts/2024/02/solver2d/).
Catto's solver comparisons are design references, not features implemented by
Worm. [Box2D collision documentation](https://box2d.org/documentation/md_collision.html)
distinguishes broad-phase pruning from exact shape queries.

Contact geometry uses f64 differences, radius sums and impulse intermediates. Plane distance subtracts its anchor before projection to preserve local clearance under large shared translations. Final positions and velocities still round to f32.

Collider IDs are monotonically assigned separately for spheres and planes. Live storage remains dense and sorted by ID, lookups use binary search, and removals preserve order (O(n)). No stale handle can alias a new collider inside the same world. A cloned or separate world has its own ID namespace.

`step_with_events()` is the same simulation path as `step()`, with an opt-in chronological log. Each successful resolution produces one pair event (including correction at time zero), using live stable IDs. A saturated tick returns events only up to the committed partial advance; a numerical error returns neither events nor altered state. Plain `step()` does not allocate the log.

For a closing contact, let relative normal velocity be v_n < 0, normal change q = -(1+e) v_n and tangent t = v_rel - v_n n. Relative velocity changes by q n - min(1, mu q / |t|) t (zero tangent gives no friction). Sphere pairs split this by inverse mass; the plane is immovable. This is an instantaneous Coulomb-limited translation approximation, not a persistent manifold or angular friction model.

A configurable low-speed restitution threshold (m/s, default zero) makes an impact inelastic when its closing normal speed is at or below that threshold. Tangential speed does not affect this comparison. Friction is limited by the actual normal impulse after suppression. This stabilizes individual resting contacts without claiming dense-stack convergence.

The solver retains two empty scratch vectors between ticks: a transactional working copy and the broad-phase sweep array. Successful steps swap committed state with the working copy; failures keep the old committed state and return both cleared scratch vectors. This retains high-water capacity to reduce repeated allocations and does not eliminate copying current body state. Cloning a world copies live state; scratch vectors are empty between ticks.

Raycast is a finite segment query against the instantaneous scene, with normalized direction and metric distance; velocities/CCD during future ticks are ignored. Initial overlap or touching is a zero-distance hit, including from the solid side of a plane. Sphere roots use an f64 perpendicular discriminant and cancellation-resistant root. Exact distance ties use body IDs before plane IDs, then ascending order. O(number of live colliders); do not call this an accelerated query BVH.

Sphere casts reduce to point casts against inflated targets: target sphere radius + query radius, plane offset by query radius. Radius zero is exactly a raycast. Filtered variants choose static/dynamic targets and an optional excluded collider ID; planes are static. This is a frozen-scene query separate from moving-body CCD, and the reported f64 position is the swept center.

Overlap queries enumerate all colliders whose signed distance to the query sphere is nonpositive. Output contains penetration (including zero for touching) and an outward normal; coincident sphere centers use +X. Output ordering is body IDs then plane IDs ascending. Zero radius queries a point. These results are geometric snapshots, not solver contact manifolds.

## Opt-in resting tolerance

The strict event solver may repeat zero-time impulses until saturation. When contact tolerance is positive, an already-touching/overlapping inelastic contact can defer resolution only if closing speed is at most 0.01 m/s and current penetration plus projected closing drift for the remaining interval plus conservative f32 storage-rounding margin fits the smaller of tolerance and 0.1% of the smaller radius. Sphere distance is bounded below by the current supporting plane throughout linear drift; plane distance is exact before rounding. Checks rerun after every other impact. Existing geometric slop for separating contacts remains. Newly predicted positive-time impacts still resolve, even at high speed. This trades a small amount of allowed penetration for convergence, not general contact-island solving.

A configured impact budget is a work bound, not a solver iteration guarantee. The stack diagnostic at tolerance 0.0001 m and budget 4,096 measures a single vertical column for 100 ticks. On the local 0.12.0 source, n=3/4/8 completed all ticks, with peak resolutions 38/98/730 and max measured penetration 0.0000939/0.0000922/0.0000988 m. At n=16, 50 of 100 ticks saturated at 4,096 events; the solver explicitly reports partial advancement. This is not dense stack stability.

## Fair zero-time tie ordering (opt-in)

Chronological TOI remains the primary key. At exactly zero-time ties, after a resolved pair the next candidate greater than that pair is chosen, wrapping to the lowest pair as necessary. This mitigates starvation without freezing stale candidate sets: all bounds/TOIs are recomputed after every event. Default ascending order is unchanged and positive-time ties use the default order. Changing zero-time tie order can change simultaneous real collision outcomes; this is not a coupled contact solver.

The same 100-tick stack diagnostic, tolerance 0.0001 m and budget 4,096: fair=false peak events n=3/4/8/16 38/98/730/4096 (n=16 saturated on 50 ticks); fair=true peaks 33/72/420/2466 and zero saturation in each scene. Maximum measured adjacent penetration remained below 0.0001 m in all fair cases. This limited vertical-column result does not establish general dense pile stability.
