//! GPU procedural generation; task and direct mesh are variants of this technique.
use monarch_gpu::{traits::*, types::PushData, *};

use super::{
    Stats,
    template_scene::{
        self, Scene,
        packing::{MAX_CANDIDATES_PER_WORK, MAX_TRIANGLES, MAX_VERTICES, Selection, WorkRecord},
        templates::Catalogue,
        upload, upload_catalogue,
    },
};
use crate::{
    Result,
    harness::{Commands, Frame, Manager, Targets},
};

pub struct ProceduralMesh {
    foliage: Handle<Shader>,
    direct_foliage: Handle<Shader>,
    direct: bool,
    catalogue: Catalogue,
    selection: Selection,
    capacities: Vec<[u32; 3]>,
    catalogue_address: u64,
    work_buffer: Handle<Buffer>,
    work_address: u64,
    uploaded_work: Vec<WorkRecord>,
}

// Direct mesh dispatch cannot amplify, so each input must fit one output group.
fn split_direct_work(
    work: &[WorkRecord],
    capacities: &[[u32; 3]],
) -> Vec<WorkRecord> {
    let mut result = Vec::new();
    for record in work {
        let capacity = capacities[record.meta[3] as usize][record.control[1] as usize];
        assert!(capacity > 0);
        let mut offset = 0;
        while offset < record.control[0] {
            let mut part = *record;
            part.meta[2] += offset;
            part.control[0] = (record.control[0] - offset).min(capacity);
            result.push(part);
            offset += part.control[0];
        }
    }
    result
}

impl ProceduralMesh {
    pub fn new(
        manager: &mut Manager,
        format: ImageFormat,
        direct: bool,
    ) -> Result<Self> {
        let catalogue = Catalogue::new();
        let catalogue_address = upload_catalogue(manager, &catalogue)?;
        let mut shader = |name: &str, code: &[u8], task: Option<&[u8]>| {
            let mut stages = vec![
                ShaderEntry {
                    stage: ShaderStage::Mesh,
                    byte_code: code,
                    entry_point: "main",
                },
                ShaderEntry {
                    stage: ShaderStage::Fragment,
                    byte_code: include_bytes!("../../../shaders/bin/shared/foliage.frag.spv"),
                    entry_point: "main",
                },
            ];
            if let Some(code) = task {
                stages.push(ShaderEntry {
                    stage: ShaderStage::Task,
                    byte_code: code,
                    entry_point: "main",
                });
            }
            manager.create_shader(&ShaderDesc {
                debug_name: Some(name),
                pipeline_type: PipelineType::Mesh,
                stages: &stages,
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
            })
        };
        let foliage = shader(
            "foliage_dynamic_meshlets",
            include_bytes!("../../../shaders/bin/procedural_mesh/foliage.mesh.spv"),
            Some(include_bytes!("../../../shaders/bin/procedural_mesh/foliage.task.spv")),
        )?;
        let direct_foliage = shader(
            "foliage_direct_mesh",
            include_bytes!("../../../shaders/bin/procedural_mesh/foliage.direct.mesh.spv"),
            None,
        )?;
        let capacities = catalogue
            .species
            .iter()
            .map(|species| {
                std::array::from_fn(|tier| {
                    let geometry = catalogue.templates[species.templates[tier] as usize].range;
                    (MAX_VERTICES / geometry[1])
                        .min(MAX_TRIANGLES / geometry[3])
                        .min(MAX_CANDIDATES_PER_WORK)
                })
            })
            .collect();
        let (work_buffer, work_address) = upload::<WorkRecord>(manager, "generation_work", &[], BufferUsage::Storage)?;
        Ok(Self {
            foliage,
            direct_foliage,
            direct,
            catalogue,
            selection: Selection::default(),
            capacities,
            catalogue_address,
            work_buffer,
            work_address,
            uploaded_work: Vec::new(),
        })
    }

    pub fn name(&self) -> &'static str {
        if self.direct {
            "procedural-direct"
        } else {
            "procedural-task"
        }
    }

    pub fn toggle_variant(&mut self) {
        self.direct = !self.direct;
    }

    pub fn prepare(
        &mut self,
        manager: &mut Manager,
        frame: &Frame<'_>,
    ) -> Result<()> {
        template_scene::select(frame, &self.catalogue, &mut self.selection)?;
        let direct_work;
        let work = if self.direct {
            direct_work = split_direct_work(&self.selection.work, &self.capacities);
            &direct_work
        } else {
            &self.selection.work
        };
        if *work != self.uploaded_work {
            let (buffer, address) = upload(manager, "generation_work", work, BufferUsage::Storage)?;
            let previous = std::mem::replace(&mut self.work_buffer, buffer);
            self.work_address = address;
            self.uploaded_work.clone_from(work);
            // Immutable replacement: the previous buffer may still be in flight.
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
        let work_count = self.uploaded_work.len();
        if work_count == 0 {
            return Ok(());
        }
        let mut scene = Scene {
            view: frame.uniform(2.0 + u32::from(frame.debug) as f32 + 8.0 * u32::from(!frame.culling) as f32),
            data: self.work_address,
            catalogue: self.catalogue_address,
        };
        let mut pass = commands.begin_rendering(targets.load(u32::try_from(work_count.div_ceil(65535))?))?;
        for start in (0..work_count).step_by(65535) {
            scene.data = self.work_address + (start * std::mem::size_of::<WorkRecord>()) as u64;
            pass.draw_mesh(&MeshDrawDesc {
                shader: if self.direct { self.direct_foliage } else { self.foliage },
                push_data: Some(PushData::from(&scene)),
                workgroups: [(work_count - start).min(65535) as u32, 1, 1],
            })?;
        }
        Ok(())
    }

    pub fn stats(&self) -> Stats {
        Stats {
            records: self.uploaded_work.len(),
            record_label: "work batches",
            candidates: self.selection.candidates,
            dynamic_bytes: self.uploaded_work.len() * std::mem::size_of::<WorkRecord>(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        template_scene::{packing, validate_work},
        *,
    };
    use crate::scene::world::{BrushKind, World};

    #[test]
    fn unsupported_species_is_rejected_before_either_gpu_path() {
        let mut world = World::new();
        world.brush(glam::Vec2::ZERO, 3.0, BrushKind::Species(9001));
        let mut selection = Selection::default();
        packing::select(
            &world,
            &packing::View {
                eye: glam::Vec3::new(0.0, 4.0, 0.0),
                radius: 8.0,
                view_projection: glam::Mat4::IDENTITY,
                culling: false,
                forced_lod: Some(0),
            },
            &mut selection,
        );
        assert!(selection.work.iter().any(|work| work.meta[3] == 9001));
        assert!(validate_work(&selection.work, 4).is_err());
        assert!(validate_work(&selection.work, 9002).is_ok());
    }

    #[test]
    fn direct_work_preserves_every_candidate_and_field() {
        let catalogue = Catalogue::new();
        let capacities: Vec<[u32; 3]> = catalogue
            .species
            .iter()
            .map(|species| {
                std::array::from_fn(|tier| {
                    let geometry = catalogue.templates[species.templates[tier] as usize].range;
                    (MAX_VERTICES / geometry[1])
                        .min(MAX_TRIANGLES / geometry[3])
                        .min(MAX_CANDIDATES_PER_WORK)
                })
            })
            .collect();
        for (species_id, species) in catalogue.species.iter().enumerate() {
            for tier in 0..3 {
                let original = WorkRecord {
                    region: [-5.0, -5.0, 0.0, 0.0],
                    field: [20.0; 4],
                    size: [1.0; 4],
                    meta: [0, 123, 37, species_id as u32],
                    control: [32, tier as u32, 0, 0],
                };
                let split = split_direct_work(&[original], &capacities);
                let geometry = catalogue.templates[species.templates[tier] as usize].range;
                let mut next = original.meta[2];
                for part in split {
                    assert_eq!(part.meta[2], next);
                    assert_eq!(part.region, original.region);
                    assert_eq!(part.field, original.field);
                    assert_eq!(part.size, original.size);
                    assert!(part.control[0] * geometry[1] <= MAX_VERTICES);
                    assert!(part.control[0] * geometry[3] <= MAX_TRIANGLES);
                    next += part.control[0];
                }
                assert_eq!(next, original.meta[2] + original.control[0]);
            }
        }
        assert!(split_direct_work(&[], &[]).is_empty());
    }
}
