use std::collections::HashMap;

use glam::Vec3;

use crate::terrain::{SIZE, Vertex};

/// Lock every boundary vertex. Neighboring chunks can select different levels
/// without changing the positions, normals, or segmentation of their shared face.
pub fn simplify(
    vertices: Vec<Vertex>,
    level: u8,
) -> Vec<Vertex> {
    assert!(level <= 3);
    if level == 0 {
        return vertices;
    }
    let spacing = (1 << level) as f32;
    let cluster = |v: &Vertex| -> Option<[i32; 3]> {
        let p = &v.position[..3];
        if p.iter().any(|&v| v <= 0.0 || v >= SIZE as f32) {
            return None;
        }
        Some([p[0], p[1], p[2]].map(|v| (v / spacing).floor() as i32))
    };
    let mut clusters: HashMap<[i32; 3], (Vec3, Vec3, usize)> = HashMap::new();
    for vertex in &vertices {
        if let Some(key) = cluster(vertex) {
            let entry = clusters.entry(key).or_default();
            entry.0 += Vec3::from_array(vertex.position[..3].try_into().unwrap());
            entry.1 += Vec3::from_array(vertex.normal[..3].try_into().unwrap());
            entry.2 += 1;
        }
    }
    let mut output = Vec::with_capacity(vertices.len() / 2);
    for triangle in vertices.chunks_exact(3) {
        let mut triangle: [Vertex; 3] = triangle.try_into().unwrap();
        for vertex in &mut triangle {
            if let Some(key) = cluster(vertex) {
                let (position, normal, count) = clusters[&key];
                vertex.position = (position / count as f32).extend(1.0).to_array();
                vertex.normal = normal.try_normalize().unwrap_or(Vec3::Y).extend(0.0).to_array();
            }
        }
        let [a, b, c] = triangle.map(|v| Vec3::from_array(v.position[..3].try_into().unwrap()));
        let face = (b - a).cross(c - a);
        if face.length_squared() < 1e-12 {
            continue;
        }
        let normal: Vec3 = triangle
            .iter()
            .map(|v| Vec3::from_array(v.normal[..3].try_into().unwrap()))
            .sum();
        if face.dot(normal) < 0.0 {
            triangle.swap(1, 2);
        }
        output.extend(triangle);
    }
    output
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;
    use crate::terrain::World;

    #[test]
    fn distant_levels_reduce_triangles_and_keep_finite_geometry() {
        let world = World::default();
        let full = world.mesh([0, 0, 1]);
        assert!(!full.is_empty());
        for level in 1..=3 {
            let mesh = simplify(full.clone(), level);
            assert!(
                mesh.len() < full.len() / 2,
                "level {level}: {} vs {}",
                mesh.len(),
                full.len()
            );
            for vertex in mesh {
                assert!(vertex.position.iter().chain(&vertex.normal).all(|f| f.is_finite()));
                let normal = Vec3::from_array(vertex.normal[..3].try_into().unwrap());
                assert!((normal.length() - 1.0).abs() < 1e-4);
            }
        }
        let unchanged = simplify(full.clone(), 0);
        assert!(
            full.iter()
                .zip(unchanged)
                .all(|(a, b)| a.position == b.position && a.normal == b.normal)
        );
    }

    #[test]
    fn simplified_heightfield_has_no_holes() {
        let world = World::default();
        for x in (-8..=8).step_by(4) {
            for z in (-8..=8).step_by(4) {
                let mesh: Vec<_> = (-2..=2).flat_map(|y| simplify(world.mesh([x, y, z]), 3)).collect();
                for sx in 0..16 {
                    for sz in 0..16 {
                        let point = glam::Vec2::new(sx as f32 + 0.37, sz as f32 + 0.61);
                        let covered = mesh.chunks_exact(3).any(|triangle| {
                            let [a, b, c] = <[Vertex; 3]>::try_from(triangle)
                                .unwrap()
                                .map(|v| glam::Vec2::new(v.position[0], v.position[2]));
                            if (b - a).perp_dot(c - a).abs() < 1e-10 {
                                return false;
                            }
                            let signs = [
                                (b - a).perp_dot(point - a),
                                (c - b).perp_dot(point - b),
                                (a - c).perp_dot(point - c),
                            ];
                            signs.iter().all(|v| *v >= 0.0) || signs.iter().all(|v| *v <= 0.0)
                        });
                        assert!(covered, "hole in tile {x},{z} at {point}");
                    }
                }
            }
        }
    }

    #[test]
    fn mixed_levels_preserve_edited_boundary_edges_on_every_axis() {
        let mut world = World::default();
        world.brush(DVec3::new(0.0, -32.0, 0.0), 6.0, -100.0);
        for axis in 0..3 {
            let right = [0, -2, 0];
            let mut left = right;
            left[axis] -= 1;
            let edges = |mesh: Vec<Vertex>, boundary: f32| {
                let mut edges = Vec::new();
                for triangle in mesh.chunks_exact(3) {
                    for i in 0..3 {
                        let a = triangle[i];
                        let b = triangle[(i + 1) % 3];
                        if a.position[axis] != boundary || b.position[axis] != boundary {
                            continue;
                        }
                        let point = |mut v: Vertex| {
                            v.position[axis] = 0.0;
                            [
                                v.position[0],
                                v.position[1],
                                v.position[2],
                                v.normal[0],
                                v.normal[1],
                                v.normal[2],
                            ]
                            .map(f32::to_bits)
                        };
                        let mut edge = [point(a), point(b)];
                        edge.sort();
                        edges.push(edge);
                    }
                }
                edges.sort();
                edges.dedup();
                edges
            };
            let reference = edges(world.mesh(left), SIZE as f32);
            assert!(!reference.is_empty());
            for level in 0..=3 {
                assert_eq!(reference, edges(simplify(world.mesh(left), level), SIZE as f32));
                assert_eq!(reference, edges(simplify(world.mesh(right), level), 0.0));
            }
        }
    }
}
