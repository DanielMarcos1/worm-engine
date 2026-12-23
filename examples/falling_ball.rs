use worm_engine::{Vector3d as V, World};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut world = World::new(1.0 / 60.0, V::new(0., -9.81, 0.))?;
    world.insert_plane(V::zero(), V::new(0., 1., 0.), 0.0)?;
    let ball = world.insert_dynamic(V::new(0., 2., 0.), 0.5, 1., 1.)?;
    let mut first_contact = true;
    for tick in 1..=120 {
        let stats = world.step()?;
        if (first_contact && stats.impacts > 0) || tick == 120 {
            first_contact = false;
            let state = world.body(ball).expect("ball exists");
            println!(
                "tick {tick:3}: y={:.3} m, vy={:.3} m/s",
                state.center.y, state.velocity.y
            );
        }
    }
    Ok(())
}
