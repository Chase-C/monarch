//! Stateless CPU scheduler and the exact procedural candidate sampler.
//!
//! Author leaves may schedule the same tile interval more than once. Their
//! half-open regions assign every root to exactly one leaf, preserving identities
//! across refinement at the cost of bounded duplicate candidate work near edges.

use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::scene::world::{Leaf, MAX_SIZE, MIN_SIZE, WORLD_MIN, World, bilinear};

pub const TILE_SIZE: f32 = 5.0;
pub const TILES_PER_AXIS: u32 = 20;
pub const CANDIDATES_PER_DENSITY: f32 = 25.0;
pub const MAX_CANDIDATES_PER_WORK: u32 = 32;
pub const MAX_VERTICES: u32 = 256;
pub const MAX_TRIANGLES: u32 = 256;

const DENSITY_FACTORS: [f32; 3] = [1.0, 0.5, 0.125];
const MAX_VIEW_DISTANCE: f32 = 140.0;

/// One mesh task workgroup. No generated plant records are retained.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct WorkRecord {
    /// Intersection min x/z and max x/z. Root ownership is half-open.
    pub region: [f32; 4],
    /// Density at SW, SE, NW, NE over `region`, after LOD reduction.
    pub field: [f32; 4],
    /// Size at SW, SE, NW, NE over `region`.
    pub size: [f32; 4],
    /// Tile index, stable layer seed, candidate start, species index.
    pub meta: [u32; 4],
    /// Candidate count, LOD tier, reserved, reserved.
    pub control: [u32; 4],
}

const _: () = assert!(std::mem::size_of::<WorkRecord>() == 80);

#[derive(Default, Debug)]
pub struct Selection {
    pub work: Vec<WorkRecord>,
    pub candidates: usize,
}

pub struct View {
    pub eye: Vec3,
    /// Maximum root-centered radius of the validated catalogue, including size and wind.
    pub radius: f32,
    pub view_projection: Mat4,
    pub culling: bool,
    pub forced_lod: Option<usize>,
}

pub mod reference {
    use super::*;

    pub const TILE_COUNT: u32 = TILES_PER_AXIS * TILES_PER_AXIS;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct CandidateSample {
        pub root: Vec2,
        pub threshold: f32,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct AcceptedSample {
        pub root: Vec2,
        pub size: f32,
    }

    /// Required integer avalanche; arithmetic intentionally wraps.
    pub fn hash_u32(mut n: u32) -> u32 {
        n ^= n >> 16;
        n = n.wrapping_mul(0x7feb_352d);
        n ^= n >> 15;
        n = n.wrapping_mul(0x846c_a68b);
        n ^= n >> 16;
        n
    }

    pub fn random_u32(n: u32) -> f32 {
        (hash_u32(n) >> 8) as f32 / 16_777_216.0
    }

    pub fn tile_seed(
        tile: u32,
        layer_seed: u32,
    ) -> u32 {
        hash_u32(tile ^ hash_u32(layer_seed))
    }

    /// Reconstructs the fixed root and equal-density-band threshold for a candidate.
    pub fn candidate_sample(
        tile: u32,
        layer_seed: u32,
        candidate: u32,
    ) -> CandidateSample {
        assert!(tile < TILE_COUNT, "tile index outside foliage world");
        let seed = tile_seed(tile, layer_seed);
        let base = candidate.wrapping_mul(3);
        let tile_x = tile % TILES_PER_AXIS;
        let tile_z = tile / TILES_PER_AXIS;
        CandidateSample {
            root: Vec2::new(
                WORLD_MIN + tile_x as f32 * TILE_SIZE + random_u32(seed ^ base) * TILE_SIZE,
                WORLD_MIN + tile_z as f32 * TILE_SIZE + random_u32(seed ^ base.wrapping_add(1)) * TILE_SIZE,
            ),
            threshold: (candidate as f32 + random_u32(seed ^ base.wrapping_add(2))) * (1.0 / CANDIDATES_PER_DENSITY),
        }
    }

    /// CPU reference for the task shader's region ownership and activation test.
    pub fn sample_work_candidate(
        work: &WorkRecord,
        candidate: u32,
    ) -> Option<AcceptedSample> {
        let start = work.meta[2];
        let end = start.checked_add(work.control[0]).expect("candidate interval overflow");
        if candidate < start || candidate >= end {
            return None;
        }
        let sample = candidate_sample(work.meta[0], work.meta[1], candidate);
        if sample.root.x < work.region[0]
            || sample.root.y < work.region[1]
            || sample.root.x >= work.region[2]
            || sample.root.y >= work.region[3]
        {
            return None;
        }
        let width = work.region[2] - work.region[0];
        let depth = work.region[3] - work.region[1];
        assert!(width > 0.0 && depth > 0.0);
        let uv = Vec2::new(
            (sample.root.x - work.region[0]) / width,
            (sample.root.y - work.region[1]) / depth,
        );
        let density = bilinear(work.field, uv);
        assert!(density.is_finite() && density >= 0.0, "invalid scheduled density");
        if sample.threshold >= density {
            return None;
        }
        let size = bilinear(work.size, uv);
        assert!(
            size.is_finite() && (MIN_SIZE..=MAX_SIZE).contains(&size),
            "invalid scheduled size"
        );
        Some(AcceptedSample {
            root: sample.root,
            size,
        })
    }
}

/// Rebuilds disposable work from the authoritative world.
pub fn select(
    world: &World,
    view: &View,
    selected: &mut Selection,
) {
    assert!(
        view.eye.is_finite() && view.radius.is_finite() && view.radius > 0.0,
        "view eye and catalogue radius must be valid"
    );
    if let Some(tier) = view.forced_lod {
        assert!(tier < DENSITY_FACTORS.len(), "forced LOD must be 0, 1, or 2");
    }
    selected.work.clear();
    selected.candidates = 0;

    let planes = frustum_planes(view.view_projection);
    world.for_each_leaf(|leaf| schedule_leaf(leaf, view, &planes, selected));
}

fn schedule_leaf(
    leaf: Leaf<'_>,
    view: &View,
    planes: &[Vec4; 6],
    selected: &mut Selection,
) {
    if leaf.layers.is_empty() {
        return;
    }
    let tile_min = ((leaf.min - Vec2::splat(WORLD_MIN)) / TILE_SIZE).floor().as_ivec2();
    let tile_max = ((leaf.max - Vec2::splat(WORLD_MIN)) / TILE_SIZE).ceil().as_ivec2();
    let x0 = tile_min.x.clamp(0, TILES_PER_AXIS as i32);
    let z0 = tile_min.y.clamp(0, TILES_PER_AXIS as i32);
    let x1 = tile_max.x.clamp(0, TILES_PER_AXIS as i32);
    let z1 = tile_max.y.clamp(0, TILES_PER_AXIS as i32);

    for tile_z in z0..z1 {
        for tile_x in x0..x1 {
            let tile_min = Vec2::new(
                WORLD_MIN + tile_x as f32 * TILE_SIZE,
                WORLD_MIN + tile_z as f32 * TILE_SIZE,
            );
            let tile_max = tile_min + Vec2::splat(TILE_SIZE);
            let region_min = leaf.min.max(tile_min);
            let region_max = leaf.max.min(tile_max);
            if region_min.x >= region_max.x || region_min.y >= region_max.y {
                continue;
            }
            let (region_center, region_extent) = conservative_bounds(region_min, region_max, view.radius);
            if view.culling && outside_frustum(region_center, region_extent, planes) {
                continue;
            }

            // Population reduction is a property of the stable generation tile,
            // never of an author leaf. Refining a field must not change LOD.
            let (tile_center, tile_extent) = conservative_bounds(tile_min, tile_max, view.radius);
            let tile_distance = ((view.eye - tile_center).abs() - tile_extent).max(Vec3::ZERO).length();
            let fade = 1.0 - smoothstep(100.0, MAX_VIEW_DISTANCE, tile_distance);
            if fade <= 0.0 {
                continue;
            }
            let tier = view.forced_lod.unwrap_or_else(|| choose_tier(tile_distance));
            let factor = DENSITY_FACTORS[tier] * fade;
            let tile = tile_x as u32 + TILES_PER_AXIS * tile_z as u32;

            for layer in leaf.layers {
                validate_layer(layer);
                let field =
                    restrict_field(layer.density, leaf.min, leaf.max, region_min, region_max).map(|v| v * factor);
                let max_density = field.into_iter().fold(0.0f32, f32::max);
                let bound = candidate_bound(max_density);
                if bound == 0 {
                    continue;
                }
                let size = restrict_field(layer.size, leaf.min, leaf.max, region_min, region_max);
                let mut start = 0u32;
                while start < bound {
                    let count = (bound - start).min(MAX_CANDIDATES_PER_WORK);
                    selected.work.push(WorkRecord {
                        region: [region_min.x, region_min.y, region_max.x, region_max.y],
                        field,
                        size,
                        meta: [tile, layer.seed, start, layer.species],
                        control: [count, tier as u32, 0, 0],
                    });
                    selected.candidates = selected
                        .candidates
                        .checked_add(count as usize)
                        .expect("scheduled candidate count overflow");
                    start = start.checked_add(count).expect("candidate interval overflow");
                }
            }
        }
    }
}

fn validate_layer(layer: &crate::scene::world::Layer) {
    assert!(
        layer.density.iter().all(|value| value.is_finite() && *value >= 0.0),
        "layer density must be finite and non-negative"
    );
    assert!(
        layer
            .size
            .iter()
            .all(|value| value.is_finite() && (MIN_SIZE..=MAX_SIZE).contains(value)),
        "layer size outside the supported authoring range"
    );
}

fn candidate_bound(max_density: f32) -> u32 {
    assert!(max_density.is_finite() && max_density >= 0.0);
    let scaled = max_density * CANDIDATES_PER_DENSITY;
    assert!(scaled.is_finite(), "candidate bound overflow");
    let bound = scaled.ceil();
    // `u32::MAX as f32` rounds up to 2^32, so compare in f64 against the
    // exclusive conversion limit rather than accepting that unrepresentable count.
    assert!((bound as f64) < 4_294_967_296.0, "candidate bound exceeds u32");
    bound as u32
}

fn smoothstep(
    low: f32,
    high: f32,
    value: f32,
) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn restrict_field(
    field: [f32; 4],
    source_min: Vec2,
    source_max: Vec2,
    region_min: Vec2,
    region_max: Vec2,
) -> [f32; 4] {
    let scale = source_max - source_min;
    let uv0 = (region_min - source_min) / scale;
    let uv1 = (region_max - source_min) / scale;
    [
        bilinear(field, uv0),
        bilinear(field, Vec2::new(uv1.x, uv0.y)),
        bilinear(field, Vec2::new(uv0.x, uv1.y)),
        bilinear(field, uv1),
    ]
}

fn conservative_bounds(
    min: Vec2,
    max: Vec2,
    radius: f32,
) -> (Vec3, Vec3) {
    // The analytic terrain is bounded by ±(1.3 + 0.45). Catalogue spheres cover
    // all supported static deformation, authored size and wind states.
    let low = Vec3::new(min.x - radius, -1.75 - radius, min.y - radius);
    let high = Vec3::new(max.x + radius, 1.75 + radius, max.y + radius);
    ((low + high) * 0.5, (high - low) * 0.5)
}

fn choose_tier(distance_to_bounds: f32) -> usize {
    if distance_to_bounds < 25.0 {
        0
    } else if distance_to_bounds < 70.0 {
        1
    } else {
        2
    }
}

pub fn frustum_planes(matrix: Mat4) -> [Vec4; 6] {
    let rows = matrix.transpose().to_cols_array_2d().map(Vec4::from_array);
    [
        rows[3] + rows[0],
        rows[3] - rows[0],
        rows[3] + rows[1],
        rows[3] - rows[1],
        rows[2],
        rows[3] - rows[2],
    ]
}

pub fn outside_frustum(
    center: Vec3,
    extent: Vec3,
    planes: &[Vec4; 6],
) -> bool {
    planes
        .iter()
        .any(|plane| plane.dot(center.extend(1.0)) + plane.truncate().abs().dot(extent) < 0.0)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{reference::*, *};
    use crate::scene::world::{BrushKind, Layer, World};

    fn view() -> View {
        View {
            eye: Vec3::new(0.0, 4.0, 0.0),
            radius: 8.0,
            view_projection: Mat4::IDENTITY,
            culling: false,
            forced_lod: Some(0),
        }
    }

    fn accepted(work: &[WorkRecord]) -> BTreeSet<(u32, u32)> {
        work.iter()
            .flat_map(|record| {
                let start = record.meta[2];
                (start..start + record.control[0]).filter_map(move |candidate| {
                    sample_work_candidate(record, candidate).map(|_| (record.meta[0], candidate))
                })
            })
            .collect()
    }

    #[test]
    fn work_layout_matches_gpu_contract() {
        assert_eq!(std::mem::size_of::<WorkRecord>(), 80);
        assert_eq!(std::mem::offset_of!(WorkRecord, field), 16);
        assert_eq!(std::mem::offset_of!(WorkRecord, size), 32);
        assert_eq!(std::mem::offset_of!(WorkRecord, meta), 48);
        assert_eq!(std::mem::offset_of!(WorkRecord, control), 64);
    }

    #[test]
    fn constant_density_sampler_has_expected_statistics() {
        let density = 4.37f32;
        let bound = candidate_bound(density);
        let mut count = 0usize;
        for tile in 0..TILE_COUNT {
            for candidate in 0..bound {
                count += usize::from(candidate_sample(tile, 0x1234_5678, candidate).threshold < density);
            }
        }
        let expected = density * TILE_SIZE * TILE_SIZE * TILE_COUNT as f32;
        assert!((count as f32 - expected).abs() < 80.0, "{count} versus {expected}");
    }

    #[test]
    fn lower_density_is_an_exact_subset() {
        for tile in 0..TILE_COUNT {
            let low: BTreeSet<_> = (0..candidate_bound(3.25))
                .filter(|candidate| candidate_sample(tile, 77, *candidate).threshold < 3.25)
                .collect();
            let high: BTreeSet<_> = (0..candidate_bound(8.5))
                .filter(|candidate| candidate_sample(tile, 77, *candidate).threshold < 8.5)
                .collect();
            assert!(low.is_subset(&high));
        }
    }

    #[test]
    fn refinement_preserves_roots_and_acceptance() {
        let tile = 210;
        let layer_seed = 99;
        let whole_field = [2.0, 8.0, 5.0, 11.0];
        let whole_size = [0.5, 1.0, 1.5, 2.0];
        let region = [-0.0, 0.0, 5.0, 5.0];
        let make = |region: [f32; 4], field: [f32; 4], size: [f32; 4]| {
            let bound = candidate_bound(field.into_iter().fold(0.0f32, f32::max));
            (0..bound)
                .step_by(MAX_CANDIDATES_PER_WORK as usize)
                .map(|start| WorkRecord {
                    region,
                    field,
                    size,
                    meta: [tile, layer_seed, start, 17],
                    control: [(bound - start).min(MAX_CANDIDATES_PER_WORK), 0, 0, 0],
                })
                .collect::<Vec<_>>()
        };
        let whole = make(region, whole_field, whole_size);
        let west_field = restrict_field(
            whole_field,
            Vec2::ZERO,
            Vec2::splat(5.0),
            Vec2::ZERO,
            Vec2::new(2.5, 5.0),
        );
        let east_field = restrict_field(
            whole_field,
            Vec2::ZERO,
            Vec2::splat(5.0),
            Vec2::new(2.5, 0.0),
            Vec2::splat(5.0),
        );
        let west_size = restrict_field(
            whole_size,
            Vec2::ZERO,
            Vec2::splat(5.0),
            Vec2::ZERO,
            Vec2::new(2.5, 5.0),
        );
        let east_size = restrict_field(
            whole_size,
            Vec2::ZERO,
            Vec2::splat(5.0),
            Vec2::new(2.5, 0.0),
            Vec2::splat(5.0),
        );
        let mut split = make([0.0, 0.0, 2.5, 5.0], west_field, west_size);
        split.extend(make([2.5, 0.0, 5.0, 5.0], east_field, east_size));
        assert_eq!(accepted(&whole), accepted(&split));
    }

    #[test]
    fn sampler_matches_stable_contract_vectors() {
        assert_eq!(hash_u32(0), 0);
        assert_eq!(hash_u32(1), 0x6889_90c0);
        assert_eq!(hash_u32(0x1234_5678), 0xf5e7_1c96);
        let sample = candidate_sample(210, 99, 300);
        assert_eq!(sample.root.x.to_bits(), 0x4056_9bd6);
        assert_eq!(sample.root.y.to_bits(), 0x409b_8c09);
        assert_eq!(sample.threshold.to_bits(), 0x4140_8f67);
    }

    #[test]
    fn automatic_lod_and_fade_are_invariant_under_author_refinement() {
        let density = [2.0, 8.0, 5.0, 11.0];
        let size = [0.5, 1.0, 1.5, 2.0];
        let layer = Layer {
            species: 17,
            seed: 99,
            density,
            size,
        };
        let view = View {
            eye: Vec3::new(0.0, 4.0, 120.0),
            radius: 8.0,
            view_projection: Mat4::IDENTITY,
            culling: false,
            forced_lod: None,
        };
        let planes = frustum_planes(view.view_projection);
        let mut whole = Selection::default();
        schedule_leaf(
            Leaf {
                min: Vec2::ZERO,
                max: Vec2::splat(5.0),
                layers: std::slice::from_ref(&layer),
            },
            &view,
            &planes,
            &mut whole,
        );

        let west = Layer {
            density: restrict_field(density, Vec2::ZERO, Vec2::splat(5.0), Vec2::ZERO, Vec2::new(2.5, 5.0)),
            size: restrict_field(size, Vec2::ZERO, Vec2::splat(5.0), Vec2::ZERO, Vec2::new(2.5, 5.0)),
            ..layer.clone()
        };
        let east = Layer {
            density: restrict_field(
                density,
                Vec2::ZERO,
                Vec2::splat(5.0),
                Vec2::new(2.5, 0.0),
                Vec2::splat(5.0),
            ),
            size: restrict_field(
                size,
                Vec2::ZERO,
                Vec2::splat(5.0),
                Vec2::new(2.5, 0.0),
                Vec2::splat(5.0),
            ),
            ..layer
        };
        let mut split = Selection::default();
        for (min, max, layer) in [
            (Vec2::ZERO, Vec2::new(2.5, 5.0), &west),
            (Vec2::new(2.5, 0.0), Vec2::splat(5.0), &east),
        ] {
            schedule_leaf(
                Leaf {
                    min,
                    max,
                    layers: std::slice::from_ref(layer),
                },
                &view,
                &planes,
                &mut split,
            );
        }

        assert!(whole.work.iter().all(|work| work.control[1] == 2));
        assert!(split.work.iter().all(|work| work.control[1] == 2));
        assert_eq!(accepted(&whole.work), accepted(&split.work));
    }

    #[test]
    fn scheduler_supports_more_than_256_candidates_and_dynamic_species() {
        let mut world = World::new();
        world.brush(Vec2::ZERO, 4.0, BrushKind::Species(9001));
        world.brush(Vec2::ZERO, 4.0, BrushKind::Species(9001));
        let mut selection = Selection::default();
        select(&world, &view(), &mut selection);
        let records: Vec<_> = selection.work.iter().filter(|record| record.meta[3] == 9001).collect();
        assert!(!records.is_empty());
        assert!(records.iter().all(|record| record.control[0] <= 32));
        assert!(records.iter().any(|record| record.meta[2] >= 256));
    }

    #[test]
    fn scheduled_region_fields_interpolate_original_leaf() {
        let world = World::new();
        let mut selection = Selection::default();
        select(&world, &view(), &mut selection);
        let work = selection
            .work
            .iter()
            .find(|work| work.meta[3] == 0 && work.meta[0] == 0)
            .unwrap();
        let center = Vec2::new(
            (work.region[0] + work.region[2]) * 0.5,
            (work.region[1] + work.region[3]) * 0.5,
        );
        let expected = world.sample(center, 0).unwrap().0;
        assert!((bilinear(work.field, Vec2::splat(0.5)) - expected).abs() < 1e-5);
    }
}
