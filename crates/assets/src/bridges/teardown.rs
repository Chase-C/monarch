use crate::{AssetId, Teardown};

use monarch_gpu::gpu::{Api, ResourceManager};
use monarch_gpu::types::{Buffer, Handle};

use super::GpuTexture;

/// Teardown for GPU textures. Destroys `Handle<Texture>` resources
/// that have been displaced by `Recreated` or removed by `Destroyed`.
pub struct GpuTextureTeardown<A: Api>(std::marker::PhantomData<A>);

impl<A: Api + 'static> Teardown for GpuTextureTeardown<A> {
    type Form = GpuTexture;
    type Context = A::ResourceManager;

    fn teardown(
        garbage: Vec<(AssetId, GpuTexture)>,
        rm: &mut A::ResourceManager,
    ) {
        for (_id, gpu_tex) in garbage {
            if let Err(e) = rm.destroy_texture(gpu_tex.handle) {
                log::error!("Failed to destroy GPU texture: {}", e);
            }
        }
    }
}

/// Teardown for GPU buffers. Destroys `Handle<Buffer>` resources
/// from the garbage queue.
pub struct GpuBufferTeardown<A: Api>(std::marker::PhantomData<A>);

impl<A: Api + 'static> Teardown for GpuBufferTeardown<A> {
    type Form = Handle<Buffer>;
    type Context = A::ResourceManager;

    fn teardown(
        garbage: Vec<(AssetId, Handle<Buffer>)>,
        rm: &mut A::ResourceManager,
    ) {
        for (_id, handle) in garbage {
            if let Err(e) = rm.destroy_buffer(handle) {
                log::error!("Failed to destroy GPU buffer: {}", e);
            }
        }
    }
}
