//! Sparse authoring data for procedural foliage populations.
//!
//! The quadtree stores bilinear density and size fields.  It never stores generated
//! plants: candidate identities come from generation tiles and stable layer seeds.

use glam::Vec2;

pub const WORLD_MIN: f32 = -50.0;
pub const WORLD_MAX: f32 = 50.0;
pub const WORLD_SIZE: f32 = WORLD_MAX - WORLD_MIN;
pub const MAX_AUTHOR_DEPTH: u8 = 7;
pub const MIN_AUTHOR_SIZE: f32 = WORLD_SIZE / (1u32 << MAX_AUTHOR_DEPTH) as f32;

const BRUSH_DENSITY: f32 = 6.0;
pub const MIN_SIZE: f32 = 0.25;
pub const MAX_SIZE: f32 = 2.0;

/// One independently sampled, spatially varying population.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub species: u32,
    pub seed: u32,
    /// South-west, south-east, north-west, north-east.
    pub density: [f32; 4],
    /// South-west, south-east, north-west, north-east.
    pub size: [f32; 4],
}

impl Layer {
    #[cfg(test)]
    pub fn density_at(
        &self,
        uv: Vec2,
    ) -> f32 {
        bilinear(self.density, uv)
    }

    #[cfg(test)]
    pub fn size_at(
        &self,
        uv: Vec2,
    ) -> f32 {
        bilinear(self.size, uv)
    }

    fn restricted(
        &self,
        uv_min: Vec2,
        uv_max: Vec2,
    ) -> Self {
        let corners = |field| {
            [
                bilinear(field, uv_min),
                bilinear(field, Vec2::new(uv_max.x, uv_min.y)),
                bilinear(field, Vec2::new(uv_min.x, uv_max.y)),
                bilinear(field, uv_max),
            ]
        };
        Self {
            species: self.species,
            seed: self.seed,
            density: corners(self.density),
            size: corners(self.size),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BrushKind {
    /// Smoothly removes every overlapping layer.
    Clear,
    /// Adds density to this species without changing any other species.
    Species(u32),
    /// Smoothly moves every existing layer's density toward this value.
    Density(f32),
    /// Smoothly moves every existing layer's size toward this value.
    Size(f32),
}

#[derive(Clone, Debug)]
struct Node {
    min: Vec2,
    max: Vec2,
    layers: Vec<Layer>,
    children: Option<Box<[Node; 4]>>,
}

/// A borrowed flattened leaf passed to consumers such as the scheduler.
#[derive(Clone, Copy)]
pub struct Leaf<'a> {
    pub min: Vec2,
    pub max: Vec2,
    pub layers: &'a [Layer],
}

pub struct World {
    root: Node,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    pub fn new() -> Self {
        let mut world = Self {
            root: Node {
                min: Vec2::splat(WORLD_MIN),
                max: Vec2::splat(WORLD_MAX),
                layers: Vec::new(),
                children: None,
            },
        };
        world.reset();
        world
    }

    /// Restores four broad, overlapping fields with exactly 20 plants/m² total
    /// at every world corner (and consequently throughout the bilinear root).
    pub fn reset(&mut self) {
        let densities = [
            [8.0, 4.0, 7.0, 3.0],
            [3.0, 7.0, 4.0, 6.0],
            [5.0, 3.0, 6.0, 7.0],
            [4.0, 6.0, 3.0, 4.0],
        ];
        let sizes = [
            [0.65, 0.90, 0.75, 1.05],
            [1.15, 0.85, 1.30, 1.00],
            [0.80, 1.20, 1.00, 1.35],
            [1.30, 1.00, 0.90, 1.15],
        ];
        self.root = Node {
            min: Vec2::splat(WORLD_MIN),
            max: Vec2::splat(WORLD_MAX),
            layers: (0..4)
                .map(|species| Layer {
                    species,
                    seed: stable_layer_seed(species),
                    density: densities[species as usize],
                    size: sizes[species as usize],
                })
                .collect(),
            children: None,
        };
    }

    /// Applies a circular, smooth radial brush at bounded authoring resolution.
    pub fn brush(
        &mut self,
        center: Vec2,
        radius: f32,
        kind: BrushKind,
    ) {
        assert!(center.is_finite(), "brush center must be finite");
        assert!(
            radius.is_finite() && radius > 0.0,
            "brush radius must be finite and positive"
        );
        match kind {
            BrushKind::Density(value) => {
                assert!(
                    value.is_finite() && value >= 0.0,
                    "density must be finite and non-negative"
                )
            },
            BrushKind::Size(value) => assert!(
                value.is_finite() && (MIN_SIZE..=MAX_SIZE).contains(&value),
                "size must be finite and between {MIN_SIZE} and {MAX_SIZE}"
            ),
            BrushKind::Clear | BrushKind::Species(_) => (),
        }
        paint_node(&mut self.root, 0, center, radius, kind);
    }

    pub fn leaf_count(&self) -> usize {
        let mut count = 0;
        self.for_each_leaf(|_| count += 1);
        count
    }

    /// Number of layer records after flattening, not number of distinct species.
    pub fn layer_count(&self) -> usize {
        let mut count = 0;
        self.for_each_leaf(|leaf| count += leaf.layers.len());
        count
    }

    pub fn for_each_leaf(
        &self,
        mut visitor: impl FnMut(Leaf<'_>),
    ) {
        visit_leaves(&self.root, &mut visitor);
    }

    /// CPU reference sampling for authoring-field validation.
    #[cfg(test)]
    pub fn sample(
        &self,
        point: Vec2,
        species: u32,
    ) -> Option<(f32, f32)> {
        if point.x < WORLD_MIN || point.y < WORLD_MIN || point.x >= WORLD_MAX || point.y >= WORLD_MAX {
            return None;
        }
        let mut node = &self.root;
        while let Some(children) = &node.children {
            let middle = (node.min + node.max) * 0.5;
            let x = usize::from(point.x >= middle.x);
            let z = usize::from(point.y >= middle.y);
            node = &children[x + z * 2];
        }
        let layer = node.layers.iter().find(|layer| layer.species == species)?;
        let uv = (point - node.min) / (node.max - node.min);
        Some((layer.density_at(uv), layer.size_at(uv)))
    }
}

/// Scalar implementation shared conceptually with the shader sampler.
pub fn bilinear(
    corners: [f32; 4],
    uv: Vec2,
) -> f32 {
    let south = corners[0] + (corners[1] - corners[0]) * uv.x;
    let north = corners[2] + (corners[3] - corners[2]) * uv.x;
    south + (north - south) * uv.y
}

pub fn stable_layer_seed(species: u32) -> u32 {
    // An odd multiply is a permutation of u32, so different species do not share
    // a seed while existing seeds remain independent of quadtree edits.
    species.wrapping_mul(0x9e37_79b9).wrapping_add(0x51ed_270b)
}

fn visit_leaves<'a>(
    node: &'a Node,
    visitor: &mut impl FnMut(Leaf<'a>),
) {
    if let Some(children) = &node.children {
        for child in children.iter() {
            visit_leaves(child, visitor);
        }
    } else {
        visitor(Leaf {
            min: node.min,
            max: node.max,
            layers: &node.layers,
        });
    }
}

fn circle_intersects(
    node: &Node,
    center: Vec2,
    radius: f32,
) -> bool {
    let nearest = center.clamp(node.min, node.max);
    nearest.distance_squared(center) < radius * radius
}

fn paint_node(
    node: &mut Node,
    depth: u8,
    center: Vec2,
    radius: f32,
    kind: BrushKind,
) {
    if !circle_intersects(node, center, radius) {
        return;
    }
    if depth < MAX_AUTHOR_DEPTH && node.max.x - node.min.x > MIN_AUTHOR_SIZE {
        subdivide(node);
        for child in node.children.as_mut().unwrap().iter_mut() {
            paint_node(child, depth + 1, center, radius, kind);
        }
        try_merge(node);
        return;
    }

    let corners = [
        node.min,
        Vec2::new(node.max.x, node.min.y),
        Vec2::new(node.min.x, node.max.y),
        node.max,
    ];
    let falloff = corners.map(|point| {
        let t = (point.distance(center) / radius).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        1.0 - smooth
    });

    match kind {
        BrushKind::Clear => {
            for layer in &mut node.layers {
                for (density, amount) in layer.density.iter_mut().zip(falloff) {
                    *density *= 1.0 - amount;
                }
            }
        },
        BrushKind::Species(species) => {
            let index = match node.layers.binary_search_by_key(&species, |layer| layer.species) {
                Ok(index) => index,
                Err(index) => {
                    node.layers.insert(
                        index,
                        Layer {
                            species,
                            seed: stable_layer_seed(species),
                            density: [0.0; 4],
                            size: [1.0; 4],
                        },
                    );
                    index
                },
            };
            for (density, amount) in node.layers[index].density.iter_mut().zip(falloff) {
                *density += BRUSH_DENSITY * amount;
            }
        },
        BrushKind::Density(target) => {
            for layer in &mut node.layers {
                for (density, amount) in layer.density.iter_mut().zip(falloff) {
                    *density += (target - *density) * amount;
                }
            }
        },
        BrushKind::Size(target) => {
            for layer in &mut node.layers {
                for (size, amount) in layer.size.iter_mut().zip(falloff) {
                    *size = (*size + (target - *size) * amount).clamp(MIN_SIZE, MAX_SIZE);
                }
            }
        },
    }
    node.layers
        .retain(|layer| layer.density.iter().any(|density| *density != 0.0));
}

fn subdivide(node: &mut Node) {
    if node.children.is_some() {
        return;
    }
    let middle = (node.min + node.max) * 0.5;
    let parent_layers = &node.layers;
    let children = std::array::from_fn(|index| {
        let east = index & 1 != 0;
        let north = index & 2 != 0;
        let min = Vec2::new(
            if east { middle.x } else { node.min.x },
            if north { middle.y } else { node.min.y },
        );
        let max = Vec2::new(
            if east { node.max.x } else { middle.x },
            if north { node.max.y } else { middle.y },
        );
        let uv_min = Vec2::new(if east { 0.5 } else { 0.0 }, if north { 0.5 } else { 0.0 });
        let uv_max = uv_min + Vec2::splat(0.5);
        Node {
            min,
            max,
            layers: parent_layers
                .iter()
                .map(|layer| layer.restricted(uv_min, uv_max))
                .collect(),
            children: None,
        }
    });
    node.layers.clear();
    node.children = Some(Box::new(children));
}

fn try_merge(node: &mut Node) {
    let Some(children) = node.children.as_ref() else {
        return;
    };
    if children.iter().any(|child| child.children.is_some()) {
        return;
    }
    let layer_count = children[0].layers.len();
    if children.iter().any(|child| child.layers.len() != layer_count) {
        return;
    }

    let mut parent_layers = Vec::with_capacity(layer_count);
    for index in 0..layer_count {
        let first = &children[0].layers[index];
        if children
            .iter()
            .any(|child| child.layers[index].species != first.species || child.layers[index].seed != first.seed)
        {
            return;
        }
        let parent = Layer {
            species: first.species,
            seed: first.seed,
            density: [
                children[0].layers[index].density[0],
                children[1].layers[index].density[1],
                children[2].layers[index].density[2],
                children[3].layers[index].density[3],
            ],
            size: [
                children[0].layers[index].size[0],
                children[1].layers[index].size[1],
                children[2].layers[index].size[2],
                children[3].layers[index].size[3],
            ],
        };
        for (quadrant, child) in children.iter().enumerate() {
            let low = Vec2::new((quadrant & 1) as f32 * 0.5, ((quadrant >> 1) & 1) as f32 * 0.5);
            if parent.restricted(low, low + Vec2::splat(0.5)) != child.layers[index] {
                return;
            }
        }
        parent_layers.push(parent);
    }
    node.layers = parent_layers;
    node.children = None;
}

pub fn terrain(p: Vec2) -> f32 {
    1.3 * (p.x * 0.085).sin() * (p.y * 0.075).cos() + 0.45 * (p.y * 0.19 + p.x * 0.11).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restriction_preserves_bilinear_field() {
        let layer = Layer {
            species: 12,
            seed: 44,
            density: [1.0, 7.0, 3.0, 11.0],
            size: [0.25, 2.0, 1.5, 0.75],
        };
        for quadrant in 0..4 {
            let low = Vec2::new((quadrant & 1) as f32 * 0.5, ((quadrant >> 1) & 1) as f32 * 0.5);
            let child = layer.restricted(low, low + Vec2::splat(0.5));
            for v in [0.0, 0.17, 0.5, 1.0] {
                for u in [0.0, 0.31, 0.75, 1.0] {
                    let child_uv = Vec2::new(u, v);
                    let parent_uv = low + child_uv * 0.5;
                    assert!((child.density_at(child_uv) - layer.density_at(parent_uv)).abs() < 2e-6);
                    assert!((child.size_at(child_uv) - layer.size_at(parent_uv)).abs() < 2e-6);
                }
            }
        }
    }

    #[test]
    fn species_brush_overlaps_without_erasing_and_has_no_species_limit() {
        let mut world = World::new();
        let point = Vec2::ZERO;
        let before = world.sample(point, 0).unwrap().0;
        world.brush(point, 3.0, BrushKind::Species(1234));
        assert_eq!(world.sample(point, 0).unwrap().0, before);
        let painted = world.sample(point, 1234).unwrap();
        assert!(painted.0 > 5.9);
        assert_eq!(painted.1, 1.0);
        assert!(world.leaf_count() > 1);
    }

    #[test]
    fn brush_with_no_representable_corner_keeps_tree_sparse() {
        let mut world = World::new();
        world.brush(Vec2::new(0.1, 0.1), 0.01, BrushKind::Species(88));
        assert_eq!(world.leaf_count(), 1);
        assert_eq!(world.layer_count(), 4);
    }

    #[test]
    fn reset_is_sparse_and_twenty_per_square_metre() {
        let world = World::new();
        assert_eq!(world.leaf_count(), 1);
        assert_eq!(world.layer_count(), 4);
        for point in [Vec2::splat(-49.0), Vec2::ZERO, Vec2::splat(49.0)] {
            let total: f32 = (0..4).map(|species| world.sample(point, species).unwrap().0).sum();
            assert!((total - 20.0).abs() < 1e-5);
        }
    }
}
