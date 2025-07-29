//! Offset Allocator - A high-performance binned memory allocator with coalescing.
//!
//! This module implements a two-level binned free list allocator optimized for GPU memory
//! allocation patterns. It uses a small float representation for logarithmic size binning
//! and supports efficient coalescing of adjacent free blocks.
//!
//! # Algorithm
//!
//! The allocator uses a two-level binning system:
//! - **Top bins**: 32 bins covering large size ranges
//! - **Leaf bins**: 8 bins per top bin for fine-grained categorization
//! - **Total bins**: 256 bins covering the entire size spectrum
//!
//! Size-to-bin mapping uses the SmallFloat representation for logarithmic distribution,
//! ensuring that similar-sized allocations are grouped together efficiently.
//!
//! # Features
//!
//! - **Fast allocation**: O(1) average case with efficient bin searching
//! - **Coalescing**: Automatically merges adjacent free blocks to reduce fragmentation
//! - **Memory efficiency**: Minimal overhead per allocation
//! - **Type safety**: Uses strong types to prevent index confusion
//!
//! # Examples
//!
//! ```
//! use crate::allocate::sub_allocator::offset_allocator::OffsetAllocator;
//!
//! let mut allocator = OffsetAllocator::new(1024 * 1024, 1000)
//!     .expect("Failed to create allocator");
//!
//! // Allocate some memory
//! let allocation = allocator.allocate(1024).expect("Allocation failed");
//! println!("Allocated at offset: {}", allocation.offset());
//!
//! // Free the memory
//! allocator.free(allocation);
//! ```

use log::debug;
use std::fmt;
use std::num::NonZeroU32;

use super::super::small_float::SmallFloat;

/// Configuration constants for the binned allocator
mod config {
    /// Number of top-level bins (covers large size ranges)
    pub const NUM_TOP_BINS: u32 = 32;
    /// Number of leaf bins per top bin (fine-grained size categorization)
    pub const BINS_PER_LEAF: u32 = 8;
    /// Bit shift to extract top bin index from combined bin index
    pub const TOP_BINS_INDEX_SHIFT: u32 = 3;
    /// Bit mask to extract leaf bin index from combined bin index
    pub const LEAF_BINS_INDEX_MASK: u32 = 0x7;
    /// Total number of leaf bins in the system
    pub const NUM_LEAF_BINS: u32 = NUM_TOP_BINS * BINS_PER_LEAF;
}

use config::*;

/// A type-safe index into the bin array, backed by SmallFloat representation.
///
/// This provides logarithmic size distribution across bins while maintaining
/// type safety and preventing accidental index confusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BinIndex {
    float: SmallFloat,
}

impl BinIndex {
    /// Creates a BinIndex from a size, rounding up to ensure the bin can fit the size
    #[inline]
    pub fn from_size_round_up(size: u32) -> Self {
        Self {
            float: SmallFloat::from_uint_round_up(size),
        }
    }

    /// Creates a BinIndex from a size, rounding down for categorization
    #[inline]
    pub fn from_size_round_down(size: u32) -> Self {
        Self {
            float: SmallFloat::from_uint_round_down(size),
        }
    }

    /// Creates a BinIndex from raw bits (for internal use)
    #[inline]
    fn from_bits(bits: u32) -> Self {
        Self {
            float: SmallFloat::from_bits(bits),
        }
    }

    /// Returns the raw bits of this BinIndex
    #[inline]
    pub fn to_bits(self) -> u32 {
        self.float.to_bits()
    }

    /// Returns the approximate size this bin represents
    #[inline]
    pub fn approximate_size(self) -> u32 {
        self.float.to_uint()
    }

    /// Extracts the top bin index (0-31)
    #[inline]
    pub fn top_bin_index(self) -> u32 {
        self.to_bits() >> TOP_BINS_INDEX_SHIFT
    }

    /// Extracts the leaf bin index within the top bin (0-7)
    #[inline]
    pub fn leaf_bin_index(self) -> u32 {
        self.to_bits() & LEAF_BINS_INDEX_MASK
    }

    /// Returns the array index for this bin (0-255)
    #[inline]
    pub fn array_index(self) -> usize {
        self.to_bits() as usize
    }
}

impl fmt::Display for BinIndex {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(
            f,
            "Bin[{}:{}](~{})",
            self.top_bin_index(),
            self.leaf_bin_index(),
            self.approximate_size()
        )
    }
}

/// A type-safe index into the node array.
///
/// This prevents accidental confusion between node indices, allocation metadata,
/// and other integer values in the allocator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeIndex {
    index: NonZeroU32,
}

impl NodeIndex {
    /// Creates a new NodeIndex from a raw index.
    ///
    /// # Panics
    /// Panics if index is 0, as 0 is reserved as the "unused" sentinel.
    #[inline]
    pub fn new(index: u32) -> Option<Self> {
        NonZeroU32::new(index).map(|index| Self { index })
    }

    /// Returns the raw index value
    #[inline]
    pub fn get(self) -> u32 {
        self.index.get()
    }

    /// Returns the raw index as usize for array indexing
    #[inline]
    pub fn as_usize(self) -> usize {
        self.index.get() as usize
    }
}

impl fmt::Display for NodeIndex {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "Node[{}]", self.get())
    }
}

/// Comprehensive error types for allocation operations
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AllocError {
    /// No space available for the requested allocation size
    OutOfMemory {
        requested_size: u32,
        available_space: u32,
        largest_free_block: u32,
    },
    /// No free node slots available (allocator capacity exceeded)
    OutOfNodes { max_allocations: u32 },
    /// Invalid allocation size (typically 0 or exceeding total capacity)
    InvalidSize { requested_size: u32, max_size: u32 },
}

impl fmt::Display for AllocError {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        match self {
            AllocError::OutOfMemory {
                requested_size,
                available_space,
                largest_free_block,
            } => {
                write!(
                    f,
                    "Out of memory: requested {} bytes, {} bytes available, largest free block {} bytes",
                    requested_size, available_space, largest_free_block
                )
            },
            AllocError::OutOfNodes { max_allocations } => {
                write!(
                    f,
                    "Out of allocation slots: maximum {} allocations supported",
                    max_allocations
                )
            },
            AllocError::InvalidSize {
                requested_size,
                max_size,
            } => {
                write!(
                    f,
                    "Invalid allocation size: {} bytes (max: {} bytes)",
                    requested_size, max_size
                )
            },
        }
    }
}

impl std::error::Error for AllocError {}

/// A successful memory allocation result from the offset allocator.
///
/// This represents a contiguous region of memory that has been allocated
/// and provides both the offset within the allocator's address space
/// and metadata needed for deallocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffsetAllocation {
    /// Offset from the start of the allocator's memory region
    offset: u32,
    /// Size of the allocated region in bytes
    size: u32,
    /// Internal node index for deallocation (opaque to users)
    node_index: NodeIndex,
}

impl OffsetAllocation {
    /// Creates a new allocation result
    #[inline]
    pub(crate) fn new(
        offset: u32,
        size: u32,
        node_index: NodeIndex,
    ) -> Self {
        Self {
            offset,
            size,
            node_index,
        }
    }

    /// Returns the byte offset of this allocation from the start of the allocator's region
    #[inline]
    pub fn offset(self) -> u32 {
        self.offset
    }

    /// Returns the size of this allocation in bytes
    #[inline]
    pub fn size(self) -> u32 {
        self.size
    }

    /// Returns the internal node index (for allocator use only)
    #[inline]
    pub(crate) fn node_index(self) -> NodeIndex {
        self.node_index
    }
}

impl fmt::Display for OffsetAllocation {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(
            f,
            "Allocation[offset={}, size={}, node={}]",
            self.offset, self.size, self.node_index
        )
    }
}

/// Information about free regions in a specific bin
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    /// Approximate size of allocations that fit in this bin
    pub size: u32,
    /// Number of free blocks currently in this bin
    pub count: u32,
}

impl Default for Region {
    fn default() -> Self {
        Self { size: 0, count: 0 }
    }
}

impl fmt::Display for Region {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "Region[size={}, count={}]", self.size, self.count)
    }
}

/// Summary report of the allocator's current state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StorageReport {
    /// Total free space available across all bins
    pub total_free_space: u32,
    /// Size of the largest single free block available
    pub largest_free_region: u32,
}

impl fmt::Display for StorageReport {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(
            f,
            "StorageReport[free={}, largest={}]",
            self.total_free_space, self.largest_free_region
        )
    }
}

/// Detailed report showing free regions in every bin
#[derive(Debug, Clone)]
pub struct StorageReportFull {
    /// Information about free regions in each of the 256 bins
    pub free_regions: [Region; NUM_LEAF_BINS as usize],
}

impl Default for StorageReportFull {
    fn default() -> Self {
        Self {
            free_regions: [Region::default(); NUM_LEAF_BINS as usize],
        }
    }
}

impl fmt::Display for StorageReportFull {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        writeln!(f, "StorageReportFull:")?;
        for (i, region) in self.free_regions.iter().enumerate() {
            if region.count > 0 {
                writeln!(f, "  Bin[{}]: {}", i, region)?;
            }
        }
        Ok(())
    }
}

/// Internal node representing a memory block in the allocator.
///
/// Nodes are organized in two ways:
/// 1. **Bin lists**: Free nodes of similar sizes are linked together
/// 2. **Neighbor links**: All nodes (free and used) are linked by memory address order
///
/// This dual linking allows for fast size-based allocation and efficient coalescing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Node {
    /// Offset of this memory block from the start of the allocator's region
    data_offset: u32,
    /// Size of this memory block in bytes
    data_size: u32,
    /// Previous node in the same bin's free list (None if this is the head)
    bin_list_prev: Option<NodeIndex>,
    /// Next node in the same bin's free list (None if this is the tail)
    bin_list_next: Option<NodeIndex>,
    /// Previous node in memory address order (None if this is the first block)
    neighbor_prev: Option<NodeIndex>,
    /// Next node in memory address order (None if this is the last block)
    neighbor_next: Option<NodeIndex>,
    /// Whether this block is currently allocated
    used: bool,
}

impl Node {
    /// Creates a new free node with the given offset and size
    #[inline]
    fn new_free(
        data_offset: u32,
        data_size: u32,
    ) -> Self {
        Self {
            data_offset,
            data_size,
            bin_list_prev: None,
            bin_list_next: None,
            neighbor_prev: None,
            neighbor_next: None,
            used: false,
        }
    }

    /// Marks this node as used with the given size
    #[inline]
    fn mark_used(
        &mut self,
        size: u32,
    ) {
        self.data_size = size;
        self.used = true;
    }

    /// Marks this node as free
    #[inline]
    fn mark_free(&mut self) {
        self.used = false;
        self.bin_list_prev = None;
        self.bin_list_next = None;
    }

    /// Returns true if this node is currently allocated
    #[inline]
    fn is_used(self) -> bool {
        self.used
    }

    /// Returns true if this node is currently free
    #[inline]
    fn is_free(self) -> bool {
        !self.used
    }
}

impl Default for Node {
    fn default() -> Self {
        Self::new_free(0, 0)
    }
}

impl fmt::Display for Node {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(
            f,
            "Node[offset={}, size={}, {}]",
            self.data_offset,
            self.data_size,
            if self.used { "USED" } else { "FREE" }
        )
    }
}

/// Finds the index of the lowest set bit at or after the given start index.
///
/// This is used to efficiently find the next non-empty bin when searching for
/// a suitable allocation candidate.
///
/// # Arguments
/// * `bit_mask` - The bitmask to search within
/// * `start_bit_index` - The minimum bit index to consider
///
/// # Returns
/// The index of the lowest set bit >= start_bit_index, or None if no such bit exists
#[inline]
fn find_lowest_set_bit_after(
    bit_mask: u32,
    start_bit_index: u32,
) -> Option<u32> {
    if start_bit_index >= 32 {
        return None;
    }

    let mask_before_start_index = (1u32.wrapping_shl(start_bit_index)).wrapping_sub(1);
    let mask_after_start_index = !mask_before_start_index;
    let bits_after = bit_mask & mask_after_start_index;

    if bits_after == 0 {
        None
    } else {
        Some(bits_after.trailing_zeros())
    }
}

/// A high-performance offset allocator using binned free lists with coalescing.
///
/// This allocator is designed for scenarios where you need to manage offsets into
/// a contiguous memory region (such as GPU memory) with minimal fragmentation.
///
/// # Algorithm Details
///
/// The allocator uses a two-level binning system for O(1) allocation performance:
/// - 32 top bins cover exponentially increasing size ranges
/// - 8 leaf bins per top bin provide fine-grained size categorization  
/// - SmallFloat representation ensures logarithmic distribution of sizes
///
/// Free blocks are maintained in doubly-linked lists per bin, and all blocks
/// (free and allocated) are linked by memory order to enable efficient coalescing.
#[derive(Debug, Clone)]
pub struct OffsetAllocator {
    /// Total size of the memory region being managed
    total_size: u32,
    /// Maximum number of concurrent allocations supported
    max_allocations: u32,
    /// Current amount of free space across all bins
    free_storage: u32,

    /// Bitmask indicating which top bins have free blocks (32 bits)
    used_bins_top: u32,
    /// Bitmasks indicating which leaf bins have free blocks (8 bits each, 32 total)
    used_bins: [u8; NUM_TOP_BINS as usize],
    /// Head of the free list for each bin (None if bin is empty)
    bin_heads: [Option<NodeIndex>; NUM_LEAF_BINS as usize],

    /// All nodes (both free and allocated) in the system
    nodes: Vec<Node>,
    /// Stack of free node indices available for new allocations
    free_node_stack: Vec<NodeIndex>,
}

impl OffsetAllocator {
    /// Creates a new OffsetAllocator managing the specified memory region.
    ///
    /// # Arguments
    /// * `total_size` - Size of the memory region to manage (in bytes)
    /// * `max_allocations` - Maximum number of concurrent allocations supported
    ///
    /// # Returns
    /// A new allocator instance, or an error if the parameters are invalid
    ///
    /// # Examples
    /// ```
    /// # use crate::allocate::sub_allocator::offset_allocator::OffsetAllocator;
    /// let allocator = OffsetAllocator::new(1024 * 1024, 1000)
    ///     .expect("Failed to create allocator");
    /// ```
    pub fn new(
        total_size: u32,
        max_allocations: u32,
    ) -> Result<Self, AllocError> {
        if total_size == 0 {
            return Err(AllocError::InvalidSize {
                requested_size: 0,
                max_size: u32::MAX,
            });
        }

        if max_allocations == 0 {
            return Err(AllocError::OutOfNodes { max_allocations: 0 });
        }

        let mut allocator = Self {
            total_size,
            max_allocations,
            free_storage: 0,
            used_bins_top: 0,
            used_bins: [0; NUM_TOP_BINS as usize],
            bin_heads: [None; NUM_LEAF_BINS as usize],
            nodes: Vec::new(),
            free_node_stack: Vec::new(),
        };

        allocator.reset();
        Ok(allocator)
    }

    /// Resets the allocator to its initial state with all memory free.
    ///
    /// This is equivalent to freeing all allocations and defragmenting
    /// the entire memory region into a single large free block.
    pub fn reset(&mut self) {
        self.free_storage = 0;
        self.used_bins_top = 0;
        self.used_bins.fill(0);
        self.bin_heads.fill(None);

        // Initialize all nodes as available
        self.nodes.clear();
        self.nodes.resize(self.max_allocations as usize, Node::default());

        // Build the free node stack (in reverse order for better cache locality)
        self.free_node_stack.clear();
        self.free_node_stack
            .extend((1..self.max_allocations).rev().filter_map(NodeIndex::new));

        // Insert the entire memory region as one large free block
        if let Err(e) = self.insert_node_into_bin(self.total_size, 0) {
            debug!("Failed to insert initial free block: {}", e);
        }
    }

    /// Allocates a block of memory of the specified size.
    ///
    /// # Arguments
    /// * `size` - Size of the allocation in bytes
    ///
    /// # Returns
    /// An allocation result containing the offset and metadata, or an error if allocation fails
    ///
    /// # Examples
    /// ```
    /// # use crate::allocate::sub_allocator::offset_allocator::OffsetAllocator;
    /// let mut allocator = OffsetAllocator::new(1024, 100).unwrap();
    /// let allocation = allocator.allocate(64).expect("Allocation failed");
    /// println!("Allocated {} bytes at offset {}", allocation.size(), allocation.offset());
    /// ```
    pub fn allocate(
        &mut self,
        size: u32,
    ) -> Result<OffsetAllocation, AllocError> {
        if size == 0 {
            return Err(AllocError::InvalidSize {
                requested_size: size,
                max_size: self.total_size,
            });
        }

        if size > self.total_size {
            return Err(AllocError::InvalidSize {
                requested_size: size,
                max_size: self.total_size,
            });
        }

        if self.free_node_stack.is_empty() {
            return Err(AllocError::OutOfNodes {
                max_allocations: self.max_allocations,
            });
        }

        // Find the appropriate bin for this allocation size
        let min_bin_index = BinIndex::from_size_round_up(size);
        let min_top_bin_index = min_bin_index.top_bin_index();
        let min_leaf_bin_index = min_bin_index.leaf_bin_index();

        // Search for a suitable bin with free space
        let (top_bin_index, leaf_bin_index) = self
            .find_suitable_bin(min_top_bin_index, min_leaf_bin_index)
            .ok_or_else(|| {
                let report = self.storage_report();
                AllocError::OutOfMemory {
                    requested_size: size,
                    available_space: report.total_free_space,
                    largest_free_block: report.largest_free_region,
                }
            })?;

        // Get the bin index and node
        let bin_index = BinIndex::from_bits((top_bin_index << TOP_BINS_INDEX_SHIFT) | leaf_bin_index);
        let node_index = self.bin_heads[bin_index.array_index()].expect("Bin should have a head node");

        let node_total_size = self.nodes[node_index.as_usize()].data_size;
        let data_offset = self.nodes[node_index.as_usize()].data_offset;

        // Remove the node from its bin and mark it as used
        self.remove_node_from_bin(node_index, bin_index)?;
        self.nodes[node_index.as_usize()].mark_used(size);

        debug!("Free storage: {} (-{}) (allocate)", self.free_storage, node_total_size);

        // If there's leftover space, create a new free block
        let remainder_size = node_total_size - size;
        if remainder_size > 0 {
            let remainder_offset = data_offset + size;
            if let Ok(new_node_index) = self.insert_node_into_bin(remainder_size, remainder_offset) {
                // Link the new node into the neighbor chain
                self.link_neighbors(node_index, new_node_index);
            }
        }

        Ok(OffsetAllocation::new(data_offset, size, node_index))
    }

    /// Frees a previously allocated block, making it available for future allocations.
    ///
    /// This operation automatically coalesces the freed block with adjacent free blocks
    /// to reduce fragmentation.
    ///
    /// # Arguments
    /// * `allocation` - The allocation to free (obtained from a previous `allocate` call)
    ///
    /// # Examples
    /// ```
    /// # use crate::allocate::sub_allocator::offset_allocator::OffsetAllocator;
    /// let mut allocator = OffsetAllocator::new(1024, 100).unwrap();
    /// let allocation = allocator.allocate(64).unwrap();
    /// allocator.free(allocation); // Memory is now available for reuse
    /// ```
    pub fn free(
        &mut self,
        allocation: OffsetAllocation,
    ) {
        let node_index = allocation.node_index();

        if self.nodes.is_empty() || node_index.as_usize() >= self.nodes.len() {
            debug!("Attempted to free invalid allocation: {}", allocation);
            return;
        }

        debug_assert!(
            self.nodes[node_index.as_usize()].is_used(),
            "Attempted to free already-free node: {}",
            node_index
        );

        let mut offset = self.nodes[node_index.as_usize()].data_offset;
        let mut size = self.nodes[node_index.as_usize()].data_size;
        let mut neighbor_prev = self.nodes[node_index.as_usize()].neighbor_prev;
        let mut neighbor_next = self.nodes[node_index.as_usize()].neighbor_next;

        // Coalesce with previous neighbor if it's free
        if let Some(prev_index) = neighbor_prev {
            if self.nodes[prev_index.as_usize()].is_free() {
                let prev_node = &self.nodes[prev_index.as_usize()];
                offset = prev_node.data_offset;
                size += prev_node.data_size;
                neighbor_prev = prev_node.neighbor_prev;

                // Remove previous node from its bin
                if let Ok(prev_bin) = self.find_node_bin(prev_index) {
                    let _ = self.remove_node_from_bin(prev_index, prev_bin);
                }

                // Return the previous node to the free stack
                self.free_node_stack.push(prev_index);
            }
        }

        // Coalesce with next neighbor if it's free
        if let Some(next_index) = neighbor_next {
            if self.nodes[next_index.as_usize()].is_free() {
                let next_node = &self.nodes[next_index.as_usize()];
                size += next_node.data_size;
                neighbor_next = next_node.neighbor_next;

                // Remove next node from its bin
                if let Ok(next_bin) = self.find_node_bin(next_index) {
                    let _ = self.remove_node_from_bin(next_index, next_bin);
                }

                // Return the next node to the free stack
                self.free_node_stack.push(next_index);
            }
        }

        // Mark the current node as free and return it to the free stack
        self.nodes[node_index.as_usize()].mark_free();
        self.free_node_stack.push(node_index);

        // Create a new combined free block
        if let Ok(combined_node_index) = self.insert_node_into_bin(size, offset) {
            // Update neighbor links
            self.nodes[combined_node_index.as_usize()].neighbor_prev = neighbor_prev;
            self.nodes[combined_node_index.as_usize()].neighbor_next = neighbor_next;

            if let Some(prev_index) = neighbor_prev {
                self.nodes[prev_index.as_usize()].neighbor_next = Some(combined_node_index);
            }
            if let Some(next_index) = neighbor_next {
                self.nodes[next_index.as_usize()].neighbor_prev = Some(combined_node_index);
            }
        }
    }

    /// Returns the size of the given allocation.
    ///
    /// # Arguments
    /// * `allocation` - The allocation to query
    ///
    /// # Returns
    /// The size of the allocation in bytes
    pub fn allocation_size(
        &self,
        allocation: OffsetAllocation,
    ) -> u32 {
        allocation.size()
    }

    /// Generates a summary report of the allocator's current state.
    ///
    /// # Returns
    /// A report containing total free space and largest free block size
    pub fn storage_report(&self) -> StorageReport {
        let total_free_space = self.free_storage;

        let largest_free_region = if self.used_bins_top != 0 {
            // Find the largest non-empty bin
            let top_bin_index = 31 - self.used_bins_top.leading_zeros();
            let leaf_bin_mask = self.used_bins[top_bin_index as usize] as u32;
            let leaf_bin_index = 31 - leaf_bin_mask.leading_zeros();

            let bin_index = BinIndex::from_bits((top_bin_index << TOP_BINS_INDEX_SHIFT) | leaf_bin_index);
            bin_index.approximate_size()
        } else {
            0
        };

        StorageReport {
            total_free_space,
            largest_free_region,
        }
    }

    /// Generates a detailed report showing free regions in every bin.
    ///
    /// # Returns
    /// A detailed report with free block counts for each of the 256 bins
    pub fn storage_report_full(&self) -> StorageReportFull {
        let mut report = StorageReportFull::default();

        for i in 0..NUM_LEAF_BINS {
            let mut count = 0;
            let mut current_node = self.bin_heads[i as usize];

            // Walk the free list for this bin
            while let Some(node_index) = current_node {
                count += 1;
                current_node = self.nodes[node_index.as_usize()].bin_list_next;
            }

            let bin_index = BinIndex::from_bits(i);
            report.free_regions[i as usize] = Region {
                size: bin_index.approximate_size(),
                count,
            };
        }

        report
    }

    /// Returns true if the allocator has no active allocations.
    ///
    /// When empty, all memory is available as a single large free block.
    pub fn is_empty(&self) -> bool {
        self.free_storage == self.total_size
    }

    /// Returns the total size of the memory region being managed.
    pub fn total_size(&self) -> u32 {
        self.total_size
    }

    /// Returns the maximum number of concurrent allocations supported.
    pub fn max_allocations(&self) -> u32 {
        self.max_allocations
    }

    /// Returns the current amount of free space.
    pub fn free_space(&self) -> u32 {
        self.free_storage
    }

    /// Returns the current number of active allocations.
    pub fn active_allocations(&self) -> u32 {
        self.max_allocations - self.free_node_stack.len() as u32
    }

    /// Inserts a free block into the appropriate bin.
    ///
    /// # Arguments
    /// * `size` - Size of the free block
    /// * `data_offset` - Offset of the free block
    ///
    /// # Returns
    /// The node index of the inserted block, or an error if no nodes are available
    fn insert_node_into_bin(
        &mut self,
        size: u32,
        data_offset: u32,
    ) -> Result<NodeIndex, AllocError> {
        let node_index = self.free_node_stack.pop().ok_or(AllocError::OutOfNodes {
            max_allocations: self.max_allocations,
        })?;

        let bin_index = BinIndex::from_size_round_down(size);
        let top_bin_index = bin_index.top_bin_index();
        let leaf_bin_index = bin_index.leaf_bin_index();

        debug!("Getting node {} from free stack (insert_node_into_bin)", node_index);

        // Initialize the node
        self.nodes[node_index.as_usize()] = Node::new_free(data_offset, size);

        // Link into the bin's free list
        let old_head = self.bin_heads[bin_index.array_index()];
        self.nodes[node_index.as_usize()].bin_list_next = old_head;

        if let Some(old_head_index) = old_head {
            self.nodes[old_head_index.as_usize()].bin_list_prev = Some(node_index);
        }

        self.bin_heads[bin_index.array_index()] = Some(node_index);

        // Update bin bitmasks
        if old_head.is_none() {
            self.used_bins[top_bin_index as usize] |= 1 << leaf_bin_index;
            self.used_bins_top |= 1 << top_bin_index;
        }

        self.free_storage += size;
        debug!("Free storage: {} (+{}) (insert_node_into_bin)", self.free_storage, size);

        Ok(node_index)
    }

    /// Removes a node from its bin's free list.
    ///
    /// # Arguments
    /// * `node_index` - The node to remove
    /// * `bin_index` - The bin containing the node
    ///
    /// # Returns
    /// Ok if successful, or an error if the operation fails
    fn remove_node_from_bin(
        &mut self,
        node_index: NodeIndex,
        bin_index: BinIndex,
    ) -> Result<(), AllocError> {
        let node = &self.nodes[node_index.as_usize()];
        let prev = node.bin_list_prev;
        let next = node.bin_list_next;
        let node_size = node.data_size;

        // Update linked list pointers
        match prev {
            Some(prev_index) => {
                // Node is not the head of the list
                self.nodes[prev_index.as_usize()].bin_list_next = next;
                if let Some(next_index) = next {
                    self.nodes[next_index.as_usize()].bin_list_prev = prev;
                }
            },
            None => {
                // Node is the head of the list
                self.bin_heads[bin_index.array_index()] = next;
                if let Some(next_index) = next {
                    self.nodes[next_index.as_usize()].bin_list_prev = None;
                }

                // Update bitmasks if bin becomes empty
                if next.is_none() {
                    let top_bin_index = bin_index.top_bin_index();
                    let leaf_bin_index = bin_index.leaf_bin_index();

                    self.used_bins[top_bin_index as usize] &= !(1 << leaf_bin_index);
                    if self.used_bins[top_bin_index as usize] == 0 {
                        self.used_bins_top &= !(1 << top_bin_index);
                    }
                }
            },
        }

        self.free_storage -= node_size;
        Ok(())
    }

    /// Finds a suitable bin for allocation of the given minimum size.
    ///
    /// # Arguments
    /// * `min_top_bin` - Minimum top bin index to consider
    /// * `min_leaf_bin` - Minimum leaf bin index within the top bin
    ///
    /// # Returns
    /// (top_bin_index, leaf_bin_index) if a suitable bin is found, None otherwise
    fn find_suitable_bin(
        &self,
        min_top_bin: u32,
        min_leaf_bin: u32,
    ) -> Option<(u32, u32)> {
        // First, check if the minimum top bin has suitable leaf bins
        if (self.used_bins_top & (1 << min_top_bin)) != 0 {
            if let Some(leaf_index) =
                find_lowest_set_bit_after(self.used_bins[min_top_bin as usize] as u32, min_leaf_bin)
            {
                return Some((min_top_bin, leaf_index));
            }
        }

        // Search higher top bins
        if let Some(top_index) = find_lowest_set_bit_after(self.used_bins_top, min_top_bin + 1) {
            let leaf_index = self.used_bins[top_index as usize].trailing_zeros();
            Some((top_index, leaf_index))
        } else {
            None
        }
    }

    /// Finds the bin that contains the given node.
    ///
    /// # Arguments
    /// * `node_index` - The node to find
    ///
    /// # Returns
    /// The bin index containing the node, or an error if not found
    fn find_node_bin(
        &self,
        node_index: NodeIndex,
    ) -> Result<BinIndex, AllocError> {
        let node = &self.nodes[node_index.as_usize()];
        if node.is_used() {
            return Err(AllocError::InvalidSize {
                requested_size: 0,
                max_size: 0,
            });
        }
        Ok(BinIndex::from_size_round_down(node.data_size))
    }

    /// Links two nodes as neighbors in memory order.
    ///
    /// # Arguments
    /// * `left_node` - The node at a lower memory address
    /// * `right_node` - The node at a higher memory address
    fn link_neighbors(
        &mut self,
        left_node: NodeIndex,
        right_node: NodeIndex,
    ) {
        let original_next = self.nodes[left_node.as_usize()].neighbor_next;

        self.nodes[left_node.as_usize()].neighbor_next = Some(right_node);
        self.nodes[right_node.as_usize()].neighbor_prev = Some(left_node);
        self.nodes[right_node.as_usize()].neighbor_next = original_next;

        if let Some(next_index) = original_next {
            self.nodes[next_index.as_usize()].neighbor_prev = Some(right_node);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test data structure for allocation scenarios
    #[derive(Debug)]
    struct AllocationTestCase {
        allocator_size: u32,
        max_allocations: u32,
        allocation_size: u32,
        expected_offset: u32,
        description: &'static str,
    }

    /// Creates a test allocator with reasonable defaults
    fn create_test_allocator() -> OffsetAllocator {
        OffsetAllocator::new(1024 * 1024 * 256, 1000).expect("Failed to create test allocator")
    }

    #[test]
    fn the_first_allocation_has_an_offset_of_zero() {
        let mut allocator = create_test_allocator();
        let allocation = allocator.allocate(100).expect("First allocation should succeed");
        assert_eq!(allocation.offset(), 0, "First allocation should start at offset 0");
        assert_eq!(allocation.size(), 100, "Allocation should have requested size");
    }

    #[test]
    fn allocation_increments_the_offset_by_the_size_of_the_allocation() {
        let mut allocator = create_test_allocator();

        // Test zero-size allocation behavior (should be rejected)
        assert!(allocator.allocate(0).is_err(), "Zero-size allocation should fail");

        let test_cases = [(1, 0), (123, 1), (1234, 124)];

        for (size, expected_offset) in test_cases {
            let allocation = allocator
                .allocate(size)
                .expect(&format!("Allocation of {} bytes should succeed", size));
            assert_eq!(
                allocation.offset(),
                expected_offset,
                "Allocation of {} bytes should be at offset {}",
                size,
                expected_offset
            );
            assert_eq!(
                allocation.size(),
                size,
                "Allocation should have requested size {}",
                size
            );
        }
    }

    #[test]
    fn freeing_all_allocations_returns_the_allocator_to_its_initial_state() {
        let mut allocator = create_test_allocator();
        let initial_free_space = allocator.free_space();

        let allocations = [
            allocator.allocate(1).unwrap(),
            allocator.allocate(123).unwrap(),
            allocator.allocate(1234).unwrap(),
        ];

        assert!(
            allocator.free_space() < initial_free_space,
            "Free space should decrease after allocations"
        );

        // Free all allocations
        for allocation in allocations {
            allocator.free(allocation);
        }

        assert_eq!(
            allocator.free_space(),
            initial_free_space,
            "Free space should return to initial value after freeing all allocations"
        );
        assert!(
            allocator.is_empty(),
            "Allocator should be empty after freeing all allocations"
        );

        // Verify we can allocate the entire space again
        let full_allocation = allocator
            .allocate(initial_free_space)
            .expect("Should be able to allocate entire space after freeing everything");
        assert_eq!(full_allocation.offset(), 0, "Full allocation should start at offset 0");
    }

    #[test]
    fn allocation_reuses_freed_memory_from_same_sized_bin() {
        let mut allocator = create_test_allocator();

        let a = allocator.allocate(1024).unwrap();
        let b = allocator.allocate(1024).unwrap();

        assert_eq!(a.offset(), 0, "First allocation should be at offset 0");
        assert_eq!(b.offset(), 1024, "Second allocation should be at offset 1024");

        allocator.free(a);

        let c = allocator
            .allocate(1024)
            .expect("Allocation should succeed after freeing");
        assert_eq!(c.offset(), 0, "Reused allocation should be at original offset");
        assert_eq!(c.size(), 1024, "Reused allocation should have correct size");
    }

    #[test]
    fn an_allocation_does_not_reuse_memory_from_a_smaller_size_bin() {
        let mut allocator = create_test_allocator();

        let a = allocator.allocate(1024).unwrap();
        let b = allocator.allocate(2345).unwrap();

        assert_eq!(a.offset(), 0);
        assert_eq!(b.offset(), 1024);

        allocator.free(a);

        // Request size larger than freed block - should allocate new space
        let c = allocator.allocate(1025).expect("Allocation should succeed");
        assert_eq!(
            c.offset(),
            1024 + 2345,
            "Larger allocation should not reuse smaller freed block"
        );

        // Smaller allocations should be able to use the freed 1024-byte block
        let test_cases = [
            (128, 0),   // Should start at beginning of freed block
            (512, 128), // Should continue after previous allocation
        ];

        for (size, expected_offset) in test_cases {
            let allocation = allocator
                .allocate(size)
                .expect(&format!("Allocation of {} bytes should succeed", size));
            assert_eq!(
                allocation.offset(),
                expected_offset,
                "Allocation of {} bytes should be at offset {}",
                size,
                expected_offset
            );
        }

        // Another 1024-byte allocation should go to the end
        let f = allocator.allocate(1024).expect("Final allocation should succeed");
        assert_eq!(f.offset(), 1024 + 2345 + 1025, "Final allocation should be at the end");
    }

    #[test]
    fn allocator_has_zero_fragmentation_when_freeing_bins() {
        let allocator_size = 1024 * 1024 * 256; // 256 MB
        let block_size = 1024 * 1024; // 1 MB
        let num_blocks = 256;

        let mut allocator = OffsetAllocator::new(allocator_size, 10000).expect("Failed to create allocator");

        // Allocate 256x 1MB blocks
        let mut allocations = Vec::new();
        for i in 0..num_blocks {
            let allocation = allocator
                .allocate(block_size)
                .expect(&format!("Allocation {} should succeed", i));
            assert_eq!(
                allocation.offset(),
                i * block_size,
                "Allocation {} should be at expected offset",
                i
            );
            allocations.push(allocation);
        }

        // Verify all memory is used
        let report = allocator.storage_report();
        assert_eq!(report.total_free_space, 0, "No free space should remain");
        assert_eq!(report.largest_free_region, 0, "No free regions should exist");

        // Free four random slots for individual reallocation
        let random_slots = [243, 5, 123, 95];
        for &slot in &random_slots {
            allocator.free(allocations[slot]);
        }

        // Free four contiguous slots for coalescing test
        let contiguous_slots = [151, 152, 153, 154];
        for &slot in &contiguous_slots {
            allocator.free(allocations[slot]);
        }

        // Reallocate the random slots
        for &slot in &random_slots {
            allocations[slot] = allocator
                .allocate(block_size)
                .expect(&format!("Reallocation of slot {} should succeed", slot));
        }

        // Allocate a 4x larger block in place of the contiguous slots
        allocations[151] = allocator
            .allocate(block_size * 4)
            .expect("4x larger allocation should succeed in coalesced space");

        // Verify all allocations are valid
        for (i, allocation) in allocations.iter().enumerate() {
            if i < 152 || i > 154 {
                // Skip slots 152-154 as they were coalesced into slot 151
                if i != 152 && i != 153 && i != 154 {
                    assert!(
                        allocation.offset() < allocator_size,
                        "Allocation {} should have valid offset",
                        i
                    );
                }
            }
        }

        // Free all allocations (except slots 152-154 which are part of 151)
        for i in 0..num_blocks {
            if i != 152 && i != 153 && i != 154 {
                allocator.free(allocations[i as usize]);
            }
        }

        // Verify complete defragmentation
        let final_report = allocator.storage_report();
        assert_eq!(
            final_report.total_free_space, allocator_size,
            "All memory should be free after freeing all allocations"
        );
        assert_eq!(
            final_report.largest_free_region, allocator_size,
            "Largest free region should be the entire allocator"
        );

        // Verify we can allocate the entire space as one block
        let full_allocation = allocator
            .allocate(allocator_size)
            .expect("Should be able to allocate entire space after complete defragmentation");
        assert_eq!(full_allocation.offset(), 0, "Full allocation should start at offset 0");
    }

    #[test]
    fn error_handling_for_invalid_sizes() {
        let mut allocator = create_test_allocator();

        // Test zero-size allocation
        match allocator.allocate(0) {
            Err(AllocError::InvalidSize { requested_size: 0, .. }) => {},
            other => panic!("Expected InvalidSize error for zero allocation, got: {:?}", other),
        }

        // Test oversized allocation
        let oversized = allocator.total_size() + 1;
        match allocator.allocate(oversized) {
            Err(AllocError::InvalidSize {
                requested_size,
                max_size,
            }) => {
                assert_eq!(requested_size, oversized);
                assert_eq!(max_size, allocator.total_size());
            },
            other => panic!("Expected InvalidSize error for oversized allocation, got: {:?}", other),
        }
    }

    #[test]
    fn out_of_memory_error_handling() {
        let small_allocator_size = 1024;
        let mut allocator = OffsetAllocator::new(small_allocator_size, 100).expect("Failed to create small allocator");

        // Allocate most of the space
        let large_allocation = allocator.allocate(900).expect("Large allocation should succeed");

        // Try to allocate more than remaining space
        match allocator.allocate(200) {
            Err(AllocError::OutOfMemory {
                requested_size: 200, ..
            }) => {},
            other => panic!("Expected OutOfMemory error, got: {:?}", other),
        }

        // Free the large allocation and verify we can allocate again
        allocator.free(large_allocation);
        let allocation = allocator
            .allocate(200)
            .expect("Allocation should succeed after freeing space");
        assert_eq!(allocation.size(), 200);
    }

    #[test]
    fn test_out_of_nodes_pure_error() {
        // Use small max_allocations and very small allocation sizes to hit node limit before memory limit
        let max_allocs = 4;
        let mut allocator = OffsetAllocator::new(1024, max_allocs).expect("Failed to create limited allocator");

        // Use very small allocations to maximize node usage before running out of space
        let block_size = 1; // Minimal allocation size
        let mut allocations = Vec::new();

        // Keep allocating until we run out of nodes (not memory)
        loop {
            match allocator.allocate(block_size) {
                Ok(allocation) => {
                    allocations.push(allocation);
                },
                Err(AllocError::OutOfNodes { max_allocations }) => {
                    assert_eq!(max_allocations, max_allocs);
                    break;
                },
                Err(AllocError::OutOfMemory { .. }) => {
                    panic!("Should have hit node limit before memory limit with 1-byte allocations");
                },
                Err(other) => {
                    panic!("Unexpected error: {:?}", other);
                },
            }
        }

        // Should have made some allocations before hitting node limit
        // The exact number depends on internal node usage and coalescing behavior
        assert!(
            !allocations.is_empty(),
            "Should have made at least one allocation before hitting node limit"
        );

        // Free one allocation and verify we can allocate again
        allocator.free(allocations.pop().unwrap());
        let allocation = allocator
            .allocate(block_size)
            .expect("Allocation should succeed after freeing a node");
        assert_eq!(allocation.size(), block_size);
    }

    #[test]
    fn test_max_allocations_boundary() {
        let max_allocs = 3; // Small limit for precise boundary testing
        let mut allocator = OffsetAllocator::new(1024, max_allocs).expect("Failed to create limited allocator");

        let mut allocations = Vec::new();

        // Allocate until we're close to the boundary
        // The exact count depends on internal node management
        let mut allocation_count = 0;
        loop {
            match allocator.allocate(50) {
                Ok(allocation) => {
                    allocations.push(allocation);
                    allocation_count += 1;
                    // Try to avoid infinite loops by limiting attempts
                    if allocation_count >= max_allocs * 2 {
                        panic!("Too many successful allocations - node limit not reached");
                    }
                },
                Err(AllocError::OutOfNodes { .. }) => {
                    break; // Hit the limit as expected
                },
                Err(other) => {
                    panic!("Unexpected error before hitting node limit: {:?}", other);
                },
            }
        }

        // Should have made at least one allocation
        assert!(!allocations.is_empty(), "Should have made at least one allocation");
        assert!(allocations.len() < max_allocs as usize, "Should not exceed max_allocs");

        // Next allocation should fail with OutOfNodes
        match allocator.allocate(50) {
            Err(AllocError::OutOfNodes { max_allocations }) => {
                assert_eq!(max_allocations, max_allocs);
            },
            Ok(_) => panic!("Allocation should fail at max_allocations boundary"),
            Err(other) => panic!("Expected OutOfNodes error, got: {:?}", other),
        }

        // Free one allocation
        let freed_allocation = allocations.pop().unwrap();
        allocator.free(freed_allocation);

        // Should be able to allocate again
        let new_allocation = allocator
            .allocate(25)
            .expect("Should be able to allocate after freeing");
        assert_eq!(new_allocation.size(), 25);

        // But trying to allocate two more should fail again
        allocations.push(new_allocation);
        match allocator.allocate(25) {
            Err(AllocError::OutOfNodes { .. }) => {
                // Expected
            },
            Ok(_) => panic!("Second allocation should fail again"),
            Err(other) => panic!("Expected OutOfNodes error, got: {:?}", other),
        }
    }

    #[test]
    fn test_node_depletion_from_fragmentation() {
        // Use moderate max_allocations but create lots of fragmentation
        let max_allocs = 10;
        let mut allocator = OffsetAllocator::new(2048, max_allocs).expect("Failed to create allocator");

        let mut allocations = Vec::new();

        // Create fragmentation by allocating different sized blocks
        // This should create many remainder blocks, consuming nodes faster than memory
        let allocation_sizes = [13, 29, 37, 17, 41, 23, 31]; // Odd sizes to maximize fragmentation

        let mut size_index = 0;
        loop {
            let size = allocation_sizes[size_index % allocation_sizes.len()];
            size_index += 1;

            match allocator.allocate(size) {
                Ok(allocation) => {
                    allocations.push(allocation);
                },
                Err(AllocError::OutOfNodes { max_allocations }) => {
                    assert_eq!(max_allocations, max_allocs);
                    break;
                },
                Err(AllocError::OutOfMemory { .. }) => {
                    // This might happen if we actually fill up memory before hitting node limit
                    // But with our sizes and total memory, nodes should be exhausted first
                    if allocations.len() < (max_allocs as usize - 2) {
                        panic!("Hit memory limit too early - may need to adjust test parameters");
                    }
                    break;
                },
                Err(other) => {
                    panic!("Unexpected error: {:?}", other);
                },
            }
        }

        // Should have created significant fragmentation
        assert!(
            allocations.len() >= 3,
            "Should have made multiple allocations before hitting node limit"
        );

        // Free a few allocations to create more fragmentation opportunities
        for _ in 0..2 {
            if let Some(allocation) = allocations.pop() {
                allocator.free(allocation);
            }
        }

        // Should be able to allocate small blocks in the freed gaps
        let small_allocation = allocator
            .allocate(5)
            .expect("Should be able to allocate small block after freeing");
        assert_eq!(small_allocation.size(), 5);
    }

    #[test]
    fn small_float_integration() {
        let mut allocator = create_test_allocator();

        // Test various sizes that exercise different bins
        let test_sizes = [1, 8, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096];
        let mut allocations = Vec::new();

        for size in test_sizes {
            let allocation = allocator
                .allocate(size)
                .expect(&format!("Allocation of {} bytes should succeed", size));
            assert_eq!(allocation.size(), size);
            allocations.push(allocation);
        }

        // Free all allocations
        for allocation in allocations {
            allocator.free(allocation);
        }

        // Verify we're back to initial state
        assert!(
            allocator.is_empty(),
            "Allocator should be empty after freeing all allocations"
        );
    }

    #[test]
    fn allocation_display_formatting() {
        let mut allocator = create_test_allocator();
        let allocation = allocator.allocate(100).unwrap();

        let display_str = format!("{}", allocation);
        assert!(display_str.contains("Allocation"));
        assert!(display_str.contains("offset=0"));
        assert!(display_str.contains("size=100"));
    }

    #[test]
    fn storage_reports() {
        let mut allocator = create_test_allocator();
        let total_size = allocator.total_size();

        // Initial state
        let initial_report = allocator.storage_report();
        assert_eq!(initial_report.total_free_space, total_size);
        assert_eq!(initial_report.largest_free_region, total_size);

        // After allocation
        let allocation = allocator.allocate(1024).unwrap();
        let after_alloc_report = allocator.storage_report();
        assert_eq!(after_alloc_report.total_free_space, total_size - 1024);

        // After freeing
        allocator.free(allocation);
        let after_free_report = allocator.storage_report();
        assert_eq!(after_free_report.total_free_space, total_size);

        // Test detailed report
        let full_report = allocator.storage_report_full();
        let total_regions: u32 = full_report.free_regions.iter().map(|r| r.count).sum();
        assert!(total_regions > 0, "Should have at least one free region");
    }
}
