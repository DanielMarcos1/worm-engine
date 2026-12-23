//! Public API regression cases for supported CPU preview and legacy helpers.
use worm_engine::{
    geometry::polygon::Polygon,
    physics::{
        aabb_collision::AABB,
        ccd::calculate_toi_sphere_sphere as toi,
        components::RigidBodyComponents,
        constants::GRAVITY,
        math::DeterministicMath,
        rigid_body::{apply_force, apply_gravity, update},
        sat_collision::are_polygons_colliding,
    },
    PhysicsError, Vector3d as V, World,
};

fn near(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 1e-4, "{actual} != {expected}");
}

fn vec_near(actual: V, expected: V) {
    near(actual.x, expected.x);
    near(actual.y, expected.y);
    near(actual.z, expected.z);
}

#[test]
fn vector_operations_have_known_analytic_results() {
    let x = V::new(1., 0., 0.);
    let y = V::new(0., 1., 0.);
    let z = V::new(0., 0., 1.);
    let a = V::new(3., 4., 0.);
    vec_near(x.add(&y), V::new(1., 1., 0.));
    vec_near(a.subtract(&x), V::new(2., 4., 0.));
    vec_near(a.scale(2.), V::new(6., 8., 0.));
    near(a.magnitude(), 5.);
    near(a.length_squared(), 25.);
    vec_near(a.normalize(), V::new(0.6, 0.8, 0.));
    vec_near(V::zero().normalize(), V::zero());
    near(a.dot(&y), 4.);
    vec_near(x.cross(&y), z);
    vec_near(y.cross(&x), z.scale(-1.));
    vec_near(a.project_onto(&y.scale(2.)), y.scale(4.));
    near(x.angle_between(&y), std::f32::consts::FRAC_PI_2);
    near(a.distance_to(&V::zero()), 5.);
    vec_near(a.reflect(&y), V::new(3., -4., 0.));
    vec_near(x.lerp(&z, 0.25), V::new(0.75, 0., 0.25));
}

#[test]
fn scalar_math_matches_elementary_identities() {
    near(25_f32.d_sqrt(), 5.);
    near(0_f32.d_acos(), std::f32::consts::FRAC_PI_2);
    near((-3_f32).d_abs(), 3.);
    near(2_f32.d_min(-1.), -1.);
    near(2_f32.d_max(-1.), 2.);
}

#[test]
fn aabb_tests_include_touch_and_all_three_axes() {
    let box_a = AABB::from_center_and_size(V::new(1., 2., 3.), V::new(2., 4., 6.));
    vec_near(box_a.min, V::zero());
    vec_near(box_a.max, V::new(2., 4., 6.));
    let touching = AABB::new(V::new(2., 0., 0.), V::new(3., 4., 6.));
    assert!(box_a.collides_with(&touching));
    assert!(touching.collides_with(&box_a));
    for point in [V::new(3., 1., 1.), V::new(1., 5., 1.), V::new(1., 1., 7.)] {
        let other = AABB::new(point, point);
        assert!(!box_a.collides_with(&other));
        assert!(box_a.intersects_circle(&point, 1.));
        assert!(!box_a.intersects_circle(&point, 0.99));
    }
    assert!(box_a.intersects_circle(&V::new(1., 1., 1.), 0.));
}

#[test]
#[should_panic(expected = "Size components must be non-negative")]
fn aabb_negative_size_is_rejected() {
    AABB::from_center_and_size(V::zero(), V::new(1., -1., 1.));
}

fn square(offset: V) -> Polygon {
    Polygon::new(
        [
            V::zero(),
            V::new(1., 0., 0.),
            V::new(1., 1., 0.),
            V::new(0., 1., 0.),
        ]
        .into_iter()
        .map(|v| v.add(&offset))
        .collect(),
    )
}

#[test]
fn polygon_wraparound_edge_and_basic_legacy_sat() {
    let a = square(V::zero());
    let edges = a.edges();
    assert_eq!(edges.len(), 4);
    vec_near(edges[3], V::new(0., -1., 0.));
    vec_near(edges.iter().fold(V::zero(), |a, b| a.add(b)), V::zero());
    assert!(Polygon::new(vec![]).edges().is_empty());
    assert!(are_polygons_colliding(&a, &square(V::new(0.5, 0.5, 0.))).is_some());
    for offset in [V::new(2., 0., 0.), V::new(0., 2., 0.), V::new(0., 0., 2.)] {
        assert!(are_polygons_colliding(&a, &square(offset)).is_none());
    }
}

#[test]
#[should_panic(expected = "Both polygons must have at least 3 vertices")]
fn legacy_sat_rejects_too_few_vertices() {
    are_polygons_colliding(&Polygon::new(vec![]), &square(V::zero()));
}

#[test]
fn legacy_components_integrate_force_and_clear_it() {
    let mut bodies = RigidBodyComponents::new();
    assert!(bodies.is_empty());
    bodies.push(square(V::zero()), 2.);
    bodies.push(square(V::new(5., 0., 0.)), 3.);
    assert_eq!(bodies.len(), 2);
    for v in [&bodies.velocities, &bodies.accelerations, &bodies.forces] {
        assert_eq!(v.len(), 2);
        vec_near(v[0], V::zero());
    }
    apply_force(&mut bodies, 0, V::new(4., 0., 0.));
    apply_force(&mut bodies, 0, V::new(2., 0., 0.));
    apply_gravity(&mut bodies, 0);
    update(&mut bodies, 0, 0.25);
    let acceleration = V::new(3., 0., 0.).add(&GRAVITY);
    vec_near(bodies.accelerations[0], acceleration);
    vec_near(bodies.velocities[0], acceleration.scale(0.25));
    vec_near(bodies.shapes[0].vertices[0], acceleration.scale(0.0625));
    vec_near(bodies.forces[0], V::zero());
    vec_near(bodies.shapes[1].vertices[0], V::new(5., 0., 0.));
    update(&mut bodies, 0, 0.25);
    vec_near(bodies.accelerations[0], V::zero());
    vec_near(bodies.shapes[0].vertices[0], acceleration.scale(0.125));
}

#[test]
#[should_panic(expected = "Mass must be greater than zero")]
fn legacy_body_rejects_zero_mass() {
    RigidBodyComponents::new().push(square(V::zero()), 0.);
}

#[test]
fn sphere_toi_matches_closed_form_and_is_symmetric() {
    for i in 1..=256 {
        let gap = i as f32 / 16.;
        let speed = 2. * gap;
        let a = V::new(-1.5 - gap, 0., 0.);
        let v = V::new(speed, 0., 0.);
        let b = V::zero();
        near(toi(a, v, 1., b, V::zero(), 0.5, 1.).unwrap(), 0.5);
        near(toi(b, V::zero(), 0.5, a, v, 1., 1.).unwrap(), 0.5);
        assert!(toi(a, v, 1., b, V::zero(), 0.5, 0.49).is_none());
        assert!(toi(a, v, 1., b, v, 0.5, 1.).is_none());
        assert!(toi(a, v.scale(-1.), 1., b, V::zero(), 0.5, 1.).is_none());
    }
}

#[test]
fn sphere_toi_endpoints_overlap_and_invalid_arguments() {
    let b = V::zero();
    let v = V::new(1., 0., 0.);
    assert_eq!(toi(V::new(-2., 0., 0.), v, 0.5, b, b, 0.5, 1.), Some(1.));
    assert_eq!(toi(V::new(-1., 0., 0.), b, 0.5, b, b, 0.5, 0.), Some(0.));
    assert_eq!(toi(b, b, 0.5, b, b, 0.5, 0.), Some(0.));
    assert_eq!(toi(V::new(-2., 0., 0.), v, 0.5, b, b, 0.5, 0.), None);
    for bad in [-1., f32::NAN, f32::INFINITY] {
        assert_eq!(toi(b, b, 0.5, b, b, 0.5, bad), None);
    }
    assert_eq!(toi(b, b, 0., b, b, 0.5, 1.), None);
    assert_eq!(toi(b, V::new(f32::NAN, 0., 0.), 0.5, b, b, 0.5, 1.), None);
}

#[test]
fn world_id_queries_and_api_errors() {
    assert_eq!(
        World::new(0., V::zero()).unwrap_err(),
        PhysicsError::InvalidStep
    );
    assert_eq!(
        World::new(0.1, V::new(0., f32::NAN, 0.)).unwrap_err(),
        PhysicsError::InvalidGravity
    );
    let mut w = World::new(0.25, V::zero()).unwrap();
    let mut other = World::new(0.25, V::zero()).unwrap();
    let id = w.insert_dynamic(V::zero(), 0.5, 1., 0.5).unwrap();
    let fixed = w.insert_static(V::new(3., 0., 0.), 0.5, 0.).unwrap();
    let plane = w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.25).unwrap();
    assert_eq!(
        w.bodies().map(|(id, _)| id).collect::<Vec<_>>(),
        vec![id, fixed]
    );
    assert!(other.body(id).is_none());
    assert!(other.plane(plane).is_none());
    near(w.plane(plane).unwrap().restitution(), 0.25);
    assert_eq!(
        other.set_velocity(id, V::zero()),
        Err(PhysicsError::UnknownBody)
    );
    assert_eq!(
        w.set_velocity(fixed, V::new(1., 0., 0.)),
        Err(PhysicsError::StaticBody)
    );
    assert_eq!(
        w.set_velocity(id, V::new(f32::INFINITY, 0., 0.)),
        Err(PhysicsError::NumericalOverflow)
    );
    vec_near(w.body(id).unwrap().velocity, V::zero());
    assert_eq!(
        w.insert_dynamic(V::zero(), 0.5, 1., 1.01),
        Err(PhysicsError::InvalidSphere)
    );
    let tick = other.step().unwrap();
    near(tick.advanced_seconds, 0.25);
    assert_eq!(tick.impacts, 0);
    assert!(!tick.saturated);
}

#[test]
fn inelastic_sphere_pair_uses_lower_restitution() {
    let mut w = World::new(1., V::zero()).unwrap();
    let first = w.insert_dynamic(V::new(-2., 0., 0.), 0.5, 1., 1.).unwrap();
    let second = w.insert_dynamic(V::zero(), 0.5, 3., 0.).unwrap();
    w.set_velocity(first, V::new(4., 0., 0.)).unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 1);
    assert!(!tick.saturated);
    near(w.body(first).unwrap().velocity.x, 1.);
    near(w.body(second).unwrap().velocity.x, 1.);
    near(
        w.body(second).unwrap().center.x - w.body(first).unwrap().center.x,
        1.,
    );
}

#[test]
fn overlapping_static_spheres_never_generate_dynamic_impacts() {
    let mut w = World::new(0.1, V::new(0., -9.81, 0.)).unwrap();
    let a = w.insert_static(V::zero(), 1., 1.).unwrap();
    let b = w.insert_static(V::new(0.5, 0., 0.), 1., 1.).unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 0);
    assert_eq!(tick.candidate_tests, 0);
    // Static-static pairs are no longer inspected on the sweep axis.
    assert_eq!(tick.sweep_overlaps, 0);
    vec_near(w.body(a).unwrap().center, V::zero());
    vec_near(w.body(b).unwrap().center, V::new(0.5, 0., 0.));
}

#[test]
fn cli_executes_the_native_ccd_demo() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_worm-engine"))
        .output()
        .expect("example executable");
    assert!(out.status.success(), "{:?}", out.stderr);
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        "Sphere CCD: impacts=1, x=-7.000 m, vx=-600.000 m/s"
    );
}

#[test]
fn cancellation_at_sweep_end_cannot_hide_a_collision() {
    // f32 multiplication rounds 100000011.9209 to 100000008 before
    // cancellation. The old broad phase stopped at x=8 and missed x=11.
    let dt = 1_f32.next_up();
    let mut w = World::new(dt, V::zero()).unwrap();
    let moving = w
        .insert_dynamic(V::new(-100_000_000., 0., 0.), 0.5, 1., 1.)
        .unwrap();
    w.insert_static(V::new(11., 0., 0.), 0.5, 1.).unwrap();
    w.set_velocity(moving, V::new(100_000_000., 0., 0.))
        .unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 1);
    assert!(!tick.saturated);
    near(
        w.body(moving).unwrap().center.x,
        20. - (100_000_000_f64 * f64::from(dt) - 100_000_000.) as f32,
    );
    near(w.body(moving).unwrap().velocity.x, -100_000_000.);
}

#[test]
fn cancellation_in_free_drift_preserves_small_representable_endpoint() {
    let dt = 1_f32.next_up();
    let mut w = World::new(dt, V::zero()).unwrap();
    let moving = w
        .insert_dynamic(V::new(-100_000_000., 0., 0.), 0.5, 1., 1.)
        .unwrap();
    w.set_velocity(moving, V::new(100_000_000., 0., 0.))
        .unwrap();
    assert_eq!(w.step().unwrap().impacts, 0);
    near(
        w.body(moving).unwrap().center.x,
        (100_000_000_f64 * f64::from(dt) - 100_000_000.) as f32,
    );
}

#[test]
fn plane_event_time_preserves_sub_ulp_remainder() {
    let dt = 1_f32.next_up();
    let mut w = World::new(dt, V::zero()).unwrap();
    let moving = w
        .insert_dynamic(V::new(100_000_000., 0., 0.), 0.5, 1., 1.)
        .unwrap();
    w.insert_plane(V::new(-10.5, 0., 0.), V::new(1., 0., 0.), 1.)
        .unwrap();
    w.set_velocity(moving, V::new(-100_000_000., 0., 0.))
        .unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 1);
    assert!(!tick.saturated);
    near(
        w.body(moving).unwrap().center.x,
        (100_000_000_f64 * f64::from(dt) - 100_000_000. - 20.) as f32,
    );
    near(w.body(moving).unwrap().velocity.x, 100_000_000.);
}

#[test]
fn stationary_drift_keeps_state_but_does_not_skip_contacts() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let resting = w.insert_dynamic(V::new(-4., 5., 6.), 0.5, 1., 1.).unwrap();
    for _ in 0..1000 {
        let tick = w.step().unwrap();
        assert_eq!(tick.impacts, 0);
        vec_near(w.body(resting).unwrap().center, V::new(-4., 5., 6.));
    }
    let other = w.insert_dynamic(V::new(-7., 5., 6.), 0.5, 1., 1.).unwrap();
    w.set_velocity(other, V::new(40., 0., 0.)).unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 1);
    near(w.body(other).unwrap().velocity.x, 0.);
    near(w.body(resting).unwrap().velocity.x, 40.);
    vec_near(w.body(resting).unwrap().center, V::new(-2., 5., 6.));
}

#[test]
fn impulse_is_mass_weighted_additive_and_does_not_teleport() {
    let mut w = World::new(0.5, V::zero()).unwrap();
    let a = w
        .insert_dynamic(V::new(-5., 0., 0.), 0.5, 2., 0.75)
        .unwrap();
    let b = w.insert_dynamic(V::new(5., 0., 0.), 0.5, 4., 0.25).unwrap();
    let impulse = V::new(4., 2., -2.);
    for id in [a, b] {
        w.apply_impulse(id, impulse).unwrap();
    }
    w.apply_impulse(a, impulse).unwrap();
    let a_state = w.body(a).unwrap();
    near(a_state.inverse_mass(), 0.5);
    near(a_state.restitution(), 0.75);
    assert!(!a_state.is_static());
    vec_near(a_state.center, V::new(-5., 0., 0.));
    vec_near(a_state.velocity, V::new(4., 2., -2.));
    vec_near(w.body(b).unwrap().velocity, V::new(1., 0.5, -0.5));
    w.step().unwrap();
    vec_near(w.body(a).unwrap().center, V::new(-3., 1., -1.));
}

#[test]
fn impulse_errors_are_atomic_and_static_bodies_are_immutable() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let mut empty = World::new(0.1, V::zero()).unwrap();
    let id = w.insert_dynamic(V::zero(), 0.5, 0.5, 0.).unwrap();
    let fixed = w.insert_static(V::new(3., 0., 0.), 0.5, 0.).unwrap();
    assert!(w.body(fixed).unwrap().is_static());
    near(w.body(fixed).unwrap().inverse_mass(), 0.);
    assert_eq!(
        empty.apply_impulse(id, V::zero()),
        Err(PhysicsError::UnknownBody)
    );
    assert_eq!(
        w.apply_impulse(fixed, V::new(1., 0., 0.)),
        Err(PhysicsError::StaticBody)
    );
    w.set_velocity(id, V::new(2., 3., 4.)).unwrap();
    for impulse in [V::new(1., f32::MAX, 3.), V::new(1., f32::NAN, 3.)] {
        assert_eq!(
            w.apply_impulse(id, impulse),
            Err(PhysicsError::NumericalOverflow)
        );
        vec_near(w.body(id).unwrap().velocity, V::new(2., 3., 4.));
    }
}

#[test]
fn impulse_uses_wide_intermediate_when_final_velocity_is_finite() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let id = w.insert_dynamic(V::zero(), 0.5, 0.5, 0.).unwrap();
    w.set_velocity(id, V::new(-3e38, 0., 0.)).unwrap();
    w.apply_impulse(id, V::new(3e38, 0., 0.)).unwrap();
    assert_eq!(w.body(id).unwrap().velocity.x, 3e38);
}

#[test]
fn gravity_can_change_between_ticks_without_mutating_velocity_immediately() {
    let mut w = World::new(0.25, V::zero()).unwrap();
    near(w.timestep(), 0.25);
    vec_near(w.gravity(), V::zero());
    let ball = w.insert_dynamic(V::zero(), 0.5, 1., 0.).unwrap();
    let new_gravity = V::new(0., -8., 0.);
    w.set_gravity(new_gravity).unwrap();
    vec_near(w.gravity(), new_gravity);
    assert_eq!(
        w.set_gravity(V::new(0., f32::INFINITY, 0.)),
        Err(PhysicsError::InvalidGravity)
    );
    vec_near(w.gravity(), new_gravity);
    vec_near(w.body(ball).unwrap().velocity, V::zero());
    w.step().unwrap();
    vec_near(w.body(ball).unwrap().velocity, V::new(0., -2., 0.));
    w.set_gravity(V::zero()).unwrap();
    w.step().unwrap();
    vec_near(w.body(ball).unwrap().velocity, V::new(0., -2., 0.));
    vec_near(w.body(ball).unwrap().center, V::new(0., -1., 0.));
}

#[test]
fn translated_oblique_plane_preserves_local_clearance() {
    let mut w = World::new(0.25, V::zero()).unwrap();
    let x = 1e20;
    w.insert_plane(V::new(x, 0., 0.), V::new(1., 1., 0.), 0.)
        .unwrap();
    let ball = w.insert_dynamic(V::new(x, 4., 0.), 0.5, 1., 0.).unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 0);
    assert!(!tick.saturated);
    assert_eq!(w.body(ball).unwrap().center.x, x);
    near(w.body(ball).unwrap().center.y, 4.);
}

#[test]
fn elastic_pair_with_wide_relative_speed_can_swap_finite_velocities() {
    let mut w = World::new(1e-39, V::zero()).unwrap();
    let a = w.insert_dynamic(V::new(-0.5, 0., 0.), 0.5, 1., 1.).unwrap();
    let b = w.insert_dynamic(V::new(0.5, 0., 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(a, V::new(3e38, 0., 0.)).unwrap();
    w.set_velocity(b, V::new(-3e38, 0., 0.)).unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 1);
    assert!(!tick.saturated);
    assert_eq!(w.body(a).unwrap().velocity.x, -3e38);
    assert_eq!(w.body(b).unwrap().velocity.x, 3e38);
}

#[test]
fn overlap_correction_handles_radius_sum_wider_than_f32() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let a = w.insert_dynamic(V::zero(), 2e38, 1., 0.).unwrap();
    let b = w.insert_dynamic(V::zero(), 2e38, 1., 0.).unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 1);
    assert!(!tick.saturated);
    assert_eq!(w.body(a).unwrap().center.x, -2e38);
    assert_eq!(w.body(b).unwrap().center.x, 2e38);
}

#[test]
fn remove_body_rejects_stale_handles_and_preserves_live_ids() {
    let mut w = World::new(0.25, V::zero()).unwrap();
    let first = w.insert_static(V::new(-10., 0., 0.), 0.5, 0.).unwrap();
    let middle = w.insert_dynamic(V::new(-4., 0., 0.), 0.5, 1., 1.).unwrap();
    let last = w.insert_dynamic(V::new(3., 0., 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(middle, V::new(2., 0., 0.)).unwrap();
    near(w.remove_body(middle).unwrap().velocity.x, 2.);
    assert!(w.remove_body(middle).is_none());
    assert!(w.body(middle).is_none());
    assert_eq!(
        w.set_velocity(middle, V::zero()),
        Err(PhysicsError::UnknownBody)
    );
    assert_eq!(
        w.apply_impulse(middle, V::zero()),
        Err(PhysicsError::UnknownBody)
    );
    let new = w.insert_static(V::zero(), 0.5, 1.).unwrap();
    assert!(new > last);
    assert_eq!(
        w.bodies().map(|(id, _)| id).collect::<Vec<_>>(),
        vec![first, last, new]
    );
    w.set_velocity(last, V::new(-12., 0., 0.)).unwrap();
    assert_eq!(w.step().unwrap().impacts, 1);
    near(w.body(last).unwrap().center.x, 2.);
    near(w.body(last).unwrap().velocity.x, 12.);
    near(w.body(first).unwrap().center.x, -10.);
}

#[test]
fn removed_plane_stops_colliding_and_ids_stay_stable() {
    let mut w = World::new(0.5, V::zero()).unwrap();
    let floor = w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    let wall = w
        .insert_plane(V::new(-5., 0., 0.), V::new(1., 0., 0.), 1.)
        .unwrap();
    near(w.remove_plane(floor).unwrap().normal().y, 1.);
    assert!(w.remove_plane(floor).is_none());
    assert!(w.plane(floor).is_none());
    let replacement = w
        .insert_plane(V::new(0., -10., 0.), V::new(0., 1., 0.), 1.)
        .unwrap();
    assert!(replacement > wall);
    assert_eq!(
        w.planes().map(|(id, _)| id).collect::<Vec<_>>(),
        vec![wall, replacement]
    );
    let ball = w.insert_dynamic(V::new(0., 1., 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(ball, V::new(0., -4., 0.)).unwrap();
    assert_eq!(w.step().unwrap().impacts, 0);
    near(w.body(ball).unwrap().center.y, -1.);
}

#[test]
fn deletion_does_not_renumber_simultaneous_collision_order() {
    let mut w = World::new(0.5, V::zero()).unwrap();
    let discarded = w.insert_static(V::new(0., 20., 0.), 0.5, 0.).unwrap();
    let left = w.insert_dynamic(V::new(-2., 0., 0.), 0.5, 1., 1.).unwrap();
    let center = w.insert_dynamic(V::zero(), 0.5, 1., 1.).unwrap();
    let right = w.insert_dynamic(V::new(2., 0., 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(left, V::new(2., 0., 0.)).unwrap();
    w.set_velocity(right, V::new(-2., 0., 0.)).unwrap();
    let mut compact = w.clone();
    compact.remove_body(discarded).unwrap();
    assert_eq!(w.step().unwrap().impacts, compact.step().unwrap().impacts);
    for id in [left, center, right] {
        let a = w.body(id).unwrap();
        let b = compact.body(id).unwrap();
        assert_eq!(a.center.x.to_bits(), b.center.x.to_bits());
        assert_eq!(a.velocity.x.to_bits(), b.velocity.x.to_bits());
    }
}

#[test]
fn resolution_log_has_chronological_stable_ids_and_matches_unlogged_step() {
    use worm_engine::ImpactPair;
    let mut w = World::new(0.6, V::zero()).unwrap();
    let discarded = w.insert_static(V::new(0., 20., 0.), 0.5, 0.).unwrap();
    let ball = w.insert_dynamic(V::new(3., 0., 0.), 0.5, 1., 1.).unwrap();
    let fixed = w.insert_static(V::new(5., 0., 0.), 0.5, 1.).unwrap();
    let plane = w.insert_plane(V::zero(), V::new(1., 0., 0.), 1.).unwrap();
    w.remove_body(discarded).unwrap();
    w.set_velocity(ball, V::new(10., 0., 0.)).unwrap();
    let mut unlogged = w.clone();
    let (stats, log) = w.step_with_events().unwrap();
    assert_eq!(unlogged.step().unwrap(), stats);
    assert_eq!(stats.impacts, log.len());
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].pair, ImpactPair::Spheres(ball, fixed));
    near(log[0].time_seconds as f32, 0.1);
    assert_eq!(log[1].pair, ImpactPair::SpherePlane(ball, plane));
    near(log[1].time_seconds as f32, 0.45);
    let actual = w.body(ball).unwrap();
    let expected = unlogged.body(ball).unwrap();
    vec_near(actual.center, expected.center);
    vec_near(actual.velocity, expected.velocity);
}

#[test]
fn saturation_logs_only_resolved_impacts_in_time_order() {
    use worm_engine::ImpactPair;
    let mut w = World::new(1., V::zero()).unwrap();
    let left = w.insert_plane(V::zero(), V::new(1., 0., 0.), 1.).unwrap();
    let right = w
        .insert_plane(V::new(2., 0., 0.), V::new(-1., 0., 0.), 1.)
        .unwrap();
    let ball = w.insert_dynamic(V::new(1., 0., 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(ball, V::new(1000., 0., 0.)).unwrap();
    let (stats, log) = w.step_with_events().unwrap();
    assert!(stats.saturated);
    assert_eq!(log.len(), World::MAX_IMPACTS);
    assert_eq!(stats.impacts, log.len());
    for (i, event) in log.iter().enumerate() {
        assert_eq!(
            event.pair,
            ImpactPair::SpherePlane(ball, if i % 2 == 0 { right } else { left })
        );
    }
    assert!(log
        .windows(2)
        .all(|pair| pair[0].time_seconds <= pair[1].time_seconds));
    near(
        log.last().unwrap().time_seconds as f32,
        stats.advanced_seconds,
    );
}

#[test]
fn overlap_only_event_occurs_at_time_zero_and_empty_tick_has_no_events() {
    use worm_engine::ImpactPair;
    let mut w = World::new(0.1, V::zero()).unwrap();
    let (stats, log) = w.step_with_events().unwrap();
    assert_eq!(stats.impacts, 0);
    assert!(log.is_empty());
    let a = w.insert_dynamic(V::zero(), 0.5, 1., 0.).unwrap();
    let b = w.insert_dynamic(V::zero(), 0.5, 1., 0.).unwrap();
    let (stats, log) = w.step_with_events().unwrap();
    assert_eq!(stats.impacts, 1);
    assert_eq!(log[0].pair, ImpactPair::Spheres(a, b));
    assert_eq!(log[0].time_seconds, 0.);
}

#[test]
fn failed_logged_tick_rolls_back_state() {
    let mut w = World::new(2., V::zero()).unwrap();
    let body = w.insert_dynamic(V::zero(), 0.5, 1., 1.).unwrap();
    w.set_velocity(body, V::new(f32::MAX, 0., 0.)).unwrap();
    assert_eq!(w.step_with_events(), Err(PhysicsError::NumericalOverflow));
    vec_near(w.body(body).unwrap().center, V::zero());
    assert_eq!(w.body(body).unwrap().velocity.x, f32::MAX);
}

#[test]
fn logged_tick_rolls_back_earlier_resolutions_if_a_later_one_overflows() {
    let mut w = World::new(1e-38, V::zero()).unwrap();
    let first = w.insert_dynamic(V::new(-0.5, 0., 0.), 0.5, 1., 1.).unwrap();
    let fixed = w.insert_static(V::new(0.5, 0., 0.), 0.5, 1.).unwrap();
    w.set_velocity(first, V::new(1., 0., 0.)).unwrap();
    let light = w
        .insert_dynamic(V::new(-0.5, 10., 0.), 0.5, 1., 1.)
        .unwrap();
    let heavy = w
        .insert_dynamic(V::new(0.5, 10., 0.), 0.5, 100., 1.)
        .unwrap();
    w.set_velocity(light, V::new(3e38, 0., 0.)).unwrap();
    w.set_velocity(heavy, V::new(-3e38, 0., 0.)).unwrap();
    assert_eq!(w.step_with_events(), Err(PhysicsError::NumericalOverflow));
    near(w.body(first).unwrap().velocity.x, 1.);
    near(w.body(first).unwrap().center.x, -0.5);
    near(w.body(fixed).unwrap().velocity.x, 0.);
    assert_eq!(w.body(light).unwrap().velocity.x, 3e38);
    assert_eq!(w.body(heavy).unwrap().velocity.x, -3e38);
}

#[test]
fn plane_friction_caps_tangent_change_and_uses_smaller_coefficient() {
    let mut w = World::new(0.25, V::zero()).unwrap();
    let ball = w.insert_dynamic(V::new(0., 0.5, 0.), 0.5, 2., 0.).unwrap();
    let plane = w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    w.set_body_friction(ball, 0.5).unwrap();
    w.set_plane_friction(plane, 0.25).unwrap();
    w.set_velocity(ball, V::new(3., -4., 4.)).unwrap();
    assert_eq!(w.step().unwrap().impacts, 1);
    vec_near(w.body(ball).unwrap().velocity, V::new(2.4, 0., 3.2));
    near(w.body(ball).unwrap().friction(), 0.5);
    near(w.plane(plane).unwrap().friction(), 0.25);
}

#[test]
fn friction_can_stop_sliding_without_reversal_or_extra_impact() {
    let mut w = World::new(0.1, V::new(0., -10., 0.)).unwrap();
    let ball = w.insert_dynamic(V::new(0., 0.5, 0.), 0.5, 2., 0.).unwrap();
    let plane = w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    w.set_body_friction(ball, 1.).unwrap();
    w.set_plane_friction(plane, 2.).unwrap();
    w.set_velocity(ball, V::new(0.5, 0., 0.)).unwrap();
    for _ in 0..20 {
        let tick = w.step().unwrap();
        assert_eq!(tick.impacts, 1);
        assert!(!tick.saturated);
        vec_near(w.body(ball).unwrap().velocity, V::zero());
        vec_near(w.body(ball).unwrap().center, V::new(0., 0.5, 0.));
    }
}

#[test]
fn sphere_friction_conserves_momentum_and_reduces_tangent_energy() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let a = w.insert_dynamic(V::new(-0.5, 0., 0.), 0.5, 1., 1.).unwrap();
    let b = w.insert_dynamic(V::new(0.5, 0., 0.), 0.5, 3., 0.).unwrap();
    w.set_body_friction(a, 1.).unwrap();
    w.set_body_friction(b, 0.5).unwrap();
    w.set_velocity(a, V::new(4., 3., 0.)).unwrap();
    assert_eq!(w.step().unwrap().impacts, 1);
    let av = w.body(a).unwrap().velocity;
    let bv = w.body(b).unwrap().velocity;
    vec_near(av, V::new(1., 1.5, 0.));
    vec_near(bv, V::new(1., 0.5, 0.));
    vec_near(av.add(&bv.scale(3.)), V::new(4., 3., 0.));
    assert!(av.length_squared() + 3. * bv.length_squared() < 25.);
}

#[test]
fn friction_is_opt_in_and_invalid_values_preserve_material() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let ball = w.insert_dynamic(V::new(0., 0.5, 0.), 0.5, 1., 0.).unwrap();
    let plane = w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    assert_eq!(w.body(ball).unwrap().friction(), 0.);
    assert_eq!(w.plane(plane).unwrap().friction(), 0.);
    w.set_body_friction(ball, 1.).unwrap();
    w.set_velocity(ball, V::new(4., -2., 0.)).unwrap();
    assert_eq!(w.step().unwrap().impacts, 1);
    vec_near(w.body(ball).unwrap().velocity, V::new(4., 0., 0.));
    for coefficient in [-1., f32::NAN, f32::INFINITY] {
        assert_eq!(
            w.set_body_friction(ball, coefficient),
            Err(PhysicsError::InvalidFriction)
        );
        assert_eq!(
            w.set_plane_friction(plane, coefficient),
            Err(PhysicsError::InvalidFriction)
        );
    }
    near(w.body(ball).unwrap().friction(), 1.);
    near(w.plane(plane).unwrap().friction(), 0.);
    w.remove_body(ball).unwrap();
    w.remove_plane(plane).unwrap();
    assert_eq!(
        w.set_body_friction(ball, 1.),
        Err(PhysicsError::UnknownBody)
    );
    assert_eq!(
        w.set_plane_friction(plane, 1.),
        Err(PhysicsError::UnknownPlane)
    );
}

#[test]
fn friction_decomposes_oblique_normal_and_tangent() {
    let mut w = World::new(0.5, V::zero()).unwrap();
    let ball = w.insert_dynamic(V::new(1., 1., 0.), 0.5, 1., 0.).unwrap();
    let plane = w.insert_plane(V::zero(), V::new(1., 1., 0.), 0.).unwrap();
    w.set_body_friction(ball, 0.25).unwrap();
    w.set_plane_friction(plane, 0.25).unwrap();
    w.set_velocity(ball, V::new(-4., -4., 3.)).unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 1);
    assert!(!tick.saturated);
    vec_near(
        w.body(ball).unwrap().velocity,
        V::new(0., 0., 3. - 2_f32.sqrt()),
    );
}

#[test]
fn threshold_suppresses_small_bounces_without_disabling_high_speed_restitution() {
    for (normal_speed, expected) in [(0.5, 0.), (1., 0.), (2., 2.)] {
        let mut w = World::new(0.1, V::zero()).unwrap();
        w.set_restitution_threshold(1.).unwrap();
        let ball = w.insert_dynamic(V::new(0., 0.5, 0.), 0.5, 1., 1.).unwrap();
        w.insert_plane(V::zero(), V::new(0., 1., 0.), 1.).unwrap();
        w.set_velocity(ball, V::new(10., -normal_speed, 0.))
            .unwrap();
        assert_eq!(w.step().unwrap().impacts, 1);
        vec_near(w.body(ball).unwrap().velocity, V::new(10., expected, 0.));
    }
}

#[test]
fn threshold_applies_to_sphere_pair_even_with_tangential_motion() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    w.set_restitution_threshold(0.5).unwrap();
    let a = w.insert_dynamic(V::new(-0.5, 0., 0.), 0.5, 1., 1.).unwrap();
    let b = w.insert_dynamic(V::new(0.5, 0., 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(a, V::new(0.5, 10., 0.)).unwrap();
    assert_eq!(w.step().unwrap().impacts, 1);
    vec_near(w.body(a).unwrap().velocity, V::new(0.25, 10., 0.));
    vec_near(w.body(b).unwrap().velocity, V::new(0.25, 0., 0.));
}

#[test]
fn low_speed_threshold_allows_restitution_one_to_rest_under_gravity() {
    let mut default = World::new(1. / 60., V::new(0., -9.81, 0.)).unwrap();
    let ball = default
        .insert_dynamic(V::new(0., 0.5, 0.), 0.5, 1., 1.)
        .unwrap();
    default
        .insert_plane(V::zero(), V::new(0., 1., 0.), 1.)
        .unwrap();
    let mut damped = default.clone();
    assert_eq!(default.restitution_threshold(), 0.);
    damped.set_restitution_threshold(0.2).unwrap();
    default.step().unwrap();
    assert!(default.body(ball).unwrap().velocity.y > 0.);
    for _ in 0..1000 {
        assert!(!damped.step().unwrap().saturated);
        near(damped.body(ball).unwrap().center.y, 0.5);
        near(damped.body(ball).unwrap().velocity.y, 0.);
    }
}

#[test]
fn threshold_rejects_invalid_input_without_changing_value() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    w.set_restitution_threshold(0.3).unwrap();
    for invalid in [f32::NAN, f32::INFINITY, -1.] {
        assert_eq!(
            w.set_restitution_threshold(invalid),
            Err(PhysicsError::InvalidRestitutionThreshold)
        );
        near(w.restitution_threshold(), 0.3);
    }
    w.set_restitution_threshold(0.).unwrap();
    assert_eq!(w.restitution_threshold(), 0.);
}

#[test]
fn scratch_reuse_does_not_restore_removed_bodies_or_share_cloned_state() {
    let mut w = World::new(0.5, V::zero()).unwrap();
    let removed = w.insert_dynamic(V::new(-10., 0., 0.), 0.5, 1., 1.).unwrap();
    let live = w.insert_dynamic(V::zero(), 0.5, 1., 1.).unwrap();
    w.step().unwrap();
    w.remove_body(removed).unwrap();
    let added = w.insert_static(V::new(3., 0., 0.), 0.5, 1.).unwrap();
    let mut clone = w.clone();
    w.set_velocity(live, V::new(6., 0., 0.)).unwrap();
    assert_eq!(w.step().unwrap().impacts, 1);
    assert_eq!(clone.step().unwrap().impacts, 0);
    assert!(w.body(removed).is_none());
    assert!(clone.body(removed).is_none());
    near(w.body(live).unwrap().center.x, 1.);
    near(clone.body(live).unwrap().center.x, 0.);
    near(w.body(added).unwrap().center.x, 3.);
}

#[test]
fn baseline_two_body_stack_exposes_event_budget_limit() {
    let mut w = World::new(1. / 60., V::new(0., -9.81, 0.)).unwrap();
    w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    for i in 0..2 {
        w.insert_dynamic(V::new(0., i as f32 + 0.5, 0.), 0.5, 1., 0.)
            .unwrap();
    }
    let stats = w.step().unwrap();
    assert!(stats.saturated);
    assert_eq!(stats.impacts, World::MAX_IMPACTS);
    near(stats.advanced_seconds, 0.);
}

#[test]
fn tolerance_allows_a_two_sphere_stack_to_advance_with_bounded_penetration() {
    let mut w = World::new(1. / 60., V::new(0., -9.81, 0.)).unwrap();
    w.set_contact_tolerance(0.0001).unwrap();
    w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    let bottom = w.insert_dynamic(V::new(0., 0.5, 0.), 0.5, 1., 0.).unwrap();
    let top = w.insert_dynamic(V::new(0., 1.5, 0.), 0.5, 1., 0.).unwrap();
    for i in 0..1000 {
        let stats = w.step().unwrap();
        assert!(!stats.saturated, "tick {i}: {stats:?}");
        near(stats.advanced_seconds, 1. / 60.);
        let a = w.body(bottom).unwrap();
        let b = w.body(top).unwrap();
        assert!(a.center.y >= 0.5 - 0.00011, "tick {i}: y={}", a.center.y);
        assert!(
            b.center.y - a.center.y >= 1. - 0.00011,
            "tick {i}: gap={}",
            b.center.y - a.center.y
        );
    }
}

#[test]
fn tolerance_does_not_skip_high_speed_or_elastic_contacts() {
    for (velocity, restitution) in [(600., 0.), (0.005, 1.)] {
        let mut w = World::new(1. / 60., V::zero()).unwrap();
        w.set_contact_tolerance(1.).unwrap();
        w.insert_plane(V::zero(), V::new(0., 1., 0.), restitution)
            .unwrap();
        let ball = w
            .insert_dynamic(V::new(0., 0.5, 0.), 0.5, 1., restitution)
            .unwrap();
        w.set_velocity(ball, V::new(0., -velocity, 0.)).unwrap();
        assert_eq!(w.step().unwrap().impacts, 1);
        near(w.body(ball).unwrap().velocity.y, velocity * restitution);
        assert!(w.body(ball).unwrap().center.y >= 0.5);
    }
}

#[test]
fn tolerance_is_capped_by_radius_and_rejects_invalid_input() {
    let mut w = World::new(1., V::zero()).unwrap();
    assert_eq!(w.contact_tolerance(), 0.);
    w.set_contact_tolerance(1.).unwrap();
    for invalid in [-1., f32::NAN, f32::INFINITY] {
        assert_eq!(
            w.set_contact_tolerance(invalid),
            Err(PhysicsError::InvalidContactTolerance)
        );
    }
    assert_eq!(w.contact_tolerance(), 1.);
    w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    let id = w
        .insert_dynamic(V::new(0., 0.001, 0.), 0.001, 1., 0.)
        .unwrap();
    w.set_velocity(id, V::new(0., -0.001, 0.)).unwrap();
    assert_eq!(w.step().unwrap().impacts, 1);
    near(w.body(id).unwrap().center.y, 0.001);
}

#[test]
fn configurable_impact_budget_caps_log_and_reports_partial_tick() {
    let mut w = World::new(1., V::zero()).unwrap();
    assert_eq!(w.impact_budget(), World::MAX_IMPACTS);
    w.set_impact_budget(3).unwrap();
    w.insert_plane(V::zero(), V::new(1., 0., 0.), 1.).unwrap();
    w.insert_plane(V::new(2., 0., 0.), V::new(-1., 0., 0.), 1.)
        .unwrap();
    let ball = w.insert_dynamic(V::new(1., 0., 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(ball, V::new(1000., 0., 0.)).unwrap();
    let (stats, events) = w.step_with_events().unwrap();
    assert!(stats.saturated);
    assert_eq!(stats.impacts, 3);
    assert_eq!(events.len(), 3);
    near(stats.advanced_seconds, 0.0025);
    assert!(w.body(ball).unwrap().center.x >= 0.5 && w.body(ball).unwrap().center.x <= 1.5);
}

#[test]
fn impact_budget_rejects_zero_and_unbounded_limits() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    w.set_impact_budget(128).unwrap();
    assert_eq!(
        w.set_impact_budget(0),
        Err(PhysicsError::InvalidImpactBudget)
    );
    assert_eq!(
        w.set_impact_budget(World::MAX_CONFIGURABLE_IMPACTS + 1),
        Err(PhysicsError::InvalidImpactBudget)
    );
    assert_eq!(w.impact_budget(), 128);
    w.set_impact_budget(World::MAX_CONFIGURABLE_IMPACTS)
        .unwrap();
    assert_eq!(w.impact_budget(), 4096);
}

#[test]
fn configured_budget_allows_eight_sphere_stack_for_100_ticks() {
    let mut w = World::new(1. / 60., V::new(0., -9.81, 0.)).unwrap();
    w.set_contact_tolerance(0.0001).unwrap();
    w.set_impact_budget(1024).unwrap();
    w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    for i in 0..8 {
        w.insert_dynamic(V::new(0., i as f32 + 0.5, 0.), 0.5, 1., 0.)
            .unwrap();
    }
    for i in 0..100 {
        let s = w.step().unwrap();
        assert!(!s.saturated, "tick {i}: {s:?}");
        near(s.advanced_seconds, 1. / 60.);
        let y = w.bodies().map(|(_, b)| b.center.y).collect::<Vec<_>>();
        assert!(y[0] >= 0.5 - 0.00011);
        assert!(y.windows(2).all(|p| p[1] - p[0] >= 1. - 0.00011));
    }
}

#[test]
fn fair_zero_time_order_advances_sixteen_sphere_stack() {
    let mut w = World::new(1. / 60., V::new(0., -9.81, 0.)).unwrap();
    assert!(!w.fair_zero_time_order());
    w.set_fair_zero_time_order(true);
    assert!(w.fair_zero_time_order());
    w.set_contact_tolerance(0.0001).unwrap();
    w.set_impact_budget(4096).unwrap();
    w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    for i in 0..16 {
        w.insert_dynamic(V::new(0., i as f32 + 0.5, 0.), 0.5, 1., 0.)
            .unwrap();
    }
    for i in 0..100 {
        let s = w.step().unwrap();
        assert!(!s.saturated, "tick {i}: {s:?}");
        near(s.advanced_seconds, 1. / 60.);
        let y = w.bodies().map(|(_, b)| b.center.y).collect::<Vec<_>>();
        assert!(y[0] >= 0.5 - 0.00011);
        assert!(y.windows(2).all(|p| p[1] - p[0] >= 1. - 0.00011));
    }
}

#[test]
fn fair_zero_time_events_are_deterministic_and_chronological() {
    let mut w = World::new(0.25, V::new(0., -9.81, 0.)).unwrap();
    w.set_fair_zero_time_order(true);
    w.set_contact_tolerance(0.0001).unwrap();
    w.set_impact_budget(512).unwrap();
    w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    for i in 0..3 {
        w.insert_dynamic(V::new(0., i as f32 + 0.5, 0.), 0.5, 1., 0.)
            .unwrap();
    }
    let mut copy = w.clone();
    let (a, log) = w.step_with_events().unwrap();
    let (b, other) = copy.step_with_events().unwrap();
    assert_eq!(a, b);
    assert_eq!(log, other);
    assert_eq!(a.impacts, log.len());
    assert!(log
        .windows(2)
        .all(|p| p[0].time_seconds <= p[1].time_seconds));
}
