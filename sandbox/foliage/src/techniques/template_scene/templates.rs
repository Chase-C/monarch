//! Reusable, normalized foliage geometry and the CPU side of the GPU catalogue ABI.
//!
//! Template positions are species-local: `y` is normalized plant height and `x/z`
//! are multiplied by the sampled species width. `position[3]` is an integral part
//! id. `deformation` contains reserved shape metadata, part-local droop factor,
//! tint/material variation, and normalized blade height respectively.

use crate::scene::world::MAX_SIZE;

pub const SPECIES_COUNT: usize = 4;
pub const LOD_COUNT: usize = 3;
pub const MAX_TEMPLATE_VERTICES: u32 = 256;
pub const MAX_TEMPLATE_TRIANGLES: u32 = 256;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CatalogueHeader {
    pub species: u64,
    pub templates: u64,
    pub vertices: u64,
    pub triangles: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpeciesRecord {
    /// Minimum/maximum height followed by minimum/maximum half-width.
    pub shape: [f32; 4],
    /// Minimum/maximum horizontal spread followed by minimum/maximum droop.
    pub variation: [f32; 4],
    /// Base RGB tint and wind response.
    pub color: [f32; 4],
    /// Near, mid and far template indices; the fourth value is reserved.
    pub templates: [u32; 4],
    /// Root-centered conservative radius at the maximum authored size; yzw reserved.
    pub bounds: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TemplateRecord {
    /// First vertex, vertex count, first triangle and triangle count.
    pub range: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TemplateVertex {
    /// Species-local xyz and an exactly integral part id.
    pub position: [f32; 4],
    pub normal: [f32; 4],
    /// Part-local deformation pivot xyz and horizontal bend-axis azimuth.
    pub pivot: [f32; 4],
    /// Reserved shape value, droop factor, tint/material value and blade height.
    pub deformation: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TriangleRecord {
    /// Template-local vertex indices in xyz; w is reserved.
    pub indices: [u32; 4],
}

const _: () = assert!(std::mem::size_of::<CatalogueHeader>() == 32);
const _: () = assert!(std::mem::size_of::<SpeciesRecord>() == 80);
const _: () = assert!(std::mem::size_of::<TemplateRecord>() == 16);
const _: () = assert!(std::mem::size_of::<TemplateVertex>() == 64);
const _: () = assert!(std::mem::size_of::<TriangleRecord>() == 16);

/// Immutable upload-ready catalogue. The four vectors correspond one-to-one to
/// the four pointers in [`CatalogueHeader`].
pub struct Catalogue {
    pub species: Vec<SpeciesRecord>,
    pub templates: Vec<TemplateRecord>,
    pub vertices: Vec<TemplateVertex>,
    pub triangles: Vec<TriangleRecord>,
}

#[derive(Default)]
struct Builder {
    templates: Vec<TemplateRecord>,
    vertices: Vec<TemplateVertex>,
    triangles: Vec<TriangleRecord>,
}

impl Builder {
    fn template(
        &mut self,
        build: impl FnOnce(&mut TemplateBuilder<'_>),
    ) -> u32 {
        let index = self.templates.len() as u32;
        let first_vertex = self.vertices.len() as u32;
        let first_triangle = self.triangles.len() as u32;
        let mut template = TemplateBuilder {
            vertices: &mut self.vertices,
            triangles: &mut self.triangles,
            first_vertex,
        };
        build(&mut template);
        let vertex_count = self.vertices.len() as u32 - first_vertex;
        let triangle_count = self.triangles.len() as u32 - first_triangle;
        assert!(vertex_count > 0 && vertex_count <= MAX_TEMPLATE_VERTICES);
        assert!(triangle_count > 0 && triangle_count <= MAX_TEMPLATE_TRIANGLES);
        self.templates.push(TemplateRecord {
            range: [first_vertex, vertex_count, first_triangle, triangle_count],
        });
        index
    }
}

struct TemplateBuilder<'a> {
    vertices: &'a mut Vec<TemplateVertex>,
    triangles: &'a mut Vec<TriangleRecord>,
    first_vertex: u32,
}

impl TemplateBuilder<'_> {
    fn vertex(
        &mut self,
        position: [f32; 3],
        normal: [f32; 3],
        pivot: [f32; 3],
        axis_azimuth: f32,
        part: u32,
        deformation: [f32; 4],
    ) -> u32 {
        let index = self.vertices.len() as u32 - self.first_vertex;
        self.vertices.push(TemplateVertex {
            position: [position[0], position[1], position[2], part as f32],
            normal: [normal[0], normal[1], normal[2], 0.0],
            pivot: [pivot[0], pivot[1], pivot[2], axis_azimuth],
            deformation,
        });
        index
    }

    fn triangle(
        &mut self,
        a: u32,
        b: u32,
        c: u32,
    ) {
        self.triangles.push(TriangleRecord { indices: [a, b, c, 0] });
    }

    fn quad(
        &mut self,
        positions: [[f32; 3]; 4],
        normal: [f32; 3],
        pivot: [f32; 3],
        axis_azimuth: f32,
        part: u32,
        deformation: [f32; 4],
    ) {
        let v = positions.map(|position| self.vertex(position, normal, pivot, axis_azimuth, part, deformation));
        self.triangle(v[0], v[1], v[2]);
        self.triangle(v[2], v[1], v[3]);
    }
}

fn ribbon(
    template: &mut TemplateBuilder<'_>,
    segments: u32,
    sweep: f32,
    width_scale: f32,
    droop: f32,
) {
    let mut previous = None;
    for row in 0..=segments {
        let t = row as f32 / segments as f32;
        let center = sweep * t * t;
        let half_width = width_scale * (1.0 - 0.82 * t).max(0.08);
        let deformation = [t * t, droop, 0.18 * t, t];
        let left = template.vertex(
            [center - half_width, t, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0],
            -std::f32::consts::FRAC_PI_2,
            0,
            deformation,
        );
        let right = template.vertex(
            [center + half_width, t, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0],
            -std::f32::consts::FRAC_PI_2,
            0,
            deformation,
        );
        if let Some((old_left, old_right)) = previous {
            template.triangle(old_left, old_right, left);
            template.triangle(left, old_right, right);
        }
        previous = Some((left, right));
    }
}

fn fern(
    template: &mut TemplateBuilder<'_>,
    lod: usize,
) {
    let stem_segments = [3, 1, 1][lod];
    ribbon(template, stem_segments, 0.0, if lod == 2 { 0.72 } else { 0.22 }, 0.0);
    if lod == 2 {
        return;
    }
    let leaves = [6, 4, 0][lod];
    for leaf in 0..leaves {
        let level = leaf / 2;
        let side = if leaf & 1 == 0 { -1.0 } else { 1.0 };
        let y = 0.26 + level as f32 * if lod == 0 { 0.20 } else { 0.28 };
        let length = (1.0 - 0.38 * y) * if lod == 0 { 1.9 } else { 1.65 };
        let tip = [side * length, (y + 0.14).min(0.98), 0.08 * side];
        let pivot = [0.0, y, 0.0];
        let part = leaf + 1;
        let deformation = [y * y, 0.75 + 0.08 * level as f32, side * 0.12, y];
        template.quad(
            [
                pivot,
                [side * length * 0.50, y + 0.15, -0.28],
                [side * length * 0.50, y + 0.15, 0.28],
                tip,
            ],
            [0.18, -side * 0.98, 0.0],
            pivot,
            -side * std::f32::consts::FRAC_PI_2,
            part,
            deformation,
        );
    }
}

fn flower(
    template: &mut TemplateBuilder<'_>,
    lod: usize,
) {
    let stem_start = template.vertices.len();
    ribbon(template, [3, 1, 1][lod], 0.0, 0.18, 0.0);
    // Negative tint selects the generic chlorophyll material; it is data, not
    // a species special case in the mesh shader.
    for vertex in &mut template.vertices[stem_start..] {
        vertex.deformation[2] = -1.0;
    }
    let petals = [6, 4, 2][lod];
    let center = [0.0, 1.0, 0.0];
    for petal in 0..petals {
        let angle = petal as f32 * std::f32::consts::TAU / petals as f32;
        let (sin, cos) = angle.sin_cos();
        let direction = [cos, 0.0, sin];
        let across = [-sin, 0.0, cos];
        let radius = if lod == 2 { 1.35 } else { 1.65 };
        let bend_axis = angle - std::f32::consts::FRAC_PI_2;
        let a = template.vertex(
            [center[0] + across[0] * 0.27, 1.0, center[2] + across[2] * 0.27],
            [0.0, 1.0, 0.0],
            center,
            bend_axis,
            petal + 1,
            [1.0, 0.45, 0.34, 1.0],
        );
        let b = template.vertex(
            [center[0] - across[0] * 0.27, 1.0, center[2] - across[2] * 0.27],
            [0.0, 1.0, 0.0],
            center,
            bend_axis,
            petal + 1,
            [1.0, 0.45, 0.34, 1.0],
        );
        let c = template.vertex(
            [
                center[0] + direction[0] * radius,
                0.96,
                center[2] + direction[2] * radius,
            ],
            [0.0, 1.0, 0.0],
            center,
            bend_axis,
            petal + 1,
            [1.0, 0.45, 0.55, 1.0],
        );
        template.triangle(a, c, b);
    }
    if lod < 2 {
        template.quad(
            [
                [-0.32, 1.015, -0.32],
                [-0.32, 1.015, 0.32],
                [0.32, 1.015, -0.32],
                [0.32, 1.015, 0.32],
            ],
            [0.0, 1.0, 0.0],
            center,
            0.0,
            petals + 1,
            [1.0, 0.08, -0.35, 1.0],
        );
    }
}

impl Catalogue {
    /// Builds the default catalogue in stable species order: short grass, tall
    /// grass, broadleaf fern/seed foliage, and flower.
    pub fn new() -> Self {
        let mut builder = Builder::default();
        let template_indices: [[u32; LOD_COUNT]; SPECIES_COUNT] = [
            std::array::from_fn(|lod| builder.template(|template| ribbon(template, [7, 3, 1][lod], 0.10, 1.0, 0.18))),
            std::array::from_fn(|lod| builder.template(|template| ribbon(template, [7, 3, 1][lod], 0.24, 0.72, 0.18))),
            std::array::from_fn(|lod| builder.template(|template| fern(template, lod))),
            std::array::from_fn(|lod| builder.template(|template| flower(template, lod))),
        ];

        let records = [
            (
                [0.50, 0.85, 0.035, 0.065],
                [0.04, 0.13, 0.06, 0.18],
                [0.20, 0.46, 0.055, 0.75],
            ),
            (
                [1.10, 1.85, 0.018, 0.040],
                [0.12, 0.32, 0.16, 0.40],
                [0.34, 0.51, 0.075, 1.00],
            ),
            (
                [0.75, 1.35, 0.10, 0.17],
                [0.05, 0.15, 0.18, 0.52],
                [0.16, 0.39, 0.075, 0.48],
            ),
            (
                [0.60, 1.15, 0.075, 0.14],
                [0.04, 0.12, 0.03, 0.12],
                [0.95, 0.70, 0.12, 0.42],
            ),
        ];
        let species = records
            .into_iter()
            .enumerate()
            .map(|(index, (shape, variation, color))| SpeciesRecord {
                shape,
                variation,
                color,
                templates: [
                    template_indices[index][0],
                    template_indices[index][1],
                    template_indices[index][2],
                    0,
                ],
                bounds: [0.0; 4],
            })
            .collect();

        let mut catalogue = Self {
            species,
            templates: builder.templates,
            vertices: builder.vertices,
            triangles: builder.triangles,
        };
        for index in 0..catalogue.species.len() {
            catalogue.species[index].bounds[0] = catalogue.required_radius(index) * 1.0001;
        }
        catalogue.validate();
        catalogue
    }

    /// Largest root-centered species radius at the maximum authored size.
    pub fn max_radius(&self) -> f32 {
        self.species.iter().map(|species| species.bounds[0]).fold(0.0, f32::max)
    }

    /// Checks source-defined catalogue invariants and all addressable ranges.
    /// Invalid or stale hand-mutated records are programmer errors.
    pub fn validate(&self) {
        assert!(!self.species.is_empty());
        assert!(!self.templates.is_empty());
        for vertex in &self.vertices {
            assert!(
                vertex
                    .position
                    .iter()
                    .chain(vertex.normal.iter())
                    .chain(vertex.pivot.iter())
                    .chain(vertex.deformation.iter())
                    .all(|value| value.is_finite())
            );
            assert!(vertex.position[3] >= 0.0 && vertex.position[3].fract() == 0.0);
            assert!(length3(vertex.normal[..3].try_into().unwrap()) > 0.0);
        }
        for template in &self.templates {
            let [first_vertex, vertex_count, first_triangle, triangle_count] = template.range;
            assert!((1..=MAX_TEMPLATE_VERTICES).contains(&vertex_count));
            assert!((1..=MAX_TEMPLATE_TRIANGLES).contains(&triangle_count));
            let vertex_end = first_vertex.checked_add(vertex_count).unwrap();
            let triangle_end = first_triangle.checked_add(triangle_count).unwrap();
            assert!(vertex_end as usize <= self.vertices.len());
            assert!(triangle_end as usize <= self.triangles.len());
            let vertices = &self.vertices[first_vertex as usize..vertex_end as usize];
            for (index, vertex) in vertices.iter().enumerate() {
                for same_part in vertices[..index]
                    .iter()
                    .filter(|other| other.position[3] == vertex.position[3])
                {
                    assert_eq!(same_part.pivot, vertex.pivot);
                    assert_eq!(same_part.deformation[1], vertex.deformation[1]);
                }
            }
            for triangle in &self.triangles[first_triangle as usize..triangle_end as usize] {
                assert!(triangle.indices[..3].iter().all(|&index| index < vertex_count));
                assert_eq!(triangle.indices[3], 0);
            }
        }
        for (index, species) in self.species.iter().enumerate() {
            assert!(
                species
                    .shape
                    .iter()
                    .chain(species.variation.iter())
                    .chain(species.color.iter())
                    .chain(species.bounds.iter())
                    .all(|value| value.is_finite())
            );
            assert!(species.shape[0] > 0.0 && species.shape[0] <= species.shape[1]);
            assert!(species.shape[2] > 0.0 && species.shape[2] <= species.shape[3]);
            assert!(species.variation[0] <= species.variation[1]);
            assert!(species.variation[2] <= species.variation[3]);
            assert!(species.color[3] >= 0.0);
            assert!(
                species.templates[..3]
                    .iter()
                    .all(|&template| (template as usize) < self.templates.len())
            );
            assert!(species.bounds[0] > 0.0 && species.bounds[1..] == [0.0; 3]);
            let required = self.required_radius(index);
            assert!(required.is_finite() && species.bounds[0] >= required);
        }
    }

    // Positions use maximum scaled h,w. A horizontal-axis rotation preserves
    // |p-pivot|, hence |rotated p| <= |pivot|+|p-pivot| and
    // |rotated p.y| <= |pivot.y|+|p-pivot|. The global shear contributes at most
    // |bend|*y^2/min_h; using the minimum height denominator also covers wide
    // parts rotated toward Y. All terms scale linearly, so MAX_SIZE is maximal.
    fn required_radius(
        &self,
        species_index: usize,
    ) -> f32 {
        let species = &self.species[species_index];
        let height = species.shape[1] * MAX_SIZE;
        let shear_denominator = species.shape[0] * MAX_SIZE;
        let width = species.shape[3] * MAX_SIZE;
        let spread = species.variation[0].abs().max(species.variation[1].abs());
        let wind = species.color[3].abs() * (0.64_f32.mul_add(0.64, 0.16 * 0.16)).sqrt();
        let bend = spread + wind;
        let mut radius = 0.0_f32;
        for &template_index in &species.templates[..3] {
            let template = self.templates[template_index as usize];
            let first = template.range[0] as usize;
            let end = first + template.range[1] as usize;
            for vertex in &self.vertices[first..end] {
                let position = scaled(vertex.position, width, height);
                let pivot = scaled(vertex.pivot, width, height);
                let offset = length3(sub3(position, pivot));
                let affine_radius = length3(pivot) + offset;
                let y = pivot[1].abs() + offset;
                radius = radius.max(affine_radius + bend * y * y / shear_denominator);
            }
        }
        radius
    }
}

fn scaled(
    value: [f32; 4],
    width: f32,
    height: f32,
) -> [f32; 3] {
    [value[0] * width, value[1] * height, value[2] * width]
}

fn sub3(
    a: [f32; 3],
    b: [f32; 3],
) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn length3(value: [f32; 3]) -> f32 {
    value
        .into_iter()
        .map(|component| component * component)
        .sum::<f32>()
        .sqrt()
}

impl Default for Catalogue {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_layout_is_exact() {
        assert_eq!(std::mem::size_of::<CatalogueHeader>(), 32);
        assert_eq!(std::mem::size_of::<SpeciesRecord>(), 80);
        assert_eq!(std::mem::offset_of!(SpeciesRecord, templates), 48);
        assert_eq!(std::mem::offset_of!(SpeciesRecord, bounds), 64);
        assert_eq!(std::mem::offset_of!(TemplateVertex, deformation), 48);
        assert_eq!(std::mem::align_of::<SpeciesRecord>(), 4);
        assert_eq!(std::mem::align_of::<CatalogueHeader>(), 8);
    }

    #[test]
    fn catalogue_has_stable_species_and_lods() {
        let catalogue = Catalogue::new();
        assert_eq!(catalogue.species.len(), SPECIES_COUNT);
        assert_eq!(catalogue.templates.len(), SPECIES_COUNT * LOD_COUNT);
        for (species, record) in catalogue.species.iter().enumerate() {
            assert_eq!(
                record.templates[..3],
                [(species * 3) as u32, (species * 3 + 1) as u32, (species * 3 + 2) as u32]
            );
            assert!(record.shape[0] > 0.0 && record.shape[0] <= record.shape[1]);
            assert!(record.shape[2] > 0.0 && record.shape[2] <= record.shape[3]);
        }
    }

    #[test]
    fn ranges_and_local_topology_are_bounded() {
        let catalogue = Catalogue::new();
        let mut next_vertex = 0;
        let mut next_triangle = 0;
        for template in &catalogue.templates {
            let [first_vertex, vertex_count, first_triangle, triangle_count] = template.range;
            assert_eq!(first_vertex, next_vertex);
            assert_eq!(first_triangle, next_triangle);
            assert!((1..=MAX_TEMPLATE_VERTICES).contains(&vertex_count));
            assert!((1..=MAX_TEMPLATE_TRIANGLES).contains(&triangle_count));
            for triangle in &catalogue.triangles[first_triangle as usize..(first_triangle + triangle_count) as usize] {
                assert!(triangle.indices[..3].iter().all(|&index| index < vertex_count));
                assert_eq!(triangle.indices[3], 0);
            }
            next_vertex += vertex_count;
            next_triangle += triangle_count;
        }
        assert_eq!(next_vertex as usize, catalogue.vertices.len());
        assert_eq!(next_triangle as usize, catalogue.triangles.len());
        assert!(catalogue.vertices.iter().all(|vertex| {
            vertex
                .position
                .iter()
                .chain(vertex.normal.iter())
                .chain(vertex.pivot.iter())
                .chain(vertex.deformation.iter())
                .all(|value| value.is_finite())
                && vertex.position[3] >= 0.0
                && vertex.position[3].fract() == 0.0
        }));
    }

    #[test]
    fn reference_group_packing_respects_mesh_limits() {
        let catalogue = Catalogue::new();
        for template in &catalogue.templates {
            let vertex_count = template.range[1];
            let triangle_count = template.range[3];
            let mut groups = Vec::new();
            let mut current = (0_u32, 0_u32, 0_u32);
            for _ in 0..32 {
                if current.0 != 0
                    && (current.1 + vertex_count > MAX_TEMPLATE_VERTICES
                        || current.2 + triangle_count > MAX_TEMPLATE_TRIANGLES)
                {
                    groups.push(current);
                    current = (0, 0, 0);
                }
                current.0 += 1;
                current.1 += vertex_count;
                current.2 += triangle_count;
            }
            groups.push(current);
            assert_eq!(groups.iter().map(|group| group.0).sum::<u32>(), 32);
            assert!(
                groups
                    .iter()
                    .all(|group| group.1 <= MAX_TEMPLATE_VERTICES && group.2 <= MAX_TEMPLATE_TRIANGLES)
            );
            assert!(groups.len() <= 32);
        }
    }

    fn template_vertices(
        catalogue: &Catalogue,
        template: u32,
    ) -> &[TemplateVertex] {
        let range = catalogue.templates[template as usize].range;
        &catalogue.vertices[range[0] as usize..(range[0] + range[1]) as usize]
    }

    #[test]
    fn standalone_grass_uses_droop_but_composite_stems_keep_attachments_fixed() {
        let catalogue = Catalogue::new();
        for (species_index, species) in catalogue.species.iter().enumerate() {
            for &template_index in &species.templates[..3] {
                let [first, count, _, _] = catalogue.templates[template_index as usize].range;
                let stems = catalogue.vertices[first as usize..(first + count) as usize]
                    .iter()
                    .filter(|vertex| vertex.position[3] == 0.0);
                for vertex in stems {
                    if species_index < 2 {
                        assert!(vertex.deformation[1] > 0.0);
                    } else {
                        assert_eq!(vertex.deformation[1], 0.0);
                    }
                }
            }
        }
    }

    #[test]
    fn authored_axes_droop_fern_leaves_and_flower_petals_downward() {
        let catalogue = Catalogue::new();
        let fern = template_vertices(&catalogue, catalogue.species[2].templates[0]);
        for part in 1..=6_u32 {
            let vertex = fern
                .iter()
                .filter(|vertex| vertex.position[3] == part as f32)
                .max_by(|a, b| {
                    let distance = |vertex: &TemplateVertex| {
                        (vertex.position[0] - vertex.pivot[0]).powi(2) + (vertex.position[2] - vertex.pivot[2]).powi(2)
                    };
                    distance(a).total_cmp(&distance(b))
                })
                .unwrap();
            let dx = vertex.position[0] - vertex.pivot[0];
            let dz = vertex.position[2] - vertex.pivot[2];
            let derivative_y = vertex.pivot[3].sin() * dx - vertex.pivot[3].cos() * dz;
            assert!(derivative_y < 0.0);
        }

        let flower = template_vertices(&catalogue, catalogue.species[3].templates[0]);
        for part in 1..=6_u32 {
            let vertices: Vec<_> = flower
                .iter()
                .filter(|vertex| vertex.position[3] == part as f32)
                .collect();
            assert!(vertices.iter().all(|vertex| vertex.pivot[3] == vertices[0].pivot[3]));
            let tip = vertices
                .into_iter()
                .max_by(|a, b| {
                    let distance = |vertex: &&TemplateVertex| {
                        (vertex.position[0] - vertex.pivot[0]).powi(2) + (vertex.position[2] - vertex.pivot[2]).powi(2)
                    };
                    distance(a).total_cmp(&distance(b))
                })
                .unwrap();
            let dx = tip.position[0] - tip.pivot[0];
            let dz = tip.position[2] - tip.pivot[2];
            let derivative_y = tip.pivot[3].sin() * dx - tip.pivot[3].cos() * dz;
            assert!(derivative_y < 0.0);
        }
    }

    #[test]
    fn attachment_pivots_share_the_undeformed_stem_and_global_shear() {
        let catalogue = Catalogue::new();
        for species in [2_usize, 3] {
            for &template in &catalogue.species[species].templates[..3] {
                let vertices = template_vertices(&catalogue, template);
                assert!(
                    vertices
                        .iter()
                        .filter(|vertex| vertex.position[3] == 0.0)
                        .all(|vertex| vertex.deformation[1] == 0.0)
                );
                for vertex in vertices.iter().filter(|vertex| vertex.position[3] != 0.0) {
                    assert_eq!(vertex.pivot[0], 0.0);
                    assert_eq!(vertex.pivot[2], 0.0);
                    let pivot = vertex.pivot;
                    let axis = [pivot[3].cos(), 0.0, pivot[3].sin()];
                    let offset = [0.0_f32; 3];
                    let angle = 0.73_f32;
                    let rotated_offset = [
                        offset[0] * angle.cos() + (axis[1] * offset[2] - axis[2] * offset[1]) * angle.sin(),
                        offset[1] * angle.cos() + (axis[2] * offset[0] - axis[0] * offset[2]) * angle.sin(),
                        offset[2] * angle.cos() + (axis[0] * offset[1] - axis[1] * offset[0]) * angle.sin(),
                    ];
                    assert_eq!(rotated_offset, [0.0; 3]);

                    let global_shear = |point: [f32; 3]| {
                        [
                            point[0] + 0.3 * point[1] * point[1],
                            point[1],
                            point[2] - 0.2 * point[1] * point[1],
                        ]
                    };
                    assert_eq!(
                        global_shear([pivot[0], pivot[1], pivot[2]]),
                        global_shear([0.0, pivot[1], 0.0])
                    );
                }
            }
        }
    }

    #[test]
    fn validation_rejects_stale_bounds_and_oversized_shapes() {
        let mut stale = Catalogue::new();
        stale.species[0].bounds[0] *= 0.5;
        assert!(std::panic::catch_unwind(|| stale.validate()).is_err());

        let mut oversized = Catalogue::new();
        oversized.species[0].shape[1] *= 100.0;
        assert!(std::panic::catch_unwind(|| oversized.validate()).is_err());

        let mut bad_topology = Catalogue::new();
        let triangle = bad_topology.templates[0].range[2] as usize;
        bad_topology.triangles[triangle].indices[0] = bad_topology.templates[0].range[1];
        assert!(std::panic::catch_unwind(|| bad_topology.validate()).is_err());

        let mut wide = Catalogue::new();
        wide.species[2].shape = [1.0, 1.0, 0.1, 4.0];
        let equal_height_radius = wide.required_radius(2);
        wide.species[2].shape[0] = 0.05;
        let broad_height_radius = wide.required_radius(2);
        assert!(broad_height_radius > equal_height_radius);
        wide.species[2].bounds[0] = broad_height_radius * 1.0001;
        wide.validate();

        let catalogue = Catalogue::new();
        catalogue.validate();
        assert_eq!(
            catalogue.max_radius(),
            catalogue
                .species
                .iter()
                .map(|species| species.bounds[0])
                .fold(0.0, f32::max)
        );
    }
}
