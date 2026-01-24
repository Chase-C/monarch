//! Indirect command buffer management for GPU-driven rendering.
//!
//! Manages the buffers needed for indirect draw calls with GPU culling.

use std::mem::size_of;

use monarch_gpu::{
    monarch::ResourceManager,
    types::{self, Handle, BufferUsage, MemoryLocation},
};

use super::types::{BoundingSphere, DrawData, DrawIndexedIndirectCommand};

/// Configuration for creating an IndirectCommandManager.
pub struct IndirectCommandManagerDesc {
    /// Maximum number of draw calls
    pub max_draws: u32,
    /// Whether to use double buffering for frame overlap
    pub double_buffered: bool,
}

impl Default for IndirectCommandManagerDesc {
    fn default() -> Self {
        Self {
            max_draws: 4096,
            double_buffered: true,
        }
    }
}

/// Manages buffers for GPU-driven indirect rendering.
///
/// Provides input buffers for CPU upload and output buffers for GPU culling.
/// Uses double-buffering to allow CPU uploads while GPU is rendering previous frame.
pub struct IndirectCommandManager {
    /// Input draw commands (CPU -> GPU, pre-cull)
    input_commands: [Handle<types::Buffer>; 2],
    /// Output draw commands (GPU writes post-cull)
    output_commands: [Handle<types::Buffer>; 2],
    /// Atomic draw count (GPU writes surviving count)
    count_buffer: [Handle<types::Buffer>; 2],
    /// Per-draw instance data (transform/material indices)
    draw_data: [Handle<types::Buffer>; 2],
    /// Bounding spheres for culling
    bounds: [Handle<types::Buffer>; 2],

    /// Buffer device addresses for shader access
    input_commands_addr: [u64; 2],
    output_commands_addr: [u64; 2],
    count_buffer_addr: [u64; 2],
    draw_data_addr: [u64; 2],
    bounds_addr: [u64; 2],

    /// Current frame index for double buffering
    frame_index: usize,
    /// Maximum number of draws supported
    max_draws: u32,
    /// Current number of draws queued
    draw_count: u32,
    /// Whether double buffering is enabled
    double_buffered: bool,
}

impl IndirectCommandManager {
    /// Create a new indirect command manager.
    pub fn new<A: monarch_gpu::Api>(
        resource_manager: &mut A::ResourceManager,
        desc: &IndirectCommandManagerDesc,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let num_buffers = if desc.double_buffered { 2 } else { 1 };
        let max_draws = desc.max_draws;

        let command_size = size_of::<DrawIndexedIndirectCommand>() as u64;
        let draw_data_size = size_of::<DrawData>() as u64;
        let bounds_size = size_of::<BoundingSphere>() as u64;

        let mut input_commands = [Handle::null(), Handle::null()];
        let mut output_commands = [Handle::null(), Handle::null()];
        let mut count_buffer = [Handle::null(), Handle::null()];
        let mut draw_data = [Handle::null(), Handle::null()];
        let mut bounds = [Handle::null(), Handle::null()];

        let mut input_commands_addr = [0u64; 2];
        let mut output_commands_addr = [0u64; 2];
        let mut count_buffer_addr = [0u64; 2];
        let mut draw_data_addr = [0u64; 2];
        let mut bounds_addr = [0u64; 2];

        for i in 0..num_buffers {
            // Input commands - CPU writable, used as indirect source
            input_commands[i] = resource_manager.create_buffer(&types::BufferDesc {
                debug_name: Some(format!("IndirectInputCommands[{}]", i)),
                size: (command_size * max_draws as u64) as usize,
                usage: BufferUsage::Indirect | BufferUsage::Storage | BufferUsage::TransferDst,
                location: MemoryLocation::CpuToGpu,
            })?;

            // Output commands - GPU writable, used as indirect source after culling
            output_commands[i] = resource_manager.create_buffer(&types::BufferDesc {
                debug_name: Some(format!("IndirectOutputCommands[{}]", i)),
                size: (command_size * max_draws as u64) as usize,
                usage: BufferUsage::Indirect | BufferUsage::Storage,
                location: MemoryLocation::GpuOnly,
            })?;

            // Count buffer - atomic counter for surviving draws
            count_buffer[i] = resource_manager.create_buffer(&types::BufferDesc {
                debug_name: Some(format!("IndirectCount[{}]", i)),
                size: size_of::<u32>(),
                usage: BufferUsage::Indirect | BufferUsage::Storage | BufferUsage::TransferDst,
                location: MemoryLocation::GpuOnly,
            })?;

            // Draw data - per-instance data for shaders
            draw_data[i] = resource_manager.create_buffer(&types::BufferDesc {
                debug_name: Some(format!("DrawData[{}]", i)),
                size: (draw_data_size * max_draws as u64) as usize,
                usage: BufferUsage::Storage | BufferUsage::TransferDst,
                location: MemoryLocation::CpuToGpu,
            })?;

            // Bounds - bounding spheres for culling
            bounds[i] = resource_manager.create_buffer(&types::BufferDesc {
                debug_name: Some(format!("Bounds[{}]", i)),
                size: (bounds_size * max_draws as u64) as usize,
                usage: BufferUsage::Storage | BufferUsage::TransferDst,
                location: MemoryLocation::CpuToGpu,
            })?;

            // Get device addresses - requires looking them up from the registry
            // For now, store 0 and let the caller set them after creation
            // TODO: Add a method to ResourceManager to get buffer device address
            input_commands_addr[i] = 0;
            output_commands_addr[i] = 0;
            count_buffer_addr[i] = 0;
            draw_data_addr[i] = 0;
            bounds_addr[i] = 0;
        }

        // If not double buffered, duplicate the first buffer handles
        if !desc.double_buffered {
            input_commands[1] = input_commands[0];
            output_commands[1] = output_commands[0];
            count_buffer[1] = count_buffer[0];
            draw_data[1] = draw_data[0];
            bounds[1] = bounds[0];
        }

        Ok(Self {
            input_commands,
            output_commands,
            count_buffer,
            draw_data,
            bounds,
            input_commands_addr,
            output_commands_addr,
            count_buffer_addr,
            draw_data_addr,
            bounds_addr,
            frame_index: 0,
            max_draws,
            draw_count: 0,
            double_buffered: desc.double_buffered,
        })
    }

    /// Reset for a new frame, clearing draw count.
    pub fn begin_frame(&mut self) {
        self.draw_count = 0;
    }

    /// Advance to the next frame (for double buffering).
    pub fn end_frame(&mut self) {
        if self.double_buffered {
            self.frame_index = (self.frame_index + 1) % 2;
        }
    }

    /// Get the current draw count.
    pub fn draw_count(&self) -> u32 {
        self.draw_count
    }

    /// Get the maximum number of draws.
    pub fn max_draws(&self) -> u32 {
        self.max_draws
    }

    /// Check if there's room for more draws.
    pub fn has_capacity(&self, count: u32) -> bool {
        self.draw_count + count <= self.max_draws
    }

    /// Reserve space for draws and return the starting index.
    pub fn reserve(&mut self, count: u32) -> Option<u32> {
        if !self.has_capacity(count) {
            return None;
        }
        let start = self.draw_count;
        self.draw_count += count;
        Some(start)
    }

    /// Get the input commands buffer for the current frame.
    pub fn input_commands_buffer(&self) -> Handle<types::Buffer> {
        self.input_commands[self.frame_index]
    }

    /// Get the output commands buffer for the current frame.
    pub fn output_commands_buffer(&self) -> Handle<types::Buffer> {
        self.output_commands[self.frame_index]
    }

    /// Get the count buffer for the current frame.
    pub fn count_buffer(&self) -> Handle<types::Buffer> {
        self.count_buffer[self.frame_index]
    }

    /// Get the draw data buffer for the current frame.
    pub fn draw_data_buffer(&self) -> Handle<types::Buffer> {
        self.draw_data[self.frame_index]
    }

    /// Get the bounds buffer for the current frame.
    pub fn bounds_buffer(&self) -> Handle<types::Buffer> {
        self.bounds[self.frame_index]
    }

    /// Get buffer device addresses for the current frame.
    pub fn buffer_addresses(&self) -> IndirectBufferAddresses {
        IndirectBufferAddresses {
            input_commands: self.input_commands_addr[self.frame_index],
            output_commands: self.output_commands_addr[self.frame_index],
            count: self.count_buffer_addr[self.frame_index],
            draw_data: self.draw_data_addr[self.frame_index],
            bounds: self.bounds_addr[self.frame_index],
        }
    }

    /// Set buffer device addresses (called after buffer creation with registry access).
    pub fn set_buffer_addresses(&mut self, frame: usize, addresses: IndirectBufferAddresses) {
        if frame < 2 {
            self.input_commands_addr[frame] = addresses.input_commands;
            self.output_commands_addr[frame] = addresses.output_commands;
            self.count_buffer_addr[frame] = addresses.count;
            self.draw_data_addr[frame] = addresses.draw_data;
            self.bounds_addr[frame] = addresses.bounds;
        }
    }

    /// Get the stride (size) of a single indirect command.
    pub fn command_stride(&self) -> u32 {
        size_of::<DrawIndexedIndirectCommand>() as u32
    }

    /// Get the stride (size) of a single draw data entry.
    pub fn draw_data_stride(&self) -> u32 {
        size_of::<DrawData>() as u32
    }

    /// Get the stride (size) of a single bounds entry.
    pub fn bounds_stride(&self) -> u32 {
        size_of::<BoundingSphere>() as u32
    }
}

/// Buffer device addresses for indirect rendering.
#[derive(Clone, Copy, Debug, Default)]
pub struct IndirectBufferAddresses {
    /// Input commands buffer address
    pub input_commands: u64,
    /// Output commands buffer address
    pub output_commands: u64,
    /// Count buffer address
    pub count: u64,
    /// Draw data buffer address
    pub draw_data: u64,
    /// Bounds buffer address
    pub bounds: u64,
}

/// Builder for constructing draw commands to upload.
pub struct DrawCommandBuilder {
    commands: Vec<DrawIndexedIndirectCommand>,
    draw_data: Vec<DrawData>,
    bounds: Vec<BoundingSphere>,
}

impl DrawCommandBuilder {
    /// Create a new builder with the given capacity.
    pub fn new(capacity: usize) -> Self {
        Self {
            commands: Vec::with_capacity(capacity),
            draw_data: Vec::with_capacity(capacity),
            bounds: Vec::with_capacity(capacity),
        }
    }

    /// Clear all queued commands.
    pub fn clear(&mut self) {
        self.commands.clear();
        self.draw_data.clear();
        self.bounds.clear();
    }

    /// Add a draw command.
    pub fn push(
        &mut self,
        command: DrawIndexedIndirectCommand,
        data: DrawData,
        bound: BoundingSphere,
    ) {
        self.commands.push(command);
        self.draw_data.push(data);
        self.bounds.push(bound);
    }

    /// Get the number of commands.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// Check if empty.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Get the commands slice.
    pub fn commands(&self) -> &[DrawIndexedIndirectCommand] {
        &self.commands
    }

    /// Get the draw data slice.
    pub fn draw_data(&self) -> &[DrawData] {
        &self.draw_data
    }

    /// Get the bounds slice.
    pub fn bounds(&self) -> &[BoundingSphere] {
        &self.bounds
    }

    /// Get commands as bytes for upload.
    pub fn commands_bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.commands)
    }

    /// Get draw data as bytes for upload.
    pub fn draw_data_bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.draw_data)
    }

    /// Get bounds as bytes for upload.
    pub fn bounds_bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.bounds)
    }
}

impl Default for DrawCommandBuilder {
    fn default() -> Self {
        Self::new(256)
    }
}
