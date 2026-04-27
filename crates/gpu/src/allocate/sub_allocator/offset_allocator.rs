// Rust port of Sebastian Aaltonen's OffsetAllocator
// Original: (C) Sebastian Aaltonen 2023, MIT License

use log::debug;
use std::fmt;
use thiserror::Error;

mod config {
    /// Config values for small_float representation
    pub const MANTISSA_BITS: u32 = 3;
    pub const MANTISSA_VALUE: u32 = 1 << MANTISSA_BITS;
    pub const MANTISSA_MASK: u32 = MANTISSA_VALUE - 1;

    /// Number of top-level bins (covers large size ranges)
    pub const NUM_TOP_BINS: usize = 32;
    /// Number of leaf bins per top bin (fine-grained size categorization)
    pub const BINS_PER_LEAF: u32 = 8;
    /// Bit shift to extract top bin index from combined bin index
    pub const TOP_BINS_INDEX_SHIFT: u32 = MANTISSA_BITS;
    /// Bit mask to extract leaf bin index from combined bin index
    pub const LEAF_BINS_INDEX_MASK: u32 = (1 << TOP_BINS_INDEX_SHIFT) - 1;
    /// Total number of leaf bins in the system
    pub const NUM_LEAF_BINS: usize = NUM_TOP_BINS * MANTISSA_VALUE as usize;
}

/// Sentinel value indicating an unused node slot.
const UNUSED: u32 = u32::MAX;

/// A handle to an allocation, returned by `OffsetAllocator::allocate`.
///
/// This is an opaque handle that must be passed back to `OffsetAllocator::free`
/// to release the allocation. The `offset` field contains the actual
/// offset into the managed memory region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffsetAllocation {
    offset: u32,
    metadata: u32,
}

impl OffsetAllocation {
    /// Get the offset of this allocation.
    pub fn offset(&self) -> u32 {
        self.offset
    }
}

/// Storage report with basic statistics.
#[derive(Debug, Clone, Copy, Default)]
pub struct StorageReport {
    pub total_free_space: u32,
    pub largest_free_region: u32,
}

/// Per-bin region information for detailed reporting.
#[derive(Debug, Clone, Copy, Default)]
pub struct StorageReportRegion {
    pub size: u32,
    pub count: u32,
}

/// Full storage report with per-bin breakdown.
#[derive(Debug, Clone)]
pub struct StorageReportFull {
    pub free_regions: [StorageReportRegion; config::NUM_LEAF_BINS],
}

impl Default for StorageReportFull {
    fn default() -> Self {
        Self {
            free_regions: [StorageReportRegion::default(); config::NUM_LEAF_BINS],
        }
    }
}

/// Internal node representing a memory region (allocated or free).
#[derive(Clone)]
struct Node {
    data_offset: u32,
    data_size: u32,
    bin_list_prev: u32,
    bin_list_next: u32,
    neighbor_prev: u32,
    neighbor_next: u32,
    used: bool,
}

impl Default for Node {
    fn default() -> Self {
        Self {
            data_offset: 0,
            data_size: 0,
            bin_list_prev: UNUSED,
            bin_list_next: UNUSED,
            neighbor_prev: UNUSED,
            neighbor_next: UNUSED,
            used: false,
        }
    }
}

/// Comprehensive error types for allocation operations
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum OffsetAllocError {
    /// No space available for the requested allocation size
    #[error(
        "Out of memory: requested {requested_size} bytes, {available_space} bytes available, largest free block {largest_free_block} bytes"
    )]
    OutOfMemory {
        requested_size: u32,
        available_space: u32,
        largest_free_block: u32,
    },
    /// No free node slots available (allocator capacity exceeded)
    #[error("Out of allocation slots: maximum {max_allocations} allocations supported")]
    OutOfNodes { max_allocations: u32 },
    /// Invalid allocation size (typically 0 or exceeding total capacity)
    #[error("Invalid allocation size: {requested_size} bytes (max: {max_size} bytes)")]
    InvalidSize { requested_size: u32, max_size: u32 },
}

/// Small-float conversion utilities.
///
/// Bin sizes follow a floating-point distribution (exponent + mantissa)
/// providing piecewise linear log approximation. This ensures that for
/// each size class, the average overhead percentage stays constant.
mod small_float {
    use super::*;

    /// Convert a size to a bin index, rounding up.
    /// Used when allocating to find the minimum bin that fits.
    pub fn uint_to_float_round_up(size: u32) -> u32 {
        let mut exp = 0u32;
        let mut mantissa;

        if size < config::MANTISSA_VALUE {
            // Denormalized: 0..(MANTISSA_VALUE-1)
            mantissa = size;
        } else {
            // Normalized: Hidden high bit always 1, not stored (like IEEE float)
            let leading_zeros = size.leading_zeros();
            let highest_set_bit = 31 - leading_zeros;
            let mantissa_start_bit = highest_set_bit - config::MANTISSA_BITS;

            exp = mantissa_start_bit + 1;
            mantissa = (size >> mantissa_start_bit) & config::MANTISSA_MASK;

            let low_bits_mask = (1 << mantissa_start_bit) - 1;

            // Round up if any low bits are set
            if (size & low_bits_mask) != 0 {
                mantissa += 1;
            }
        }

        // Using + allows mantissa overflow to carry into exponent (for round up)
        (exp << config::MANTISSA_BITS as usize) + mantissa
    }

    /// Convert a size to a bin index, rounding down.
    /// Used when inserting free nodes to ensure bin >= actual size.
    pub fn uint_to_float_round_down(size: u32) -> u32 {
        let mut exp = 0u32;
        let mantissa;

        if size < config::MANTISSA_VALUE {
            // Denormalized: 0..(MANTISSA_VALUE-1)
            mantissa = size;
        } else {
            // Normalized: Hidden high bit always 1, not stored
            let leading_zeros = size.leading_zeros();
            let highest_set_bit = 31 - leading_zeros;
            let mantissa_start_bit = highest_set_bit - config::MANTISSA_BITS;

            exp = mantissa_start_bit + 1;
            mantissa = (size >> mantissa_start_bit) & config::MANTISSA_MASK;
        }

        (exp << config::MANTISSA_BITS) | mantissa
    }

    /// Convert a bin index back to the minimum size for that bin.
    pub fn float_to_uint(float_value: u32) -> u32 {
        let exponent = float_value >> config::MANTISSA_BITS;
        let mantissa = float_value & config::MANTISSA_MASK;

        if exponent == 0 {
            mantissa
        } else {
            (mantissa | config::MANTISSA_VALUE) << (exponent - 1)
        }
    }
}

/// Find the lowest set bit at or after `start_bit_index`.
/// Returns `None` if no bits are set at or after that position.
fn find_lowest_set_bit_after(
    bit_mask: u32,
    start_bit_index: u32,
) -> Option<u32> {
    let mask_before_start = (1u32 << start_bit_index).wrapping_sub(1);
    let bits_after = bit_mask & !mask_before_start;

    if bits_after == 0 {
        None
    } else {
        Some(bits_after.trailing_zeros())
    }
}

/// A fast O(1) offset allocator using a two-level binning structure.
///
/// This allocator manages a contiguous region of offsets [0, size) and
/// provides fast allocation and deallocation with automatic coalescing
/// of adjacent free regions.
///
/// # Example
///
/// ```ignore
/// use offset_allocator::OffsetAllocator;
///
/// let allocator = OffsetAllocator::new(1024 * 1024, 1000)
///     .expect("Failed to create allocator");
///
/// let allocation = allocator.allocate(64).expect("Allocation failed");
/// println!("Allocated {} bytes at offset {}", allocation.size(), allocation.offset());
/// ```
pub struct OffsetAllocator {
    size: u32,
    max_allocs: u32,
    free_storage: u32,
    used_bins_top: u32,
    used_bins: [u8; config::NUM_TOP_BINS],
    bin_indices: [u32; config::NUM_LEAF_BINS],
    nodes: Vec<Node>,
    free_nodes: Vec<u32>,
    free_offset: u32,
}

impl OffsetAllocator {
    /// Create a new allocator managing `size` units of offset space,
    /// with capacity for `max_allocs` simultaneous allocations.
    pub fn new(
        size: u32,
        max_allocs: u32,
    ) -> Result<Self, OffsetAllocError> {
        if size == 0 {
            return Err(OffsetAllocError::InvalidSize {
                requested_size: 0,
                max_size: u32::MAX,
            });
        }

        if max_allocs == 0 {
            return Err(OffsetAllocError::OutOfNodes { max_allocations: 0 });
        }

        let mut allocator = Self {
            size,
            max_allocs,
            free_storage: 0,
            used_bins_top: 0,
            used_bins: [0; config::NUM_TOP_BINS],
            bin_indices: [UNUSED; config::NUM_LEAF_BINS],
            nodes: Vec::with_capacity(max_allocs as usize),
            free_nodes: Vec::with_capacity(max_allocs as usize),
            free_offset: 0,
        };

        allocator.reset();
        Ok(allocator)
    }

    /// Reset the allocator to its initial state, invalidating all existing allocations.
    pub fn reset(&mut self) {
        self.free_storage = 0;
        self.used_bins_top = 0;
        self.free_offset = self.max_allocs - 1;

        self.used_bins.fill(0);
        self.bin_indices.fill(UNUSED);

        self.nodes.clear();
        self.nodes.resize(self.max_allocs as usize, Node::default());

        self.free_nodes.clear();
        self.free_nodes.extend((0..self.max_allocs).rev());

        // Initial state: entire storage as one big node
        self.insert_node_into_bin(self.size, 0);

        debug!(
            "reset: size={}, max_allocs={}, free_storage={}",
            self.size, self.max_allocs, self.free_storage
        );
    }

    /// Returns true if the allocator has no active allocations.
    ///
    /// When empty, all memory is available as a single large free block.
    pub fn is_empty(&self) -> bool {
        self.free_storage == self.size
    }

    /// Returns the total size of the memory region being managed.
    pub fn total_size(&self) -> u32 {
        self.size
    }

    /// Returns the maximum number of concurrent allocations supported.
    pub fn max_allocations(&self) -> u32 {
        self.max_allocs
    }

    /// Returns the current amount of free space.
    pub fn free_space(&self) -> u32 {
        self.free_storage
    }

    /// Returns the current number of active allocations.
    pub fn active_allocations(&self) -> u32 {
        self.max_allocs - self.free_nodes.len() as u32
    }

    /// Allocate a contiguous region of at least `size` units.
    ///
    /// Returns `Some(OffsetAllocation)` on success, or `None` if there is
    /// insufficient contiguous space or the allocation limit is reached.
    pub fn allocate(
        &mut self,
        size: u32,
    ) -> Result<OffsetAllocation, OffsetAllocError> {
        if size == 0 {
            return Err(OffsetAllocError::InvalidSize {
                requested_size: size,
                max_size: self.size,
            });
        }
        if size > self.size {
            return Err(OffsetAllocError::InvalidSize {
                requested_size: size,
                max_size: self.size,
            });
        }
        if self.free_nodes.is_empty() {
            return Err(OffsetAllocError::OutOfNodes {
                max_allocations: self.max_allocs,
            });
        }

        // Round up to find smallest bin that can satisfy this allocation
        let min_bin_index = small_float::uint_to_float_round_up(size);
        let min_top_bin_index = min_bin_index >> config::TOP_BINS_INDEX_SHIFT;
        let min_leaf_bin_index = min_bin_index & config::LEAF_BINS_INDEX_MASK;

        let (top_bin_index, leaf_bin_index) = self
            .find_suitable_bin(min_top_bin_index, min_leaf_bin_index)
            .ok_or_else(|| {
                let report = self.storage_report();
                OffsetAllocError::OutOfMemory {
                    requested_size: size,
                    available_space: report.total_free_space,
                    largest_free_block: report.largest_free_region,
                }
            })?;

        let bin_index = ((top_bin_index << config::TOP_BINS_INDEX_SHIFT) | leaf_bin_index) as usize;
        let node_index = self.bin_indices[bin_index];
        debug_assert_ne!(
            node_index, UNUSED,
            "find_suitable_bin should only return indices for non-empty bins"
        );

        let node_total_size = self.nodes[node_index as usize].data_size;
        let node_offset = self.nodes[node_index as usize].data_offset;
        let bin_list_next = self.nodes[node_index as usize].bin_list_next;

        self.nodes[node_index as usize].data_size = size;
        self.nodes[node_index as usize].used = true;
        self.bin_indices[bin_index] = bin_list_next;

        if bin_list_next != UNUSED {
            self.nodes[bin_list_next as usize].bin_list_prev = UNUSED;
        }

        self.free_storage -= node_total_size;

        // Bin empty?
        if self.bin_indices[bin_index] == UNUSED {
            // Remove leaf bin mask bit
            self.used_bins[top_bin_index as usize] &= !(1u8 << leaf_bin_index);

            // All leaf bins empty?
            if self.used_bins[top_bin_index as usize] == 0 {
                // Remove top bin mask bit
                self.used_bins_top &= !(1 << top_bin_index);
            }
        }

        // Handle remainder: split and insert back into appropriate bin
        let remainder_size = node_total_size - size;
        if remainder_size > 0 {
            let new_node_index =
                self.insert_node_into_bin(remainder_size, self.nodes[node_index as usize].data_offset + size);

            debug!(
                "allocate: split remainder size={remainder_size} at offset={} into node={new_node_index}",
                node_offset + size
            );

            // Link nodes next to each other so we can merge them later if both are free.
            // Update the old next neighbor to point to the new node (in middle).
            let old_neighbor_next = self.nodes[node_index as usize].neighbor_next;
            if old_neighbor_next != UNUSED {
                self.nodes[old_neighbor_next as usize].neighbor_prev = new_node_index;
            }
            self.nodes[new_node_index as usize].neighbor_prev = node_index;
            self.nodes[new_node_index as usize].neighbor_next = old_neighbor_next;
            self.nodes[node_index as usize].neighbor_next = new_node_index;
        }

        debug!(
            "allocate: size={size} -> node={node_index}, offset={node_offset}, bin={bin_index}, free_storage={}",
            self.free_storage
        );

        Ok(OffsetAllocation {
            offset: self.nodes[node_index as usize].data_offset,
            metadata: node_index,
        })
    }

    /// Free a previously allocated region.
    ///
    /// Adjacent free regions are automatically coalesced.
    ///
    /// # Panics
    ///
    /// Panics in debug mode if the allocation was already freed (double-free).
    pub fn free(
        &mut self,
        allocation: OffsetAllocation,
    ) {
        debug_assert_ne!(
            allocation.metadata, UNUSED,
            "Invalid allocation handle: metadata index is UNUSED"
        );

        let node_index = allocation.metadata;
        let node = &self.nodes[node_index as usize];

        debug_assert!(node.used, "Double free detected");

        // Merge with neighbors
        let mut offset = self.nodes[node_index as usize].data_offset;
        let mut size = self.nodes[node_index as usize].data_size;

        debug!("free: node={node_index}, offset={offset}, size={size}");

        // Try merge with previous (contiguous) free node
        let neighbor_prev = self.nodes[node_index as usize].neighbor_prev;
        if neighbor_prev != UNUSED && !self.nodes[neighbor_prev as usize].used {
            let prev_size = self.nodes[neighbor_prev as usize].data_size;
            offset = self.nodes[neighbor_prev as usize].data_offset;
            size += prev_size;

            debug!("free: merge prev node={neighbor_prev}, prev_size={prev_size}, combined_size={size}");

            self.remove_node_from_bin(neighbor_prev);

            debug_assert_eq!(self.nodes[neighbor_prev as usize].neighbor_next, node_index);
            self.nodes[node_index as usize].neighbor_prev = self.nodes[neighbor_prev as usize].neighbor_prev;
        }

        // Try merge with next (contiguous) free node
        let neighbor_next = self.nodes[node_index as usize].neighbor_next;
        if neighbor_next != UNUSED && !self.nodes[neighbor_next as usize].used {
            let next_size = self.nodes[neighbor_next as usize].data_size;
            size += next_size;

            debug!("free: merge next node={neighbor_next}, next_size={next_size}, combined_size={size}");

            self.remove_node_from_bin(neighbor_next);

            debug_assert_eq!(self.nodes[neighbor_next as usize].neighbor_prev, node_index);
            self.nodes[node_index as usize].neighbor_next = self.nodes[neighbor_next as usize].neighbor_next;
        }

        let neighbor_next = self.nodes[node_index as usize].neighbor_next;
        let neighbor_prev = self.nodes[node_index as usize].neighbor_prev;

        // Return the current node to the free list
        self.free_offset += 1;
        self.free_nodes[self.free_offset as usize] = node_index;

        // Insert the (combined) free node into the appropriate bin
        let combined_node_index = self.insert_node_into_bin(size, offset);

        debug!(
            "free: result node={combined_node_index}, offset={offset}, size={size}, free_storage={}",
            self.free_storage
        );

        // Connect neighbors with the new combined node
        if neighbor_next != UNUSED {
            self.nodes[combined_node_index as usize].neighbor_next = neighbor_next;
            self.nodes[neighbor_next as usize].neighbor_prev = combined_node_index;
        }
        if neighbor_prev != UNUSED {
            self.nodes[combined_node_index as usize].neighbor_prev = neighbor_prev;
            self.nodes[neighbor_prev as usize].neighbor_next = combined_node_index;
        }
    }

    /// Get the size of an allocation.
    pub fn allocation_size(
        &self,
        allocation: OffsetAllocation,
    ) -> u32 {
        self.nodes[allocation.metadata as usize].data_size
    }

    /// Get a summary of free storage statistics.
    pub fn storage_report(&self) -> StorageReport {
        if self.free_offset == 0 {
            return StorageReport::default();
        }

        let mut largest_free_region = 0;

        if self.used_bins_top != 0 {
            let top_bin_index = 31 - self.used_bins_top.leading_zeros();
            let leaf_bin_index = 31 - (self.used_bins[top_bin_index as usize] as u32).leading_zeros();
            let bin_index = (top_bin_index << config::TOP_BINS_INDEX_SHIFT) | leaf_bin_index;
            largest_free_region = small_float::float_to_uint(bin_index);
            debug_assert!(self.free_storage >= largest_free_region);
        }

        StorageReport {
            total_free_space: self.free_storage,
            largest_free_region,
        }
    }

    /// Get a detailed per-bin breakdown of free regions.
    pub fn storage_report_full(&self) -> StorageReportFull {
        let mut report = StorageReportFull::default();

        for i in 0..config::NUM_LEAF_BINS {
            let mut count = 0u32;
            let mut node_index = self.bin_indices[i];

            while node_index != UNUSED {
                node_index = self.nodes[node_index as usize].bin_list_next;
                count += 1;
            }

            report.free_regions[i] = StorageReportRegion {
                size: small_float::float_to_uint(i as u32),
                count,
            };
        }

        report
    }

    /// Insert a free node into the appropriate bin.
    fn insert_node_into_bin(
        &mut self,
        size: u32,
        data_offset: u32,
    ) -> u32 {
        // Round down to bin index to ensure bin size >= actual size
        let bin_index = small_float::uint_to_float_round_down(size) as usize;
        let top_bin_index = bin_index >> config::TOP_BINS_INDEX_SHIFT as usize;
        let leaf_bin_index = bin_index & config::LEAF_BINS_INDEX_MASK as usize;

        // Set bin mask bits if this bin was empty
        if self.bin_indices[bin_index] == UNUSED {
            self.used_bins[top_bin_index] |= 1u8 << leaf_bin_index;
            self.used_bins_top |= 1u32 << top_bin_index;
        }

        // Pop a node from freelist and insert at the head of the bin's linked list
        let top_node_index = self.bin_indices[bin_index];
        let node_index = self.free_nodes[self.free_offset as usize];
        self.free_offset -= 1;

        // Initialize and link the node
        self.nodes[node_index as usize] = Node {
            data_offset,
            data_size: size,
            bin_list_next: top_node_index,
            ..Node::default()
        };

        if top_node_index != UNUSED {
            self.nodes[top_node_index as usize].bin_list_prev = node_index;
        }

        self.bin_indices[bin_index] = node_index;
        self.free_storage += size;

        debug!(
            "insert_node_into_bin: node={node_index}, bin={bin_index}, offset={data_offset}, size={size}, free_storage={}",
            self.free_storage
        );

        node_index
    }

    /// Remove a node from its bin's linked list.
    fn remove_node_from_bin(
        &mut self,
        node_index: u32,
    ) {
        let bin_list_prev = self.nodes[node_index as usize].bin_list_prev;
        let bin_list_next = self.nodes[node_index as usize].bin_list_next;
        let data_size = self.nodes[node_index as usize].data_size;

        // Easy case: not the first node in the bin. Just unlink from middle.
        if bin_list_prev != UNUSED {
            self.nodes[bin_list_prev as usize].bin_list_next = bin_list_next;
            if bin_list_next != UNUSED {
                self.nodes[bin_list_next as usize].bin_list_prev = bin_list_prev;
            }
        }
        // Hard case: first node in the bin. Find and update the bin head.
        else {
            let bin_index = small_float::uint_to_float_round_down(data_size) as usize;
            let top_bin_index = bin_index >> config::TOP_BINS_INDEX_SHIFT as usize;
            let leaf_bin_index = bin_index & config::LEAF_BINS_INDEX_MASK as usize;

            self.bin_indices[bin_index] = bin_list_next;
            if bin_list_next != UNUSED {
                self.nodes[bin_list_next as usize].bin_list_prev = UNUSED;
            }

            // Update bin masks if bin is now empty
            if self.bin_indices[bin_index] == UNUSED {
                self.used_bins[top_bin_index] &= !(1u8 << leaf_bin_index);
                if self.used_bins[top_bin_index] == 0 {
                    self.used_bins_top &= !(1u32 << top_bin_index);
                }
            }
        }

        // Return node to freelist
        self.free_offset += 1;
        self.free_nodes[self.free_offset as usize] = node_index;
        self.free_storage -= data_size;

        debug!(
            "remove_node_from_bin: node={node_index}, size={data_size}, free_storage={}",
            self.free_storage
        );
    }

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
}

impl fmt::Debug for OffsetAllocator {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        let report = self.storage_report();
        let used_nodes = self.max_allocs - 1 - self.free_offset;

        f.debug_struct("OffsetAllocator")
            .field("size", &self.size)
            .field("free_storage", &self.free_storage)
            .field("largest_free_region", &report.largest_free_region)
            .field("used_nodes", &used_nodes)
            .field("max_allocs", &self.max_allocs)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_allocate_and_free() {
        let mut alloc = OffsetAllocator::new(1024, 256).unwrap();

        let a = alloc.allocate(100).expect("should allocate");
        assert_eq!(a.offset(), 0);
        assert_eq!(alloc.allocation_size(a), 100);

        let b = alloc.allocate(200).expect("should allocate");
        assert_eq!(b.offset(), 100);

        alloc.free(a);
        alloc.free(b);

        let report = alloc.storage_report();
        assert_eq!(report.total_free_space, 1024);
    }

    #[test]
    fn allocate_full_space() {
        let mut alloc = OffsetAllocator::new(1024, 256).unwrap();
        let a = alloc.allocate(1024).expect("should allocate");
        assert_eq!(a.offset(), 0);

        // Should be out of space now
        assert!(alloc.allocate(1).is_err());

        alloc.free(a);
        let b = alloc.allocate(1024).expect("should allocate after free");
        assert_eq!(b.offset(), 0);
        alloc.free(b);
    }

    #[test]
    fn coalesce_neighbors() {
        let mut alloc = OffsetAllocator::new(1024, 256).unwrap();
        let a = alloc.allocate(256).unwrap();
        let b = alloc.allocate(256).unwrap();
        let c = alloc.allocate(256).unwrap();

        // Free middle then neighbors — should coalesce into one big block
        alloc.free(b);
        alloc.free(a);
        alloc.free(c);

        // Should be able to allocate 768 contiguously
        let d = alloc.allocate(768).expect("should coalesce");
        assert_eq!(d.offset(), 0);
        alloc.free(d);
    }

    #[test]
    fn many_small_allocations() {
        let mut alloc = OffsetAllocator::new(1024, 256).unwrap();
        let mut allocs = Vec::new();

        for _ in 0..128 {
            if let Ok(a) = alloc.allocate(1) {
                allocs.push(a);
            } else {
                break;
            }
        }

        for a in allocs {
            alloc.free(a);
        }

        let report = alloc.storage_report();
        assert_eq!(report.total_free_space, 1024);
    }

    #[test]
    fn storage_report_accuracy() {
        let mut alloc = OffsetAllocator::new(1024, 256).unwrap();

        let report = alloc.storage_report();
        assert_eq!(report.total_free_space, 1024);
        assert_eq!(report.largest_free_region, 1024);

        let a = alloc.allocate(512).unwrap();

        let report = alloc.storage_report();
        assert_eq!(report.total_free_space, 512);
        assert_eq!(report.largest_free_region, 512);

        alloc.free(a);
    }

    #[test]
    fn small_float_round_trip() {
        // Verify small float encoding round trips correctly for small values
        for i in 0..8 {
            assert_eq!(small_float::float_to_uint(small_float::uint_to_float_round_down(i)), i);
        }
    }

    #[test]
    fn reset_restores_full_capacity() {
        let mut alloc = OffsetAllocator::new(1024, 256).unwrap();
        let _ = alloc.allocate(512);
        let _ = alloc.allocate(256);

        alloc.reset();

        let report = alloc.storage_report();
        assert_eq!(report.total_free_space, 1024);
        assert_eq!(report.largest_free_region, 1024);
    }

    #[test]
    fn find_lowest_set_bit_after_works() {
        assert_eq!(find_lowest_set_bit_after(0b1010, 0), Some(1));
        assert_eq!(find_lowest_set_bit_after(0b1010, 1), Some(1));
        assert_eq!(find_lowest_set_bit_after(0b1010, 2), Some(3));
        assert_eq!(find_lowest_set_bit_after(0b1010, 4), None);
        assert_eq!(find_lowest_set_bit_after(0, 0), None);
    }
}
