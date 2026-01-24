//! Resource registries for bindless rendering.
//!
//! This module provides generational index-based resource management for bindless
//! resources (Buffer, Texture). Each resource type has a registry that:
//! - Allocates generational handles (index + generation packed into u32)
//! - Stores Vulkan handles and metadata
//! - Validates handles against current generation
//! - Recycles indices with incremented generations

use std::mem::ManuallyDrop;
use std::sync::RwLock;

use ash::vk;

use crate::allocate::allocation::Allocation;
use crate::types::{self, BindlessResource};

use super::allocate::VulkanMemory;

/// Data stored for each texture slot in the registry.
#[derive(Debug)]
pub struct TextureSlot {
    /// Vulkan image handle
    pub image: vk::Image,
    /// Vulkan image view handle
    pub image_view: vk::ImageView,
    /// Memory allocation backing this texture
    pub(crate) allocation: Option<Allocation<VulkanMemory>>,
    /// Image format
    pub format: vk::Format,
    /// Debug name for validation layers
    pub debug_name: Option<String>,
    /// Whether this is a swapchain image (not owned by us)
    pub swapchain_image: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(u32);

impl Key {
    const INDEX_BITS: u32 = 18;
    const GEN_BITS: u32 = 14;
    const INDEX_MASK: u32 = (1 << Self::INDEX_BITS) - 1;
    const GEN_MASK: u32 = (1 << Self::GEN_BITS) - 1;

    #[inline(always)]
    pub fn from_parts(index: u32, generation: u32) -> Self {
        debug_assert!(index <= Self::INDEX_MASK, "Index exceeds maximum bindless slots");
        debug_assert!(generation <= Self::GEN_MASK, "Generation exceeds maximum");
        Self((generation << Self::INDEX_BITS) | (index & Self::INDEX_MASK))
    }

    #[inline(always)]
    pub fn index(&self) -> u32 {
        self.0 & Self::INDEX_MASK
    }

    #[inline(always)]
    pub fn generation(&self) -> u32 {
        (self.0 >> Self::INDEX_BITS) & Self::GEN_MASK
    }
}

union SlotData<T> {
    pub value: ManuallyDrop<T>,
    pub next_free: u32,
} 

struct PrimarySlot<T> {
    pub data: SlotData<T>,
    pub generation: u16,
}

enum SecondarySlot<T> {
    Occupied(T),
    Vacant,
}

/// A generational index registry for bindless resources.
///
/// Provides O(1) allocation, lookup, and deallocation with generation-based
/// validation to catch use-after-free errors.
pub struct ResourceRegistry<T, C> {
    first_free: u32,
    slots: Vec<PrimarySlot<T>>,
    cold_data: Vec<SecondarySlot<C>>,
    high_water_mark: u32,
    max_size: u32,
}

const FREE_BIT: u16 = 1 << 15;

impl<T, C> ResourceRegistry<T, C> {
    /// Create a new registry with the given initial capacity.
    pub fn new() -> Self {
        let size = 1 << (Key::INDEX_BITS - 1);
        Self {
            first_free: 0,
            slots: Vec::with_capacity(size as usize),
            cold_data: Vec::with_capacity(size as usize),
            high_water_mark: 0,
            max_size: size,
        }
    }

    /// Allocate a new handle and store the slot data.
    pub fn insert(
        &mut self,
        value: T,
        cold: C,
    ) -> Option<Key> {
        if let Some(slot) = self.slots.get_mut(self.first_free as usize) {
            let generation = slot.generation & !FREE_BIT;
            let index = self.first_free;

            unsafe {
                self.first_free = slot.data.next_free;
                slot.data.value = ManuallyDrop::new(value);
            }

            slot.generation = generation;
            return Some(Key::from_parts(index, generation as u32));
        }

        if self.slots.len() as u32 >= self.max_size {
            return None;
        }

        let index = self.slots.len() as u32;
        self.slots.push(Slot {
            data: SlotData { value: ManuallyDrop::new(value) },
            generation: 0,
        });

        self.first_free += index + 1;
        return Some(Key::from_parts(index, 0));
    }

    /// Free a handle and return its slot data if valid.
    ///
    /// The index is added to the free list with an incremented generation.
    pub fn free(&mut self, key: Key) -> Option<T> {
        if self.has_key(key) {
            let index = key.index();
            let slot = unsafe { self.slots.get_unchecked_mut(index as usize) };
            let value = unsafe { ManuallyDrop::take(&mut slot.data.value) };
            slot.data.next_free = self.first_free;
            slot.generation = (key.generation() as u16 + 1) | FREE_BIT;
            self.first_free = index;
            Some(value)
        } else {
            None
        }
    }

    #[inline]
    pub fn has_key(&self, key: Key) -> bool {
        self.slots
            .get(key.index() as usize)
            .map_or(false, |slot| { slot.generation as u32 == key.generation() })
    }

    #[inline]
    pub fn get(&self, key: Key) -> Option<&T> {
        self.slots
            .get(key.index() as usize)
            .filter(|slot| key.generation() as u16 == slot.generation)
            .map(|slot| unsafe { &*slot.data.value })
    }

    #[inline]
    pub fn get_mut(&mut self, key: Key) -> Option<&mut T> {
        self.slots
            .get_mut(key.index() as usize)
            .filter(|slot| key.generation() as u16 == slot.generation)
            .map(|slot| unsafe { &mut *slot.data.value })
    }

    /// Iterate over all valid (index, slot) pairs.
    pub fn iter(&self) -> impl Iterator<Item = (Key, &T)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                if slot.generation & FREE_BIT > 0 {
                    None
                } else {
                    Some((
                        Key::from_parts(index as u32, slot.generation as u32),
                        unsafe { &*slot.data.value },
                    ))
                }
            })
    }

    /// Iterate over all valid (index, slot) pairs.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Key, &mut T)> {
        self.slots
            .iter_mut()
            .enumerate()
            .filter_map(|(index, slot)| {
                if slot.generation & FREE_BIT > 0 {
                    None
                } else {
                    Some((
                        Key::from_parts(index as u32, slot.generation as u32),
                        unsafe { &mut *slot.data.value },
                    ))
                }
            })
    }

    /// Get the high water mark (maximum index ever allocated).
    pub fn high_water_mark(&self) -> u32 {
        self.high_water_mark
    }
}

impl<T: RegistryResource> Default for ResourceRegistry<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Thread-safe wrapper around ResourceRegistry for use in VulkanResources.
pub struct SyncRegistry<T: RegistryResource>(RwLock<ResourceRegistry<T>>);

impl<T: RegistryResource> SyncRegistry<T> {
    pub fn new(initial_capacity: usize) -> Self {
        Self(RwLock::new(ResourceRegistry::new(initial_capacity)))
    }

    #[inline]
    pub fn allocate(&self, slot: T::Slot) -> Handle<T> {
        self.0.write().expect("Registry lock poisoned").allocate(slot)
    }

    #[inline]
    pub fn free(&self, handle: Handle<T>) -> Option<T::Slot> {
        self.0.write().expect("Registry lock poisoned").free(handle)
    }

    /// Execute a closure with read access to a slot.
    #[inline]
    pub fn with<R>(&self, handle: Handle<T>, f: impl FnOnce(&T::Slot) -> R) -> Option<R> {
        let guard = self.0.read().expect("Registry lock poisoned");
        guard.get(handle).map(f)
    }

    /// Execute a closure with mutable access to a slot.
    #[inline]
    pub fn with_mut<R>(&self, handle: Handle<T>, f: impl FnOnce(&mut T::Slot) -> R) -> Option<R> {
        let mut guard = self.0.write().expect("Registry lock poisoned");
        guard.get_mut(handle).map(f)
    }

    #[inline]
    pub fn validate(&self, handle: Handle<T>) -> bool {
        self.0.read().expect("Registry lock poisoned").validate(handle)
    }

    /// Get read access to the underlying registry.
    pub fn read(&self) -> std::sync::RwLockReadGuard<'_, ResourceRegistry<T>> {
        self.0.read().expect("Registry lock poisoned")
    }

    /// Get write access to the underlying registry.
    pub fn write(&self) -> std::sync::RwLockWriteGuard<'_, ResourceRegistry<T>> {
        self.0.write().expect("Registry lock poisoned")
    }

    /// Iterate over all resources (requires holding the read lock).
    /// The closure receives the read guard which can be used to iterate.
    pub fn iter_with<R, F>(&self, f: F) -> R
    where
        F: FnOnce(&ResourceRegistry<T>) -> R,
    {
        let guard = self.0.read().expect("Registry lock poisoned");
        f(&*guard)
    }
}

impl<T: RegistryResource> Default for SyncRegistry<T> {
    fn default() -> Self {
        Self::new(256)
    }
}
