//! Reports real work for three sparse 3D scenes; not a competitor benchmark.
use std::time::Instant;
use worm_engine::{Vector3d as V, World};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const N: usize = 10_000;
    const TICKS: usize = 120;
    for (axis, direction) in [
        ("X", V::new(1., 0., 0.)),
        ("Y", V::new(0., 1., 0.)),
        ("Z", V::new(0., 0., 1.)),
    ] {
        let mut w = World::new(1. / 60., V::zero())?;
        for i in 0..N {
            w.insert_dynamic(direction.scale(i as f32 * 3.), 0.5, 1., 0.)?;
        }
        let start = Instant::now();
        let mut candidates = 0;
        let mut overlaps = 0;
        for _ in 0..TICKS {
            let stats = w.step()?;
            candidates += stats.candidate_tests;
            overlaps += stats.sweep_overlaps;
        }
        println!(
            "{axis}: {N} spheres × {TICKS} ticks: {overlaps} primary-axis overlaps, {candidates} narrow-phase tests, {:.3} ms/tick on this host",
            start.elapsed().as_secs_f64() * 1000. / TICKS as f64
        );
    }
    Ok(())
}
