use super::error::GltfError;

/// Pre-extracted accessor data from a single glTF primitive.
///
/// All fields except `positions` are optional — the glTF spec only requires
/// position data. Each `Vec` (when present) has the same length as `positions`.
///
/// This struct decouples the `gltf` crate's reader API from vertex construction,
/// allowing [`GltfVertex`](super::vertex::GltfVertex) implementations to select
/// only the attributes they need.
pub struct PrimitiveData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Option<Vec<[f32; 3]>>,
    pub tex_coords_0: Option<Vec<[f32; 2]>>,
    pub tex_coords_1: Option<Vec<[f32; 2]>>,
    pub tangents: Option<Vec<[f32; 4]>>,
    pub colors_0: Option<Vec<[f32; 4]>>,
    pub joints_0: Option<Vec<[u16; 4]>>,
    pub weights_0: Option<Vec<[f32; 4]>>,
    pub indices: Option<Vec<u32>>,
}

impl PrimitiveData {
    /// Extract accessor data from a glTF primitive.
    ///
    /// Reads all available standard attributes. Positions are required;
    /// returns `GltfError::MissingPositions` if absent.
    pub fn from_gltf(
        primitive: &gltf::Primitive,
        buffers: &[gltf::buffer::Data],
    ) -> Result<Self, GltfError> {
        let reader = primitive.reader(|buf| Some(&buffers[buf.index()]));

        let positions: Vec<[f32; 3]> = reader
            .read_positions()
            .ok_or(GltfError::MissingPositions)?
            .collect();

        let normals = reader
            .read_normals()
            .map(|iter| iter.collect());

        let tex_coords_0 = reader
            .read_tex_coords(0)
            .map(|iter| iter.into_f32().collect());

        let tex_coords_1 = reader
            .read_tex_coords(1)
            .map(|iter| iter.into_f32().collect());

        let tangents = reader
            .read_tangents()
            .map(|iter| iter.collect());

        let colors_0 = reader
            .read_colors(0)
            .map(|iter| iter.into_rgba_f32().collect());

        let joints_0 = reader
            .read_joints(0)
            .map(|iter| iter.into_u16().collect());

        let weights_0 = reader
            .read_weights(0)
            .map(|iter| iter.into_f32().collect());

        let indices = reader
            .read_indices()
            .map(|iter| iter.into_u32().collect());

        Ok(Self {
            positions,
            normals,
            tex_coords_0,
            tex_coords_1,
            tangents,
            colors_0,
            joints_0,
            weights_0,
            indices,
        })
    }
}
