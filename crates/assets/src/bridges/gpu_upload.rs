use std::error::Error;
use std::marker::PhantomData;

use crate::{AssetId, Bridge, DirtyAsset, RawImage, SyncResult};

use monarch_gpu::gpu::{Api, CommandBuffer, Dispatcher, ResourceManager};
use monarch_gpu::types::*;

/// GPU-resident texture form. Stored in the asset system's form store
/// after a successful upload.
#[derive(Debug, Clone, Copy)]
pub struct GpuTexture {
    pub handle: Handle<Texture>,
    pub bindless_index: u32,
}

/// Bridge context for GPU texture upload. Holds mutable references to
/// the resource manager and dispatcher needed for GPU operations.
pub struct GpuUploadContext<'a, A: Api> {
    pub resource_manager: &'a mut A::ResourceManager,
    pub dispatcher: &'a A::Dispatcher,
}

/// Maximum textures to upload per `sync` call. Remaining dirty assets
/// are omitted from results and automatically re-enqueued by `run_bridge`.
const MAX_UPLOADS_PER_FRAME: usize = 32;

/// Bridge that uploads `RawImage` data to GPU textures.
///
/// For each dirty asset:
/// - If no existing GPU texture exists, creates a new one
/// - If an existing texture has matching dimensions, re-uploads in-place (`Updated`)
/// - If dimensions changed, creates a new texture (`Value` → `Recreated`)
///
/// Throttled to `MAX_UPLOADS_PER_FRAME` per sync call.
pub struct GpuUploadBridge<A: Api>(PhantomData<A>);

impl<A: Api> Bridge for GpuUploadBridge<A>
where
    A: 'static,
{
    type Source = RawImage;
    type Target = GpuTexture;
    type Context<'a> = GpuUploadContext<'a, A>;

    fn sync(
        dirty: &[DirtyAsset<'_, RawImage, GpuTexture>],
        ctx: &mut Self::Context<'_>,
    ) -> Vec<(AssetId, SyncResult<GpuTexture>)> {
        let mut results = Vec::new();

        for asset in dirty.iter().take(MAX_UPLOADS_PER_FRAME) {
            let rgba = asset.source.to_rgba8();
            let width = asset.source.width;
            let height = asset.source.height;

            // Check if we can re-upload in-place (same dimensions).
            if let Some(existing) = asset.target {
                match upload_to_existing::<A>(
                    ctx.resource_manager,
                    ctx.dispatcher,
                    existing.handle,
                    &rgba,
                    width,
                    height,
                ) {
                    Ok(true) => {
                        results.push((asset.id, SyncResult::Updated));
                        continue;
                    }
                    Ok(false) => {
                        // Dimensions changed — fall through to create new.
                    }
                    Err(e) => {
                        results.push((asset.id, SyncResult::Failed(e)));
                        continue;
                    }
                }
            }

            match upload_new::<A>(ctx.resource_manager, ctx.dispatcher, &rgba, width, height) {
                Ok(gpu_tex) => {
                    results.push((asset.id, SyncResult::Value(gpu_tex)));
                }
                Err(e) => {
                    results.push((asset.id, SyncResult::Failed(e)));
                }
            }
        }

        results
    }
}

/// Upload pixel data to a new GPU texture. Returns the `GpuTexture` form.
fn upload_new<A: Api>(
    rm: &mut A::ResourceManager,
    dispatcher: &A::Dispatcher,
    pixels: &[u8],
    width: u32,
    height: u32,
) -> Result<GpuTexture, Box<dyn Error + Send + Sync>> {
    let texture = rm
        .create_texture(&TextureDesc {
            debug_name: None,
            dimensions: [width, height, 1],
            format: ImageFormat::R8G8B8A8Unorm,
            usage: ImageUsage::Sampled | ImageUsage::Storage | ImageUsage::TransferDst,
            ..Default::default()
        })
        .map_err(boxed_send_sync)?;

    stage_and_upload::<A>(rm, dispatcher, texture, pixels, width, height)?;

    let bindless_index = rm.texture_bindless_index(texture).map_err(boxed_send_sync)?;

    Ok(GpuTexture {
        handle: texture,
        bindless_index,
    })
}

/// Attempt to re-upload to an existing texture. Returns `Ok(true)` if
/// the upload succeeded in-place, `Ok(false)` if dimensions don't match
/// (caller should create a new texture instead).
fn upload_to_existing<A: Api>(
    rm: &mut A::ResourceManager,
    dispatcher: &A::Dispatcher,
    texture: Handle<Texture>,
    pixels: &[u8],
    width: u32,
    height: u32,
) -> Result<bool, Box<dyn Error + Send + Sync>> {
    // TODO: Query texture dimensions from ResourceManager to compare.
    // For now, always create a new texture (conservative but correct).
    // When ResourceManager gains a texture_info() method, this can
    // compare dimensions and re-upload in-place when they match.
    let _ = (rm, dispatcher, texture, pixels, width, height);
    Ok(false)
}

/// One-shot helper: create texture, stage pixels, upload, return `GpuTexture`.
///
/// Use this for textures created outside the asset pipeline (e.g. default
/// white texture, procedural textures).
pub fn upload_texture_from_pixels<A: Api>(
    rm: &mut A::ResourceManager,
    dispatcher: &A::Dispatcher,
    pixels: &[u8],
    width: u32,
    height: u32,
    format: ImageFormat,
    debug_name: Option<&str>,
) -> Result<GpuTexture, Box<dyn Error + Send + Sync>> {
    let texture = rm
        .create_texture(&TextureDesc {
            debug_name: debug_name.map(|s| s.to_string()),
            dimensions: [width, height, 1],
            format,
            usage: ImageUsage::Sampled | ImageUsage::Storage | ImageUsage::TransferDst,
            ..Default::default()
        })
        .map_err(boxed_send_sync)?;

    stage_and_upload::<A>(rm, dispatcher, texture, pixels, width, height)?;

    let bindless_index = rm.texture_bindless_index(texture).map_err(boxed_send_sync)?;

    Ok(GpuTexture {
        handle: texture,
        bindless_index,
    })
}

/// Create a staging buffer, copy pixels, record barrier+copy commands,
/// submit, wait for completion, and destroy the staging buffer.
pub fn stage_and_upload<A: Api>(
    rm: &mut A::ResourceManager,
    dispatcher: &A::Dispatcher,
    texture: Handle<Texture>,
    pixels: &[u8],
    width: u32,
    height: u32,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let staging = rm
        .create_buffer(&BufferDesc {
            debug_name: None,
            size: pixels.len(),
            usage: BufferUsage::TransferSrc,
            location: MemoryLocation::CpuToGpu,
            scheme: BufferScheme::Managed,
        })
        .map_err(boxed_send_sync)?;

    rm.copy_slice_to_buffer(SliceToBufferCopyDesc {
        slice: pixels,
        buffer: staging,
        offset: 0,
    })
    .map_err(boxed_send_sync)?;

    let mut cmd = dispatcher.begin_command_buffer().map_err(boxed_send_sync)?;

    cmd.insert_barriers(&[BarrierDesc {
        barrier_type: BarrierType::Image {
            texture,
            old_layout: ImageLayout::Undefined,
            new_layout: ImageLayout::TransferDst,
            queue_transfer: None,
        },
        src_stage: PipelineStage::empty(),
        dst_stage: PipelineStage::Transfer,
    }])
    .map_err(boxed_send_sync)?;

    cmd.copy_texture(&TextureCopyDesc {
        direction: TextureCopyDirection::BufferToTexture,
        texture,
        buffer: staging,
        regions: &[TextureCopyRegion {
            image_extent: Extent3D {
                width,
                height,
                depth: 1,
            },
            ..Default::default()
        }],
    })
    .map_err(boxed_send_sync)?;

    cmd.insert_barriers(&[BarrierDesc {
        barrier_type: BarrierType::Image {
            texture,
            old_layout: ImageLayout::TransferDst,
            new_layout: ImageLayout::General,
            queue_transfer: None,
        },
        src_stage: PipelineStage::Transfer,
        dst_stage: PipelineStage::FragmentShader,
    }])
    .map_err(boxed_send_sync)?;

    dispatcher
        .submit_command_buffer(cmd)
        .map_err(boxed_send_sync)?;

    // Wait for upload completion by cycling the 2-frame ring buffer.
    for _ in 0..2 {
        let empty = dispatcher.begin_command_buffer().map_err(boxed_send_sync)?;
        dispatcher
            .submit_command_buffer(empty)
            .map_err(boxed_send_sync)?;
    }

    rm.destroy_buffer(staging).map_err(boxed_send_sync)?;

    Ok(())
}

/// Convert a `Box<dyn Error>` to `Box<dyn Error + Send + Sync>`.
fn boxed_send_sync(e: Box<dyn Error>) -> Box<dyn Error + Send + Sync> {
    // Box<dyn Error> may not be Send+Sync; wrap the message.
    e.to_string().into()
}
