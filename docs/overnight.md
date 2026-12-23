# Engineering checkpoint — 2026-12-22

All changes in this log are local; the remote main branch was not modified.

## Base: 652c36e (continuous static planes)

- Sphere–sphere and sphere–plane time of impact with normal restitution.
- Static infinite half-spaces, including floors, walls, and ramps.
- Simultaneous endpoint contacts, fixed-step gravity and numerical rollback.
- 17 integration tests and one doctest passed on Linux; optional GPU feature compiled.

## 0.2.0 — Cycle 1: adaptive broad phase

- Select X, Y, or Z by occupied span relative to total interval widths.
- Canonical candidate IDs, inclusive endpoint overlap, and unchanged impact tie-break.
- Introduce primary-axis overlap counter, independent of narrow-phase count.
- 200 reproducible randomized/deterministic AABB scenes compared to brute force, including
  exact touching and zero-width intervals. 18 integration tests, one unit test
  and one doctest passed on Linux Rust 1.100.1; unit/integration also passed in release.
- For each axis separately, 10,000 stationary spheres × 120 ticks produced zero
  primary-axis overlaps and zero narrow-phase tests. Under the old fixed-X sweep,
  Y/Z layouts would inspect 49,995,000 primary-axis overlaps per tick. This is
  a pair-count comparison, not a claimed wall-clock speedup.
- Dense contacts still require a better solver. Next: conservative swept bounds
  against f64 TOI, numerical/property regression corpus, then safe API additions.

The first formally versioned overnight release is 0.2.0, which includes the
headless sphere preview, static planes and adaptive sweep. Subsequent validated
cycles increment the package version and receive a local Git tag. No public
release has been published.

## 0.2.1 — Regression baseline and release gate

- Add 14 public API/legacy and native CLI regression cases, including 256 analytic TOI inputs.
- Map current functionality to named tests; identify unverified legacy and GPU separately.
- Require formatting, debug/release suite, doctests and both examples in the CPU CI matrix.
- 33 CPU tests in debug and release plus one doctest passed on Linux Rust 1.100.1; both examples and GPU compile passed. No hosted CI or GPU runtime claim.

## 0.2.2 — Numerical sweep and event-time fix

- Two pre-fix reproductions failed: cancellation rounded the free-drift endpoint from 11.920929 m to 8 m and entirely missed an in-range sphere collision.
- Widen swept AABBs, internal TOI and remaining time to f64, round bounds outward and use fused multiply-add before f32 state conversion. Add plane-event remainder regression. Public state and query API stay f32.
- Very large coordinates can still lose small contact geometry during f32 position storage; no blanket robustness guarantee.
- 36 CPU tests debug/release + one doctest passed; both examples and GPU compile passed on Linux. Sparse example still has zero candidate pairs; wider numerical operations have a runtime cost and should be profiled rather than presented as a speedup.

## 0.2.3 — Idle-state integration fast path

- Avoid fused multiply-add for exact-zero velocity components; skip zero-velocity positional drift without skipping broad phase, overlap correction, gravity, or incoming impulses.
- New regression runs 1,000 stationary ticks and then transfers velocity through an elastic collision.
- Local exploratory A/B: Linux x86_64 cloud, Rust 1.100.1 release defaults, five interleaved runs of 10,000 stationary spheres × 120 ticks per axis, baseline 7ee79f4 and this source. Median X 0.500→0.413, Y 0.481→0.386, Z 0.491→0.390 ms/tick. Baseline ranges X 0.479–0.554, Y 0.476–0.520, Z 0.471–0.555; candidate ranges X 0.400–0.491, Y 0.377–0.663, Z 0.379–0.430. CPU model unavailable; no guarantee for other machines or dense scenes. All primary-axis overlaps and narrow-phase pair counts remained zero.
- 37 CPU tests debug/release + one doctest passed; both examples and GPU compile passed.

## 0.3.0 — Application-facing impulse and gravity controls

- Linear instantaneous impulse API, mass-weighted, additive and atomic on errors. F64 intermediate prevents avoidable overflow when final f32 velocity is representable. No torque/angular motion.
- Set gravity between ticks; read fixed timestep, gravity, inverse mass, static status and restitution.
- Four new regression tests for analytic mass/velocity, invalid and static errors, numerical cancellation, gravity timing.
- 41 CPU tests debug/release + one doctest passed; both examples and GPU compile passed.

## 0.3.1 — Wide contact resolution and plane-local coordinates

- Red tests reproduced three defects: translated oblique plane reported 64 false impacts; finite elastic velocity swap and representable overlap correction failed due to f32 intermediate overflow.
- Plane distance now subtracts anchor before projection. Sphere contact uses f64 differences, radius sums, normal and mass-weighted correction/impulses. Final state still validates finite f32.
- No guarantee of arbitrarily small positional increments at extreme world coordinates.
- 44 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.4.0 — Stable collider lifecycle

- Remove spheres or planes, return last state, reject stale IDs, retain exact-size ordered iteration and deterministic impact tie order. Dense vectors compact in O(n), queries are O(log n); no handle reuse or implicit world-global identity.
- Four new tests cover stale handles, deleted planes, tie order and ID counter exhaustion; all prior contracts pass.
- 48 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.5.0 — Opt-in resolution events

- Same solver path for plain and logged step; chronological f64 elapsed time and stable sphere/plane pair IDs. Includes zero-time correction, no persistent start/end semantics.
- Five tests check exact timeline, equality to ordinary step, event cap, empty/overlap cases, and atomic rollback even after an earlier successful event.
- 53 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.6.0 — Opt-in translational Coulomb friction

- Material coefficient per sphere/plane, default zero; finite nonnegative validation, minimum pair mixing. Normal-limited sliding impulse stops but never intentionally reverses tangent; no angular inertia, torque or persistent contact force.
- Five new analytic regressions: plane cap and mixing, gravity-supported stopping, sphere momentum and energy, default/invalid/stale handling, oblique contact.
- 58 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.7.0 — Configurable low-speed restitution suppression

- World threshold in m/s, opt-in (default zero). Closing normal speed at or below threshold gets effective restitution zero on spheres and planes. Strong impacts unchanged.
- Four tests: boundary and high-speed response, relative versus tangent speed, resting restitution-one sphere over 1,000 ticks, invalid/default values. This is not sleeping or a persistent-contact solver.
- 62 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.7.1 — Reusable transactional buffers

- Reuse cleared body and sweep buffers across ticks. Swap on success, retain committed state on error, reset scratch length after both. High-water memory retained; current state is still copied.
- Pointer regression proves reuse across successful and failed ticks; lifecycle/clone regression proves removed objects are not restored and cloned state is independent.
- Exploratory sparse A/B on Linux x86_64 Rust 1.100.1 release, baseline f3efcf0, five interleaved runs: 10k spheres × 120 ticks X/Y/Z median ms/tick 0.408→0.396, 0.401→0.381, 0.392→0.384. Baseline ranges .405–.477/.387–.416/.388–.402; changed .395–.399/.379–.384/.380–.385. Small scene-specific result; no universal speedup or allocator-profile claim.
- 64 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.8.0 — Read-only raycast

- Finite ray against live spheres and half-space planes (both dynamic/static at current position), stable nearest-hit selection, f64 distance/position and outward normal. Includes initial overlap and exact boundary contact. O(n), velocities intentionally ignored.
- Six tests include normalization, closest hit, removal, direction/range errors, grazing and wide-coordinate local plane distance.
- 70 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.9.0 — Filtered swept-sphere queries

- Read-only sphere cast inflates sphere and half-space targets by query radius; exact zero radius is a ray. Stable nearest hit, f64 swept center position, outward normal. Optional static/dynamic flags and excluded collider (self).
- Five regressions: analytic cast distance, grazing cast not hit by a center ray, plane clearance and overlap, filtered/removed targets, invalid radius and non-mutation.
- 75 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.10.0 — Filtered overlap/depth queries

- Enumerate sphere/half-space intersections including touching, f64 penetration, outward normal, stable ID order; deterministic +X fallback for coincident sphere centers. Point query is radius zero; use same filter semantics as casts. Read-only geometry, not persistent solver manifolds.
- Five tests include depth/normal/ordering, zero radius, filter and deleted IDs, wide radii, and 100 cross-checks against zero-length sphere casts.
- 80 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.11.0 — Bounded resting-contact drift tolerance (opt-in)

- Baseline two-sphere stack reproducibly saturates at 64 zero-time resolutions, with residual velocity ~-3.8e-11 m/s and no time advance. Default remains unchanged.
- Positive tolerance allows deferral only for already touching inelastic contacts, closing speed <= 0.01 m/s, projected penetration within tolerance capped at 0.1% of radius including storage-rounding margin. Other collisions still resolve/recheck.
- Five tests document baseline limit, 1,000 full two-sphere stack ticks with bounded penetration, high-speed/elastic protection, radius/invalid-value limits and conservative rounding. Not a general multi-contact solver.
- 85 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.12.0 — Configurable impact budget and stack corpus

- Keep default cap 64, allow explicit 1–4,096. At cap the solver reports saturation and committed partial time, never silently drifts unchecked.
- At 0.0001 m tolerance and budget 1,024, eight-sphere vertical stack advances 100 full ticks with measured penetration <=0.00011 m. New stack diagnostic also measures 3/4/8/16 bodies at budget 4,096; 16 still saturated on 50/100 ticks. This is an explicit workload limit, not general contact solving.
- Three tests cover bounds, log truncation, and stack progress.
- 88 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.13.0 — Fair zero-time contact tie-break (opt-in)

- At exact zero-time ties cycle sorted pair order after the previously resolved event; positive-time chronology and default ascending priority unchanged. Recompute sweeps after each impulse. Not a block solver; simultaneous outcomes may differ.
- Same 100-tick diagnostic with 0.0001 m tolerance and 4,096 cap: 16-body column goes from 50 saturated ticks to zero; peak resolutions 4,096→2,466. 8-body peak 730→420. Measured penetration remains <=0.00011 m. Three regressions cover ordering, 16-body progress and logged repeatability.
- 91 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.13.1 — Wide gravity kick

- A finite velocity and finite gravity can produce a kick wider than f32, then cancel to a representable final velocity. The new regression failed on 0.13.0; accumulate the kick in f64 and check the actual stored result before CCD. True overflow rolls the entire tick back.
- 93 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.14.0 — One-tick linear forces

- Additive newton accumulator, mass-weighted combined gravity/force kick, f64 XYZ storage, clear API. Consumed on successful tick including saturation (full initial kick); retained on error. No angular forces or persistent constraint integration.
- Five tests cover mass and gravity, invalid/static/stale handling, rollback, wide force cancellation, and saturation semantics.
- 98 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.14.1 — Skip idle force and zero-time drift work

- Avoid a fused wide calculation for each zero force component, preserve wide gravity. Skip the no-motion drift loop on zero-time impacts. All contact candidates are still recomputed after resolutions.
- Two new tests cover a zero-time impact with an unrelated forced body and bitwise equivalence of zero-force versus gravity-only ticks. Existing stack outputs (saturation, peak impacts, max penetration) matched exactly.
- Five interleaved A/B release runs, Linux x86_64 Rust 1.100.1, baseline b8cb06a: 10k spheres × 120 ticks X/Y/Z median ms/tick .489/.469/.467 → .468/.439/.434. Ranges .479–.497/.465–.491/.457–.488 vs .458–.603/.433–.467/.423–.480. Stack program median 1182→1174 ms, overlapping ranges, no meaningful speedup established there. Scene-specific measurements only.
- 100 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.15.0 — Physical state diagnostics

- Allocation-free O(n) dynamic mass, linear momentum, kinetic energy and center of mass, in f64, plus live collider counts. Static colliders and pending kicks excluded from totals. No angular energy or conservation promise in externally forced scenes.
- Three regressions cover analytic totals and lifecycle, isolated elastic/inelastic pair conservation/loss, and finite wide-coordinate/velocity products.
- 103 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.16.0 — Strict full-tick transactions

- Opt-in logged/unlogged strict stepping rejects saturation with ImpactBudgetExhausted, neither commits partial state nor consumes pending force; numerical errors remain distinct. Reuse existing scratch and solver. Legacy partial-tick behavior unchanged.
- Three tests check rollback after earlier event and retry equality, legacy partial commits, exact cap success and overflow distinction.
- 106 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.17.0 — Timestep and body gravity control

- Validated timestep setter changes subsequent fixed ticks without mutation of body state; per-dynamic-sphere finite gravity multiplier (default 1, zero off, negative reverse), independent of force and impulses. Wide precision preserves safe zero scaling even with huge finite world gravity.
- Four tests cover scaled gravity with force, invalid/stale/static inputs, exact endpoint event time after timestep change, and extreme cancellation/overflow.
- 110 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.18.0 — Physical collision group masks

- Symmetric u32 membership/acceptance masks on spheres and planes; all allowed by default. Rejected pairs do not reach narrow-phase contact resolution; geometric queries intentionally remain independent. No sensor event or automatic group query behavior.
- Three tests cover mutual acceptance, high-speed filtered crossings, re-enabling planes and stale IDs, and mask symmetry.
- 113 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.19.0 — Versioned lossless CPU snapshots

- Explicit v1 little-endian bit representation, including all solver options, pending forces, collision groups, exact plane normals, live IDs and monotonic allocation counters. Restore constructs a separate timeline, never mutates a live World. Scratch excluded. Checked lengths, finite values, physical limits and strict ID ordering, no authentication/checksum.
- Four regressions verify exact snapshot equality and 200 strict replay ticks with impacts, all truncated prefixes/unknown versions/trailing bytes/count overflow, invalid values and duplicate IDs, empty snapshot and deleted-ID high-water.
- 117 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.20.0 — Composable query collision masks

- QueryOptions combines static/dynamic/excluded-ID filters with optional mutual collision masks for overlap, ray and sphere casts. Existing queries ignore physical masks, preserving their geometry-only contract.
- Three regressions check mutual body/plane selection, exclusion composition, zero-length overlap/cast equivalence, nonmutation and invalid input handling.
- 120 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.21.0 — Bounded snapshot loading and adversarial corpus

- Caller-defined live body/plane decode limits checked before collider allocation; reject counts impossible given allocation counters. The byte format is unchanged. Applications must still limit incoming file size and simulation complexity themselves.
- Three tests add exact-boundary limits, 2,504 single-bit mutations of the 313-byte mixed snapshot, and 2,048 seeded random/multi-byte cases: either reject or re-encode exactly. These are deterministic regression corpora, not exhaustive security proofs.
- 123 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.22.0 — Stable-ID geometry edits

- Instantaneously move a static/dynamic sphere or replace a plane point/normal between ticks. Preserve IDs, material, groups and sphere velocity/pending forces. Queries see changes immediately; enabled destination overlaps resolve on the next tick. This is not a swept teleport or kinematic collider integration.
- Four tests verify physical metadata and immediate queries, zero-time static sphere and moved plane recovery, atomic invalid/stale edits.
- 127 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.23.0 — Reusable lossless snapshot output and replay demo

- Caller-owned output buffer, checked exact encoded size, fallible reservation before clearing. Previously allocated capacity is reused across ticks and shrinking scenes. Same canonical bytes and format v1.
- Two regressions prove pointer/capacity reuse and byte equality across 50 ticks and removal, growth from empty and decode equality. Replay example checks 240 strict same-build ticks, including impact logs and exact state, with diagnostics; added to configured CI.
- 129 CPU tests debug/release + one doctest passed; examples (including replay) and GPU compile passed.
- Observed native debug and release demo: 240 identical ticks, 4 impacts, 229-byte checkpoint, kinetic energy 4.577995 J.

## 0.24.0 — Stable-ID physical properties

- Validated edits of dynamic mass, sphere radius, sphere and plane restitution. Retain identity and velocity, pending force uses new mass, radius edit is instantaneous. No static/dynamic conversion or momentum conservation during explicit mass changes.
- Four tests cover mass/force, radius/queries and overlap recovery, changed impulse response for both collider types, atomic invalid/stale inputs.
- 133 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.25.0 — Strict multi-substep ticks

- Power-of-two subdivision 1–64 with exact representability check. Smaller gravity/force kicks, one original force consumed only after whole-tick success, impact cap per substep, checked accumulated work. Uses existing transactional buffers; no intermediate world commits. Optional event times offset to whole-tick time.
- Four tests compare manual repeated smaller ticks, two chronological corridor impacts with cap one per substep, rollback following a successful substep and later overflow, invalid/tiny timestep and count-one equality.
- 137 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.26.0 — Bounded adaptive strict stepping

- Attempt a full strict tick; on impact-budget exhaustion alone retry powers-of-two substeps up to caller cap 64. Every rejected attempt rolls back. Return selected subdivision, attempts, committed-only work and optional committed-only chronological events. Other errors return immediately. Refined trajectories differ, convergence is not guaranteed.
- Three regressions prove corridor retry equivalence and discarded failed events, one-attempt fast path, bounded failure and non-saturation error rollback.
- 140 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.26.1 — Avoid false overflow from hypothetical swept endpoints

- Reproduced two defects on v0.26.0: broad phase rejected an unimpeded endpoint wider than f32 even when a preceding elastic plane/sphere impact keeps the actual path finite. Keep hypothetical bounds in f64, validate positions at each actual drift instead of rejecting the extrapolation. True overflow still rolls back the tick.
- Three regressions: wide plane and sphere reflection (both red before fix), actual free-drift overflow and rollback.
- 143 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.26.2 — Static-aware broad-phase sweep

- Link the next dynamic entry in the sorted sweep. A dynamic left entry inspects all later candidates; a static left entry follows only dynamic links. Every relevant pair is still visited once; static-static interval work is eliminated. Statistic sweep_overlaps now excludes these uninspected pairs. Extra link per scratch entry and linear setup trades memory/work for static-heavy pruning.
- Three regressions: 200 mixed brute-force oracle scenes, 10,000 overlapping statics plus distant dynamic body, both traversal directions against static obstacles.
- Linux Rust 1.100.1 release, baseline 484ca96, five interleaved A/B runs: deliberately pathological 10,000 overlapping statics + distant dynamic, 20 ticks, inspected overlaps 999,900,000→0; median 352.712→0.429 ms/tick (ranges 351.486–355.421 vs 0.412–0.555). All-dynamic sparse XYZ 10,000 ×120 ticks medians .472/.451/.452→.492/.471/.478 ms/tick (approx 4–6% regression, noisy Z outlier .636); this is a tradeoff, not universal speedup.
- 146 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.26.3 — Compact all-dynamic sweep path

- Separate reusable mixed-scene link array, allocated only when a static collider is present. Restore compact (ID, bounds) entries for the all-dynamic path (8 fewer bytes/entry on the measured 64-bit host); do not build links there. Retain mixed-scene high-water memory and clear scratch after both success and failure. Preserves v0.26.2 pruning.
- One regression checks lazy allocation, reuse across strict substeps, error and deletion. Both brute-force oracles preserved.
- Five interleaved A/B release runs versus d048675: dense median .416→.425 ms/tick; sparse XYZ .511/.472/.478→.495/.475/.473. Overlapping samples, no reliable speed improvement claimed; all-dynamic scratch representation is smaller. Static-dense inspected overlap count remains zero.
- 147 CPU tests debug/release + one doctest passed; examples and GPU compile passed.

## 0.27.0 — Reusable resolution event logs

- Four caller-owned log APIs retain allocation and replace prior contents, for ordinary, strict, strict-substep and adaptive steps. Empty on any error; ordinary successful partial ticks retain committed events. Allocating APIs delegate to the same implementations.
- Three regressions compare all entry points against allocating equivalents, verify pointer/capacity reuse, saturation and argument rejection rollback, and clear a log after numerical failure following an earlier impact.
- 150 CPU tests debug/release + one doctest; examples and GPU compile gate.

## 0.27.1 — Strict lint gate and safe dispatch arithmetic

- Resolve Clippy warnings rather than suppressing them: use by-value private SIMD conversion, equivalent early-return SAT, group contact policy arguments, and compute ceiling division without overflowing the integer addition in the optional GPU prototype.
- Add hardware-independent workgroup-count boundary test (0, 1, 64, 65 and u32::MAX). No actual dispatch, limits validation or GPU hardware behavior is certified. Replay demo uses reusable event logs.
- Configure strict Clippy for CPU and GPU-feature CI, plus the pure GPU arithmetic regression. 150 CPU tests debug/release + one doctest, one additional feature-gated CPU arithmetic test; examples, GPU compile and both lint gates.

## 0.27.2 — Adaptive analytic scene corpus and release handoff

- Add 128 independent unfolded-path elastic corridor cases, spanning both directions, 64 speeds, varied budgets, exact hit count/pairs/times, end velocity/position and energy; verify rejected smaller subdivisions roll back and same-build snapshot replay is exact.
- Add 32 gravity/force scenes comparing adaptive committed attempt against its selected direct subdivision and force consumption, without claiming equivalence to failed/coarser trajectories.
- Add release handoff with bundle instructions, strict step/force semantics, measured evidence, publication checklist, and acceptance-driven roadmap for future manifolds, rotation, convex shapes, constraints and GPU research. No published GitHub release is claimed.
- 152 normal CPU tests debug/release + one doctest + one feature-gated CPU arithmetic test (154 distinct cases); examples, strict CPU/GPU-feature Clippy and GPU compile gate.
