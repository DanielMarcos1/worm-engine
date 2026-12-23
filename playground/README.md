# Worm Engine live playground (v0.28.0)

A zero-extra-dependency WebAssembly adapter for the same Sphere/Plane World
shipped in v0.27.2. JS only renders positions, handles UI and schedules 60 Hz
fixed ticks; physics, strict rollback, collision response, and metrics are Rust.

## Build and run
```sh
rustup target add wasm32-unknown-unknown
cargo test --locked --manifest-path playground/wasm/Cargo.toml
bash playground/build.sh
python3 -m http.server 8000 --directory playground/web
```
Open `http://localhost:8000/live.html`. No server-side physics or network
calls are needed after the static assets load. The interface caps the arena at
96 bodies and rejects out-of-bounds/overlapping spawns. Each step is strict
and pauses visibly if the solver rejects the tick. The 600 m/s test preset
can be inspected with single-step; expected x≈−7 m and vx≈−600 m/s at tick 1.

The 3D model is visualized by XY and XZ projections. The depth slider gives
new spheres different Z positions; collisions use XYZ. This is a translational
CPU prototype, not full rotational rigid bodies, arbitrary convex shapes,
a general stack solver, or a GPU runtime.

## Regression checks
```sh
cargo test --locked --all-targets
cargo test --locked --manifest-path playground/wasm/Cargo.toml
bash playground/build.sh
node playground/test-wasm.cjs
```
