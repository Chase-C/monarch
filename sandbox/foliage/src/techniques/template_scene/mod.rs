//! Optional shared model for controlled template-based comparisons, not a technique interface.
pub mod packing;
pub mod templates;

use monarch_gpu::{traits::*, *};
use packing::{MAX_CANDIDATES_PER_WORK, Selection, View, WorkRecord};
use templates::{Catalogue, CatalogueHeader};

use crate::{
    Result,
    harness::{Frame, Manager, ViewUniform},
};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Scene {
    pub view: ViewUniform,
    pub data: u64,
    pub catalogue: u64,
}
const _: () = assert!(std::mem::size_of::<Scene>() == 128);
const _: () = assert!(std::mem::offset_of!(Scene, data) == 112);

pub fn upload<T: Copy>(
    manager: &mut Manager,
    name: &str,
    data: &[T],
    usage: BufferUsage,
) -> Result<(Handle<Buffer>, u64)> {
    let buffer = manager.create_buffer(&BufferDesc {
        debug_name: Some(name),
        size: std::mem::size_of_val(data).max(16),
        usage,
        location: MemoryLocation::CpuToGpu,
        ..Default::default()
    })?;
    if !data.is_empty() {
        manager.copy_slice_to_buffer(SliceToBufferCopyDesc {
            slice: data,
            buffer,
            offset: 0,
        })?;
    }
    Ok((buffer, manager.buffer_gpu_ptr(buffer)?))
}

pub fn upload_catalogue(
    manager: &mut Manager,
    catalogue: &Catalogue,
) -> Result<u64> {
    catalogue.validate();
    // Startup-only resources live in the resource manager until application shutdown.
    let (_, species) = upload(manager, "species", &catalogue.species, BufferUsage::Storage)?;
    let (_, templates) = upload(manager, "templates", &catalogue.templates, BufferUsage::Storage)?;
    let (_, vertices) = upload(manager, "template_vertices", &catalogue.vertices, BufferUsage::Storage)?;
    let (_, triangles) = upload(
        manager,
        "template_triangles",
        &catalogue.triangles,
        BufferUsage::Storage,
    )?;
    let (_, address) = upload(
        manager,
        "catalogue",
        &[CatalogueHeader {
            species,
            templates,
            vertices,
            triangles,
        }],
        BufferUsage::Storage,
    )?;
    Ok(address)
}

pub fn select(
    frame: &Frame<'_>,
    catalogue: &Catalogue,
    selection: &mut Selection,
) -> Result<()> {
    packing::select(
        frame.world,
        &View {
            eye: frame.camera.eye,
            radius: catalogue.max_radius(),
            view_projection: frame.camera.matrix(),
            culling: frame.culling,
            forced_lod: frame.forced_lod,
        },
        selection,
    );
    validate_work(&selection.work, catalogue.species.len())
}

pub fn validate_work(
    work: &[WorkRecord],
    species_count: usize,
) -> Result<()> {
    for record in work {
        if record.meta[3] as usize >= species_count {
            return Err(format!(
                "Population references species {} absent from the catalogue",
                record.meta[3]
            )
            .into());
        }
        assert!(record.control[1] < 3 && record.control[0] <= MAX_CANDIDATES_PER_WORK);
    }
    Ok(())
}
