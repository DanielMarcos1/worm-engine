# Regression coverage matrix (0.27.2)

This matrix records behavioral contracts of the current CPU preview. It is
not a line-coverage claim. Every new release extends this matrix and runs all
previous tests before packaging. For bug fixes, add a reproduction and verify
it fails before the fix whenever feasible.

| Feature | Automated evidence |
| --- | --- |
| World creation, finite gravity, IDs, body/plane queries, rejected velocity changes | `world_id_queries_and_api_errors`, `invalid_inputs_and_overflow_do_not_poison_state`, `gravity_only_affects_dynamic_spheres` |
| Linear impulses and metadata | `impulse_is_mass_weighted_additive_and_does_not_teleport`, `impulse_errors_are_atomic_and_static_bodies_are_immutable`, `impulse_uses_wide_intermediate_when_final_velocity_is_finite` |
| No-force and zero-time drift fast paths | `zero_time_impact_preserves_unrelated_body_until_real_time_advances`, `zero_force_components_match_gravity_only_exactly` |
| World physical diagnostics | `diagnostics_counts_mass_momentum_and_center_of_mass`, `diagnostics_conservation_for_elastic_pair_and_loss_for_inelastic_pair`, `diagnostics_use_wide_products_for_extreme_finite_state` |
| One-tick force accumulation | `force_accumulates_for_one_tick_and_respects_mass_and_gravity`, `force_invalid_static_stale_and_clear_are_atomic`, `force_accumulator_is_preserved_on_failed_tick`, `force_accumulation_wider_than_f32_can_cancel`, `force_is_consumed_on_saturated_tick_with_full_initial_kick` |
| Wide gravity kick and rollback | `gravity_kick_can_cancel_a_wide_intermediate`, `unrepresentable_gravity_kick_rolls_back_all_bodies` |
| Timestep and per-body gravity control | `gravity_scale_supports_zero_reverse_and_amplified_gravity_without_scaling_force`, `timestep_and_gravity_scale_reject_invalid_inputs_atomically`, `timestep_changes_kick_and_event_chronology_for_next_step_only`, `scaled_gravity_can_disable_a_wide_kick_without_overflow` |
| Gravity controls and fixed timestep query | `gravity_can_change_between_ticks_without_mutating_velocity_immediately` |
| Mass/radius/restitution edits | `mass_edit_preserves_velocity_and_force_but_changes_next_acceleration`, `radius_edit_updates_query_and_zero_time_overlap_resolution`, `restitution_edits_change_next_plane_and_sphere_impulses`, `property_edits_reject_bad_values_and_stale_handles_atomically` |
| Instantaneous geometry edits | `teleport_changes_queries_immediately_but_not_velocity_or_pending_force`, `moved_static_sphere_can_create_overlap_recovered_at_zero_time`, `moved_plane_preserves_material_and_recovers_overlap`, `invalid_or_stale_geometry_changes_are_atomic` |
| Stable collider lifecycle | `remove_body_rejects_stale_handles_and_preserves_live_ids`, `removed_plane_stops_colliding_and_ids_stay_stable`, `deletion_does_not_renumber_simultaneous_collision_order`, `exhausted_identifier_counters_do_not_mutate_world` |
| Bounded snapshot decoding and mutation corpus | `snapshot_limits_reject_excess_live_counts_before_allocating`, `snapshot_bit_flip_corpus_rejects_or_roundtrips_exactly`, `snapshot_seeded_random_input_corpus_is_panic_free_and_canonical` |
| Reusable snapshot output | `snapshot_buffer_reuses_capacity_and_matches_canonical_bytes`, `snapshot_buffer_grows_from_empty_and_roundtrips_after_scene_growth`; replay example exercised explicitly |
| Versioned lossless snapshot | `snapshot_roundtrip_preserves_bits_and_replays_200_ticks`, `snapshot_rejects_all_truncations_unknown_version_and_trailing_data`, `snapshot_rejects_invalid_state_and_duplicate_handles`, `empty_snapshot_and_id_high_water_survive_roundtrip` |
| Symmetric physical contact groups | `group_masks_require_mutual_acceptance_and_omit_filtered_contacts`, `plane_contact_filter_can_be_reenabled_after_crossing`, `group_masks_are_symmetric_and_stale_handles_do_not_change_live_masks` |
| Static/static filtering | `overlapping_static_spheres_never_generate_dynamic_impacts` |
| Fixed timestep, gravity and rest | `gravity_only_affects_dynamic_spheres`, `inelastic_sphere_stays_on_floor_for_a_thousand_ticks`, `stationary_drift_keeps_state_but_does_not_skip_contacts` |
| Sphere CCD and TOI | `sphere_toi_matches_closed_form_and_is_symmetric` (256 analytic cases, pair reversal, co-motion, separation, short step), `sphere_toi_endpoints_overlap_and_invalid_arguments`, `crosses_world_without_tunnelling_along_z`, `long_grazing_sweeps_distinguish_hit_from_miss` |
| Sphere impulse and overlap response | `unequal_mass_bounce_conserves_momentum_and_energy`, `inelastic_sphere_pair_uses_lower_restitution`, `coincident_spheres_separate` |
| Infinite plane CCD, restitution and tangential velocity | `fast_sphere_bounces_off_elevated_floor_within_tick`, `oblique_inelastic_contact_preserves_tangential_motion`, `one_sided_plane_recovers_dynamic_overlap_and_ignores_static_bodies`, `invalid_planes_are_rejected` |
| Translational Coulomb friction | `plane_friction_caps_tangent_change_and_uses_smaller_coefficient`, `friction_can_stop_sliding_without_reversal_or_extra_impact`, `sphere_friction_conserves_momentum_and_reduces_tangent_energy`, `friction_is_opt_in_and_invalid_values_preserve_material`, `friction_decomposes_oblique_normal_and_tangent` |
| Low-speed restitution threshold | `threshold_suppresses_small_bounces_without_disabling_high_speed_restitution`, `threshold_applies_to_sphere_pair_even_with_tangential_motion`, `low_speed_threshold_allows_restitution_one_to_rest_under_gravity`, `threshold_rejects_invalid_input_without_changing_value` |
| Mixed contacts, endpoint ordering, replay | `earliest_hit_wins_across_collider_types`, `resolves_both_wall_contacts_at_exact_tick_end`, `simultaneous_pairs_repeat_in_same_build` |
| Lazy mixed-sweep links | `dynamic_link_scratch_is_lazy_and_reused_after_mixed_ticks`; both 200-scene oracles retained |
| Static-aware broad phase | `mixed_static_dynamic_sweep_matches_brute_force` (200 scenes), `static_dense_world_skips_primary_axis_static_static_work`, `mixed_sweep_keeps_static_candidates_on_both_sides_of_dynamic_body` |
| Adaptive swept AABB broad phase | `adaptive_sweep_matches_brute_force` (200 reproducible scenes), `sparse_scene_has_no_narrow_phase_pairs`, `sparse_vertical_and_depth_scenes_avoid_quadratic_axis_work` |
| Hypothetical endpoint beyond f32 | `wide_hypothetical_drift_is_not_overflow_if_plane_reflection_keeps_actual_path_finite`, `wide_hypothetical_drift_is_not_overflow_if_sphere_collision_keeps_actual_path_finite`, `true_wide_drift_overflow_is_still_transactional` |
| Numerical cancellation in drift, swept bounds and event time | `cancellation_at_sweep_end_cannot_hide_a_collision`, `cancellation_in_free_drift_preserves_small_representable_endpoint`, `plane_event_time_preserves_sub_ulp_remainder` |
| Wide contact geometry and translated plane | `translated_oblique_plane_preserves_local_clearance`, `elastic_pair_with_wide_relative_speed_can_swap_finite_velocities`, `overlap_correction_handles_radius_sum_wider_than_f32` |
| Adaptive analytical and force corpus | `adaptive_corridor_matches_unfolded_analytic_path` (128 reflected paths), `adaptive_forced_scenes_match_selected_strict_substeps` (32 scenes with pending forces) |
| Bounded adaptive strict stepping | `adaptive_retries_saturation_and_returns_only_committed_events`, `adaptive_easy_tick_uses_single_attempt_and_matches_strict`, `adaptive_bound_and_non_saturation_error_leave_state_unchanged` |
| Strict substep transactions | `strict_substeps_match_manual_smaller_ticks_with_constant_force`, `strict_substep_logs_report_full_tick_time_and_aggregate_work`, `strict_substeps_roll_back_earlier_success_when_later_kick_overflows`, `strict_substep_count_and_tiny_duration_validation_and_single_step_parity` |
| Full-tick transactional stepping | `strict_saturation_rolls_back_force_state_and_events_and_can_retry`, `strict_unlogged_step_rejects_saturation_but_ordinary_step_remains_partial`, `strict_step_accepts_exact_budget_if_no_more_contacts_and_preserves_overflow_error` |
| Event cap and atomic error handling | `event_budget_stops_before_advancing_through_obstacles`, `invalid_inputs_and_overflow_do_not_poison_state`, `unrepresentable_plane_reflection_rolls_back_the_tick` |
| Vector and elementary maths | `vector_operations_have_known_analytic_results`, `scalar_math_matches_elementary_identities` |
| Standalone legacy AABB utilities | `aabb_tests_include_touch_and_all_three_axes`, `aabb_negative_size_is_rejected` |
| Standalone legacy polygon utilities | `polygon_wraparound_edge_and_basic_legacy_sat`, `legacy_sat_rejects_too_few_vertices` |
| Standalone legacy components and force integration | `legacy_components_integrate_force_and_clear_it`, `legacy_body_rejects_zero_mass` |
| Reusable caller-owned event logs | `reusable_event_logs_match_allocating_api_and_retain_capacity`, `reusable_event_logs_clear_rejected_attempts_and_keep_rollback`, `reusable_event_logs_clear_on_numerical_error_after_earlier_impact` |
| Opt-in resolution event log | `resolution_log_has_chronological_stable_ids_and_matches_unlogged_step`, `saturation_logs_only_resolved_impacts_in_time_order`, `overlap_only_event_occurs_at_time_zero_and_empty_tick_has_no_events`, `failed_logged_tick_rolls_back_state`, `logged_tick_rolls_back_earlier_resolutions_if_a_later_one_overflows` |
| Transactional scratch buffers | `transactional_buffers_are_reused_across_success_and_error`, `scratch_reuse_does_not_restore_removed_bodies_or_share_cloned_state` |
| Current-scene raycast | `raycast_nearest_body_normal_and_nonunit_direction`, `raycast_tangent_and_zero_distance_overlap`, `raycast_plane_is_one_sided_and_ties_use_stable_ids`, `raycast_invalid_inputs_and_empty_scene`, `translated_oblique_plane_query_preserves_local_gap`, `raycast_distant_grazing_and_tiny_nonzero_direction` |
| Composable optional group query masks | `query_groups_select_mutually_allowed_bodies_and_planes_without_changing_legacy`, `query_group_mask_composes_with_exclusion_and_overlap_zero_cast`, `query_options_do_not_bypass_invalid_input_checks` |
| Filtered sphere casts | `sphere_cast_matches_analytic_contact_and_zero_radius_ray`, `sphere_cast_can_hit_when_center_ray_misses`, `sphere_cast_plane_clearance_includes_radius`, `query_filters_exclude_self_and_select_static_dynamic_or_none`, `sphere_cast_rejects_invalid_radius_and_does_not_change_state` |
| Filtered overlap query | `overlap_query_returns_stable_order_depth_and_normals`, `overlap_query_handles_coincident_centers_and_point_radius`, `overlap_filters_and_removed_ids_match_cast_semantics`, `overlap_query_rejects_invalid_inputs_and_handles_wide_radius_sum`, `overlap_query_agrees_with_zero_length_cast_for_first_target` |
| Opt-in bounded resting tolerance | `baseline_two_body_stack_exposes_event_budget_limit`, `tolerance_allows_a_two_sphere_stack_to_advance_with_bounded_penetration`, `tolerance_does_not_skip_high_speed_or_elastic_contacts`, `tolerance_is_capped_by_radius_and_rejects_invalid_input`, `rounding_margin_prevents_unsafe_deferral_at_large_coordinates` |
| Configurable event cap and stack diagnostic | `configurable_impact_budget_caps_log_and_reports_partial_tick`, `impact_budget_rejects_zero_and_unbounded_limits`, `configured_budget_allows_eight_sphere_stack_for_100_ticks` |
| Fair zero-time tie ordering | `fair_ties_cycle_only_at_zero_time`, `fair_zero_time_order_advances_sixteen_sphere_stack`, `fair_zero_time_events_are_deterministic_and_chronological` |
| CLI entry point and embedding | `cli_executes_the_native_ccd_demo`, README doctest; falling_ball and sparse examples executed explicitly |

## Release gate

- `cargo fmt --all --check`
- `cargo clippy --locked --all-targets -- -D warnings`
- `cargo clippy --locked --all-targets --features gpu-prototype -- -D warnings`
- `cargo test --locked --features gpu-prototype --lib workgroup_count_rounds_up_without_integer_overflow`
- `cargo test --locked --all-targets`
- `cargo test --locked --release --all-targets`
- `cargo test --locked --doc`
- `cargo run --locked --example falling_ball`
- `cargo run --locked --example replay`
- `cargo run --locked --release --example sparse`
- `cargo check --locked --features gpu-prototype`

CI config executes gates on Linux/Windows for CPU; GPU check is Linux only.
Hosted CI has not been run on this local branch.

## Explicit gaps and risk boundaries

The supported World API contains translation-only spheres/planes, not general
rigid bodies. The standalone legacy polygon SAT test proves only simple
axis-aligned overlap/separation, not arbitrary convex 3D SAT, minimum
translation vectors, containment or robustness with degenerate edges.
The legacy AABB and vector helpers lack extreme floating-point and invalid
parameter contracts; zero-length projection/angle can produce NaN. Legacy
components expose mutable parallel arrays and do not enforce invariants for
externally corrupted data. These modules are not used as World colliders.

The GPU prototype is compile-checked and its CPU dispatch-count arithmetic
is unit-tested. No GPU device, shader execution or
CPU/GPU parity test is claimed. Inactive source modules not exported by
`physics/mod.rs` are not built or tested. No cross-platform determinism,
dense-stack solver, rolling friction, angular inertia, or continuous convex solver
is claimed. The next regression priority is extreme/grazing TOI and contact geometry precision, then supported-solver contact scene tests.
