//! Scene loading from glTF files.

use std::path::Path;

use glam::Mat4;
use log::info;

use monarch_gpu as gpu;
use monarch_gpu::traits::*;
use monarch_gpu::types::*;

/// A vertex with position, normal, and texture coordinates.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 4],
    pub normal: [f32; 4],
    pub uv: [f32; 2],
    pub _padding: [f32; 2],
}

/// A loaded mesh ready for GPU rendering.
pub struct LoadedMesh {
    #[allow(dead_code)]
    pub vertex_buffer: gpu::Handle<gpu::Buffer>,
    pub vertex_gpu_ptr: u64,
    pub vertex_count: u32,
    pub transform: Mat4,
    pub material_index: Option<usize>,
}

/// A loaded material with texture indices.
pub struct LoadedMaterial {
    pub base_color_texture: Option<u32>,
    pub base_color_factor: [f32; 4],
    /// Alpha cutoff for masked materials (0.0 = opaque, no discard).
    pub alpha_cutoff: f32,
}

impl Default for LoadedMaterial {
    fn default() -> Self {
        Self {
            base_color_texture: None,
            base_color_factor: [1.0, 1.0, 1.0, 1.0],
            alpha_cutoff: 0.0,
        }
    }
}

/// A loaded scene containing meshes, materials, and textures.
pub struct Scene {
    pub meshes: Vec<LoadedMesh>,
    pub materials: Vec<LoadedMaterial>,
    pub textures: Vec<gpu::Handle<gpu::Texture>>,
    pub texture_bindless_indices: Vec<u32>,
}

impl Scene {
    /// Load a glTF scene from a file path.
    pub fn load_gltf<A: gpu::Api>(
        path: impl AsRef<Path>,
        resource_manager: &mut A::ResourceManager,
        dispatcher: &A::Dispatcher,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let path = path.as_ref();

        info!("Loading glTF: {:?}", path);

        let (document, buffers, images) = gltf::import(path)?;

        // Batch upload all textures in a single command buffer
        let (textures, image_bindless_indices) =
            Self::upload_textures_batched::<A>(resource_manager, dispatcher, &images)?;

        // Map glTF texture indices to bindless indices via texture→image relationship
        let texture_bindless_indices: Vec<u32> = document
            .textures()
            .map(|tex| {
                let image_index = tex.source().index();
                image_bindless_indices[image_index]
            })
            .collect();

        info!("Loaded {} textures", textures.len());

        // Load materials
        let materials: Vec<LoadedMaterial> = document
            .materials()
            .map(|mat| {
                let pbr = mat.pbr_metallic_roughness();
                let base_color_texture = pbr
                    .base_color_texture()
                    .map(|info| info.texture().index() as u32);

                let alpha_cutoff = match mat.alpha_mode() {
                    gltf::material::AlphaMode::Mask => mat.alpha_cutoff().unwrap_or(0.5),
                    _ => 0.0,
                };

                LoadedMaterial {
                    base_color_texture,
                    base_color_factor: pbr.base_color_factor(),
                    alpha_cutoff,
                }
            })
            .collect();

        info!("Loaded {} materials", materials.len());

        let mut meshes = Vec::new();
        for node in document.nodes() {
            let transform = Mat4::from_cols_array_2d(&node.transform().matrix());

            if let Some(mesh) = node.mesh() {
                for primitive in mesh.primitives() {
                    if let Some(loaded_mesh) =
                        Self::load_primitive::<A>(resource_manager, &buffers, &primitive, transform)?
                    {
                        let material_index = primitive.material().index();
                        meshes.push(LoadedMesh {
                            material_index,
                            ..loaded_mesh
                        });
                    }
                }
            }
        }

        info!("Loaded {} meshes", meshes.len());

        Ok(Scene {
            meshes,
            materials,
            textures,
            texture_bindless_indices,
        })
    }

    /// Upload all textures in a single batched command buffer to avoid synchronization issues.
    fn upload_textures_batched<A: gpu::Api>(
        resource_manager: &mut A::ResourceManager,
        dispatcher: &A::Dispatcher,
        images: &[gltf::image::Data],
    ) -> Result<(Vec<gpu::Handle<gpu::Texture>>, Vec<u32>), Box<dyn std::error::Error>> {
        if images.is_empty() {
            return Ok((Vec::new(), Vec::new()));
        }

        let mut textures = Vec::with_capacity(images.len());
        let mut staging_buffers = Vec::with_capacity(images.len());
        let mut rgba_data_vec = Vec::with_capacity(images.len());

        info!("Loading {} textures", images.len());

        // Phase 1: Create all textures and staging buffers, copy data to staging
        for (i, image) in images.iter().enumerate() {
            info!("Loading texture {} ({}x{} - {:?})", i, image.width, image.height, image.format);

            // Convert to RGBA if needed
            let rgba_data: Vec<u8> = match image.format {
                gltf::image::Format::R8G8B8 => {
                    image.pixels.chunks(3)
                        .flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255])
                        .collect()
                }
                gltf::image::Format::R8G8B8A8 => {
                    image.pixels.clone()
                }
                gltf::image::Format::R8 => {
                    image.pixels.iter()
                        .flat_map(|&l| [l, l, l, 255])
                        .collect()
                }
                gltf::image::Format::R8G8 => {
                    image.pixels.chunks(2)
                        .flat_map(|la| [la[0], la[0], la[0], la[1]])
                        .collect()
                }
                other => {
                    log::warn!("Unsupported image format {:?}, skipping texture {}", other, i);
                    continue;
                }
            };

            info!("Texture {} size after RGBA conversion: {} bytes", i, rgba_data.len());

            let texture = resource_manager
                .create_texture(&gpu::TextureDesc {
                    debug_name: Some(format!("texture_{}", i)),
                    dimensions: [image.width, image.height, 1],
                    format: gpu::ImageFormat::R8G8B8A8SRGB,
                    usage: gpu::ImageUsage::Sampled | gpu::ImageUsage::TransferDst,
                    ..Default::default()
                })
                .map_err(|e| format!("Failed to create texture {}: {:?}", i, e))?;

            info!("Created texture {} handle", i);

            let staging_buffer = resource_manager
                .create_buffer(&gpu::BufferDesc {
                    debug_name: Some(format!("texture_{}_staging", i)),
                    size: rgba_data.len(),
                    usage: gpu::BufferUsage::TransferSrc,
                    location: gpu::MemoryLocation::CpuToGpu,
                    ..Default::default()
                })
                .map_err(|e| format!("Failed to create staging buffer {}: {:?}", i, e))?;

            info!("Created staging buffer {} handle", i);

            resource_manager
                .copy_slice_to_buffer(gpu::SliceToBufferCopyDesc {
                    slice: &rgba_data,
                    buffer: staging_buffer,
                    offset: 0,
                })
                .map_err(|e| format!("Failed to copy to staging {}: {:?}", i, e))?;

            info!("Copied data to staging buffer {}", i);

            textures.push(texture);
            staging_buffers.push(staging_buffer);
            rgba_data_vec.push((image.width, image.height));
        }

        // Phase 2: Record all barriers and copies into a single command buffer
        let mut cmd = dispatcher
            .begin_command_buffer()
            .map_err(|e| format!("Failed to begin command buffer: {:?}", e))?;

        // Transition all textures to TransferDst
        let pre_barriers: Vec<BarrierDesc> = textures.iter()
            .map(|&texture| BarrierDesc {
                barrier_type: BarrierType::Image {
                    texture,
                    old_layout: ImageLayout::Undefined,
                    new_layout: ImageLayout::TransferDst,
                    queue_transfer: None,
                },
                src_stage: PipelineStage::empty(),
                dst_stage: PipelineStage::Transfer,
            })
            .collect();

        cmd.insert_barriers(&pre_barriers)
            .map_err(|e| format!("Failed to insert pre-barriers: {:?}", e))?;

        // Copy all textures
        for (i, (&texture, &staging_buffer)) in textures.iter().zip(staging_buffers.iter()).enumerate() {
            let (width, height) = rgba_data_vec[i];
            cmd.copy_texture(&gpu::TextureCopyDesc {
                direction: gpu::TextureCopyDirection::BufferToTexture,
                texture,
                buffer: staging_buffer,
                regions: &[gpu::TextureCopyRegion {
                    buffer_offset: 0,
                    image_subresource: gpu::ImageSubresourceLayers::default(),
                    image_extent: gpu::Extent3D {
                        width,
                        height,
                        depth: 1,
                    },
                    ..Default::default()
                }],
            })
            .map_err(|e| format!("Failed to copy texture {}: {:?}", i, e))?;
        }

        // Transition all textures to General for shader access
        let post_barriers: Vec<BarrierDesc> = textures.iter()
            .map(|&texture| BarrierDesc {
                barrier_type: BarrierType::Image {
                    texture,
                    old_layout: ImageLayout::TransferDst,
                    new_layout: ImageLayout::General,
                    queue_transfer: None,
                },
                src_stage: PipelineStage::Transfer,
                dst_stage: PipelineStage::FragmentShader,
            })
            .collect();

        cmd.insert_barriers(&post_barriers)
            .map_err(|e| format!("Failed to insert post-barriers: {:?}", e))?;

        // Phase 3: Submit the single command buffer
        dispatcher
            .submit_command_buffer(cmd)
            .map_err(|e| format!("Failed to submit texture uploads: {:?}", e))?;

        // Phase 4: Wait for the upload to complete by cycling through the 2-frame
        // command buffer ring. Each begin_command_buffer blocks until its slot's
        // previous submission finishes, so two cycles guarantee the upload is done.
        for _ in 0..2 {
            let empty_cmd = dispatcher
                .begin_command_buffer()
                .map_err(|e| format!("Failed to begin sync command buffer: {:?}", e))?;
            dispatcher
                .submit_command_buffer(empty_cmd)
                .map_err(|e| format!("Failed to submit sync command buffer: {:?}", e))?;
        }

        // Phase 5: Destroy staging buffers now that the upload is complete
        info!("Freeing {} staging buffers", staging_buffers.len());
        for staging_buffer in staging_buffers {
            resource_manager
                .destroy_buffer(staging_buffer)
                .map_err(|e| format!("Failed to destroy staging buffer: {:?}", e))?;
        }

        // Phase 6: Get bindless indices (after submission ensures textures are ready)
        let mut texture_bindless_indices = Vec::with_capacity(textures.len());
        for (i, &texture) in textures.iter().enumerate() {
            let bindless_index = resource_manager
                .texture_bindless_index(texture)
                .map_err(|e| format!("Failed to get bindless index for texture {}: {:?}", i, e))?;
            texture_bindless_indices.push(bindless_index);
        }

        Ok((textures, texture_bindless_indices))
    }

    fn load_primitive<A: gpu::Api>(
        resource_manager: &mut A::ResourceManager,
        buffers: &[gltf::buffer::Data],
        primitive: &gltf::Primitive,
        transform: Mat4,
    ) -> Result<Option<LoadedMesh>, Box<dyn std::error::Error>> {
        let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));

        // Get positions
        let positions: Vec<[f32; 3]> = match reader.read_positions() {
            Some(iter) => iter.collect(),
            None => return Ok(None), // Skip primitives without positions
        };

        // Get normals (default to up if not present)
        let normals: Vec<[f32; 3]> = reader
            .read_normals()
            .map(|iter| iter.collect())
            .unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; positions.len()]);

        // Get texture coordinates (default to 0,0 if not present)
        let uvs: Vec<[f32; 2]> = reader
            .read_tex_coords(0)
            .map(|iter| iter.into_f32().collect())
            .unwrap_or_else(|| vec![[0.0, 0.0]; positions.len()]);

        // Get indices or generate them
        let indices: Vec<u32> = reader
            .read_indices()
            .map(|iter| iter.into_u32().collect())
            .unwrap_or_else(|| (0..positions.len() as u32).collect());

        // Build vertex buffer (unindexed for simplicity)
        let vertices: Vec<Vertex> = indices
            .iter()
            .map(|&i| {
                let i = i as usize;
                Vertex {
                    position: [positions[i][0], positions[i][1], positions[i][2], 1.0],
                    normal: [normals[i][0], normals[i][1], normals[i][2], 0.0],
                    uv: uvs[i],
                    _padding: [0.0, 0.0],
                }
            })
            .collect();

        let vertex_count = vertices.len() as u32;

        let vertex_buffer = resource_manager
            .create_buffer(&gpu::BufferDesc {
                debug_name: Some("mesh_vertices".to_string()),
                size: vertices.len() * std::mem::size_of::<Vertex>(),
                usage: gpu::BufferUsage::Storage,
                location: gpu::MemoryLocation::CpuToGpu,
                ..Default::default()
            })
            .map_err(|e| format!("Failed to create vertex buffer: {:?}", e))?;

        resource_manager
            .copy_slice_to_buffer(gpu::SliceToBufferCopyDesc {
                slice: &vertices,
                buffer: vertex_buffer,
                offset: 0,
            })
            .map_err(|e| format!("Failed to copy vertex data: {:?}", e))?;

        let vertex_gpu_ptr = resource_manager
            .buffer_gpu_ptr(vertex_buffer)
            .map_err(|e| format!("Failed to get buffer GPU ptr: {:?}", e))?;

        Ok(Some(LoadedMesh {
            vertex_buffer,
            vertex_gpu_ptr,
            vertex_count,
            transform,
            material_index: None,
        }))
    }

    /// Get the bindless texture index for a material's base color, or 0 (white) if none.
    #[allow(dead_code)]
    pub fn get_base_color_texture_index(&self, material_index: Option<usize>) -> u32 {
        material_index
            .and_then(|i| self.materials.get(i))
            .and_then(|m| m.base_color_texture)
            .and_then(|tex_idx| self.texture_bindless_indices.get(tex_idx as usize).copied())
            .unwrap_or(0) // Default to first texture or handle in shader
    }
}
