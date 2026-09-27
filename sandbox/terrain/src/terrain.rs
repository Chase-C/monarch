use std::collections::{HashMap, HashSet};

use glam::{DVec3, Vec3};

pub const SIZE: i64 = 16;
pub type Key = [i64; 3];
const HALO: usize = SIZE as usize + 3;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub position: [f32; 4],
    pub normal: [f32; 4],
}

pub fn chunk_at(p: DVec3) -> Key {
    p.to_array().map(|v| (v.floor() as i64).div_euclid(SIZE))
}

pub fn origin(key: Key) -> DVec3 {
    DVec3::from_array(key.map(|v| v as f64 * SIZE as f64))
}

fn owner(p: Key) -> (Key, Key) {
    (p.map(|v| v.div_euclid(SIZE)), p.map(|v| v.rem_euclid(SIZE)))
}

fn hash(
    x: i64,
    z: i64,
) -> f64 {
    let mut n = (x as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ (z as u64).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    (n ^ (n >> 31)) as f64 / u64::MAX as f64 * 2.0 - 1.0
}

fn noise(
    x: f64,
    z: f64,
) -> f64 {
    let ix = x.floor() as i64;
    let iz = z.floor() as i64;
    let smooth = |t: f64| t * t * (3.0 - 2.0 * t);
    let u = smooth(x - ix as f64);
    let v = smooth(z - iz as f64);
    let a = hash(ix, iz) * (1.0 - u) + hash(ix + 1, iz) * u;
    let b = hash(ix, iz + 1) * (1.0 - u) + hash(ix + 1, iz + 1) * u;
    a * (1.0 - v) + b * v
}

const BASE_HEIGHT: f64 = 8.0;
const AMPLITUDES: [f64; 3] = [18.0, 6.0, 1.5];

fn height(
    x: f64,
    z: f64,
) -> f64 {
    BASE_HEIGHT
        + AMPLITUDES[0] * noise(x / 75.0, z / 75.0)
        + AMPLITUDES[1] * noise(x / 27.0, z / 27.0)
        + AMPLITUDES[2] * noise(x / 9.0, z / 9.0)
}

fn base(p: Key) -> f32 {
    (height(p[0] as f64, p[2] as f64) - p[1] as f64) as f32
}

/// Procedural voxels plus chunk-owned sparse overrides. Each lattice sample has
/// exactly one owner, including at negative coordinates and shared mesh borders.
#[derive(Default)]
pub struct World {
    edits: HashMap<Key, HashMap<Key, f32>>,
}

impl World {
    pub fn sample(
        &self,
        p: Key,
    ) -> f32 {
        self.edited(p).unwrap_or_else(|| base(p))
    }

    fn edited(
        &self,
        p: Key,
    ) -> Option<f32> {
        let (chunk, local) = owner(p);
        self.edits.get(&chunk).and_then(|c| c.get(&local)).copied()
    }

    /// Jobs copy only the edited chunks intersecting this mesh's sample halo,
    /// never the entire edit history and never mutable data shared with input.
    pub fn snapshot(
        &self,
        key: Key,
    ) -> Self {
        let mut edits = HashMap::new();
        for z in -1..=1 {
            for y in -1..=1 {
                for x in -1..=1 {
                    let neighbor = [key[0] + x, key[1] + y, key[2] + z];
                    if let Some(values) = self.edits.get(&neighbor) {
                        edits.insert(neighbor, values.clone());
                    }
                }
            }
        }
        Self { edits }
    }

    /// A conservative procedural bound, not a vertical world limit. Any nearby
    /// edits disable this shortcut, so underground cavities/floating edits load.
    pub fn may_have_surface(
        &self,
        key: Key,
    ) -> bool {
        let y = origin(key).y;
        let amplitude: f64 = AMPLITUDES.iter().sum();
        if y <= BASE_HEIGHT + amplitude && y + SIZE as f64 >= BASE_HEIGHT - amplitude {
            return true;
        }
        if self.edits.is_empty() {
            return false;
        }
        for z in -1..=1 {
            for y in -1..=1 {
                for x in -1..=1 {
                    if self.edits.contains_key(&[key[0] + x, key[1] + y, key[2] + z]) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn density(
        &self,
        p: DVec3,
    ) -> f32 {
        let low = p.floor();
        let f = (p - low).as_vec3();
        let low = low.to_array().map(|v| v as i64);
        let mut value = 0.0;
        for z in 0..2 {
            for y in 0..2 {
                for x in 0..2 {
                    let w = Vec3::new(
                        if x == 0 { 1.0 - f.x } else { f.x },
                        if y == 0 { 1.0 - f.y } else { f.y },
                        if z == 0 { 1.0 - f.z } else { f.z },
                    );
                    value += self.sample([low[0] + x, low[1] + y, low[2] + z]) * w.x * w.y * w.z;
                }
            }
        }
        value
    }

    pub fn raycast(
        &self,
        eye: DVec3,
        direction: DVec3,
        reach: f64,
    ) -> Option<DVec3> {
        let mut previous = self.density(eye);
        let step = 0.25;
        for i in 1..=(reach / step) as usize {
            let distance = i as f64 * step;
            let value = self.density(eye + direction * distance);
            if (value > 0.0) != (previous > 0.0) {
                let mut lo = distance - step;
                let mut hi = distance;
                for _ in 0..10 {
                    let mid = (lo + hi) * 0.5;
                    if (self.density(eye + direction * mid) > 0.0) == (previous > 0.0) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                return Some(eye + direction * ((lo + hi) * 0.5));
            }
            previous = value;
        }
        None
    }

    /// Positive strength adds material; negative strength carves it away.
    pub fn brush(
        &mut self,
        center: DVec3,
        radius: f64,
        strength: f32,
    ) -> HashSet<Key> {
        assert!(radius.is_finite() && radius > 0.0 && strength.is_finite());
        let min = (center - DVec3::splat(radius)).floor().to_array().map(|v| v as i64);
        let max = (center + DVec3::splat(radius)).ceil().to_array().map(|v| v as i64);
        let mut dirty = HashSet::new();
        for z in min[2]..=max[2] {
            for y in min[1]..=max[1] {
                for x in min[0]..=max[0] {
                    let p = [x, y, z];
                    let distance = DVec3::new(x as f64, y as f64, z as f64).distance(center);
                    if distance >= radius {
                        continue;
                    }
                    let t = (1.0 - distance / radius) as f32;
                    let value = self.sample(p) + strength * t * t * (3.0 - 2.0 * t);
                    let (chunk, local) = owner(p);
                    self.edits.entry(chunk).or_default().insert(local, value);
                    // A mesh reads [-1, SIZE+1] for central-difference normals.
                    let lo = p.map(|v| (v - 2).div_euclid(SIZE));
                    let hi = p.map(|v| (v + 1).div_euclid(SIZE));
                    for cz in lo[2]..=hi[2] {
                        for cy in lo[1]..=hi[1] {
                            for cx in lo[0]..=hi[0] {
                                dirty.insert([cx, cy, cz]);
                            }
                        }
                    }
                }
            }
        }
        dirty
    }

    pub fn mesh(
        &self,
        key: Key,
    ) -> Vec<Vertex> {
        if !self.may_have_surface(key) {
            return Vec::new();
        }
        let start = key.map(|v| v * SIZE);
        let index = |x: usize, y: usize, z: usize| (z * HALO + y) * HALO + x;
        // The initial field is a height function: evaluate it once per column,
        // rather than repeating its noise calculation for every Y sample.
        let heights: Vec<_> = (0..HALO)
            .flat_map(|z| {
                (0..HALO).map(move |x| height((start[0] + x as i64 - 1) as f64, (start[2] + z as i64 - 1) as f64))
            })
            .collect();
        let mut samples = vec![0.0; HALO * HALO * HALO];
        for z in 0..HALO {
            for y in 0..HALO {
                for x in 0..HALO {
                    let p = [
                        start[0] + x as i64 - 1,
                        start[1] + y as i64 - 1,
                        start[2] + z as i64 - 1,
                    ];
                    samples[index(x, y, z)] = self.edited(p).unwrap_or((heights[z * HALO + x] - p[1] as f64) as f32);
                }
            }
        }
        let get = |x, y, z| samples[index(x, y, z)];
        let mut mesh = Vec::new();
        const CORNERS: [[usize; 3]; 8] = [
            [0, 0, 0],
            [1, 0, 0],
            [1, 1, 0],
            [0, 1, 0],
            [0, 0, 1],
            [1, 0, 1],
            [1, 1, 1],
            [0, 1, 1],
        ];
        // Consistent body diagonal gives identical triangulation on chunk faces.
        const TETS: [[usize; 4]; 6] = [
            [0, 1, 2, 6],
            [0, 2, 3, 6],
            [0, 3, 7, 6],
            [0, 7, 4, 6],
            [0, 4, 5, 6],
            [0, 5, 1, 6],
        ];
        for z in 1..=SIZE as usize {
            for y in 1..=SIZE as usize {
                for x in 1..=SIZE as usize {
                    let values = CORNERS.map(|[dx, dy, dz]| get(x + dx, y + dy, z + dz));
                    if values.iter().all(|v| *v > 0.0) || values.iter().all(|v| *v <= 0.0) {
                        continue;
                    }
                    let positions = CORNERS
                        .map(|[dx, dy, dz]| Vec3::new((x + dx - 1) as f32, (y + dy - 1) as f32, (z + dz - 1) as f32));
                    let normals = CORNERS.map(|[dx, dy, dz]| {
                        let (a, b, c) = (x + dx, y + dy, z + dz);
                        Vec3::new(
                            get(a - 1, b, c) - get(a + 1, b, c),
                            get(a, b - 1, c) - get(a, b + 1, c),
                            get(a, b, c - 1) - get(a, b, c + 1),
                        )
                    });
                    for tet in TETS {
                        polygonize(
                            tet.map(|i| positions[i]),
                            tet.map(|i| values[i]),
                            tet.map(|i| normals[i]),
                            &mut mesh,
                        );
                    }
                }
            }
        }
        mesh
    }
}

fn polygonize(
    p: [Vec3; 4],
    d: [f32; 4],
    n: [Vec3; 4],
    mesh: &mut Vec<Vertex>,
) {
    let mut inside = [0; 4];
    let mut outside = [0; 4];
    let (mut count, mut out_count) = (0, 0);
    for (i, density) in d.iter().enumerate() {
        if *density > 0.0 {
            inside[count] = i;
            count += 1;
        } else {
            outside[out_count] = i;
            out_count += 1;
        }
    }
    let edge = |mut a: usize, mut b: usize| {
        // Evaluate shared edges in the same direction for bit-stable borders.
        if p[a].to_array() > p[b].to_array() {
            std::mem::swap(&mut a, &mut b);
        }
        let t = d[a] / (d[a] - d[b]);
        (p[a].lerp(p[b], t), n[a].lerp(n[b], t).normalize_or_zero())
    };
    let mut triangle = |a: (Vec3, Vec3), mut b: (Vec3, Vec3), mut c: (Vec3, Vec3)| {
        let face = (b.0 - a.0).cross(c.0 - a.0);
        if face.length_squared() < 1e-12 {
            return;
        }
        if face.dot(a.1 + b.1 + c.1) < 0.0 {
            std::mem::swap(&mut b, &mut c);
        }
        for (position, normal) in [a, b, c] {
            mesh.push(Vertex {
                position: position.extend(1.0).to_array(),
                normal: normal.extend(0.0).to_array(),
            });
        }
    };
    match count {
        1 => triangle(
            edge(inside[0], outside[0]),
            edge(inside[0], outside[1]),
            edge(inside[0], outside[2]),
        ),
        3 => triangle(
            edge(outside[0], inside[0]),
            edge(outside[0], inside[1]),
            edge(outside[0], inside[2]),
        ),
        2 => {
            let a = edge(inside[0], outside[0]);
            let b = edge(inside[0], outside[1]);
            let c = edge(inside[1], outside[0]);
            let d = edge(inside[1], outside[1]);
            triangle(a, b, c);
            triangle(b, d, c);
        },
        _ => {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_snapshots_are_local_and_immutable() {
        let mut world = World::default();
        world.brush(DVec3::ZERO, 2.0, -5.0);
        world.brush(DVec3::splat(10_000.0), 2.0, 5.0);
        let snapshot = world.snapshot([0, 0, 0]);
        let before = world.sample([0, 0, 0]);
        let halo_before = world.sample([-1, 0, 0]);
        assert!(snapshot.edits.len() < world.edits.len());
        world.brush(DVec3::ZERO, 2.0, -5.0);
        assert_eq!(snapshot.sample([0, 0, 0]), before);
        assert_ne!(snapshot.sample([0, 0, 0]), world.sample([0, 0, 0]));
        assert_eq!(snapshot.sample([-1, 0, 0]), halo_before);
    }

    #[test]
    fn surface_bounds_never_skip_edits_above_or_below_ground() {
        let mut world = World::default();
        for (y, strength) in [(-800.0, -1000.0), (800.0, 1000.0)] {
            let center = DVec3::new(4.0, y + 4.0, 4.0);
            let key = chunk_at(center);
            assert!(!world.may_have_surface(key));
            world.brush(center, 4.0, strength);
            assert!(world.may_have_surface(key));
            assert!(!world.mesh(key).is_empty());
        }
    }

    #[test]
    fn negative_coordinates_have_canonical_owners() {
        assert_eq!(owner([-1, -16, -17]), ([-1, -1, -2], [15, 0, 15]));
        assert_eq!(chunk_at(DVec3::new(-0.1, 16.0, -16.1)), [-1, 1, -2]);
    }

    #[test]
    fn brush_dirties_both_sides_and_preserves_edits_between_meshes() {
        let mut world = World::default();
        let p = [0, 0, 0];
        let before = world.sample(p);
        let dirty = world.brush(DVec3::ZERO, 2.0, -5.0);
        for x in -1..=0 {
            for y in -1..=0 {
                for z in -1..=0 {
                    assert!(dirty.contains(&[x, y, z]));
                }
            }
        }
        assert_eq!(world.sample(p), before - 5.0);
        let mesh = world.mesh([0, 0, 0]);
        drop(world.mesh([20, 20, 20]));
        let again = world.mesh([0, 0, 0]);
        assert_eq!(mesh.len(), again.len());
        assert!(
            mesh.iter()
                .zip(again)
                .all(|(a, b)| a.position == b.position && a.normal == b.normal)
        );
        world.brush(DVec3::ZERO, 2.0, 5.0);
        assert!((world.sample(p) - before).abs() < 1e-5);
    }

    #[test]
    fn gradient_halo_is_invalidated() {
        let mut world = World::default();
        let dirty = world.brush(DVec3::new(17.0, 8.0, 8.0), 0.5, 1.0);
        assert!(dirty.contains(&[0, 0, 0]));
        assert!(dirty.contains(&[1, 0, 0]));
    }

    #[test]
    fn mesh_is_finite_and_shared_faces_match_after_editing() {
        let mut world = World::default();
        world.brush(DVec3::new(0.0, -13.0, 8.0), 4.0, -8.0);
        let left = world.mesh([-1, -1, 0]);
        let right = world.mesh([0, -1, 0]);
        let face = |mesh: &[Vertex], x: f32| {
            let mut values: Vec<_> = mesh
                .iter()
                .filter(|v| (v.position[0] - x).abs() < 1e-5)
                .map(|v| {
                    [v.position[1], v.position[2], v.normal[0], v.normal[1], v.normal[2]]
                        .map(|f| (f * 10000.0).round() as i32)
                })
                .collect();
            values.sort();
            values.dedup();
            values
        };
        assert!(!face(&left, 16.0).is_empty());
        assert_eq!(face(&left, 16.0), face(&right, 0.0));
        for v in left.iter().chain(&right) {
            assert!(v.position.iter().chain(&v.normal).all(|f| f.is_finite()));
            assert!((Vec3::from_array(v.normal[..3].try_into().unwrap()).length() - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn carved_cavity_has_matching_seams_on_all_three_axes() {
        let mut world = World::default();
        let center = DVec3::new(0.0, -32.0, 0.0);
        assert!(world.density(center) > 0.0);
        world.brush(center, 6.0, -100.0);
        assert!(world.density(center) < 0.0);
        for axis in 0..3 {
            let right_key = [0, -2, 0];
            let mut left_key = right_key;
            left_key[axis] -= 1;
            let face = |key, boundary: f32| {
                world
                    .mesh(key)
                    .into_iter()
                    .filter(|v| (v.position[axis] - boundary).abs() < 1e-6)
                    .map(|mut v| {
                        v.position[axis] = 0.0;
                        v
                    })
                    .collect::<Vec<_>>()
            };
            let left = face(left_key, SIZE as f32);
            let right = face(right_key, 0.0);
            assert!(!left.is_empty());
            for (a, b) in [(&left, &right), (&right, &left)] {
                assert!(
                    a.iter()
                        .all(|v| b.iter().any(|w| v.position == w.position && v.normal == w.normal)),
                    "axis {axis}"
                );
            }
        }
        assert!(world.raycast(center, DVec3::X, 10.0).is_some());
    }

    #[test]
    fn distant_chunks_use_local_vertices_and_keep_edits() {
        let mut world = World::default();
        let key = [1_000_000_000, 0, -1_000_000_000];
        let p = origin(key) + DVec3::splat(4.0);
        let sample = p.to_array().map(|v| v as i64);
        let before = world.sample(sample);
        world.brush(p, 3.0, 12.0);
        assert_eq!(world.sample(sample), before + 12.0);
        for v in world.mesh(key) {
            assert!(v.position[..3].iter().all(|p| (0.0..=SIZE as f32).contains(p)));
        }
        assert_eq!(chunk_at(p), key);
    }

    #[test]
    fn ray_finds_surface_and_respects_reach() {
        let world = World::default();
        let eye = DVec3::new(0.0, 40.0, 0.0);
        let hit = world.raycast(eye, -DVec3::Y, 100.0).unwrap();
        assert!(world.density(hit).abs() < 0.001);
        assert!(world.raycast(eye, DVec3::Y, 20.0).is_none());
        assert!(world.raycast(eye, -DVec3::Y, 1.0).is_none());
        assert!(world.mesh([0, 100, 0]).is_empty());
        assert!(world.mesh([0, -100, 0]).is_empty());
    }
}
