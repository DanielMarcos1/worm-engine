//! Deliberately overlapping static objects: static-static contact is disabled.
use std::time::Instant;
use worm_engine::{Vector3d as V, World};
fn main() {
    let mut w = World::new(1. / 60., V::zero()).unwrap();
    for _ in 0..10000 {
        w.insert_static(V::zero(), 0.5, 0.).unwrap();
    }
    w.insert_dynamic(V::new(100., 0., 0.), 0.5, 1., 0.).unwrap();
    let t = Instant::now();
    let mut pairs = 0;
    for _ in 0..20 {
        let stats = w.step_strict().unwrap();
        assert_eq!(stats.impacts, 0);
        assert_eq!(stats.candidate_tests, 0);
        pairs += stats.sweep_overlaps;
    }
    println!(
        "static-dense: {} primary-axis overlaps / 20 ticks, {:.3} ms/tick",
        pairs,
        t.elapsed().as_secs_f64() * 1000. / 20.
    );
}
