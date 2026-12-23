# Release handoff: 0.27.2

This is an experimental CPU physics preview, not a production-ready general
rigid-body engine. The overnight development branch and its tags have been
preserved in a Git bundle. They have not been pushed to the public GitHub
repository because GitHub write access was unavailable.

## Verify and try locally

Unzip the delivery, then either build the source under `worm-engine/` or
clone the bundled Git history:

```sh
git bundle list-heads worm-engine.bundle
git clone -b codex/worm-plane-ccd worm-engine.bundle worm-engine-history
cd worm-engine-history
git status --short
git describe --tags --exact-match
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked --release --all-targets
cargo test --locked --doc
cargo run --locked
cargo run --locked --example falling_ball
cargo run --locked --example replay
cargo run --locked --release --example sparse
cargo run --locked --release --example static_dense
cargo check --locked --features gpu-prototype
cargo clippy --locked --all-targets --features gpu-prototype -- -D warnings
cargo test --locked --features gpu-prototype --lib workgroup_count_rounds_up_without_integer_overflow
```

The cumulative release gate on Linux x86_64 uses current stable Rust
(1.100.1 for this checkpoint). There are 152 normal CPU tests plus one
doctest, and one additional feature-gated CPU arithmetic test. These are
154 distinct automated test cases, not line coverage or a proof of physical
correctness. CI is configured for Linux and Windows CPU and Linux GPU
compile/lint; hosted CI, Windows runtime, and actual GPU execution remain
unverified.

## Integration contract

Use one fixed simulation tick and submit input forces once per tick.
Select strict stepping for applications that must commit the entire tick
or nothing; handle `ImpactBudgetExhausted` separately from numerical or
input errors. Adaptive strict stepping retries only saturation, with bounded
power-of-two subdivisions; its reported events/work are for the committed
attempt, not the CPU cost of discarded attempts. Refined trajectories can
differ because acceleration is sampled at smaller time intervals.
For repeated logs and snapshots, use caller-owned buffers. Never treat
snapshot bytes as an authenticated record; limit file size and collider
counts before loading. Replay guarantees are scoped to the same build.

## Evidence worth showcasing

- Native CCD demonstration: 600 m/s sphere, 1/60 s, one detected impact
  and final x=-7 m rather than an unimpeded endpoint at +5 m.
- Exact same-build replay: 240 ticks, four impacts, 229-byte checkpoint.
- Independent broad-phase oracles: 200 all-dynamic and 200 mixed scenes.
- Pathological 10,000 overlapping static spheres with one distant dynamic
  sphere: eliminating static-static pair inspection reduced median time
  from 352.712 to 0.429 ms/tick in five interleaved runs for v0.26.2.
  This is not a claim of general speedup. See the full results and sparse
  tradeoffs in [overnight.md](overnight.md).
- Adaptive strict stepping: 128 independent 1D analytic reflected paths
  plus 32 force/gravity scenes; rejected attempts preserve snapshots.

## Before publishing

1. Review the branch diff, repository licensing and dependency obligations.
2. Restore authorized GitHub write access, verify current remote history,
   and push a review branch without force-pushing or replacing remote main.
3. Run hosted CI on the exact commit; review and resolve platform failures.
4. Publish a clearly labelled experimental release only after reviewing
   the changes, version, license, README and CI evidence. Do not claim
   general rigid-body support or GPU acceleration.
5. Retain the bundle, benchmark method and release notes as a reproducibility
   record. The public marketing website can describe the preview, while
   distinguishing unpushed checkpoints from public repository contents.

## Engineering roadmap (ordered by dependency)

| Stage | Deliverable | Acceptance evidence |
| --- | --- | --- |
| A | Stable contact manifolds, warm-started iterative constraints, island separation | Analytical impulses and multi-contact invariants, long resting stacks, timing/penetration distributions, regression against current CCD |
| B | Orientation, angular velocity, inertia and dynamic rotations | Torque-free and applied-torque analytic cases, conservation, off-center collision and friction cases |
| C | Convex shapes and contact generation (begin with boxes; evaluate GJK/EPA or feature-based methods) | Separating-axis and analytic fixtures, randomized oracle, degenerate inputs, swept conservative advancement and no-tunnelling cases |
| D | Joints, sleeping, stable broad phase and constraint scheduling | Joint error drift, wake propagation, scene-scale profiling and stable identity; no performance claim without reproducible workload comparisons |
| E | Native/Windows and portability hardening | Hosted target matrix, explicit MSRV, fuzz/adversarial corpus, documented numerical tolerances and replay scope |
| F | GPU research path (only after CPU contracts stabilize) | Device-limit and error-handling tests, shader execution on hardware, CPU/GPU parity with tolerances, transfer overhead and break-even benchmarks |

Prefer rigorous incremental implementation over adding broad promises. The
existing translation-only solver intentionally does not pretend to implement
these stages. See [physics.md](physics.md) for the design and research references
and [regression.md](regression.md) for coverage and remaining gaps.
