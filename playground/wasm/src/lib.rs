//! Small, bounded browser adapter. All simulation and contact calculations
//! are performed by the unchanged Worm Engine World implementation.
use std::cell::RefCell;
use worm_engine::{PhysicsError, StepStats, Vector3d as V, World};

const DT: f32 = 1.0 / 60.0;
const LIMIT: usize = 96;
const B: [f32; 3] = [10.0, 12.0, 3.0];

struct Lab {
    world: World,
    tick: u32,
    total_impacts: u32,
    stats: StepStats,
    restitution: f32,
    last_impact: f64,
    frame: Vec<f32>,
}

impl Lab {
    fn new(scene: u32) -> Result<Self, PhysicsError> {
        if scene > 2 {
            return Err(PhysicsError::InvalidQuery);
        }
        let bounce = if scene == 1 { 1.0 } else { 0.8 };
        let mut world = World::new(DT, V::new(0., if scene == 1 { 0. } else { -9.81 }, 0.))?;
        world.set_impact_budget(2048)?;
        world.set_fair_zero_time_order(true);
        world.set_contact_tolerance(0.0001)?;
        for (point, normal) in [
            (V::new(-B[0], 0., 0.), V::new(1., 0., 0.)),
            (V::new(B[0], 0., 0.), V::new(-1., 0., 0.)),
            (V::zero(), V::new(0., 1., 0.)),
            (V::new(0., B[1], 0.), V::new(0., -1., 0.)),
            (V::new(0., 0., -B[2]), V::new(0., 0., 1.)),
            (V::new(0., 0., B[2]), V::new(0., 0., -1.)),
        ] {
            world.insert_plane(point, normal, bounce)?;
        }
        match scene {
            0 => {
                for (i, (x, y, z)) in [
                    (-5., 9., 0.),
                    (-2., 6., 1.),
                    (1., 10., -1.),
                    (4., 7., 0.),
                    (7., 4., 1.),
                ]
                .into_iter()
                .enumerate()
                {
                    let id =
                        world.insert_dynamic(V::new(x, y, z), 0.5 + 0.05 * i as f32, 1., bounce)?;
                    world.set_velocity(id, V::new(2.0 - i as f32, 0., 0.5))?;
                }
            }
            1 => {
                let projectile = world.insert_dynamic(V::new(-5., 6., 0.), 0.5, 1., 1.)?;
                world.set_velocity(projectile, V::new(600., 0., 0.))?;
                world.insert_static(V::new(0., 6., 0.), 0.5, 1.)?;
            }
            _ => {
                for x in [-4., 0., 4.] {
                    world.insert_static(V::new(x, 3., 0.), 0.8, bounce)?;
                }
            }
        }
        Ok(Self {
            world,
            tick: 0,
            total_impacts: 0,
            stats: StepStats::default(),
            restitution: bounce,
            last_impact: -1.,
            frame: Vec::with_capacity(LIMIT * 8),
        })
    }
    fn spawn(&mut self, center: V, r: f32, velocity: V) -> bool {
        let V { x, y, z } = center;
        let V {
            x: vx,
            y: vy,
            z: vz,
        } = velocity;
        if self.world.bodies().len() >= LIMIT
            || ![x, y, z, r, vx, vy, vz].iter().all(|v| v.is_finite())
            || !(0.2..=1.0).contains(&r)
            || x.abs() + r > B[0]
            || y < r
            || y + r > B[1]
            || z.abs() + r > B[2]
            || vx.abs() > 600.
            || vy.abs() > 600.
            || vz.abs() > 600.
        {
            return false;
        }
        // Prevent spawning interpenetrating colliders. Actual collision
        // detection during simulation is still the engine's swept CCD.
        if self
            .world
            .bodies()
            .any(|(_, s)| s.center.subtract(&center).length_squared() < (s.radius + r).powi(2))
        {
            return false;
        }
        match self.world.insert_dynamic(center, r, 1., self.restitution) {
            Ok(id) => {
                if self.world.set_velocity(id, velocity).is_err() {
                    self.world.remove_body(id);
                    return false;
                }
                true
            }
            Err(_) => false,
        }
    }
    fn step(&mut self) -> bool {
        // Strict stepping rolls back on failure: no partially advanced frame.
        match self.world.step_strict_with_events() {
            Ok((stats, events)) => {
                self.tick = self.tick.saturating_add(1);
                self.total_impacts = self.total_impacts.saturating_add(stats.impacts as u32);
                if let Some(event) = events.last() {
                    self.last_impact =
                        (f64::from(self.tick) - 1.) * f64::from(DT) + event.time_seconds;
                }
                self.stats = stats;
                true
            }
            Err(_) => false,
        }
    }
    fn set_restitution(&mut self, value: f32) -> bool {
        if !(0.0..=1.0).contains(&value) {
            return false;
        }
        let ids: Vec<_> = self.world.bodies().map(|(id, _)| id).collect();
        let planes: Vec<_> = self.world.planes().map(|(id, _)| id).collect();
        for id in ids {
            if self.world.set_body_restitution(id, value).is_err() {
                return false;
            }
        }
        for id in planes {
            if self.world.set_plane_restitution(id, value).is_err() {
                return false;
            }
        }
        self.restitution = value;
        true
    }
    fn frame(&mut self) -> *const f32 {
        self.frame.clear();
        for (_, s) in self.world.bodies() {
            self.frame.extend_from_slice(&[
                s.center.x,
                s.center.y,
                s.center.z,
                s.radius,
                s.velocity.x,
                s.velocity.y,
                s.velocity.z,
                if s.is_static() { 1. } else { 0. },
            ]);
        }
        self.frame.as_ptr()
    }
}

thread_local! {static LAB: RefCell<Option<Lab>> = const { RefCell::new(None) };}

fn with<T>(default: T, f: impl FnOnce(&mut Lab) -> T) -> T {
    LAB.with(|lab| lab.borrow_mut().as_mut().map_or(default, f))
}

#[no_mangle]
pub extern "C" fn lab_reset(scene: u32) -> u32 {
    LAB.with(|lab| match Lab::new(scene) {
        Ok(new) => {
            *lab.borrow_mut() = Some(new);
            1
        }
        Err(_) => 0,
    })
}
#[no_mangle]
pub extern "C" fn lab_step() -> u32 {
    with(0, |lab| lab.step() as u32)
}
#[no_mangle]
pub extern "C" fn lab_spawn(x: f32, y: f32, z: f32, r: f32, vx: f32, vy: f32, vz: f32) -> u32 {
    with(0, |lab| {
        lab.spawn(V::new(x, y, z), r, V::new(vx, vy, vz)) as u32
    })
}
#[no_mangle]
pub extern "C" fn lab_gravity(value: f32) -> u32 {
    with(0, |lab| {
        ((-30.0..=30.0).contains(&value) && lab.world.set_gravity(V::new(0., -value, 0.)).is_ok())
            as u32
    })
}
#[no_mangle]
pub extern "C" fn lab_restitution(value: f32) -> u32 {
    with(0, |lab| lab.set_restitution(value) as u32)
}
#[no_mangle]
pub extern "C" fn lab_count() -> u32 {
    with(0, |lab| lab.world.bodies().len() as u32)
}
#[no_mangle]
pub extern "C" fn lab_frame() -> *const f32 {
    with(std::ptr::null(), Lab::frame)
}
#[no_mangle]
pub extern "C" fn lab_tick() -> u32 {
    with(0, |lab| lab.tick)
}
#[no_mangle]
pub extern "C" fn lab_impacts() -> u32 {
    with(0, |lab| lab.total_impacts)
}
#[no_mangle]
pub extern "C" fn lab_candidates() -> u32 {
    with(0, |lab| lab.stats.candidate_tests as u32)
}
#[no_mangle]
pub extern "C" fn lab_energy() -> f64 {
    with(0., |lab| lab.world.diagnostics().kinetic_energy)
}
#[no_mangle]
pub extern "C" fn lab_last_impact() -> f64 {
    with(-1., |lab| lab.last_impact)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn high_speed_collision_uses_engine() {
        let mut l = Lab::new(1).unwrap();
        assert!(l.step());
        let s = l.world.bodies().next().unwrap().1;
        assert!((s.center.x + 7.).abs() < 0.001);
        assert!((s.velocity.x + 600.).abs() < 0.001);
        assert_eq!(l.total_impacts, 1);
        assert!((l.last_impact - 4. / 600.).abs() < 1e-7);
    }
    #[test]
    fn spawn_bounds_and_overlap_are_enforced() {
        let mut l = Lab::new(2).unwrap();
        assert!(!l.spawn(V::new(0., 3., 0.), 0.5, V::zero()));
        assert!(!l.spawn(V::new(9.8, 1., 0.), 0.5, V::zero()));
        assert!(!l.spawn(V::new(f32::NAN, 1., 0.), 0.5, V::zero()));
        assert!(l.spawn(V::new(0., 3., 2.), 0.5, V::zero()));
        assert_eq!(l.world.bodies().len(), 4);
    }
    #[test]
    fn restitution_updated_for_all_colliders() {
        let mut l = Lab::new(0).unwrap();
        assert!(!l.set_restitution(f32::NAN));
        assert!(l.set_restitution(0.25));
        assert!(l.world.bodies().all(|(_, s)| s.restitution() == 0.25));
        assert!(l.spawn(V::new(0., 1., 0.), 0.5, V::zero()));
        assert_eq!(l.world.bodies().last().unwrap().1.restitution(), 0.25);
    }
    #[test]
    fn scene_reset_and_frame_layout() {
        assert_eq!(lab_reset(1), 1);
        assert_eq!(lab_count(), 2);
        assert_eq!(lab_tick(), 0);
        assert!(!lab_frame().is_null());
        assert_eq!(lab_step(), 1);
        assert_eq!(lab_tick(), 1);
        assert_eq!(lab_reset(99), 0);
        assert_eq!(lab_tick(), 1);
        assert_eq!(lab_reset(0), 1);
        assert_eq!(lab_count(), 5);
        assert_eq!(lab_tick(), 0);
        assert_eq!(lab_impacts(), 0);
    }
}
