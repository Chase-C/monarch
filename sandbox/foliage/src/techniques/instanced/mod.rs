//! CPU-materialized plants with indexed instancing and vertex-shader deformation.
use glam::Vec3;
use monarch_gpu::{
    traits::*,
    types::{IndirectDrawIndexedCommand, PushData},
    *,
};

use super::{
    Stats,
    template_scene::{
        self, Scene,
        packing::{
            self, Selection, WorkRecord,
            reference::{random_u32, sample_work_candidate, tile_seed},
        },
        templates::{Catalogue, LOD_COUNT, SpeciesRecord},
        upload, upload_catalogue,
    },
};
use crate::{
    Result,
    harness::{Commands, Frame, Manager, Targets},
    scene::world::terrain,
};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Instance {
    root_height: [f32; 4],
    shape: [f32; 4],
    variation: [f32; 4],
    meta: [u32; 4],
}
const _: () = assert!(std::mem::size_of::<Instance>() == 64);
const _: () = assert!(std::mem::offset_of!(Instance, meta) == 48);

fn materialize(
    work: &WorkRecord,
    candidate: u32,
    species: &SpeciesRecord,
) -> Option<Instance> {
    let sample = sample_work_candidate(work, candidate)?;
    let seed = tile_seed(work.meta[0], work.meta[1]);
    let sequence = candidate.wrapping_mul(3);
    let random = |salt| random_u32(seed ^ sequence.wrapping_add(salt));
    let mix = |a: f32, b: f32, t: f32| a * (1.0 - t) + b * t;
    Some(Instance {
        root_height: [
            sample.root.x,
            terrain(sample.root),
            sample.root.y,
            mix(species.shape[0], species.shape[1], random(0x9e37_79b9)) * sample.size,
        ],
        shape: [
            mix(species.shape[2], species.shape[3], random(0x85eb_ca6b)) * sample.size,
            random(0x1656_67b1) * std::f32::consts::TAU,
            mix(species.variation[0], species.variation[1], random(0xc2b2_ae35)),
            mix(species.variation[2], species.variation[3], random(0x27d4_eb2f)),
        ],
        variation: [
            random(0xd3a2_646c) * std::f32::consts::TAU,
            random(0xfd70_46c5) * 2.0 - 1.0,
            0.0,
            0.0,
        ],
        meta: [work.meta[3], work.control[1], 0, 0],
    })
}

fn build_instances(
    selection: &Selection,
    catalogue: &Catalogue,
    frame: &Frame<'_>,
) -> Result<(Vec<Instance>, Vec<IndirectDrawIndexedCommand>)> {
    template_scene::validate_work(&selection.work, catalogue.species.len())?;
    let mut groups = vec![Vec::new(); catalogue.species.len() * LOD_COUNT];
    let planes = packing::frustum_planes(frame.camera.matrix());
    for work in &selection.work {
        let species = &catalogue.species[work.meta[3] as usize];
        for candidate in work.meta[2]..work.meta[2] + work.control[0] {
            let Some(instance) = materialize(work, candidate, species) else {
                continue;
            };
            let root = Vec3::from_array(instance.root_height[..3].try_into().unwrap());
            let extent = Vec3::splat(species.bounds[0]);
            if frame.culling
                && (((frame.camera.eye - root).abs() - extent).max(Vec3::ZERO).length() > 180.0
                    || packing::outside_frustum(root, extent, &planes))
            {
                continue;
            }
            groups[work.meta[3] as usize * LOD_COUNT + work.control[1] as usize].push(instance);
        }
    }
    let mut instances = Vec::new();
    let mut draws = Vec::new();
    for (group, plants) in groups.into_iter().enumerate() {
        let species = &catalogue.species[group / LOD_COUNT];
        let geometry = catalogue.templates[species.templates[group % LOD_COUNT] as usize].range;
        draws.push(IndirectDrawIndexedCommand {
            index_count: geometry[3] * 3,
            instance_count: u32::try_from(plants.len())?,
            first_index: geometry[2] * 3,
            vertex_offset: i32::try_from(geometry[0])?,
            first_instance: u32::try_from(instances.len())?,
        });
        instances.extend(plants);
    }
    Ok((instances, draws))
}

pub struct Instanced {
    shader: Handle<Shader>,
    catalogue: Catalogue,
    catalogue_address: u64,
    indices: Handle<Buffer>,
    count_buffer: Handle<Buffer>,
    instance_buffer: Handle<Buffer>,
    instance_address: u64,
    draw_buffer: Handle<Buffer>,
    uploaded_instances: Vec<Instance>,
    uploaded_draws: Vec<IndirectDrawIndexedCommand>,
    selection: Selection,
}

impl Instanced {
    pub fn new(
        manager: &mut Manager,
        format: ImageFormat,
    ) -> Result<Self> {
        let catalogue = Catalogue::new();
        let catalogue_address = upload_catalogue(manager, &catalogue)?;
        let shader = manager.create_shader(&ShaderDesc {
            debug_name: Some("foliage_instanced"),
            pipeline_type: PipelineType::Graphics,
            stages: &[
                ShaderEntry {
                    stage: ShaderStage::Vertex,
                    byte_code: include_bytes!("../../../shaders/bin/instanced/foliage.vert.spv"),
                    entry_point: "main",
                },
                ShaderEntry {
                    stage: ShaderStage::Fragment,
                    byte_code: include_bytes!("../../../shaders/bin/shared/foliage.frag.spv"),
                    entry_point: "main",
                },
            ],
            graphics_state: Some(GraphicsStateDesc {
                color_formats: &[format],
                depth_stencil_format: Some(ImageFormat::D32Float),
                depth_test: Some(DepthTest {
                    compare: CompareOp::LessOrEqual,
                    write: true,
                    ..Default::default()
                }),
                enable_cull: false,
                ..Default::default()
            }),
        })?;
        let indices: Vec<u32> = catalogue
            .triangles
            .iter()
            .flat_map(|triangle| triangle.indices[..3].iter().copied())
            .collect();
        let (indices, _) = upload(manager, "template_indices", &indices, BufferUsage::Index)?;
        let count = u32::try_from(catalogue.species.len() * LOD_COUNT)?;
        let (count_buffer, _) = upload(manager, "instance_draw_count", &[count], BufferUsage::Indirect)?;
        let (instance_buffer, instance_address) =
            upload::<Instance>(manager, "plant_instances", &[], BufferUsage::Storage)?;
        let (draw_buffer, _) =
            upload::<IndirectDrawIndexedCommand>(manager, "instance_draws", &[], BufferUsage::Indirect)?;
        Ok(Self {
            shader,
            catalogue,
            catalogue_address,
            indices,
            count_buffer,
            instance_buffer,
            instance_address,
            draw_buffer,
            uploaded_instances: Vec::new(),
            uploaded_draws: Vec::new(),
            selection: Selection::default(),
        })
    }

    pub fn prepare(
        &mut self,
        manager: &mut Manager,
        frame: &Frame<'_>,
    ) -> Result<()> {
        template_scene::select(frame, &self.catalogue, &mut self.selection)?;
        let (instances, draws) = build_instances(&self.selection, &self.catalogue, frame)?;
        if instances != self.uploaded_instances {
            let (buffer, address) = upload(manager, "plant_instances", &instances, BufferUsage::Storage)?;
            let previous = std::mem::replace(&mut self.instance_buffer, buffer);
            self.instance_address = address;
            self.uploaded_instances = instances;
            manager.destroy_buffer(previous)?;
        }
        if draws != self.uploaded_draws {
            let (buffer, _) = upload(manager, "instance_draws", &draws, BufferUsage::Indirect)?;
            let previous = std::mem::replace(&mut self.draw_buffer, buffer);
            self.uploaded_draws = draws;
            manager.destroy_buffer(previous)?;
        }
        Ok(())
    }

    pub fn record(
        &self,
        commands: &mut Commands,
        targets: Targets,
        frame: &Frame<'_>,
    ) -> Result<()> {
        if self.uploaded_instances.is_empty() {
            return Ok(());
        }
        let scene = Scene {
            view: frame.uniform(2.0 + u32::from(frame.debug) as f32),
            data: self.instance_address,
            catalogue: self.catalogue_address,
        };
        let mut pass = commands.begin_rendering(targets.load(1))?;
        // Monarch's direct draw descriptor has no instance count; indirect indexed
        // commands provide ordinary hardware instancing without changing the GPU API.
        pass.draw_indirect(&IndirectDrawDesc {
            shader: self.shader,
            push_data: Some(PushData::from(&scene)),
            draw_buffer: self.draw_buffer,
            draw_offset: 0,
            count_buffer: self.count_buffer,
            count_offset: 0,
            max_draw_count: u32::try_from(self.uploaded_draws.len())?,
            stride: std::mem::size_of::<IndirectDrawIndexedCommand>() as u32,
            index_buffer: Some(self.indices),
        })?;
        Ok(())
    }

    pub fn stats(&self) -> Stats {
        Stats {
            records: self.uploaded_instances.len(),
            record_label: "instances",
            candidates: self.selection.candidates,
            dynamic_bytes: self.uploaded_instances.len() * std::mem::size_of::<Instance>()
                + self.uploaded_draws.len() * std::mem::size_of::<IndirectDrawIndexedCommand>(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        harness::camera::Camera,
        scene::world::{BrushKind, World},
    };

    #[test]
    fn instances_match_sampler_and_indexed_draw_ranges() {
        let mut world = World::new();
        world.brush(glam::Vec2::ZERO, 3.0, BrushKind::Size(1.5));
        let camera = Camera::new();
        let frame = Frame {
            world: &world,
            camera: &camera,
            time: 0.0,
            culling: false,
            forced_lod: Some(0),
            debug: false,
        };
        let catalogue = Catalogue::new();
        let mut selection = Selection::default();
        template_scene::select(&frame, &catalogue, &mut selection).unwrap();
        let (instances, draws) = build_instances(&selection, &catalogue, &frame).unwrap();
        let expected = selection
            .work
            .iter()
            .map(|work| {
                (work.meta[2]..work.meta[2] + work.control[0])
                    .filter(|&candidate| sample_work_candidate(work, candidate).is_some())
                    .count()
            })
            .sum::<usize>();
        assert_eq!(instances.len(), expected);
        assert!(expected > 100_000);
        let mut next = 0;
        for (group, draw) in draws.iter().enumerate() {
            assert_eq!(draw.first_instance, next);
            let species = group / LOD_COUNT;
            let tier = group % LOD_COUNT;
            let geometry = catalogue.templates[catalogue.species[species].templates[tier] as usize].range;
            assert_eq!(draw.first_index, geometry[2] * 3);
            assert_eq!(draw.index_count, geometry[3] * 3);
            assert_eq!(draw.vertex_offset, geometry[0] as i32);
            for instance in &instances[next as usize..(next + draw.instance_count) as usize] {
                assert_eq!(instance.meta[..2], [species as u32, tier as u32]);
                assert!(
                    instance
                        .root_height
                        .iter()
                        .chain(&instance.shape)
                        .chain(&instance.variation)
                        .all(|v| v.is_finite())
                );
                assert!(instance.root_height[3] > 0.0 && instance.shape[0] > 0.0);
            }
            next += draw.instance_count;
        }
        assert_eq!(next as usize, instances.len());
        assert_eq!(
            build_instances(&selection, &catalogue, &frame).unwrap(),
            (instances, draws)
        );
    }

    #[test]
    fn empty_population_and_unknown_species() {
        let world = World::new();
        let camera = Camera::new();
        let frame = Frame {
            world: &world,
            camera: &camera,
            time: 0.0,
            culling: false,
            forced_lod: Some(0),
            debug: false,
        };
        let catalogue = Catalogue::new();
        let mut selection = Selection::default();
        let (instances, draws) = build_instances(&selection, &catalogue, &frame).unwrap();
        assert!(instances.is_empty());
        assert!(draws.iter().all(|draw| draw.instance_count == 0));
        selection.work.push(WorkRecord {
            meta: [0, 0, 0, 9001],
            ..Default::default()
        });
        assert!(build_instances(&selection, &catalogue, &frame).is_err());
    }

    #[test]
    fn fine_culling_rejects_plants_behind_camera() {
        let world = World::new();
        let camera = Camera::new();
        let mut frame = Frame {
            world: &world,
            camera: &camera,
            time: 0.0,
            culling: false,
            forced_lod: Some(0),
            debug: false,
        };
        let catalogue = Catalogue::new();
        let mut selection = Selection::default();
        template_scene::select(&frame, &catalogue, &mut selection).unwrap();
        let unculled = build_instances(&selection, &catalogue, &frame).unwrap().0;
        frame.culling = true;
        let culled = build_instances(&selection, &catalogue, &frame).unwrap().0;
        assert!(!culled.is_empty());
        assert!(culled.len() < unculled.len());
    }
}
