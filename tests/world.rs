use worm_engine::{PhysicsError, Vector3d as V, World};

fn near(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 1e-4, "{actual} != {expected}");
}

#[test]
fn crosses_world_without_tunnelling_along_z() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let a = w.insert_dynamic(V::new(0., 0., -10.), 0.5, 1., 1.).unwrap();
    let b = w.insert_static(V::zero(), 0.5, 1.).unwrap();
    w.set_velocity(a, V::new(0., 0., 200.)).unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 1);
    assert!(!tick.saturated);
    near(tick.advanced_seconds, 0.1);
    near(w.body(a).unwrap().center.z, -12.);
    near(w.body(a).unwrap().velocity.z, -200.);
    near(w.body(b).unwrap().center.z, 0.);
}

#[test]
fn unequal_mass_bounce_conserves_momentum_and_energy() {
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w.insert_dynamic(V::new(-2., 0., 0.), 0.5, 1., 1.).unwrap();
    let b = w.insert_dynamic(V::zero(), 0.5, 3., 1.).unwrap();
    w.set_velocity(a, V::new(4., 0., 0.)).unwrap();
    assert_eq!(w.step().unwrap().impacts, 1);
    near(w.body(a).unwrap().velocity.x, -2.);
    near(w.body(b).unwrap().velocity.x, 2.);
}

#[test]
fn gravity_only_affects_dynamic_spheres() {
    let mut w = World::new(0.25, V::new(0., -8., 0.)).unwrap();
    let a = w.insert_dynamic(V::new(0., 10., 0.), 0.5, 1., 0.).unwrap();
    let b = w.insert_static(V::zero(), 0.5, 0.).unwrap();
    assert_eq!(w.step().unwrap().impacts, 0);
    near(w.body(a).unwrap().velocity.y, -2.);
    near(w.body(a).unwrap().center.y, 9.5);
    near(w.body(b).unwrap().center.y, 0.);
}

#[test]
fn coincident_spheres_separate() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let a = w.insert_dynamic(V::zero(), 0.5, 1., 0.).unwrap();
    let b = w.insert_dynamic(V::zero(), 0.5, 1., 0.).unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 1);
    near(
        w.body(a)
            .unwrap()
            .center
            .distance_to(&w.body(b).unwrap().center),
        1.,
    );
}

#[test]
fn invalid_inputs_and_overflow_do_not_poison_state() {
    assert_eq!(
        World::new(f32::NAN, V::zero()).unwrap_err(),
        PhysicsError::InvalidStep
    );
    let mut w = World::new(2., V::zero()).unwrap();
    assert_eq!(
        w.insert_dynamic(V::zero(), 0.5, 0., 0.),
        Err(PhysicsError::InvalidSphere)
    );
    assert_eq!(
        w.insert_static(V::zero(), -0.5, 0.),
        Err(PhysicsError::InvalidSphere)
    );
    let a = w.insert_dynamic(V::zero(), 0.5, 1., 0.).unwrap();
    w.set_velocity(a, V::new(f32::MAX, 0., 0.)).unwrap();
    assert_eq!(w.step(), Err(PhysicsError::NumericalOverflow));
    near(w.body(a).unwrap().center.x, 0.);
    assert_eq!(w.body(a).unwrap().velocity.x, f32::MAX);
}

#[test]
fn sparse_scene_has_no_narrow_phase_pairs() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    for i in 0..1000 {
        w.insert_dynamic(V::new(i as f32 * 3., 0., 0.), 0.5, 1., 0.)
            .unwrap();
    }
    let tick = w.step().unwrap();
    assert_eq!(tick.candidate_tests, 0);
    assert_eq!(tick.impacts, 0);
}

#[test]
fn event_budget_stops_before_advancing_through_obstacles() {
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w.insert_dynamic(V::zero(), 0.5, 1., 1.).unwrap();
    for x in [-2., 2.] {
        w.insert_static(V::new(x, 0., 0.), 0.5, 1.).unwrap();
    }
    w.set_velocity(a, V::new(1000., 0., 0.)).unwrap();
    let tick = w.step().unwrap();
    assert!(tick.saturated);
    assert_eq!(tick.impacts, World::MAX_IMPACTS);
    assert!(tick.advanced_seconds < 0.2);
    assert!(w.body(a).unwrap().center.x.abs() <= 1.0001);
}

#[test]
fn long_grazing_sweeps_distinguish_hit_from_miss() {
    use worm_engine::physics::ccd::calculate_toi_sphere_sphere as toi;
    let target = V::zero();
    let velocity = V::new(2e16, 0., 0.);
    assert!(toi(
        V::new(-1e16, 1.0001, 0.),
        velocity,
        0.5,
        target,
        target,
        0.5,
        1.
    )
    .is_none());
    near(
        toi(
            V::new(-1e16, 1., 0.),
            velocity,
            0.5,
            target,
            target,
            0.5,
            1.,
        )
        .unwrap(),
        0.5,
    );
}

#[test]
fn simultaneous_pairs_repeat_in_same_build() {
    let mut w = World::new(0.25, V::zero()).unwrap();
    for y in [-2., 2.] {
        let id = w.insert_dynamic(V::new(-2., y, 0.), 0.5, 1., 1.).unwrap();
        w.insert_static(V::new(0., y, 0.), 0.5, 1.).unwrap();
        w.set_velocity(id, V::new(20., 0., 0.)).unwrap();
    }
    let mut copy = w.clone();
    let a = w.step().unwrap();
    assert_eq!(a.impacts, 2);
    assert!(!a.saturated);
    assert_eq!(a, copy.step().unwrap());
    for ((i, a), (j, b)) in w.bodies().zip(copy.bodies()) {
        assert_eq!(i, j);
        assert_eq!(a.center.x.to_bits(), b.center.x.to_bits());
        assert_eq!(a.velocity.x.to_bits(), b.velocity.x.to_bits());
    }
}

#[test]
fn fast_sphere_bounces_off_elevated_floor_within_tick() {
    let mut w = World::new(1. / 60., V::zero()).unwrap();
    let ball = w.insert_dynamic(V::new(0., 7., 0.), 0.5, 2., 0.9).unwrap();
    let plane = w
        .insert_plane(V::new(0., 2., 0.), V::new(0., 10., 0.), 0.5)
        .unwrap();
    w.set_velocity(ball, V::new(60., -600., 0.)).unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 1);
    assert!(!tick.saturated);
    near(tick.advanced_seconds, 1. / 60.);
    let state = w.body(ball).unwrap();
    near(state.center.y, 5.25);
    near(state.velocity.y, 300.);
    near(state.center.x, 1.);
    near(state.velocity.x, 60.);
    near(w.plane(plane).unwrap().normal().y, 1.);
}

#[test]
fn inelastic_sphere_stays_on_floor_for_a_thousand_ticks() {
    let mut w = World::new(1. / 60., V::new(0., -9.81, 0.)).unwrap();
    w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    let ball = w.insert_dynamic(V::new(0., 2., 0.), 0.5, 1., 1.).unwrap();
    for _ in 0..1000 {
        let tick = w.step().unwrap();
        assert!(!tick.saturated);
        assert!(w.body(ball).unwrap().center.y >= 0.5 - 1e-5);
        near(tick.advanced_seconds, 1. / 60.);
    }
    near(w.body(ball).unwrap().center.y, 0.5);
    near(w.body(ball).unwrap().velocity.y, 0.);
}

#[test]
fn resolves_both_wall_contacts_at_exact_tick_end() {
    let mut w = World::new(0.25, V::zero()).unwrap();
    for normal in [V::new(1., 0., 0.), V::new(0., 1., 0.)] {
        w.insert_plane(V::zero(), normal, 1.).unwrap();
    }
    let ball = w.insert_dynamic(V::new(1.5, 1.5, 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(ball, V::new(-4., -4., 0.)).unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 2);
    assert!(!tick.saturated);
    let state = w.body(ball).unwrap();
    near(state.center.x, 0.5);
    near(state.center.y, 0.5);
    near(state.velocity.x, 4.);
    near(state.velocity.y, 4.);
}

#[test]
fn earliest_hit_wins_across_collider_types() {
    let mut w = World::new(0.25, V::zero()).unwrap();
    w.insert_plane(V::zero(), V::new(1., 0., 0.), 1.).unwrap();
    w.insert_static(V::new(2., 0., 0.), 0.5, 1.).unwrap();
    let ball = w.insert_dynamic(V::new(5., 0., 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(ball, V::new(-20., 0., 0.)).unwrap();
    assert_eq!(w.step().unwrap().impacts, 1);
    near(w.body(ball).unwrap().center.x, 6.);
    near(w.body(ball).unwrap().velocity.x, 20.);
}

#[test]
fn oblique_inelastic_contact_preserves_tangential_motion() {
    let mut w = World::new(1., V::zero()).unwrap();
    w.insert_plane(V::zero(), V::new(2., -3., 5.), 0.).unwrap();
    let ball = w.insert_dynamic(V::new(2., -3., 5.), 0.5, 1., 1.).unwrap();
    w.set_velocity(ball, V::new(-2., 7.21, -9.13)).unwrap();
    let tick = w.step().unwrap();
    assert_eq!(tick.impacts, 1);
    assert!(!tick.saturated);
    let v = w.body(ball).unwrap().velocity;
    near(2. * v.x - 3. * v.y + 5. * v.z, 0.);
    // (3, 2, 0) lies in the plane.
    near(3. * v.x + 2. * v.y, -6. + 14.42);
}

#[test]
fn one_sided_plane_recovers_dynamic_overlap_and_ignores_static_bodies() {
    let mut w = World::new(0.25, V::zero()).unwrap();
    w.insert_plane(V::zero(), V::new(0., 1., 0.), 1.).unwrap();
    let ball = w.insert_dynamic(V::new(0., -2., 0.), 0.5, 1., 1.).unwrap();
    let fixed = w.insert_static(V::new(5., -3., 0.), 0.5, 1.).unwrap();
    w.set_velocity(ball, V::new(0., 2., 0.)).unwrap();
    assert_eq!(w.step().unwrap().impacts, 1);
    near(w.body(ball).unwrap().center.y, 1.);
    near(w.body(ball).unwrap().velocity.y, 2.);
    near(w.body(fixed).unwrap().center.y, -3.);
}

#[test]
fn invalid_planes_are_rejected() {
    let mut w = World::new(0.25, V::zero()).unwrap();
    for (point, normal, restitution) in [
        (V::zero(), V::zero(), 0.),
        (V::zero(), V::new(0., f32::INFINITY, 0.), 0.),
        (V::new(f32::NAN, 0., 0.), V::new(0., 1., 0.), 0.),
        (V::zero(), V::new(0., 1., 0.), 1.01),
    ] {
        assert_eq!(
            w.insert_plane(point, normal, restitution),
            Err(PhysicsError::InvalidPlane)
        );
    }
}

#[test]
fn unrepresentable_plane_reflection_rolls_back_the_tick() {
    let mut w = World::new(1e-38, V::zero()).unwrap();
    w.insert_plane(V::zero(), V::new(1., 0.414_213_57, 0.), 1.)
        .unwrap();
    let ball = w.insert_dynamic(V::zero(), 0.5, 1., 1.).unwrap();
    let incoming = V::new(-3e38, -3e38, 0.);
    w.set_velocity(ball, incoming).unwrap();
    assert_eq!(w.step(), Err(PhysicsError::NumericalOverflow));
    let state = w.body(ball).unwrap();
    assert_eq!(state.center.x, 0.);
    assert_eq!(state.velocity.x, incoming.x);
    assert_eq!(state.velocity.y, incoming.y);
}

#[test]
fn sparse_vertical_and_depth_scenes_avoid_quadratic_axis_work() {
    for direction in [V::new(1., 0., 0.), V::new(0., 1., 0.), V::new(0., 0., 1.)] {
        let mut w = World::new(0.1, V::zero()).unwrap();
        for i in 0..10_000 {
            w.insert_dynamic(direction.scale(i as f32 * 3.), 0.5, 1., 0.)
                .unwrap();
        }
        let tick = w.step().unwrap();
        assert_eq!(tick.sweep_overlaps, 0);
        assert_eq!(tick.candidate_tests, 0);
        assert_eq!(tick.impacts, 0);
    }
}

#[test]
fn gravity_kick_can_cancel_a_wide_intermediate() {
    let mut w = World::new(2., V::new(3e38, 0., 0.)).unwrap();
    let a = w
        .insert_dynamic(V::new(-3e38, 0., 0.), 0.5, 1., 0.)
        .unwrap();
    w.set_velocity(a, V::new(-3e38, 0., 0.)).unwrap();
    let tick = w.step().unwrap();
    assert!(!tick.saturated);
    assert_eq!(w.body(a).unwrap().velocity.x, 3e38);
    assert_eq!(w.body(a).unwrap().center.x, 3e38);
}

#[test]
fn unrepresentable_gravity_kick_rolls_back_all_bodies() {
    let mut w = World::new(2., V::new(3e38, 0., 0.)).unwrap();
    let a = w
        .insert_dynamic(V::new(-3e38, 0., 0.), 0.5, 1., 0.)
        .unwrap();
    w.set_velocity(a, V::new(-3e38, 0., 0.)).unwrap();
    let b = w.insert_dynamic(V::zero(), 0.5, 1., 0.).unwrap();
    assert_eq!(w.step(), Err(PhysicsError::NumericalOverflow));
    assert_eq!(w.body(a).unwrap().velocity.x, -3e38);
    assert_eq!(w.body(a).unwrap().center.x, -3e38);
    assert_eq!(w.body(b).unwrap().velocity.x, 0.);
}

#[test]
fn force_accumulates_for_one_tick_and_respects_mass_and_gravity() {
    let mut w = World::new(0.5, V::new(0., -2., 0.)).unwrap();
    let a = w.insert_dynamic(V::zero(), 0.5, 2., 0.).unwrap();
    w.apply_force(a, V::new(4., 4., 0.)).unwrap();
    w.apply_force(a, V::new(4., 0., 0.)).unwrap();
    assert_eq!(w.body(a).unwrap().pending_force(), [8., 4., 0.]);
    near(w.body(a).unwrap().velocity.x, 0.);
    w.step().unwrap();
    near(w.body(a).unwrap().velocity.x, 2.);
    near(w.body(a).unwrap().velocity.y, 0.);
    near(w.body(a).unwrap().center.x, 1.);
    assert_eq!(w.body(a).unwrap().pending_force(), [0.; 3]);
    w.step().unwrap();
    near(w.body(a).unwrap().velocity.x, 2.);
    near(w.body(a).unwrap().velocity.y, -1.);
    near(w.body(a).unwrap().center.x, 2.);
}

#[test]
fn force_invalid_static_stale_and_clear_are_atomic() {
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w.insert_dynamic(V::zero(), 0.5, 1., 0.).unwrap();
    let b = w.insert_static(V::new(10., 0., 0.), 0.5, 0.).unwrap();
    w.apply_force(a, V::new(0., 4., 0.)).unwrap();
    assert_eq!(
        w.apply_force(a, V::new(0., f32::NAN, 0.)),
        Err(PhysicsError::NumericalOverflow)
    );
    assert_eq!(w.body(a).unwrap().pending_force(), [0., 4., 0.]);
    assert_eq!(
        w.apply_force(b, V::new(0., 4., 0.)),
        Err(PhysicsError::StaticBody)
    );
    assert_eq!(w.clear_force(b), Err(PhysicsError::StaticBody));
    w.clear_force(a).unwrap();
    w.step().unwrap();
    near(w.body(a).unwrap().velocity.y, 0.);
    w.remove_body(a).unwrap();
    assert_eq!(w.apply_force(a, V::zero()), Err(PhysicsError::UnknownBody));
    assert_eq!(w.clear_force(a), Err(PhysicsError::UnknownBody));
}

#[test]
fn force_accumulator_is_preserved_on_failed_tick() {
    let mut w = World::new(2., V::zero()).unwrap();
    let a = w.insert_dynamic(V::zero(), 0.5, 1., 0.).unwrap();
    w.apply_force(a, V::new(3e38, 0., 0.)).unwrap();
    assert_eq!(w.step(), Err(PhysicsError::NumericalOverflow));
    assert_eq!(
        w.body(a).unwrap().pending_force(),
        [f64::from(3e38f32), 0., 0.]
    );
    near(w.body(a).unwrap().velocity.x, 0.);
    w.apply_force(a, V::new(-3e38, 0., 0.)).unwrap();
    w.step().unwrap();
    assert_eq!(w.body(a).unwrap().pending_force(), [0.; 3]);
}

#[test]
fn force_accumulation_wider_than_f32_can_cancel() {
    let mut w = World::new(0.25, V::new(-3e38, 0., 0.)).unwrap();
    let a = w.insert_dynamic(V::zero(), 0.5, 2., 0.).unwrap();
    for _ in 0..2 {
        w.apply_force(a, V::new(3e38, 0., 0.)).unwrap();
    }
    assert!(w.body(a).unwrap().pending_force()[0] > f64::from(f32::MAX));
    w.step().unwrap();
    near(w.body(a).unwrap().velocity.x, 0.);
}

#[test]
fn force_is_consumed_on_saturated_tick_with_full_initial_kick() {
    let mut w = World::new(1., V::zero()).unwrap();
    w.set_impact_budget(1).unwrap();
    w.insert_plane(V::zero(), V::new(1., 0., 0.), 1.).unwrap();
    w.insert_plane(V::new(3., 0., 0.), V::new(-1., 0., 0.), 1.)
        .unwrap();
    let a = w.insert_dynamic(V::new(1., 0., 0.), 0.5, 1., 1.).unwrap();
    w.apply_force(a, V::new(10., 0., 0.)).unwrap();
    let (stats, events) = w.step_with_events().unwrap();
    assert!(stats.saturated);
    assert_eq!(events.len(), 1);
    near(stats.advanced_seconds, 0.15);
    near(w.body(a).unwrap().velocity.x, -10.);
    assert_eq!(w.body(a).unwrap().pending_force(), [0.; 3]);
}

#[test]
fn zero_time_impact_preserves_unrelated_body_until_real_time_advances() {
    let mut w = World::new(0.5, V::zero()).unwrap();
    w.insert_plane(V::zero(), V::new(0., 1., 0.), 1.).unwrap();
    let a = w.insert_dynamic(V::new(0., 0.5, 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(a, V::new(0., -2., 0.)).unwrap();
    let b = w.insert_dynamic(V::new(100., 2., 0.), 0.5, 1., 0.).unwrap();
    w.set_velocity(b, V::new(3., 0., 0.)).unwrap();
    w.apply_force(b, V::new(2., 0., 0.)).unwrap();
    let (stats, events) = w.step_with_events().unwrap();
    assert_eq!(stats.impacts, 1);
    assert_eq!(events[0].time_seconds, 0.);
    near(w.body(a).unwrap().center.y, 1.5);
    near(w.body(b).unwrap().center.x, 102.);
    near(w.body(b).unwrap().velocity.x, 4.);
}

#[test]
fn zero_force_components_match_gravity_only_exactly() {
    let mut w = World::new(0.03125, V::new(3.27, -9.81, 0.001)).unwrap();
    let a = w.insert_dynamic(V::zero(), 0.5, 1., 0.).unwrap();
    let mut other = w.clone();
    other.apply_force(a, V::new(-0., 0., 0.)).unwrap();
    for _ in 0..20 {
        assert_eq!(w.step().unwrap(), other.step().unwrap());
        let s = w.body(a).unwrap();
        let t = other.body(a).unwrap();
        assert_eq!(
            [
                s.center.x.to_bits(),
                s.center.y.to_bits(),
                s.center.z.to_bits()
            ],
            [
                t.center.x.to_bits(),
                t.center.y.to_bits(),
                t.center.z.to_bits()
            ]
        );
        assert_eq!(
            [
                s.velocity.x.to_bits(),
                s.velocity.y.to_bits(),
                s.velocity.z.to_bits()
            ],
            [
                t.velocity.x.to_bits(),
                t.velocity.y.to_bits(),
                t.velocity.z.to_bits()
            ]
        );
    }
}

#[test]
fn diagnostics_counts_mass_momentum_and_center_of_mass() {
    let mut w = World::new(0.5, V::zero()).unwrap();
    assert_eq!(w.diagnostics(), worm_engine::WorldDiagnostics::default());
    let a = w.insert_dynamic(V::new(-2., 0., 0.), 0.5, 2., 1.).unwrap();
    let b = w.insert_dynamic(V::new(4., 0., 0.), 0.5, 4., 1.).unwrap();
    let fixed = w.insert_static(V::new(0., 50., 0.), 0.5, 1.).unwrap();
    w.insert_plane(V::new(0., -50., 0.), V::new(0., 1., 0.), 1.)
        .unwrap();
    w.set_velocity(a, V::new(4., 0., 0.)).unwrap();
    w.set_velocity(b, V::new(-2., 0., 0.)).unwrap();
    // This force is pending, not part of the committed momentum yet.
    w.apply_force(a, V::new(0., 10., 0.)).unwrap();
    let d = w.diagnostics();
    assert_eq!((d.dynamic_bodies, d.static_bodies, d.planes), (2, 1, 1));
    assert_eq!(d.mass, 6.);
    assert_eq!(d.linear_momentum, [0.; 3]);
    assert_eq!(d.kinetic_energy, 24.);
    assert_eq!(d.center_of_mass, Some([2., 0., 0.]));
    assert_eq!(w.body(a).unwrap().pending_force(), [0., 10., 0.]);
    w.remove_body(a).unwrap();
    w.remove_body(b).unwrap();
    assert_eq!(w.diagnostics().center_of_mass, None);
    assert_eq!(w.diagnostics().mass, 0.);
    assert!(w.body(fixed).is_some());
}

#[test]
fn diagnostics_conservation_for_elastic_pair_and_loss_for_inelastic_pair() {
    for restitution in [0., 1.] {
        let mut w = World::new(1., V::zero()).unwrap();
        let a = w
            .insert_dynamic(V::new(-2., 0., 0.), 0.5, 1., restitution)
            .unwrap();
        w.insert_dynamic(V::zero(), 0.5, 1., restitution).unwrap();
        w.set_velocity(a, V::new(4., 0., 0.)).unwrap();
        let before = w.diagnostics();
        w.step().unwrap();
        let after = w.diagnostics();
        assert_eq!(before.linear_momentum, after.linear_momentum);
        assert_eq!(
            after.kinetic_energy,
            if restitution == 1. { 8. } else { 4. }
        );
    }
}

#[test]
fn diagnostics_use_wide_products_for_extreme_finite_state() {
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w
        .insert_dynamic(V::new(3e38, 0., 0.), 1., 1e30, 0.)
        .unwrap();
    w.set_velocity(a, V::new(3e38, 0., 0.)).unwrap();
    let d = w.diagnostics();
    assert!(d.kinetic_energy.is_finite() && d.kinetic_energy > f64::from(f32::MAX));
    assert!(d.linear_momentum[0].is_finite() && d.linear_momentum[0] > f64::from(f32::MAX));
    assert!((d.center_of_mass.unwrap()[0] / f64::from(3e38f32) - 1.).abs() < 1e-12);
}

fn narrow_corridor_with_force() -> (World, worm_engine::BodyId) {
    let mut w = World::new(1., V::zero()).unwrap();
    w.set_impact_budget(1).unwrap();
    w.insert_plane(V::zero(), V::new(1., 0., 0.), 1.).unwrap();
    w.insert_plane(V::new(3., 0., 0.), V::new(-1., 0., 0.), 1.)
        .unwrap();
    let a = w.insert_dynamic(V::new(1., 0., 0.), 0.5, 1., 1.).unwrap();
    w.apply_force(a, V::new(10., 0., 0.)).unwrap();
    (w, a)
}

#[test]
fn strict_saturation_rolls_back_force_state_and_events_and_can_retry() {
    let (mut w, a) = narrow_corridor_with_force();
    let mut expected = w.clone();
    for _ in 0..2 {
        assert_eq!(
            w.step_strict_with_events(),
            Err(PhysicsError::ImpactBudgetExhausted)
        );
        near(w.body(a).unwrap().center.x, 1.);
        near(w.body(a).unwrap().velocity.x, 0.);
        assert_eq!(w.body(a).unwrap().pending_force(), [10., 0., 0.]);
    }
    w.set_impact_budget(16).unwrap();
    expected.set_impact_budget(16).unwrap();
    let (stats, events) = w.step_strict_with_events().unwrap();
    assert_eq!((stats, events), expected.step_with_events().unwrap());
    assert!(!stats.saturated);
    near(stats.advanced_seconds, 1.);
    near(
        w.body(a).unwrap().center.x,
        expected.body(a).unwrap().center.x,
    );
    assert_eq!(w.body(a).unwrap().pending_force(), [0.; 3]);
}

#[test]
fn strict_unlogged_step_rejects_saturation_but_ordinary_step_remains_partial() {
    let (mut w, a) = narrow_corridor_with_force();
    assert_eq!(w.step_strict(), Err(PhysicsError::ImpactBudgetExhausted));
    near(w.body(a).unwrap().center.x, 1.);
    let s = w.step().unwrap();
    assert!(s.saturated);
    near(s.advanced_seconds, 0.15);
    near(w.body(a).unwrap().center.x, 2.5);
}

#[test]
fn strict_step_accepts_exact_budget_if_no_more_contacts_and_preserves_overflow_error() {
    let mut w = World::new(1., V::zero()).unwrap();
    w.set_impact_budget(1).unwrap();
    w.insert_plane(V::zero(), V::new(1., 0., 0.), 1.).unwrap();
    let a = w.insert_dynamic(V::new(1., 0., 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(a, V::new(-1., 0., 0.)).unwrap();
    let s = w.step_strict().unwrap();
    assert_eq!(s.impacts, 1);
    assert!(!s.saturated);
    near(s.advanced_seconds, 1.);
    w.set_velocity(a, V::new(f32::MAX, 0., 0.)).unwrap();
    w.apply_force(a, V::new(f32::MAX, 0., 0.)).unwrap();
    assert_eq!(w.step_strict(), Err(PhysicsError::NumericalOverflow));
    assert_eq!(w.body(a).unwrap().pending_force()[0], f64::from(f32::MAX));
    near(w.body(a).unwrap().center.x, 1.);
}

#[test]
fn gravity_scale_supports_zero_reverse_and_amplified_gravity_without_scaling_force() {
    let mut w = World::new(0.5, V::new(0., -10., 0.)).unwrap();
    for (i, scale) in [0., -1., 2., 1.].into_iter().enumerate() {
        let a = w
            .insert_dynamic(V::new(i as f32 * 10., 0., 0.), 0.5, 2., 0.)
            .unwrap();
        assert_eq!(w.body(a).unwrap().gravity_scale(), 1.);
        w.set_gravity_scale(a, scale).unwrap();
        w.apply_force(a, V::new(0., 4., 0.)).unwrap();
    }
    let s = w.step().unwrap();
    assert!(!s.saturated);
    for ((_, body), scale) in w.bodies().zip([0., -1., 2., 1.]) {
        near(body.velocity.y, 1. - 5. * scale);
        near(body.center.y, (1. - 5. * scale) * 0.5);
        assert_eq!(body.gravity_scale(), scale);
    }
}

#[test]
fn timestep_and_gravity_scale_reject_invalid_inputs_atomically() {
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w.insert_dynamic(V::zero(), 0.5, 1., 0.).unwrap();
    let b = w.insert_static(V::new(10., 0., 0.), 0.5, 0.).unwrap();
    w.set_gravity_scale(a, 2.).unwrap();
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            w.set_gravity_scale(a, invalid),
            Err(PhysicsError::InvalidGravityScale)
        );
        assert_eq!(w.body(a).unwrap().gravity_scale(), 2.);
    }
    for invalid in [0., -1., f32::NAN, f32::INFINITY] {
        assert_eq!(w.set_timestep(invalid), Err(PhysicsError::InvalidStep));
        assert_eq!(w.timestep(), 1.);
    }
    assert_eq!(w.set_gravity_scale(b, 0.), Err(PhysicsError::StaticBody));
    w.remove_body(a).unwrap();
    assert_eq!(w.set_gravity_scale(a, 0.), Err(PhysicsError::UnknownBody));
}

#[test]
fn timestep_changes_kick_and_event_chronology_for_next_step_only() {
    let mut w = World::new(1., V::zero()).unwrap();
    w.insert_plane(V::zero(), V::new(1., 0., 0.), 1.).unwrap();
    let a = w.insert_dynamic(V::new(1.5, 0., 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(a, V::new(-3., 0., 0.)).unwrap();
    w.apply_force(a, V::new(-4., 0., 0.)).unwrap();
    w.set_timestep(0.25).unwrap();
    near(w.body(a).unwrap().velocity.x, -3.);
    near(w.body(a).unwrap().center.x, 1.5);
    let (s, events) = w.step_strict_with_events().unwrap();
    near(s.advanced_seconds, 0.25);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].time_seconds, 0.25);
    near(w.body(a).unwrap().velocity.x, 4.);
    near(w.body(a).unwrap().center.x, 0.5);
    assert_eq!(w.timestep(), 0.25);
}

#[test]
fn scaled_gravity_can_disable_a_wide_kick_without_overflow() {
    let mut w = World::new(2., V::new(3e38, 0., 0.)).unwrap();
    let a = w.insert_dynamic(V::zero(), 1., 1., 0.).unwrap();
    w.set_gravity_scale(a, 0.).unwrap();
    w.step_strict().unwrap();
    near(w.body(a).unwrap().velocity.x, 0.);
    w.set_gravity_scale(a, 1.).unwrap();
    assert_eq!(w.step_strict(), Err(PhysicsError::NumericalOverflow));
    near(w.body(a).unwrap().velocity.x, 0.);
}

#[test]
fn group_masks_require_mutual_acceptance_and_omit_filtered_contacts() {
    use worm_engine::CollisionGroups as G;
    for allow in [false, true] {
        let mut w = World::new(1., V::zero()).unwrap();
        let a = w.insert_dynamic(V::new(-3., 0., 0.), 0.5, 1., 1.).unwrap();
        let b = w.insert_static(V::zero(), 0.5, 1.).unwrap();
        w.set_body_collision_groups(a, G::new(1, 2)).unwrap();
        w.set_body_collision_groups(b, G::new(2, if allow { 1 } else { 0 }))
            .unwrap();
        w.set_velocity(a, V::new(6., 0., 0.)).unwrap();
        let (s, events) = w.step_strict_with_events().unwrap();
        assert_eq!(s.impacts, usize::from(allow));
        assert_eq!(events.len(), usize::from(allow));
        if allow {
            near(w.body(a).unwrap().velocity.x, -6.);
        } else {
            near(w.body(a).unwrap().center.x, 3.);
            assert_eq!(s.candidate_tests, 0);
        }
    }
}

#[test]
fn plane_contact_filter_can_be_reenabled_after_crossing() {
    use worm_engine::CollisionGroups as G;
    let mut w = World::new(1., V::zero()).unwrap();
    let p = w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    let a = w.insert_dynamic(V::new(0., 2., 0.), 0.5, 1., 0.).unwrap();
    assert_eq!(w.plane(p).unwrap().collision_groups(), G::ALL);
    w.set_plane_collision_groups(p, G::NONE).unwrap();
    w.set_velocity(a, V::new(0., -4., 0.)).unwrap();
    assert_eq!(w.step().unwrap().impacts, 0);
    near(w.body(a).unwrap().center.y, -2.);
    // Geometric queries still see the plane.
    assert!(w
        .overlap_sphere(V::new(0., -4., 0.), 0.)
        .unwrap()
        .iter()
        .any(|h| h.collider == worm_engine::ColliderId::Plane(p)));
    w.set_plane_collision_groups(p, G::ALL).unwrap();
    assert_eq!(w.step().unwrap().impacts, 1);
    near(w.body(a).unwrap().center.y, 0.5);
}

#[test]
fn group_masks_are_symmetric_and_stale_handles_do_not_change_live_masks() {
    use worm_engine::CollisionGroups as G;
    for a in [G::NONE, G::ALL, G::new(1, 2), G::new(2, 1), G::new(4, 4)] {
        for b in [G::NONE, G::ALL, G::new(1, 2), G::new(2, 1), G::new(4, 4)] {
            assert_eq!(a.interacts_with(b), b.interacts_with(a));
        }
    }
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w.insert_static(V::zero(), 0.5, 0.).unwrap();
    let p = w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    w.remove_body(a).unwrap();
    w.remove_plane(p).unwrap();
    let b = w.insert_static(V::zero(), 0.5, 0.).unwrap();
    assert_eq!(
        w.set_body_collision_groups(a, G::NONE),
        Err(PhysicsError::UnknownBody)
    );
    assert_eq!(
        w.set_plane_collision_groups(p, G::NONE),
        Err(PhysicsError::UnknownPlane)
    );
    assert_eq!(w.body(b).unwrap().collision_groups(), G::ALL);
}

fn replay_world() -> (World, worm_engine::BodyId) {
    use worm_engine::CollisionGroups as G;
    let mut w = World::new(0.025, V::new(0., -9.81, 0.)).unwrap();
    w.set_contact_tolerance(0.0001).unwrap();
    w.set_restitution_threshold(0.02).unwrap();
    w.set_impact_budget(1024).unwrap();
    w.set_fair_zero_time_order(true);
    let old = w.insert_static(V::zero(), 0.5, 0.).unwrap();
    let old_plane = w.insert_plane(V::zero(), V::new(1., 0., 0.), 0.).unwrap();
    w.remove_body(old);
    w.remove_plane(old_plane);
    let p = w
        .insert_plane(V::new(0., -1., 0.), V::new(0.125, 1., 0.25), 0.6)
        .unwrap();
    let a = w.insert_dynamic(V::new(0., 3., 0.), 0.5, 2., 0.8).unwrap();
    let b = w.insert_static(V::new(3., 3., 0.), 0.5, 0.75).unwrap();
    w.set_body_friction(a, 0.25).unwrap();
    w.set_plane_friction(p, 0.5).unwrap();
    w.set_gravity_scale(a, 0.75).unwrap();
    w.set_body_collision_groups(a, G::new(1, 2)).unwrap();
    w.set_body_collision_groups(b, G::new(2, 1)).unwrap();
    w.set_plane_collision_groups(p, G::new(2, 1)).unwrap();
    w.apply_force(a, V::new(5., 0., 1.)).unwrap();
    w.set_velocity(a, V::new(10., -2., 0.)).unwrap();
    // Deleted high ID must not be reused.
    let dead = w.insert_static(V::new(100., 0., 0.), 1., 0.).unwrap();
    w.remove_body(dead);
    (w, a)
}

#[test]
fn snapshot_roundtrip_preserves_bits_and_replays_200_ticks() {
    let (mut w, a) = replay_world();
    let bytes = w.snapshot_bytes();
    let mut replay = World::from_snapshot_bytes(&bytes).unwrap();
    assert_eq!(bytes, replay.snapshot_bytes());
    assert_eq!(w.diagnostics(), replay.diagnostics());
    assert_eq!(
        w.body(a).unwrap().pending_force(),
        replay.body(a).unwrap().pending_force()
    );
    let mut impacts = 0;
    for _ in 0..200 {
        let expected = w.step_strict_with_events().unwrap();
        impacts += expected.0.impacts;
        assert_eq!(expected, replay.step_strict_with_events().unwrap());
        assert_eq!(w.snapshot_bytes(), replay.snapshot_bytes());
    }
    assert!(impacts > 0);
    assert_eq!(
        w.insert_static(V::zero(), 1., 0.).unwrap(),
        replay.insert_static(V::zero(), 1., 0.).unwrap()
    );
    assert_eq!(
        w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap(),
        replay
            .insert_plane(V::zero(), V::new(0., 1., 0.), 0.)
            .unwrap()
    );
}

#[test]
fn snapshot_rejects_all_truncations_unknown_version_and_trailing_data() {
    let (w, _) = replay_world();
    let bytes = w.snapshot_bytes();
    for n in 0..bytes.len() {
        assert!(
            World::from_snapshot_bytes(&bytes[..n]).is_err(),
            "prefix {n}"
        );
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(World::from_snapshot_bytes(&trailing).is_err());
    let mut unknown = bytes.clone();
    unknown[4] = 2;
    assert!(World::from_snapshot_bytes(&unknown).is_err());
    let mut bad_count = bytes.clone();
    bad_count[57..65].fill(255);
    assert!(World::from_snapshot_bytes(&bad_count).is_err());
}

#[test]
fn snapshot_rejects_invalid_state_and_duplicate_handles() {
    let (w, _) = replay_world();
    let bytes = w.snapshot_bytes();
    let mut invalid = bytes.clone();
    invalid[8..12].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(World::from_snapshot_bytes(&invalid).is_err());
    // v1 header is 73 bytes; first record contains ID then center.
    let mut invalid = bytes.clone();
    invalid[81..85].copy_from_slice(&f32::INFINITY.to_le_bytes());
    assert!(World::from_snapshot_bytes(&invalid).is_err());
    let mut duplicate = bytes.clone();
    duplicate[157..165].copy_from_slice(&bytes[73..81]);
    assert!(World::from_snapshot_bytes(&duplicate).is_err());
    let mut invalid_normal = bytes.clone();
    // two 84-byte body records then 8-byte plane ID and 24-byte plane point.
    invalid_normal[273..297].fill(0);
    assert!(World::from_snapshot_bytes(&invalid_normal).is_err());
}

#[test]
fn empty_snapshot_and_id_high_water_survive_roundtrip() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let old = w.insert_static(V::zero(), 1., 0.).unwrap();
    w.remove_body(old);
    let mut restored = World::from_snapshot_bytes(&w.snapshot_bytes()).unwrap();
    assert_eq!(restored.bodies().len(), 0);
    let new = restored.insert_static(V::zero(), 1., 0.).unwrap();
    assert_ne!(new, old);
    assert!(restored.body(old).is_none());
    assert_eq!(new, w.insert_static(V::zero(), 1., 0.).unwrap());
}

#[test]
fn snapshot_limits_reject_excess_live_counts_before_allocating() {
    use worm_engine::{SnapshotError as E, SnapshotLimits as L};
    let (w, _) = replay_world();
    let bytes = w.snapshot_bytes();
    for limits in [
        L {
            max_bodies: 1,
            max_planes: 1,
        },
        L {
            max_bodies: 2,
            max_planes: 0,
        },
    ] {
        assert_eq!(
            World::from_snapshot_bytes_with_limits(&bytes, limits).unwrap_err(),
            E::TooLarge
        );
    }
    let limits = L {
        max_bodies: 2,
        max_planes: 1,
    };
    assert_eq!(
        World::from_snapshot_bytes_with_limits(&bytes, limits)
            .unwrap()
            .snapshot_bytes(),
        bytes
    );
    let mut bad_counter = bytes.clone();
    bad_counter[41..49].copy_from_slice(&1u64.to_le_bytes());
    assert_eq!(
        World::from_snapshot_bytes(&bad_counter).unwrap_err(),
        E::InvalidState
    );
}

#[test]
fn snapshot_bit_flip_corpus_rejects_or_roundtrips_exactly() {
    let (w, _) = replay_world();
    let bytes = w.snapshot_bytes();
    let mut accepted = 0;
    let mut rejected = 0;
    // Exhaustive one-bit mutations of the whole small but mixed-format scene.
    // Valid alternate states may decode: this is intentionally not a checksum.
    for bit in 0..bytes.len() * 8 {
        let mut candidate = bytes.clone();
        candidate[bit / 8] ^= 1u8 << (bit % 8);
        match World::from_snapshot_bytes(&candidate) {
            Ok(restored) => {
                assert_eq!(restored.snapshot_bytes(), candidate, "bit {bit}");
                assert_eq!(restored.bodies().len(), 2);
                assert_eq!(restored.planes().len(), 1);
                accepted += 1;
            }
            Err(_) => rejected += 1,
        }
    }
    assert!(accepted > 0 && rejected > 0);
    assert_eq!(accepted + rejected, bytes.len() * 8);
}

#[test]
fn snapshot_seeded_random_input_corpus_is_panic_free_and_canonical() {
    let (w, _) = replay_world();
    let bytes = w.snapshot_bytes();
    let mut seed = 0x14be208au32;
    let mut next = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed
    };
    for i in 0..2048 {
        let mut candidate = if i % 2 == 0 {
            bytes.clone()
        } else {
            vec![0; (next() % 400) as usize]
        };
        if i % 2 == 0 {
            for _ in 0..(next() % 8 + 1) {
                let idx = (next() as usize) % candidate.len();
                candidate[idx] = (next() >> 24) as u8;
            }
        } else {
            for b in &mut candidate {
                *b = (next() >> 24) as u8;
            }
        }
        let limits = worm_engine::SnapshotLimits {
            max_bodies: 32,
            max_planes: 32,
        };
        if let Ok(restored) = World::from_snapshot_bytes_with_limits(&candidate, limits) {
            assert_eq!(restored.snapshot_bytes(), candidate);
            assert!(restored.bodies().len() <= 32 && restored.planes().len() <= 32);
        }
    }
}

#[test]
fn teleport_changes_queries_immediately_but_not_velocity_or_pending_force() {
    use worm_engine::{ColliderId, CollisionGroups as G};
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w.insert_dynamic(V::new(5., 0., 0.), 0.5, 2., 0.6).unwrap();
    w.set_body_friction(a, 0.3).unwrap();
    w.set_body_collision_groups(a, G::new(2, 1)).unwrap();
    w.set_velocity(a, V::new(2., 0., 0.)).unwrap();
    w.apply_force(a, V::new(4., 0., 0.)).unwrap();
    w.set_body_position(a, V::new(10., 0., 0.)).unwrap();
    let b = w.body(a).unwrap();
    near(b.center.x, 10.);
    near(b.velocity.x, 2.);
    near(b.friction(), 0.3);
    assert_eq!(b.pending_force(), [4., 0., 0.]);
    assert_eq!(b.collision_groups(), G::new(2, 1));
    assert!(w.overlap_sphere(V::new(5., 0., 0.), 0.).unwrap().is_empty());
    assert_eq!(
        w.overlap_sphere(V::new(10., 0., 0.), 0.).unwrap()[0].collider,
        ColliderId::Body(a)
    );
    w.step_strict().unwrap();
    near(w.body(a).unwrap().center.x, 14.);
}

#[test]
fn moved_static_sphere_can_create_overlap_recovered_at_zero_time() {
    let mut w = World::new(0.25, V::zero()).unwrap();
    let a = w.insert_dynamic(V::new(0.5, 0., 0.), 0.5, 1., 0.).unwrap();
    let fixed = w.insert_static(V::new(10., 0., 0.), 0.5, 0.).unwrap();
    w.set_body_position(fixed, V::zero()).unwrap();
    let (stats, events) = w.step_strict_with_events().unwrap();
    assert_eq!(stats.impacts, 1);
    assert_eq!(events[0].time_seconds, 0.);
    near(w.body(a).unwrap().center.x, 1.);
    near(w.body(fixed).unwrap().center.x, 0.);
}

#[test]
fn moved_plane_preserves_material_and_recovers_overlap() {
    use worm_engine::CollisionGroups as G;
    let mut w = World::new(0.1, V::zero()).unwrap();
    let p = w
        .insert_plane(V::new(0., -5., 0.), V::new(0., 1., 0.), 0.4)
        .unwrap();
    let a = w.insert_dynamic(V::new(1., 0., 0.), 0.5, 1., 0.).unwrap();
    w.set_plane_friction(p, 0.3).unwrap();
    w.set_plane_collision_groups(p, G::new(2, 1)).unwrap();
    w.set_body_collision_groups(a, G::new(1, 2)).unwrap();
    w.set_plane_geometry(p, V::new(1., 0., 0.), V::new(2., 0., 0.))
        .unwrap();
    let plane = w.plane(p).unwrap();
    near(plane.normal().x, 1.);
    near(plane.restitution(), 0.4);
    near(plane.friction(), 0.3);
    assert_eq!(plane.collision_groups(), G::new(2, 1));
    let (_, events) = w.step_strict_with_events().unwrap();
    assert_eq!(events[0].time_seconds, 0.);
    near(w.body(a).unwrap().center.x, 1.5);
}

#[test]
fn invalid_or_stale_geometry_changes_are_atomic() {
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w.insert_static(V::zero(), 1., 0.).unwrap();
    let p = w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    let before = w.snapshot_bytes();
    assert_eq!(
        w.set_body_position(a, V::new(f32::NAN, 0., 0.)),
        Err(PhysicsError::InvalidSphere)
    );
    assert_eq!(
        w.set_plane_geometry(p, V::zero(), V::zero()),
        Err(PhysicsError::InvalidPlane)
    );
    assert_eq!(
        w.set_plane_geometry(p, V::new(f32::INFINITY, 0., 0.), V::new(0., 1., 0.)),
        Err(PhysicsError::InvalidPlane)
    );
    assert_eq!(w.snapshot_bytes(), before);
    w.remove_body(a);
    w.remove_plane(p);
    assert_eq!(
        w.set_body_position(a, V::zero()),
        Err(PhysicsError::UnknownBody)
    );
    assert_eq!(
        w.set_plane_geometry(p, V::zero(), V::new(0., 1., 0.)),
        Err(PhysicsError::UnknownPlane)
    );
}

#[test]
fn snapshot_buffer_reuses_capacity_and_matches_canonical_bytes() {
    let (mut w, _) = replay_world();
    let mut buffer = vec![0xaa; 4096];
    let ptr = buffer.as_ptr();
    let capacity = buffer.capacity();
    for _ in 0..50 {
        w.try_snapshot_into(&mut buffer).unwrap();
        assert_eq!(buffer, w.snapshot_bytes());
        assert_eq!(buffer.as_ptr(), ptr);
        assert_eq!(buffer.capacity(), capacity);
        w.step_strict().unwrap();
    }
    let body = w.bodies().next().unwrap().0;
    w.remove_body(body);
    w.try_snapshot_into(&mut buffer).unwrap();
    assert_eq!(buffer, w.snapshot_bytes());
    assert_eq!(buffer.as_ptr(), ptr);
}

#[test]
fn snapshot_buffer_grows_from_empty_and_roundtrips_after_scene_growth() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let mut buffer = Vec::new();
    w.try_snapshot_into(&mut buffer).unwrap();
    assert_eq!(buffer.len(), 73);
    for i in 0..100 {
        w.insert_static(V::new(i as f32 * 3., 0., 0.), 1., 0.)
            .unwrap();
    }
    w.try_snapshot_into(&mut buffer).unwrap();
    assert_eq!(buffer.len(), 73 + 100 * 84);
    assert_eq!(
        World::from_snapshot_bytes(&buffer)
            .unwrap()
            .snapshot_bytes(),
        buffer
    );
}

#[test]
fn mass_edit_preserves_velocity_and_force_but_changes_next_acceleration() {
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w.insert_dynamic(V::zero(), 1., 1., 0.).unwrap();
    w.set_velocity(a, V::new(2., 0., 0.)).unwrap();
    w.apply_force(a, V::new(8., 0., 0.)).unwrap();
    w.set_body_mass(a, 4.).unwrap();
    near(w.body(a).unwrap().velocity.x, 2.);
    assert_eq!(w.body(a).unwrap().pending_force(), [8., 0., 0.]);
    assert_eq!(w.diagnostics().mass, 4.);
    w.step_strict().unwrap();
    near(w.body(a).unwrap().velocity.x, 4.);
    near(w.body(a).unwrap().center.x, 4.);
}

#[test]
fn radius_edit_updates_query_and_zero_time_overlap_resolution() {
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w.insert_dynamic(V::new(1.5, 0., 0.), 0.5, 1., 0.).unwrap();
    let b = w.insert_static(V::zero(), 0.5, 0.).unwrap();
    w.set_body_radius(b, 2.).unwrap();
    assert!(w
        .overlap_sphere(V::new(-1.5, 0., 0.), 0.)
        .unwrap()
        .iter()
        .any(|h| h.collider == worm_engine::ColliderId::Body(b)));
    let (_, events) = w.step_strict_with_events().unwrap();
    assert_eq!(events[0].time_seconds, 0.);
    near(w.body(a).unwrap().center.x, 2.5);
}

#[test]
fn restitution_edits_change_next_plane_and_sphere_impulses() {
    for plane in [false, true] {
        let mut w = World::new(1., V::zero()).unwrap();
        let a = w.insert_dynamic(V::new(2., 0., 0.), 0.5, 1., 0.).unwrap();
        w.set_body_restitution(a, 1.).unwrap();
        if plane {
            let p = w.insert_plane(V::zero(), V::new(1., 0., 0.), 0.).unwrap();
            w.set_plane_restitution(p, 0.5).unwrap();
        } else {
            let b = w.insert_static(V::zero(), 0.5, 0.).unwrap();
            w.set_body_restitution(b, 0.5).unwrap();
        }
        w.set_velocity(a, V::new(-4., 0., 0.)).unwrap();
        w.step_strict().unwrap();
        near(w.body(a).unwrap().velocity.x, 2.);
    }
}

#[test]
fn property_edits_reject_bad_values_and_stale_handles_atomically() {
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w.insert_dynamic(V::zero(), 1., 1., 0.).unwrap();
    let b = w.insert_static(V::new(3., 0., 0.), 1., 0.).unwrap();
    let p = w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    let before = w.snapshot_bytes();
    for x in [0., -1., f32::NAN, f32::INFINITY] {
        assert_eq!(w.set_body_mass(a, x), Err(PhysicsError::InvalidSphere));
        assert_eq!(w.set_body_radius(a, x), Err(PhysicsError::InvalidSphere));
    }
    for x in [-1., 1.01, f32::NAN, f32::INFINITY] {
        assert_eq!(
            w.set_body_restitution(a, x),
            Err(PhysicsError::InvalidSphere)
        );
        assert_eq!(
            w.set_plane_restitution(p, x),
            Err(PhysicsError::InvalidPlane)
        );
    }
    assert_eq!(w.set_body_mass(b, 1.), Err(PhysicsError::StaticBody));
    assert_eq!(w.snapshot_bytes(), before);
    w.remove_body(a);
    w.remove_plane(p);
    assert_eq!(w.set_body_mass(a, 1.), Err(PhysicsError::UnknownBody));
    assert_eq!(w.set_body_radius(a, 1.), Err(PhysicsError::UnknownBody));
    assert_eq!(
        w.set_body_restitution(a, 1.),
        Err(PhysicsError::UnknownBody)
    );
    assert_eq!(
        w.set_plane_restitution(p, 1.),
        Err(PhysicsError::UnknownPlane)
    );
}

#[test]
fn strict_substeps_match_manual_smaller_ticks_with_constant_force() {
    let mut w = World::new(1., V::new(0., -8., 0.)).unwrap();
    let a = w.insert_dynamic(V::zero(), 0.5, 2., 0.).unwrap();
    let force = V::new(8., 0., 0.);
    w.apply_force(a, force).unwrap();
    let mut manual = w.clone();
    manual.set_timestep(0.25).unwrap();
    for _ in 0..3 {
        // first tick already has its force
        manual.step_strict().unwrap();
        manual.apply_force(a, force).unwrap();
    }
    manual.step_strict().unwrap();
    manual.set_timestep(1.).unwrap();
    let stats = w.step_substeps_strict(4).unwrap();
    assert_eq!(stats.advanced_seconds, 1.);
    assert_eq!(w.snapshot_bytes(), manual.snapshot_bytes());
    near(w.body(a).unwrap().velocity.x, 4.);
    near(w.body(a).unwrap().velocity.y, -8.);
    near(w.body(a).unwrap().center.x, 2.5);
    near(w.body(a).unwrap().center.y, -5.);
    assert_eq!(w.body(a).unwrap().pending_force(), [0.; 3]);
}

#[test]
fn strict_substep_logs_report_full_tick_time_and_aggregate_work() {
    let mut w = World::new(1., V::zero()).unwrap();
    w.set_impact_budget(1).unwrap();
    w.insert_plane(V::zero(), V::new(1., 0., 0.), 1.).unwrap();
    w.insert_plane(V::new(3., 0., 0.), V::new(-1., 0., 0.), 1.)
        .unwrap();
    let a = w.insert_dynamic(V::new(0.5, 0., 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(a, V::new(5., 0., 0.)).unwrap();
    let before = w.snapshot_bytes();
    assert_eq!(w.step_strict(), Err(PhysicsError::ImpactBudgetExhausted));
    assert_eq!(w.snapshot_bytes(), before);
    let (stats, events) = w.step_substeps_strict_with_events(2).unwrap();
    assert_eq!(stats.impacts, 2);
    assert_eq!(events.len(), 2);
    assert!((events[0].time_seconds - 0.4).abs() < 1e-6);
    assert!((events[1].time_seconds - 0.8).abs() < 1e-6);
    assert_eq!(stats.advanced_seconds, 1.);
    near(w.body(a).unwrap().center.x, 1.5);
}

#[test]
fn strict_substeps_roll_back_earlier_success_when_later_kick_overflows() {
    let mut w = World::new(2., V::zero()).unwrap();
    let a = w
        .insert_dynamic(V::new(-2e38, 0., 0.), 0.5, 1., 0.)
        .unwrap();
    w.apply_force(a, V::new(2e38, 0., 0.)).unwrap();
    let before = w.snapshot_bytes();
    assert_eq!(
        w.step_substeps_strict_with_events(2),
        Err(PhysicsError::NumericalOverflow)
    );
    assert_eq!(w.snapshot_bytes(), before);
    w.clear_force(a).unwrap();
    assert!(w.step_substeps_strict(2).is_ok());
}

#[test]
fn strict_substep_count_and_tiny_duration_validation_and_single_step_parity() {
    let (mut w, a) = narrow_corridor_with_force();
    let before = w.snapshot_bytes();
    for count in [0, 3, 65, 128] {
        assert_eq!(
            w.step_substeps_strict(count),
            Err(PhysicsError::InvalidSubstepCount)
        );
        assert_eq!(w.snapshot_bytes(), before);
    }
    let mut fast = w.clone();
    fast.set_velocity(a, V::new(20., 0., 0.)).unwrap();
    let fast_before = fast.snapshot_bytes();
    assert_eq!(
        fast.step_substeps_strict(2),
        Err(PhysicsError::ImpactBudgetExhausted)
    );
    assert_eq!(fast.snapshot_bytes(), fast_before);
    assert_eq!(w.snapshot_bytes(), before);
    w.set_impact_budget(16).unwrap();
    let mut other = w.clone();
    assert_eq!(
        w.step_substeps_strict_with_events(1).unwrap(),
        other.step_strict_with_events().unwrap()
    );
    assert_eq!(w.snapshot_bytes(), other.snapshot_bytes());
    assert_eq!(w.body(a).unwrap().pending_force(), [0.; 3]);
    w.set_timestep(f32::from_bits(1)).unwrap();
    let before = w.snapshot_bytes();
    assert_eq!(w.step_substeps_strict(2), Err(PhysicsError::InvalidStep));
    assert_eq!(w.snapshot_bytes(), before);
}

#[test]
fn adaptive_retries_saturation_and_returns_only_committed_events() {
    let mut w = World::new(1., V::zero()).unwrap();
    w.set_impact_budget(1).unwrap();
    w.insert_plane(V::zero(), V::new(1., 0., 0.), 1.).unwrap();
    w.insert_plane(V::new(3., 0., 0.), V::new(-1., 0., 0.), 1.)
        .unwrap();
    let a = w.insert_dynamic(V::new(0.5, 0., 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(a, V::new(5., 0., 0.)).unwrap();
    let mut direct = w.clone();
    let (expected, expected_events) = direct.step_substeps_strict_with_events(2).unwrap();
    let (adaptive, events) = w.step_adaptive_strict_with_events(8).unwrap();
    assert_eq!((adaptive.substeps, adaptive.attempts), (2, 2));
    assert_eq!(adaptive.committed, expected);
    assert_eq!(events, expected_events);
    assert_eq!(events.len(), 2);
    assert_eq!(w.snapshot_bytes(), direct.snapshot_bytes());
}

#[test]
fn adaptive_easy_tick_uses_single_attempt_and_matches_strict() {
    let mut w = World::new(1., V::new(0., -1., 0.)).unwrap();
    let a = w.insert_dynamic(V::zero(), 0.5, 2., 0.).unwrap();
    w.apply_force(a, V::new(2., 0., 0.)).unwrap();
    let mut direct = w.clone();
    let expected = direct.step_strict().unwrap();
    let s = w.step_adaptive_strict(64).unwrap();
    assert_eq!((s.attempts, s.substeps), (1, 1));
    assert_eq!(s.committed, expected);
    assert_eq!(w.snapshot_bytes(), direct.snapshot_bytes());
}

#[test]
fn adaptive_bound_and_non_saturation_error_leave_state_unchanged() {
    let (mut w, a) = narrow_corridor_with_force();
    w.set_velocity(a, V::new(20., 0., 0.)).unwrap();
    let before = w.snapshot_bytes();
    assert_eq!(
        w.step_adaptive_strict(2),
        Err(PhysicsError::ImpactBudgetExhausted)
    );
    assert_eq!(w.snapshot_bytes(), before);
    for n in [0, 3, 128] {
        assert_eq!(
            w.step_adaptive_strict(n),
            Err(PhysicsError::InvalidSubstepCount)
        );
        assert_eq!(w.snapshot_bytes(), before);
    }
    // Smaller substeps might avoid this first kick overflow, but the
    // documented adaptive policy retries saturation only.
    let mut w = World::new(2., V::zero()).unwrap();
    let a = w
        .insert_dynamic(V::new(-2e38, 0., 0.), 0.5, 1., 0.)
        .unwrap();
    w.apply_force(a, V::new(2e38, 0., 0.)).unwrap();
    let before = w.snapshot_bytes();
    assert_eq!(
        w.step_adaptive_strict(64),
        Err(PhysicsError::NumericalOverflow)
    );
    assert_eq!(w.snapshot_bytes(), before);
}

#[test]
fn wide_hypothetical_drift_is_not_overflow_if_plane_reflection_keeps_actual_path_finite() {
    let mut w = World::new(2., V::zero()).unwrap();
    w.insert_plane(V::new(2e38, 0., 0.), V::new(-1., 0., 0.), 1.)
        .unwrap();
    let a = w.insert_dynamic(V::zero(), 1e37, 1., 1.).unwrap();
    w.set_velocity(a, V::new(3e38, 0., 0.)).unwrap();
    let (s, events) = w.step_strict_with_events().unwrap();
    assert_eq!(s.impacts, 1);
    assert_eq!(events.len(), 1);
    assert!((events[0].time_seconds - 1.9 / 3.).abs() < 1e-6);
    let b = w.body(a).unwrap();
    assert_eq!(b.velocity.x, -3e38);
    assert!((f64::from(b.center.x) / -2.2e38 - 1.).abs() < 1e-5);
}

#[test]
fn wide_hypothetical_drift_is_not_overflow_if_sphere_collision_keeps_actual_path_finite() {
    let mut w = World::new(2., V::zero()).unwrap();
    w.insert_static(V::new(2e38, 0., 0.), 1e37, 1.).unwrap();
    let a = w.insert_dynamic(V::zero(), 1e37, 1., 1.).unwrap();
    w.set_velocity(a, V::new(3e38, 0., 0.)).unwrap();
    let s = w.step_strict().unwrap();
    assert_eq!(s.impacts, 1);
    assert_eq!(w.body(a).unwrap().velocity.x, -3e38);
    assert!((f64::from(w.body(a).unwrap().center.x) / -2.4e38 - 1.).abs() < 1e-5);
}

#[test]
fn true_wide_drift_overflow_is_still_transactional() {
    let mut w = World::new(2., V::zero()).unwrap();
    let a = w.insert_dynamic(V::zero(), 1., 1., 0.).unwrap();
    w.set_velocity(a, V::new(3e38, 0., 0.)).unwrap();
    let before = w.snapshot_bytes();
    assert_eq!(w.step_strict(), Err(PhysicsError::NumericalOverflow));
    assert_eq!(w.snapshot_bytes(), before);
}

#[test]
fn static_dense_world_skips_primary_axis_static_static_work() {
    let mut w = World::new(1., V::zero()).unwrap();
    for _ in 0..10000 {
        w.insert_static(V::zero(), 0.5, 0.).unwrap();
    }
    w.insert_dynamic(V::new(100., 0., 0.), 0.5, 1., 0.).unwrap();
    let stats = w.step_strict().unwrap();
    assert_eq!(stats.sweep_overlaps, 0);
    assert_eq!(stats.candidate_tests, 0);
    assert_eq!(stats.impacts, 0);
}

#[test]
fn mixed_sweep_keeps_static_candidates_on_both_sides_of_dynamic_body() {
    for direction in [-1., 1.] {
        let mut w = World::new(1., V::zero()).unwrap();
        w.insert_static(V::new(-3., 0., 0.), 0.5, 1.).unwrap();
        w.insert_static(V::new(3., 0., 0.), 0.5, 1.).unwrap();
        let a = w.insert_dynamic(V::zero(), 0.5, 1., 1.).unwrap();
        w.set_velocity(a, V::new(3. * direction, 0., 0.)).unwrap();
        let s = w.step_strict().unwrap();
        assert_eq!(s.impacts, 1);
        near(w.body(a).unwrap().velocity.x, -3. * direction);
        near(w.body(a).unwrap().center.x, direction);
    }
}

#[test]
fn reusable_event_logs_match_allocating_api_and_retain_capacity() {
    let mut initial = World::new(1., V::zero()).unwrap();
    initial.set_impact_budget(1).unwrap();
    initial
        .insert_plane(V::zero(), V::new(1., 0., 0.), 1.)
        .unwrap();
    initial
        .insert_plane(V::new(3., 0., 0.), V::new(-1., 0., 0.), 1.)
        .unwrap();
    let body = initial
        .insert_dynamic(V::new(0.5, 0., 0.), 0.5, 1., 1.)
        .unwrap();
    initial.set_velocity(body, V::new(5., 0., 0.)).unwrap();
    let mut log = Vec::with_capacity(64);
    let ptr = log.as_ptr();
    for mode in 0..4 {
        let mut actual = initial.clone();
        let mut expected = initial.clone();
        if mode == 1 {
            actual.set_impact_budget(8).unwrap();
            expected.set_impact_budget(8).unwrap();
        }
        let (s, e) = match mode {
            0 => {
                let s = actual.step_with_events_into(&mut log).unwrap();
                let (t, e) = expected.step_with_events().unwrap();
                assert!(s.saturated);
                assert_eq!(s, t);
                (s, e)
            }
            1 => {
                let s = actual.step_strict_with_events_into(&mut log).unwrap();
                let (t, e) = expected.step_strict_with_events().unwrap();
                assert_eq!(s, t);
                (s, e)
            }
            2 => {
                let s = actual
                    .step_substeps_strict_with_events_into(2, &mut log)
                    .unwrap();
                let (t, e) = expected.step_substeps_strict_with_events(2).unwrap();
                assert_eq!(s, t);
                (s, e)
            }
            _ => {
                let s = actual
                    .step_adaptive_strict_with_events_into(8, &mut log)
                    .unwrap();
                let (t, e) = expected.step_adaptive_strict_with_events(8).unwrap();
                assert_eq!(s, t);
                assert!(s.attempts > 1);
                (s.committed, e)
            }
        };
        assert_eq!(log, e);
        assert_eq!(log.len(), s.impacts);
        assert_eq!(actual.snapshot_bytes(), expected.snapshot_bytes());
        assert_eq!(log.capacity(), 64);
        assert_eq!(log.as_ptr(), ptr);
    }
    let mut empty = World::new(1., V::zero()).unwrap();
    assert_eq!(empty.step_with_events_into(&mut log).unwrap().impacts, 0);
    assert!(log.is_empty());
    assert_eq!(log.as_ptr(), ptr);
}

#[test]
fn reusable_event_logs_clear_rejected_attempts_and_keep_rollback() {
    let (mut w, body) = narrow_corridor_with_force();
    w.set_velocity(body, V::new(20., 0., 0.)).unwrap();
    let before = w.snapshot_bytes();
    let mut log = Vec::with_capacity(32);
    let ptr = log.as_ptr();
    let mut partial = w.clone();
    assert!(partial.step_with_events_into(&mut log).unwrap().saturated);
    assert!(!log.is_empty());
    let prior_event = log[0];
    assert_eq!(
        w.step_strict_with_events_into(&mut log),
        Err(PhysicsError::ImpactBudgetExhausted)
    );
    assert!(log.is_empty());
    assert_eq!(w.snapshot_bytes(), before);
    for count in [0, 3, 2] {
        log.push(prior_event);
        let expected = if count == 2 {
            PhysicsError::ImpactBudgetExhausted
        } else {
            PhysicsError::InvalidSubstepCount
        };
        assert_eq!(
            w.step_substeps_strict_with_events_into(count, &mut log),
            Err(expected)
        );
        assert!(log.is_empty());
        assert_eq!(w.snapshot_bytes(), before);
        log.push(prior_event);
        assert_eq!(
            w.step_adaptive_strict_with_events_into(count, &mut log),
            Err(expected)
        );
        assert!(log.is_empty());
        assert_eq!(w.snapshot_bytes(), before);
    }
    w.clear_force(body).unwrap();
    w.set_velocity(body, V::zero()).unwrap();
    assert!(w.step_strict_with_events_into(&mut log).is_ok());
    assert!(log.is_empty());
    assert_eq!(log.as_ptr(), ptr);
}

#[test]
fn reusable_event_logs_clear_on_numerical_error_after_earlier_impact() {
    // First ball hits a plane at t=0. A distant independent sphere then
    // overflows during the remaining free drift. The earlier event is rejected.
    let mut w = World::new(2., V::zero()).unwrap();
    w.insert_plane(V::zero(), V::new(0., 1., 0.), 1.).unwrap();
    let a = w.insert_dynamic(V::new(0., 0.5, 0.), 0.5, 1., 1.).unwrap();
    w.set_velocity(a, V::new(0., -1., 0.)).unwrap();
    let b = w.insert_dynamic(V::new(0., 10., 0.), 0.5, 1., 0.).unwrap();
    w.set_velocity(b, V::new(3e38, 0., 0.)).unwrap();
    let before = w.snapshot_bytes();
    let mut log = Vec::new();
    assert_eq!(
        w.step_with_events_into(&mut log),
        Err(PhysicsError::NumericalOverflow)
    );
    assert!(log.is_empty());
    assert!(log.capacity() >= 1);
    assert_eq!(w.snapshot_bytes(), before);
    assert_eq!(
        w.step_strict_with_events_into(&mut log),
        Err(PhysicsError::NumericalOverflow)
    );
    assert!(log.is_empty());
    assert_eq!(w.snapshot_bytes(), before);
    assert_eq!(
        w.step_adaptive_strict_with_events_into(64, &mut log),
        Err(PhysicsError::NumericalOverflow)
    );
    assert!(log.is_empty());
    assert_eq!(w.snapshot_bytes(), before);
}

#[test]
fn adaptive_corridor_matches_unfolded_analytic_path() {
    // In a frictionless 1D corridor the exact solution is a triangle wave:
    // unfold the wall reflections into straight-line motion, then fold back.
    // Nonintegral starting offsets avoid ambiguous endpoint contacts.
    for speed in 1..=64 {
        for sign in [-1., 1.] {
            let offset = if speed % 2 == 0 { 0.25 } else { 1.75 };
            let v = speed as f32 * sign;
            let budget = 1 + speed % 4;
            let mut w = World::new(1., V::zero()).unwrap();
            w.set_impact_budget(budget).unwrap();
            let left = w.insert_plane(V::zero(), V::new(1., 0., 0.), 1.).unwrap();
            let right = w
                .insert_plane(V::new(4., 0., 0.), V::new(-1., 0., 0.), 1.)
                .unwrap();
            let id = w
                .insert_dynamic(V::new(0.5 + offset, 0., 0.), 0.5, 2., 1.)
                .unwrap();
            w.set_velocity(id, V::new(v, 0., 0.)).unwrap();
            let bytes = w.snapshot_bytes();
            let initial_energy = w.diagnostics().kinetic_energy;
            let mut replay = World::from_snapshot_bytes(&bytes).unwrap();
            let (stats, log) = w.step_adaptive_strict_with_events(64).unwrap();
            assert_eq!(stats.committed.advanced_seconds, 1.);
            assert!(!stats.committed.saturated);
            assert_eq!(stats.attempts, stats.substeps.ilog2() as usize + 1);
            assert_eq!(
                (stats, log.clone()),
                replay.step_adaptive_strict_with_events(64).unwrap()
            );
            assert_eq!(w.snapshot_bytes(), replay.snapshot_bytes());

            let unfolded = offset + v;
            let phase = unfolded.rem_euclid(6.);
            let (folded, end_speed) = if phase < 3. {
                (phase, v)
            } else {
                (6. - phase, -v)
            };
            near(w.body(id).unwrap().center.x, 0.5 + folded);
            near(w.body(id).unwrap().velocity.x, end_speed);
            assert_eq!(w.diagnostics().kinetic_energy, initial_energy);
            let first_distance = if v > 0. { 3. - offset } else { offset };
            let expect_hits = if first_distance > v.abs() {
                0
            } else {
                1 + ((v.abs() - first_distance) / 3.).floor() as usize
            };
            assert_eq!(stats.committed.impacts, expect_hits);
            assert_eq!(log.len(), expect_hits);
            for (i, event) in log.iter().enumerate() {
                let time = (f64::from(first_distance) + 3. * i as f64) / f64::from(v.abs());
                assert!(
                    (event.time_seconds - time).abs() < 1e-6,
                    "speed={v}, event={event:?}, expected={time}"
                );
                let plane = if (v > 0.) == (i % 2 == 0) {
                    right
                } else {
                    left
                };
                assert_eq!(event.pair, worm_engine::ImpactPair::SpherePlane(id, plane));
            }
            // Every strictly smaller subdivision must fail with the original
            // snapshot unchanged, proving adaptive selects the first success.
            let mut count = 1;
            while count < stats.substeps {
                let mut rejected = World::from_snapshot_bytes(&bytes).unwrap();
                assert_eq!(
                    rejected.step_substeps_strict(count),
                    Err(PhysicsError::ImpactBudgetExhausted)
                );
                assert_eq!(rejected.snapshot_bytes(), bytes);
                count *= 2;
            }
        }
    }
}

#[test]
fn adaptive_forced_scenes_match_selected_strict_substeps() {
    // Different gravity/force kicks make each subdivision a different
    // trajectory. Compare only against its selected subdivision, not the
    // coarser failed attempt, and verify committed force consumption.
    for i in 0..32 {
        let mut w = World::new(1., V::new(0., -2., 0.)).unwrap();
        w.set_impact_budget(1 + i % 3).unwrap();
        w.insert_plane(V::zero(), V::new(1., 0., 0.), 1.).unwrap();
        w.insert_plane(V::new(4., 0., 0.), V::new(-1., 0., 0.), 1.)
            .unwrap();
        let a = w
            .insert_dynamic(V::new(0.75, 10., 0.), 0.5, 2., 1.)
            .unwrap();
        w.set_velocity(a, V::new(4. + i as f32, 0., 0.)).unwrap();
        w.apply_force(a, V::new(2., 4., 0.)).unwrap();
        let bytes = w.snapshot_bytes();
        let mut direct = World::from_snapshot_bytes(&bytes).unwrap();
        let (stats, log) = w.step_adaptive_strict_with_events(64).unwrap();
        let (expected, events) = direct
            .step_substeps_strict_with_events(stats.substeps)
            .unwrap();
        assert_eq!(stats.committed, expected);
        assert_eq!(log, events);
        assert_eq!(w.snapshot_bytes(), direct.snapshot_bytes());
        assert_eq!(w.body(a).unwrap().pending_force(), [0.; 3]);
        near(w.body(a).unwrap().center.y, 10.);
        near(w.body(a).unwrap().velocity.y, 0.);
    }
}
