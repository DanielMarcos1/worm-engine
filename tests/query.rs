use worm_engine::{ColliderId, PhysicsError, Vector3d as V, World};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-5, "{a} != {b}");
}

#[test]
fn raycast_nearest_body_normal_and_nonunit_direction() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let far = w.insert_static(V::new(10., 0., 0.), 1., 0.).unwrap();
    let near_id = w.insert_dynamic(V::new(5., 0., 0.), 1., 1., 0.).unwrap();
    w.set_velocity(near_id, V::new(100., 0., 0.)).unwrap();
    let h = w
        .raycast(V::zero(), V::new(10., 0., 0.), 20.)
        .unwrap()
        .unwrap();
    assert_eq!(h.collider, ColliderId::Body(near_id));
    near(h.distance, 4.);
    assert_eq!(h.position, [4., 0., 0.]);
    near(f64::from(h.normal.x), -1.);
    assert!(w
        .raycast(V::zero(), V::new(1., 0., 0.), 3.99)
        .unwrap()
        .is_none());
    assert!(w
        .raycast(V::zero(), V::new(-1., 0., 0.), 20.)
        .unwrap()
        .is_none());
    w.remove_body(near_id).unwrap();
    assert_eq!(
        w.raycast(V::zero(), V::new(1., 0., 0.), 10.)
            .unwrap()
            .unwrap()
            .collider,
        ColliderId::Body(far)
    );
}

#[test]
fn raycast_tangent_and_zero_distance_overlap() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let id = w.insert_static(V::new(5., 1., 0.), 1., 0.).unwrap();
    let h = w
        .raycast(V::zero(), V::new(1., 0., 0.), 5.)
        .unwrap()
        .unwrap();
    assert_eq!(h.collider, ColliderId::Body(id));
    near(h.distance, 5.);
    near(f64::from(h.normal.y), -1.);
    assert!(w
        .raycast(V::new(0., -0.01, 0.), V::new(1., 0., 0.), 10.)
        .unwrap()
        .is_none());
    let inside = w
        .raycast(V::new(5., 1., 0.), V::new(0., 0., 2.), 0.)
        .unwrap()
        .unwrap();
    near(inside.distance, 0.);
    near(f64::from(inside.normal.z), -1.);
    let surface = w
        .raycast(V::new(5., 0., 0.), V::new(0., -1., 0.), 0.)
        .unwrap()
        .unwrap();
    near(surface.distance, 0.);
}

#[test]
fn raycast_plane_is_one_sided_and_ties_use_stable_ids() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let plane = w.insert_plane(V::zero(), V::new(0., 2., 0.), 0.).unwrap();
    let above = V::new(0., 5., 0.);
    let down = V::new(0., -1., 0.);
    let p = w.raycast(above, down, 5.).unwrap().unwrap();
    assert_eq!(p.collider, ColliderId::Plane(plane));
    near(p.distance, 5.);
    assert_eq!(p.position, [0., 0., 0.]);
    near(f64::from(p.normal.y), 1.);
    assert!(w.raycast(above, V::new(1., 0., 0.), 10.).unwrap().is_none());
    assert!(w.raycast(above, V::new(0., 1., 0.), 10.).unwrap().is_none());
    near(
        w.raycast(V::new(0., -1., 0.), V::new(0., 1., 0.), 10.)
            .unwrap()
            .unwrap()
            .distance,
        0.,
    );
    let first = w.insert_static(V::new(0., -1., 0.), 1., 0.).unwrap();
    w.insert_static(V::new(0., -1., 0.), 1., 0.).unwrap();
    assert_eq!(
        w.raycast(above, down, 5.).unwrap().unwrap().collider,
        ColliderId::Body(first)
    );
}

#[test]
fn raycast_invalid_inputs_and_empty_scene() {
    let w = World::new(0.1, V::zero()).unwrap();
    assert!(w
        .raycast(V::zero(), V::new(1., 0., 0.), 0.)
        .unwrap()
        .is_none());
    for (o, d, m) in [
        (V::zero(), V::zero(), 1.),
        (V::new(f32::NAN, 0., 0.), V::new(1., 0., 0.), 1.),
        (V::zero(), V::new(f32::INFINITY, 0., 0.), 1.),
        (V::zero(), V::new(1., 0., 0.), -1.),
        (V::zero(), V::new(1., 0., 0.), f32::INFINITY),
    ] {
        assert!(matches!(
            w.raycast(o, d, m),
            Err(PhysicsError::InvalidQuery)
        ));
    }
}

#[test]
fn translated_oblique_plane_query_preserves_local_gap() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let x = 1e20;
    let id = w
        .insert_plane(V::new(x, 0., 0.), V::new(1., 1., 0.), 0.)
        .unwrap();
    let hit = w
        .raycast(V::new(x, 4., 0.), V::new(0., -1., 0.), 5.)
        .unwrap()
        .unwrap();
    assert_eq!(hit.collider, ColliderId::Plane(id));
    near(hit.distance, 4.);
    near(hit.position[1], 0.);
}

#[test]
fn raycast_distant_grazing_and_tiny_nonzero_direction() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let id = w.insert_static(V::new(1e8, 1., 0.), 1., 0.).unwrap();
    let h = w
        .raycast(V::zero(), V::new(f32::from_bits(1), 0., 0.), 1e8)
        .unwrap()
        .unwrap();
    assert_eq!(h.collider, ColliderId::Body(id));
    near(h.distance, 1e8);
    near(f64::from(h.normal.y), -1.);
    assert!(w
        .raycast(V::new(0., -0.001, 0.), V::new(1., 0., 0.), 1e8)
        .unwrap()
        .is_none());
}

#[test]
fn sphere_cast_matches_analytic_contact_and_zero_radius_ray() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let target = w.insert_static(V::new(5., 0., 0.), 1., 0.).unwrap();
    let h = w
        .sphere_cast(V::zero(), 0.5, V::new(1., 0., 0.), 10.)
        .unwrap()
        .unwrap();
    assert_eq!(h.collider, ColliderId::Body(target));
    near(h.distance, 3.5);
    near(h.position[0], 3.5);
    near(f64::from(h.normal.x), -1.);
    let ray = w
        .raycast(V::zero(), V::new(1., 0., 0.), 10.)
        .unwrap()
        .unwrap();
    let zero = w
        .sphere_cast(V::zero(), 0., V::new(1., 0., 0.), 10.)
        .unwrap()
        .unwrap();
    assert_eq!(ray.collider, zero.collider);
    assert_eq!(ray.distance, zero.distance);
    assert_eq!(ray.position, zero.position);
}

#[test]
fn sphere_cast_can_hit_when_center_ray_misses() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let id = w.insert_static(V::new(5., 1.5, 0.), 1., 0.).unwrap();
    let d = V::new(1., 0., 0.);
    assert!(w.raycast(V::zero(), d, 10.).unwrap().is_none());
    let h = w.sphere_cast(V::zero(), 0.5, d, 5.).unwrap().unwrap();
    assert_eq!(h.collider, ColliderId::Body(id));
    near(h.distance, 5.);
    near(f64::from(h.normal.y), -1.);
}

#[test]
fn sphere_cast_plane_clearance_includes_radius() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let plane = w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    let d = V::new(0., -1., 0.);
    let h = w
        .sphere_cast(V::new(0., 5., 0.), 1., d, 4.)
        .unwrap()
        .unwrap();
    assert_eq!(h.collider, ColliderId::Plane(plane));
    near(h.distance, 4.);
    near(h.position[1], 1.);
    assert!(w
        .sphere_cast(V::new(0., 5., 0.), 1., d, 3.9)
        .unwrap()
        .is_none());
    near(
        w.sphere_cast(V::new(0., 0.5, 0.), 1., d, 0.)
            .unwrap()
            .unwrap()
            .distance,
        0.,
    );
}

#[test]
fn query_filters_exclude_self_and_select_static_dynamic_or_none() {
    use worm_engine::QueryFilter;
    let mut w = World::new(0.1, V::zero()).unwrap();
    let own = w.insert_dynamic(V::zero(), 0.5, 1., 0.).unwrap();
    let other = w.insert_dynamic(V::new(3., 0., 0.), 0.5, 1., 0.).unwrap();
    let fixed = w.insert_static(V::new(5., 0., 0.), 0.5, 0.).unwrap();
    let plane = w
        .insert_plane(V::new(7., 0., 0.), V::new(-1., 0., 0.), 0.)
        .unwrap();
    let dir = V::new(1., 0., 0.);
    let filter = QueryFilter {
        exclude: Some(ColliderId::Body(own)),
        ..Default::default()
    };
    assert_eq!(
        w.raycast_filtered(V::zero(), dir, 10., filter)
            .unwrap()
            .unwrap()
            .collider,
        ColliderId::Body(other)
    );
    let static_only = QueryFilter {
        include_dynamic: false,
        ..filter
    };
    assert_eq!(
        w.sphere_cast_filtered(V::zero(), 0.5, dir, 10., static_only)
            .unwrap()
            .unwrap()
            .collider,
        ColliderId::Body(fixed)
    );
    let dynamic_only = QueryFilter {
        include_static: false,
        ..filter
    };
    assert_eq!(
        w.sphere_cast_filtered(V::zero(), 0.5, dir, 10., dynamic_only)
            .unwrap()
            .unwrap()
            .collider,
        ColliderId::Body(other)
    );
    let none = QueryFilter {
        include_static: false,
        include_dynamic: false,
        ..filter
    };
    assert!(w
        .raycast_filtered(V::zero(), dir, 10., none)
        .unwrap()
        .is_none());
    w.remove_body(fixed).unwrap();
    assert_eq!(
        w.raycast_filtered(V::zero(), dir, 10., static_only)
            .unwrap()
            .unwrap()
            .collider,
        ColliderId::Plane(plane)
    );
}

#[test]
fn sphere_cast_rejects_invalid_radius_and_does_not_change_state() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let id = w.insert_dynamic(V::new(3., 0., 0.), 1., 1., 1.).unwrap();
    w.set_velocity(id, V::new(5., 1., 0.)).unwrap();
    for radius in [-1., f32::NAN, f32::INFINITY] {
        assert!(matches!(
            w.sphere_cast(V::zero(), radius, V::new(1., 0., 0.), 10.),
            Err(PhysicsError::InvalidQuery)
        ));
    }
    assert!(w
        .sphere_cast(V::zero(), 0.5, V::new(1., 0., 0.), 10.)
        .unwrap()
        .is_some());
    near(f64::from(w.body(id).unwrap().center.x), 3.);
    near(f64::from(w.body(id).unwrap().velocity.x), 5.);
}

#[test]
fn overlap_query_returns_stable_order_depth_and_normals() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let a = w.insert_static(V::new(-1., 0., 0.), 1., 0.).unwrap();
    let b = w.insert_dynamic(V::new(2., 0., 0.), 1., 1., 0.).unwrap();
    w.insert_static(V::new(10., 0., 0.), 1., 0.).unwrap();
    let p = w
        .insert_plane(V::new(0., -0.25, 0.), V::new(0., 1., 0.), 0.)
        .unwrap();
    let hits = w.overlap_sphere(V::zero(), 1.).unwrap();
    assert_eq!(
        hits.iter().map(|h| h.collider).collect::<Vec<_>>(),
        vec![
            ColliderId::Body(a),
            ColliderId::Body(b),
            ColliderId::Plane(p)
        ]
    );
    near(hits[0].penetration, 1.);
    near(f64::from(hits[0].normal.x), 1.);
    near(hits[1].penetration, 0.);
    near(f64::from(hits[1].normal.x), -1.);
    near(hits[2].penetration, 0.75);
    near(f64::from(hits[2].normal.y), 1.);
}

#[test]
fn overlap_query_handles_coincident_centers_and_point_radius() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let id = w.insert_static(V::zero(), 1., 0.).unwrap();
    let h = w.overlap_sphere(V::zero(), 0.).unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].collider, ColliderId::Body(id));
    near(h[0].penetration, 1.);
    near(f64::from(h[0].normal.x), 1.);
    let touch = w.overlap_sphere(V::new(0., 1., 0.), 0.).unwrap();
    near(touch[0].penetration, 0.);
    near(f64::from(touch[0].normal.y), 1.);
    assert!(w
        .overlap_sphere(V::new(0., 1.01, 0.), 0.)
        .unwrap()
        .is_empty());
}

#[test]
fn overlap_filters_and_removed_ids_match_cast_semantics() {
    use worm_engine::QueryFilter;
    let mut w = World::new(0.1, V::zero()).unwrap();
    let own = w.insert_dynamic(V::zero(), 1., 1., 0.).unwrap();
    let other = w.insert_dynamic(V::new(1., 0., 0.), 1., 1., 0.).unwrap();
    let fixed = w.insert_static(V::zero(), 1., 0.).unwrap();
    let p = w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    let dynamic_only = QueryFilter {
        include_static: false,
        exclude: Some(ColliderId::Body(own)),
        ..Default::default()
    };
    let hits = w
        .overlap_sphere_filtered(V::zero(), 1., dynamic_only)
        .unwrap();
    assert_eq!(
        hits.iter().map(|h| h.collider).collect::<Vec<_>>(),
        vec![ColliderId::Body(other)]
    );
    let static_only = QueryFilter {
        include_dynamic: false,
        ..Default::default()
    };
    w.remove_body(fixed).unwrap();
    let hits = w
        .overlap_sphere_filtered(V::zero(), 1., static_only)
        .unwrap();
    assert_eq!(
        hits.iter().map(|h| h.collider).collect::<Vec<_>>(),
        vec![ColliderId::Plane(p)]
    );
    w.remove_body(other).unwrap();
    assert!(w
        .overlap_sphere_filtered(V::zero(), 1., dynamic_only)
        .unwrap()
        .is_empty());
}

#[test]
fn overlap_query_rejects_invalid_inputs_and_handles_wide_radius_sum() {
    let mut w = World::new(0.1, V::zero()).unwrap();
    let id = w.insert_static(V::zero(), 2e38, 0.).unwrap();
    assert!(matches!(
        w.overlap_sphere(V::new(f32::NAN, 0., 0.), 1.),
        Err(PhysicsError::InvalidQuery)
    ));
    for radius in [-1., f32::NAN, f32::INFINITY] {
        assert!(matches!(
            w.overlap_sphere(V::zero(), radius),
            Err(PhysicsError::InvalidQuery)
        ));
    }
    let h = w.overlap_sphere(V::zero(), 2e38).unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].collider, ColliderId::Body(id));
    assert_eq!(h[0].penetration, 2. * f64::from(2e38_f32));
}

#[test]
fn overlap_query_agrees_with_zero_length_cast_for_first_target() {
    // Fixed deterministic scene set, verify presence and stable first ID.
    let mut w = World::new(0.1, V::zero()).unwrap();
    for i in 0..16 {
        w.insert_static(V::new(i as f32 * 2., (i % 3) as f32, 0.), 0.75, 0.)
            .unwrap();
    }
    w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    for i in 0..100 {
        let center = V::new(i as f32 * 0.37 - 2., (i % 7) as f32 * 0.5 - 0.25, 0.);
        let hits = w.overlap_sphere(center, 0.5).unwrap();
        let cast = w.sphere_cast(center, 0.5, V::new(1., 0., 0.), 0.).unwrap();
        assert_eq!(hits.first().map(|h| h.collider), cast.map(|h| h.collider));
    }
}

#[test]
fn query_groups_select_mutually_allowed_bodies_and_planes_without_changing_legacy() {
    use worm_engine::{CollisionGroups as G, QueryOptions as O};
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w.insert_static(V::new(2., 0., 0.), 0.5, 0.).unwrap();
    let b = w.insert_dynamic(V::new(4., 0., 0.), 0.5, 1., 0.).unwrap();
    let p = w
        .insert_plane(V::new(6., 0., 0.), V::new(-1., 0., 0.), 0.)
        .unwrap();
    w.set_body_collision_groups(a, G::new(2, 0)).unwrap();
    w.set_body_collision_groups(b, G::new(2, 1)).unwrap();
    w.set_plane_collision_groups(p, G::new(2, 1)).unwrap();
    let options = O {
        groups: Some(G::new(1, 2)),
        ..O::default()
    };
    let dir = V::new(1., 0., 0.);
    assert_eq!(
        w.raycast(V::zero(), dir, 10.).unwrap().unwrap().collider,
        ColliderId::Body(a)
    );
    assert_eq!(
        w.raycast_with_options(V::zero(), dir, 10., options)
            .unwrap()
            .unwrap()
            .collider,
        ColliderId::Body(b)
    );
    let h = w
        .sphere_cast_with_options(V::zero(), 0.25, dir, 10., options)
        .unwrap()
        .unwrap();
    assert_eq!(h.collider, ColliderId::Body(b));
    near(h.distance, 3.25);
    let mut only_static = options;
    only_static.targets.include_dynamic = false;
    assert_eq!(
        w.raycast_with_options(V::zero(), dir, 10., only_static)
            .unwrap()
            .unwrap()
            .collider,
        ColliderId::Plane(p)
    );
    assert!(w
        .raycast_with_options(
            V::zero(),
            dir,
            10.,
            O {
                groups: Some(G::NONE),
                ..O::default()
            }
        )
        .unwrap()
        .is_none());
}

#[test]
fn query_group_mask_composes_with_exclusion_and_overlap_zero_cast() {
    use worm_engine::{CollisionGroups as G, QueryOptions as O};
    let mut w = World::new(1., V::zero()).unwrap();
    let a = w.insert_static(V::zero(), 1., 0.).unwrap();
    let b = w.insert_dynamic(V::zero(), 1., 1., 0.).unwrap();
    let p = w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
    w.set_body_collision_groups(a, G::NONE).unwrap();
    w.set_body_collision_groups(b, G::new(4, 2)).unwrap();
    w.set_plane_collision_groups(p, G::new(4, 2)).unwrap();
    let mut options = O {
        groups: Some(G::new(2, 4)),
        ..O::default()
    };
    let before = w.snapshot_bytes();
    let hits = w
        .overlap_sphere_with_options(V::zero(), 0., options)
        .unwrap();
    assert_eq!(
        hits.iter().map(|h| h.collider).collect::<Vec<_>>(),
        vec![ColliderId::Body(b), ColliderId::Plane(p)]
    );
    let hit = w
        .sphere_cast_with_options(V::zero(), 0., V::new(1., 0., 0.), 0., options)
        .unwrap()
        .unwrap();
    assert_eq!(hit.collider, hits[0].collider);
    options.targets.exclude = Some(ColliderId::Body(b));
    assert_eq!(
        w.overlap_sphere_with_options(V::zero(), 0., options)
            .unwrap()[0]
            .collider,
        ColliderId::Plane(p)
    );
    assert_eq!(before, w.snapshot_bytes());
}

#[test]
fn query_options_do_not_bypass_invalid_input_checks() {
    use worm_engine::{CollisionGroups as G, QueryOptions as O};
    let w = World::new(1., V::zero()).unwrap();
    let options = O {
        groups: Some(G::NONE),
        ..O::default()
    };
    assert_eq!(
        w.overlap_sphere_with_options(V::zero(), -1., options)
            .unwrap_err(),
        PhysicsError::InvalidQuery
    );
    assert_eq!(
        w.raycast_with_options(V::zero(), V::zero(), 1., options)
            .unwrap_err(),
        PhysicsError::InvalidQuery
    );
    assert_eq!(
        w.sphere_cast_with_options(V::zero(), 0., V::new(1., 0., 0.), f32::NAN, options)
            .unwrap_err(),
        PhysicsError::InvalidQuery
    );
}
