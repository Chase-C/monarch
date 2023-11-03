use log::{ debug, warn };
//use test_log::test;
//use env_logger;

use super::super::small_float::*;

const NUM_TOP_BINS:         u32 = 32;
const BINS_PER_LEAF:        u32 = 8;
const TOP_BINS_INDEX_SHIFT: u32 = 3;
const LEAF_BINS_INDEX_MASK: u32 = 0x7;
const NUM_LEAF_BINS:        u32 = NUM_TOP_BINS * BINS_PER_LEAF;

#[derive(Copy, Clone, Debug)]
pub struct OffsetAllocation {
    pub offset:   u32,
    pub metadata: u32,
}

impl OffsetAllocation {
    pub const NO_SPACE: u32 = 0xffffffff;

    pub fn new() -> Self {
        Self {
            offset:   Self::NO_SPACE,
            metadata: Self::NO_SPACE,
        }
    }
}

impl Default for OffsetAllocation {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Copy, Clone, Default)]
pub struct Region {
    pub size:  u32,
    pub count: u32,
}

pub struct StorageReport {
    pub total_free_space:    u32,
    pub largest_free_region: u32,
}

#[derive(Copy, Clone)]
pub struct StorageReportFull {
    pub free_regions: [ Region; NUM_LEAF_BINS as usize ],
}

impl Default for StorageReportFull {
    fn default() -> Self {
        Self {
            free_regions: [ Region { size: 0, count: 0 }; NUM_LEAF_BINS as usize ],
        }
    }
}

#[derive(Copy, Clone, Debug)]
struct Node {
    data_offset:   u32,
    data_size:     u32,
    bin_list_prev: u32,
    bin_list_next: u32,
    neighbor_prev: u32,
    neighbor_next: u32,
    used:          bool,
}

impl Node {
    const UNUSED: u32 = 0xffffffff;

    fn uninitialized() -> Self {
        Self {
            data_offset:   0,
            data_size:     0,
            bin_list_prev: Self::UNUSED,
            bin_list_next: Self::UNUSED,
            neighbor_prev: Self::UNUSED,
            neighbor_next: Self::UNUSED,
            used:          false,
        }
    }
}

impl Default for Node {
    fn default() -> Self {
        Self {
            data_offset:   0,
            data_size:     0,
            bin_list_prev: Self::UNUSED,
            bin_list_next: Self::UNUSED,
            neighbor_prev: Self::UNUSED,
            neighbor_next: Self::UNUSED,
            used:          false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct OffsetAllocator {
    size:         u32,
    max_allocs:   u32,
    free_storage: u32,

    used_bins_top: u32,
    used_bins:     [ u8;  NUM_TOP_BINS  as usize ],
    bin_indices:   [ u32; NUM_LEAF_BINS as usize ],

    nodes:       Vec<Node>,
    free_nodes:  Vec<u32>,
    free_offset: u32,
}

fn find_lowest_set_bit_after(bit_mask: u32, start_bit_index: u32) -> u32 {
    let mask_before_start_index = (1 << start_bit_index) - 1;
    let mask_after_start_index = !mask_before_start_index;
    let bits_after = bit_mask & mask_after_start_index;
    if bits_after == 0 {
        return OffsetAllocation::NO_SPACE;
    }
    bits_after.trailing_zeros()
}

impl OffsetAllocator {
    pub fn new(size: u32, max_allocs: u32) -> Self {
        let mut allocator = Self {
            size,
            max_allocs,
            nodes:         Vec::new(),
            free_nodes:    Vec::new(),
            free_storage:  0,
            used_bins_top: 0,
            free_offset:   max_allocs - 1,
            used_bins:     [ 0;            NUM_TOP_BINS  as usize ],
            bin_indices:   [ Node::UNUSED; NUM_LEAF_BINS as usize ],
        };
        allocator.reset();
        allocator
    }

    pub fn reset(&mut self) {
        self.free_storage = 0;
        self.used_bins_top = 0;
        self.free_offset = self.max_allocs - 1;

        for i in 0..NUM_TOP_BINS as usize {
            self.used_bins[i] = 0;
        }

        for i in 0..NUM_LEAF_BINS as usize {
            self.bin_indices[i] = Node::UNUSED;
        }

        self.nodes      = (0..self.max_allocs).map(|_| Node::default()).collect();
        self.free_nodes = (0..self.max_allocs).rev().collect();

        self.insert_node_into_bin(self.size, 0);
    }

    pub fn allocate(&mut self, size: u32) -> Option<OffsetAllocation> {
        if self.free_offset == 0 {
            return None
        }

        let min_bin_index      = uint_to_float_round_up(size);
        let min_top_bin_index  = min_bin_index >> TOP_BINS_INDEX_SHIFT;
        let min_leaf_bin_index = min_bin_index  & LEAF_BINS_INDEX_MASK;

        let mut top_bin_index  = min_top_bin_index;
        let mut leaf_bin_index = OffsetAllocation::NO_SPACE;

        if (self.used_bins_top & (1 << top_bin_index)) != 0 {
            leaf_bin_index = find_lowest_set_bit_after(
                self.used_bins[top_bin_index as usize] as u32,
                min_leaf_bin_index,
            );
        }

        if leaf_bin_index == OffsetAllocation::NO_SPACE {
            top_bin_index = find_lowest_set_bit_after(self.used_bins_top, min_top_bin_index + 1);

            if top_bin_index == OffsetAllocation::NO_SPACE {
                return None;
            }

            leaf_bin_index = self.used_bins[top_bin_index as usize].trailing_zeros();
        }

        // We need to use unsafe here so we can mutate multiple nodes without aliasing issues.
        unsafe {
            let nodes_ptr       = self.nodes.as_mut_ptr();
            let bin_index       = (top_bin_index << TOP_BINS_INDEX_SHIFT) | leaf_bin_index;
            let node_index      = self.bin_indices[bin_index as usize];
            let node            = nodes_ptr.add(node_index as usize).as_mut().unwrap();
            let node_total_size = node.data_size;

            node.data_size = size;
            node.used      = true;

            {
                let test_node = &self.nodes[node_index as usize];
                warn!("1: Allocated node {}: {:?}", node_index, test_node);
            }

            self.bin_indices[bin_index as usize] = node.bin_list_next;
            if node.bin_list_next != Node::UNUSED {
                self.nodes[node.bin_list_next as usize].bin_list_prev = Node::UNUSED;
            }

            self.free_storage -= node_total_size;
            debug!("Free storage: {} (-{}) (allocate)", self.free_storage, node_total_size);

            if self.bin_indices[bin_index as usize] == Node::UNUSED {
                self.used_bins[top_bin_index as usize] &= !(1 << leaf_bin_index);
                if self.used_bins[top_bin_index as usize] == 0 {
                    self.used_bins_top &= !(1 << top_bin_index);
                }
            }

            let remainder_size = node_total_size - size;
            if remainder_size > 0 {
                let new_node_index = self.insert_node_into_bin(remainder_size, node.data_offset + size);

                if node.neighbor_next != Node::UNUSED {
                    self.nodes[node.neighbor_next as usize].neighbor_prev = new_node_index;
                }
                self.nodes[new_node_index as usize].neighbor_prev = node_index;
                self.nodes[new_node_index as usize].neighbor_next = node.neighbor_next;
                node.neighbor_next = new_node_index;
            }

            warn!("Allocating node {} (offset: {}, size: {})", node_index, node.data_offset, node.data_size);

            {
                let test_node = &self.nodes[node_index as usize];
                warn!("2: Allocated node {}: {:?}", node_index, test_node);
            }

            Some(OffsetAllocation {
                offset:   node.data_offset,
                metadata: node_index,
            })
        }
    }

    pub fn free(&mut self, allocation: OffsetAllocation) {
        assert!(allocation.metadata != OffsetAllocation::NO_SPACE);
        if self.nodes.is_empty() {
            return;
        }

        unsafe {
            let node_index = allocation.metadata;
            let nodes_ptr  = self.nodes.as_mut_ptr();
            let node            = nodes_ptr.add(node_index as usize).as_mut().unwrap();

            warn!("Freeing node {} (offset: {}, size: {})", node_index, node.data_offset, node.data_size);
            assert!(node.used);

            let mut offset = node.data_offset;
            let mut size   = node.data_size;

            if node.neighbor_prev != Node::UNUSED && !self.nodes[node.neighbor_prev as usize].used {
                let prev_node = nodes_ptr.add(node.neighbor_prev as usize).as_mut().unwrap();
                offset = prev_node.data_offset;
                size += prev_node.data_size;

                self.remove_node_from_bin(node.neighbor_prev);

                assert_eq!(prev_node.neighbor_next, node_index);
                node.neighbor_prev = prev_node.neighbor_prev;
            }

            if node.neighbor_next != Node::UNUSED && !self.nodes[node.neighbor_next as usize].used {
                let next_node = nodes_ptr.add(node.neighbor_next as usize).as_mut().unwrap();
                size += next_node.data_size;

                self.remove_node_from_bin(node.neighbor_next);

                assert_eq!(next_node.neighbor_prev, node_index);
                node.neighbor_next = next_node.neighbor_next;
            }

            let neighbor_next = node.neighbor_next;
            let neighbor_prev = node.neighbor_prev;

            debug!("Putting node {} into freelist[{}] (free)", node_index, self.free_offset + 1);
            self.free_offset += 1;
            self.free_nodes[self.free_offset as usize] = node_index;

            let combined_node_index = self.insert_node_into_bin(size, offset);

            if neighbor_next != Node::UNUSED {
                self.nodes[combined_node_index as usize].neighbor_next = neighbor_next;
                self.nodes[neighbor_next       as usize].neighbor_prev = combined_node_index;
            }
            if neighbor_prev != Node::UNUSED {
                self.nodes[combined_node_index as usize].neighbor_prev = neighbor_prev;
                self.nodes[neighbor_prev       as usize].neighbor_next = combined_node_index;
            }
        }
    }

    pub fn allocation_size(&self, allocation: OffsetAllocation) -> u32 {
        if allocation.metadata == OffsetAllocation::NO_SPACE {
            return 0;
        }
        if self.nodes.is_empty() {
            return 0;
        }

        self.nodes[allocation.metadata as usize].data_size
    }

    pub fn storage_report(&self) -> StorageReport {
        let mut largest_free_region = 0;
        let mut free_storage = 0;

        if self.free_offset > 0 {
            free_storage = self.free_storage;
            if self.used_bins_top != 0 {
                let top_bin_index   = 31 - self.used_bins_top.leading_zeros();
                let leaf_bin_index  = 31 - (self.used_bins[top_bin_index as usize] as u32).leading_zeros();
                largest_free_region = float_to_uint((top_bin_index << TOP_BINS_INDEX_SHIFT) | leaf_bin_index);
                assert!(free_storage >= largest_free_region);
            }
        }

        StorageReport {
            total_free_space: free_storage,
            largest_free_region,
        }
    }

    pub fn storage_report_full(&self) -> StorageReportFull {
        let mut report = StorageReportFull::default();

        for i in 0..NUM_LEAF_BINS {
            let mut count = 0;
            let mut node_index = self.bin_indices[i as usize];

            while node_index != Node::UNUSED {
                node_index = self.nodes[node_index as usize].bin_list_next;
                count += 1;
            }

            report.free_regions[i as usize] = Region {
                size: float_to_uint(i),
                count,
            };
        }

        report
    }

    pub fn is_empty(&self) -> bool {
        self.free_storage == self.size
    }

    fn insert_node_into_bin(&mut self, size: u32, data_offset: u32) -> u32 {
        let bin_index      = uint_to_float_round_down(size);
        let top_bin_index  = bin_index >> TOP_BINS_INDEX_SHIFT;
        let leaf_bin_index = bin_index & LEAF_BINS_INDEX_MASK;

        if self.bin_indices[bin_index as usize] == Node::UNUSED {
            self.used_bins[top_bin_index as usize] |= 1 << leaf_bin_index;
            self.used_bins_top                     |= 1 << top_bin_index;
        }

        let top_node_index = self.bin_indices[bin_index as usize];
        let node_index     = self.free_nodes[self.free_offset as usize];
        debug!("Getting node {} from free list[{}]", node_index, self.free_offset);

        self.free_offset  -= 1;

        self.nodes[node_index as usize] = Node {
            data_offset,
            data_size: size,
            bin_list_next: top_node_index,
            ..Default::default()
        };

        if top_node_index != Node::UNUSED {
            self.nodes[top_node_index as usize].bin_list_prev = node_index;
        }

        self.bin_indices[bin_index as usize] = node_index;
        self.free_storage += size;

        debug!("Free storage: {} (+{}) (insert_node_into_bin)", self.free_storage, size);
        node_index
    }

    fn remove_node_from_bin(&mut self, node_index: u32) {
        unsafe {
            let nodes_ptr = self.nodes.as_mut_ptr();
            let node      = nodes_ptr.add(node_index as usize).as_mut().unwrap();

            if node.bin_list_prev != Node::UNUSED {
                self.nodes[node.bin_list_prev as usize].bin_list_next = node.bin_list_next;
                if node.bin_list_next != Node::UNUSED {
                    self.nodes[node.bin_list_next as usize].bin_list_prev = node.bin_list_prev;
                }
            } else {
                let bin_index      = uint_to_float_round_down(node.data_size);
                let top_bin_index  = bin_index >> TOP_BINS_INDEX_SHIFT;
                let leaf_bin_index = bin_index & LEAF_BINS_INDEX_MASK;

                self.bin_indices[bin_index as usize] = node.bin_list_next;
                if node.bin_list_next != Node::UNUSED {
                    self.nodes[node.bin_list_next as usize].bin_list_prev = Node::UNUSED;
                }

                if self.bin_indices[bin_index as usize] == Node::UNUSED {
                    self.used_bins[top_bin_index as usize] &= !(1 << leaf_bin_index);

                    if self.used_bins[top_bin_index as usize] == 0 {
                        self.used_bins_top &= !(1 << top_bin_index);
                    }
                }
            }

            self.free_nodes[self.free_offset as usize + 1] = node_index;
            self.free_offset += 1;

            self.free_storage -= node.data_size;
        }
    }
}

#[cfg(test)]
mod tests {
    // use log::{ LevelFilter };
    // use env_logger;

    #[test]
    fn the_first_allocation_has_an_offset_of_zero() {
        // let _ = env_logger::builder()
        //     .filter_level(LevelFilter::Debug)
        //     .try_init();

        let mut storage = super::OffsetAllocator::new(1024 * 1024 * 256, 10);
        let allocation = storage.allocate(100);
        match allocation {
            Some(a) => assert_eq!(a.offset, 0),
            None    => panic!("Allocation failed."),
        }
    }

    #[test]
    fn allocation_increments_the_offset_by_the_size_of_the_allocation() {
        let mut storage = super::OffsetAllocator::new(1024 * 1024 * 256, 10);
        let a = storage.allocate(0);
        match a {
            Some(a) => assert_eq!(a.offset, 0),
            None    => panic!("Allocation failed."),
        }

        let b = storage.allocate(1);
        match b {
            Some(b) => assert_eq!(b.offset, 0),
            None    => panic!("Allocation failed."),
        }

        let c = storage.allocate(123);
        match c {
            Some(c) => assert_eq!(c.offset, 1),
            None    => panic!("Allocation failed."),
        }

        let d = storage.allocate(1234);
        match d {
            Some(d) => assert_eq!(d.offset, 124),
            None    => panic!("Allocation failed."),
        }
    }

    #[test]
    fn freeing_all_allocations_returns_the_allocator_to_its_initial_state() {
        let mut storage = super::OffsetAllocator::new(1024 * 1024 * 256, 10);
        let a = storage.allocate(0).unwrap();
        let b = storage.allocate(1).unwrap();
        let c = storage.allocate(123).unwrap();
        let d = storage.allocate(1234).unwrap();

        storage.free(a);
        storage.free(b);
        storage.free(c);
        storage.free(d);

        let validate = storage.allocate(0);
        match validate {
            Some(a) => assert_eq!(a.offset, 0),
            None    => panic!("Allocation failed."),
        }
    }

    #[test]
    fn allocation_reuses_freed_memory_from_same_sized_bin() {
        let mut storage = super::OffsetAllocator::new(1024 * 1024 * 256, 10);
        let a = storage.allocate(1024).unwrap();
        let b = storage.allocate(1024).unwrap();

        storage.free(a);

        let c = storage.allocate(1024);
        match c {
            Some(c) => assert_eq!(c.offset, 0),
            None    => panic!("Allocation failed."),
        }
    }

    #[test]
    fn an_allocation_does_not_reuse_memory_from_a_smaller_size_bin() {
        let mut storage = super::OffsetAllocator::new(1024 * 1024 * 256, 10);
        let a = storage.allocate(1024).unwrap();
        let b = storage.allocate(2345).unwrap();

        storage.free(a);

        let c = storage.allocate(1025);
        match c {
            Some(c) => assert_eq!(c.offset, 1024 + 2345),
            None    => panic!("Allocation failed."),
        }

        let d = storage.allocate(128);
        match d {
            Some(d) => assert_eq!(d.offset, 0),
            None    => panic!("Allocation failed."),
        }

        let e = storage.allocate(512);
        match e {
            Some(e) => assert_eq!(e.offset, 128),
            None    => panic!("Allocation failed."),
        }

        let f = storage.allocate(1024);
        match f {
            Some(f) => assert_eq!(f.offset, 1024 + 2345 + 1025),
            None    => panic!("Allocation failed."),
        }
    }

    #[test]
    fn allocator_has_zero_fragmentation_when_freeing_bins() {
        let mut allocator = super::OffsetAllocator::new(1024 * 1024 * 256, 10000);

        // Allocate 256x 1MB. Should fit. Then free four random slots and reallocate four slots.
        // Plus free four contiguous slots an allocate 4x larger slot. All must be zero fragmentation!
        let mut allocations = vec![];
        for i in 0..256 {
            let allocation = allocator.allocate(1024 * 1024);
            match allocation {
                Some(a) => allocations.push(a),
                None    => panic!("Allocation failed."),
            }
            assert_eq!(allocations[i].offset, i as u32 * 1024 * 1024);
        }

        let report = allocator.storage_report();
        assert_eq!(report.total_free_space, 0);
        assert_eq!(report.largest_free_region, 0);

        // Free four random slots
        allocator.free(allocations[243]);
        allocator.free(allocations[5]);
        allocator.free(allocations[123]);
        allocator.free(allocations[95]);

        // Free four contiguous slot (allocator must merge)
        allocator.free(allocations[151]);
        allocator.free(allocations[152]);
        allocator.free(allocations[153]);
        allocator.free(allocations[154]);

        // Allocate four slots
        allocations[243] = allocator.allocate(1024 * 1024).unwrap();
        allocations[5]   = allocator.allocate(1024 * 1024).unwrap();
        allocations[123] = allocator.allocate(1024 * 1024).unwrap();
        allocations[95]  = allocator.allocate(1024 * 1024).unwrap();
        allocations[151] = allocator.allocate(1024 * 1024 * 4).unwrap(); // 4x larger

        assert_ne!(allocations[243].offset, super::OffsetAllocation::NO_SPACE);
        assert_ne!(allocations[5].offset,   super::OffsetAllocation::NO_SPACE);
        assert_ne!(allocations[123].offset, super::OffsetAllocation::NO_SPACE);
        assert_ne!(allocations[95].offset,  super::OffsetAllocation::NO_SPACE);
        assert_ne!(allocations[151].offset, super::OffsetAllocation::NO_SPACE);

        for i in 0..256 {
            if i < 152 || i > 154 {
                allocator.free(allocations[i]);
            }
        }

        let report2 = allocator.storage_report();
        assert_eq!(report2.total_free_space,    1024 * 1024 * 256);
        assert_eq!(report2.largest_free_region, 1024 * 1024 * 256);

        // End: Validate that allocator has no fragmentation left. Should be 100% clean.
        let validate = allocator.allocate(1024 * 1024 * 256);
        match validate {
            Some(a) => assert_eq!(a.offset, 0),
            None    => panic!("Allocation failed."),
        }
    }
}
