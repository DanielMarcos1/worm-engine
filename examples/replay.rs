//! Recover a committed checkpoint and verify same-build replay.
use worm_engine::{SnapshotLimits, Vector3d as V, World};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut world = World::new(1.0 / 60.0, V::new(0., -9.81, 0.))?;
    world.insert_plane(V::zero(), V::new(0., 1., 0.), 0.8)?;
    let ball = world.insert_dynamic(V::new(0., 3., 0.), 0.5, 2., 0.8)?;
    world.apply_force(ball, V::new(4., 0., 0.))?;
    let mut checkpoint = Vec::new();
    world.try_snapshot_into(&mut checkpoint)?;
    let mut replay = World::from_snapshot_bytes_with_limits(
        &checkpoint,
        SnapshotLimits {
            max_bodies: 16,
            max_planes: 4,
        },
    )?;
    let mut a = Vec::new();
    let mut b = Vec::new();
    let mut impacts = 0;
    let mut events = Vec::new();
    let mut replay_events = Vec::new();
    for _ in 0..240 {
        let first = world.step_strict_with_events_into(&mut events)?;
        assert_eq!(
            first,
            replay.step_strict_with_events_into(&mut replay_events)?
        );
        assert_eq!(events, replay_events);
        impacts += first.impacts;
        world.try_snapshot_into(&mut a)?;
        replay.try_snapshot_into(&mut b)?;
        assert_eq!(a, b);
    }
    let d = world.diagnostics();
    println!("Replay: 240 identical ticks, {impacts} impacts, {}-byte checkpoint, kinetic energy {:.6} J", checkpoint.len(), d.kinetic_energy);
    assert!(impacts > 0);
    Ok(())
}
