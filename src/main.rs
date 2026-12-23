use worm_engine::{Vector3d, World};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut world = World::new(1.0 / 60.0, Vector3d::zero())?;
    let moving = world.insert_dynamic(Vector3d::new(-5.0, 0.0, 0.0), 0.5, 1.0, 1.0)?;
    world.insert_static(Vector3d::zero(), 0.5, 1.0)?;
    world.set_velocity(moving, Vector3d::new(600.0, 0.0, 0.0))?;
    let stats = world.step()?;
    let state = world.body(moving).unwrap();
    println!(
        "Sphere CCD: impacts={}, x={:.3} m, vx={:.3} m/s",
        stats.impacts, state.center.x, state.velocity.x
    );
    Ok(())
}
