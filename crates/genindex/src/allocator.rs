//! Generational index allocator for SoA data structures.

use crate::index::{GenIndex, MAX_INDEX};

/// Sentinel value indicating end of free list.
const FREE_LIST_END: u32 = u32::MAX;

/// A slot in the allocator, tracking generation and free-list linkage.
#[derive(Clone)]
struct Slot {
    /// Current generation for this slot. 0 = never allocated.
    generation: u8,
    /// If occupied: unused. If free: index of next free slot (or FREE_LIST_END).
    next_free: u32,
    /// Whether this slot is currently occupied.
    occupied: bool,
}

impl Default for Slot {
    fn default() -> Self {
        Self {
            generation: 0,
            next_free: FREE_LIST_END,
            occupied: false,
        }
    }
}

/// A generational index allocator.
///
/// Manages slot allocation and generation tracking without storing values.
/// Designed for SoA (struct-of-arrays) patterns where the same `GenIndex`
/// is used to access multiple parallel arrays.
///
/// # Example
///
/// ```
/// use monarch_genindex::{GenAllocator, GenIndex};
///
/// let mut alloc = GenAllocator::new();
///
/// // Allocate indices
/// let a = alloc.allocate();
/// let b = alloc.allocate();
///
/// assert!(alloc.is_live(a));
/// assert!(alloc.is_live(b));
///
/// // Deallocate and verify stale index detection
/// alloc.deallocate(a);
/// assert!(!alloc.is_live(a)); // Old generation no longer valid
///
/// // Reuse slot with new generation
/// let c = alloc.allocate();
/// assert_eq!(a.index(), c.index()); // Same slot reused
/// assert_ne!(a.generation(), c.generation()); // Different generation
/// ```
pub struct GenAllocator {
    slots: Vec<Slot>,
    free_head: u32,
    len: u32,
}

impl GenAllocator {
    /// Creates a new empty allocator.
    #[inline]
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            free_head: FREE_LIST_END,
            len: 0,
        }
    }

    /// Creates an allocator with pre-allocated capacity.
    #[inline]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            slots: Vec::with_capacity(capacity),
            free_head: FREE_LIST_END,
            len: 0,
        }
    }

    /// Allocates a new index.
    ///
    /// Returns a `GenIndex` with generation >= 1.
    ///
    /// # Panics
    /// Panics if the allocator exceeds `MAX_INDEX` slots.
    pub fn allocate(&mut self) -> GenIndex {
        if self.free_head != FREE_LIST_END {
            // Reuse a freed slot
            let idx = self.free_head as usize;
            let slot = &mut self.slots[idx];
            self.free_head = slot.next_free;
            slot.occupied = true;
            self.len += 1;
            GenIndex::new(idx as u32, slot.generation)
        } else {
            // Allocate new slot
            let idx = self.slots.len();
            assert!(idx <= MAX_INDEX as usize, "allocator capacity exceeded");

            self.slots.push(Slot {
                generation: 1, // Start at generation 1 (0 = invalid)
                next_free: FREE_LIST_END,
                occupied: true,
            });
            self.len += 1;
            GenIndex::new(idx as u32, 1)
        }
    }

    /// Deallocates an index, returning `true` if it was live.
    ///
    /// The slot's generation is incremented (wrapping 255 → 1),
    /// invalidating any existing references to this index.
    pub fn deallocate(&mut self, index: GenIndex) -> bool {
        let idx = index.index() as usize;
        if idx >= self.slots.len() {
            return false;
        }

        let slot = &mut self.slots[idx];
        if !slot.occupied || slot.generation != index.generation() {
            return false;
        }

        slot.occupied = false;
        // Bump generation, wrapping 255 → 1 (skip 0)
        slot.generation = if slot.generation == 255 {
            1
        } else {
            slot.generation + 1
        };
        slot.next_free = self.free_head;
        self.free_head = idx as u32;
        self.len -= 1;
        true
    }

    /// Returns `true` if the index refers to a currently live slot.
    #[inline]
    pub fn is_live(&self, index: GenIndex) -> bool {
        let idx = index.index() as usize;
        if idx >= self.slots.len() {
            return false;
        }
        let slot = &self.slots[idx];
        slot.occupied && slot.generation == index.generation()
    }

    /// Returns the number of live allocations.
    #[inline]
    pub fn len(&self) -> usize {
        self.len as usize
    }

    /// Returns `true` if there are no live allocations.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the total number of slots (live + freed, not including unused capacity).
    #[inline]
    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// Clears all allocations, resetting the allocator.
    ///
    /// Generations are preserved to invalidate any outstanding indices.
    pub fn clear(&mut self) {
        let slot_count = self.slots.len();

        // Build free list from all slots
        self.free_head = if slot_count == 0 { FREE_LIST_END } else { 0 };

        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.occupied {
                // Bump generation for occupied slots
                slot.generation = if slot.generation == 255 {
                    1
                } else {
                    slot.generation + 1
                };
            }
            slot.occupied = false;
            slot.next_free = if i + 1 < slot_count {
                (i + 1) as u32
            } else {
                FREE_LIST_END
            };
        }

        self.len = 0;
    }
}

impl Default for GenAllocator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocate_single() {
        let mut alloc = GenAllocator::new();
        let idx = alloc.allocate();

        assert!(idx.is_valid());
        assert_eq!(idx.index(), 0);
        assert_eq!(idx.generation(), 1);
        assert!(alloc.is_live(idx));
        assert_eq!(alloc.len(), 1);
    }

    #[test]
    fn allocate_multiple() {
        let mut alloc = GenAllocator::new();
        let a = alloc.allocate();
        let b = alloc.allocate();
        let c = alloc.allocate();

        assert_eq!(a.index(), 0);
        assert_eq!(b.index(), 1);
        assert_eq!(c.index(), 2);
        assert_eq!(alloc.len(), 3);
    }

    #[test]
    fn deallocate_and_reuse() {
        let mut alloc = GenAllocator::new();
        let a = alloc.allocate();
        let b = alloc.allocate();

        assert!(alloc.deallocate(a));
        assert!(!alloc.is_live(a));
        assert!(alloc.is_live(b));
        assert_eq!(alloc.len(), 1);

        // Next allocation reuses slot 0
        let c = alloc.allocate();
        assert_eq!(c.index(), a.index());
        assert_ne!(c.generation(), a.generation());
        assert_eq!(c.generation(), 2);
    }

    #[test]
    fn deallocate_invalid() {
        let mut alloc = GenAllocator::new();
        let a = alloc.allocate();

        // Deallocate twice fails
        assert!(alloc.deallocate(a));
        assert!(!alloc.deallocate(a));

        // Invalid index fails
        assert!(!alloc.deallocate(GenIndex::INVALID));

        // Out of bounds fails
        assert!(!alloc.deallocate(GenIndex::new(999, 1)));
    }

    #[test]
    fn generation_wrap() {
        let mut alloc = GenAllocator::new();
        let mut idx = alloc.allocate();

        // Simulate many allocate/deallocate cycles
        for _ in 0..255 {
            alloc.deallocate(idx);
            idx = alloc.allocate();
        }

        // After 255 cycles: gen should wrap from 255 → 1, then be at 1
        // Initial: 1, after 254 cycles: 255, after 255 cycles: wrap to 1
        assert_eq!(idx.generation(), 1);
        assert!(alloc.is_live(idx));
    }

    #[test]
    fn clear() {
        let mut alloc = GenAllocator::new();
        let a = alloc.allocate();
        let b = alloc.allocate();
        let _c = alloc.allocate();

        alloc.clear();

        assert!(!alloc.is_live(a));
        assert!(!alloc.is_live(b));
        assert_eq!(alloc.len(), 0);
        assert_eq!(alloc.slot_count(), 3);

        // New allocations reuse slots with bumped generations
        let d = alloc.allocate();
        assert_eq!(d.index(), 0);
        assert_eq!(d.generation(), 2); // Was 1, now 2
    }

    #[test]
    fn is_live_stale_generation() {
        let mut alloc = GenAllocator::new();
        let old = alloc.allocate();
        alloc.deallocate(old);
        let new = alloc.allocate();

        assert!(!alloc.is_live(old)); // Stale generation
        assert!(alloc.is_live(new)); // Current generation
    }
}
