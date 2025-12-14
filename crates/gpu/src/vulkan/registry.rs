//! Resource registries for bindless rendering.
//!
//! This module provides generational index-based resource management for bindless
//! resources (Buffer, Texture). Each resource type has a registry that:
//! - Allocates generational handles (index + generation packed into u32)
//! - Stores Vulkan handles and metadata
//! - Validates handles against current generation
//! - Recycles indices with incremented generations

use std::marker::PhantomData;
use std::sync::RwLock;

use ash::vk;

use crate::allocate::allocation::Allocation;
use crate::types::{self, BindlessResource, Handle};

use super::allocate::VulkanMemory;

/// Data stored for each buffer slot in the registry.
#[derive(Debug)]
pub struct BufferSlot {
    /// Vulkan buffer handle
    pub buffer: vk::Buffer,
    /// Buffer device address for BDA access (0 if BDA not enabled)
    pub device_address: vk::DeviceAddress,
    /// Memory allocation backing this buffer
    pub(crate) allocation: Option<Allocation<VulkanMemory>>,
    /// Size in bytes
    pub size: u64,
    /// Debug name for validation layers
    pub debug_name: Option<String>,
}

/// Data stored for each texture slot in the registry.
#[derive(Debug)]
pub struct TextureSlot {
    /// Vulkan image handle
    pub image: vk::Image,
    /// Vulkan image view handle
    pub image_view: vk::ImageView,
    /// Optional sampler (if created with texture)
    pub sampler: Option<vk::Sampler>,
    /// Memory allocation backing this texture
    pub(crate) allocation: Option<Allocation<VulkanMemory>>,
    /// Image format
    pub format: vk::Format,
    /// Debug name for validation layers
    pub debug_name: Option<String>,
    /// Whether this is a swapchain image (not owned by us)
    pub swapchain_image: bool,
}

/// Trait for resource types that can be stored in a registry.
pub trait RegistryResource: BindlessResource {
    /// The slot data type for this resource
    type Slot: Send + Sync;
}

impl RegistryResource for types::Buffer {
    type Slot = BufferSlot;
}

impl RegistryResource for types::Texture {
    type Slot = TextureSlot;
}

/// A generational index registry for bindless resources.
///
/// Provides O(1) allocation, lookup, and deallocation with generation-based
/// validation to catch use-after-free errors.
pub struct ResourceRegistry<T: RegistryResource> {
    /// Free list of available indices (LIFO for cache locality)
    free_indices: Vec<u32>,
    /// Generation counter per slot (wraps at 4096)
    generations: Vec<u16>,
    /// Slot data indexed by handle index
    slots: Vec<Option<T::Slot>>,
    /// Highest allocated index (for iteration)
    high_water_mark: u32,
    /// Phantom type marker
    _phantom: PhantomData<T>,
}

impl<T: RegistryResource> ResourceRegistry<T> {
    /// Create a new registry with the given initial capacity.
    pub fn new(initial_capacity: usize) -> Self {
        Self {
            free_indices: Vec::with_capacity(initial_capacity),
            generations: Vec::with_capacity(initial_capacity),
            slots: Vec::with_capacity(initial_capacity),
            high_water_mark: 0,
            _phantom: PhantomData,
        }
    }

    /// Allocate a new handle and store the slot data.
    pub fn allocate(&mut self, slot: T::Slot) -> Handle<T> {
        let (index, generation) = if let Some(index) = self.free_indices.pop() {
            // Reuse a freed index
            let gen = self.generations[index as usize];
            self.slots[index as usize] = Some(slot);
            (index, gen)
        } else {
            // Allocate a new index
            let index = self.slots.len() as u32;
            self.slots.push(Some(slot));
            self.generations.push(0);
            self.high_water_mark = index + 1;
            (index, 0)
        };

        Handle::from_parts(index, generation as u32)
    }

    /// Free a handle and return its slot data if valid.
    ///
    /// The index is added to the free list with an incremented generation.
    pub fn free(&mut self, handle: Handle<T>) -> Option<T::Slot> {
        let index = handle.index() as usize;
        let generation = handle.generation() as u16;

        if index >= self.slots.len() {
            return None;
        }

        if self.generations[index] != generation {
            return None; // Stale handle
        }

        let slot = self.slots[index].take()?;

        // Increment generation (wraps at GEN_MASK)
        self.generations[index] = (generation + 1) & (T::GEN_MASK as u16);
        self.free_indices.push(index as u32);

        Some(slot)
    }

    /// Get a reference to slot data if the handle is valid.
    #[inline]
    pub fn get(&self, handle: Handle<T>) -> Option<&T::Slot> {
        let index = handle.index() as usize;
        let generation = handle.generation() as u16;

        if index >= self.slots.len() {
            return None;
        }

        if self.generations[index] != generation {
            return None; // Stale handle
        }

        self.slots[index].as_ref()
    }

    /// Get a mutable reference to slot data if the handle is valid.
    #[inline]
    pub fn get_mut(&mut self, handle: Handle<T>) -> Option<&mut T::Slot> {
        let index = handle.index() as usize;
        let generation = handle.generation() as u16;

        if index >= self.slots.len() {
            return None;
        }

        if self.generations[index] != generation {
            return None; // Stale handle
        }

        self.slots[index].as_mut()
    }

    /// Check if a handle is valid (correct generation, slot occupied).
    #[inline]
    pub fn validate(&self, handle: Handle<T>) -> bool {
        let index = handle.index() as usize;
        let generation = handle.generation() as u16;

        index < self.slots.len()
            && self.generations[index] == generation
            && self.slots[index].is_some()
    }

    /// Iterate over all valid (index, slot) pairs.
    pub fn iter(&self) -> impl Iterator<Item = (Handle<T>, &T::Slot)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                slot.as_ref().map(|s| {
                    let gen = self.generations[index] as u32;
                    (Handle::from_parts(index as u32, gen), s)
                })
            })
    }

    /// Get the number of currently allocated resources.
    pub fn len(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    /// Check if the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Get the high water mark (maximum index ever allocated).
    pub fn high_water_mark(&self) -> u32 {
        self.high_water_mark
    }
}

impl<T: RegistryResource> Default for ResourceRegistry<T> {
    fn default() -> Self {
        Self::new(256)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_buffer_registry_allocation() {
        let mut registry = ResourceRegistry::<types::Buffer>::new(16);

        let slot = BufferSlot {
            buffer: vk::Buffer::null(),
            device_address: 0,
            allocation: None,
            size: 1024,
            debug_name: Some("test".to_string()),
        };

        let handle = registry.allocate(slot);
        assert_eq!(handle.index(), 0);
        assert_eq!(handle.generation(), 0);
        assert!(registry.validate(handle));
    }

    #[test]
    fn test_generation_increment_on_free() {
        let mut registry = ResourceRegistry::<types::Buffer>::new(16);

        let slot = BufferSlot {
            buffer: vk::Buffer::null(),
            device_address: 0,
            allocation: None,
            size: 1024,
            debug_name: None,
        };

        let handle1 = registry.allocate(slot);
        assert_eq!(handle1.generation(), 0);

        registry.free(handle1);

        // Allocate again - should reuse index with incremented generation
        let slot2 = BufferSlot {
            buffer: vk::Buffer::null(),
            device_address: 0,
            allocation: None,
            size: 2048,
            debug_name: None,
        };
        let handle2 = registry.allocate(slot2);
        assert_eq!(handle2.index(), 0); // Same index
        assert_eq!(handle2.generation(), 1); // Incremented generation

        // Old handle should be invalid
        assert!(!registry.validate(handle1));
        assert!(registry.validate(handle2));
    }

    #[test]
    fn test_stale_handle_rejected() {
        let mut registry = ResourceRegistry::<types::Buffer>::new(16);

        let slot = BufferSlot {
            buffer: vk::Buffer::null(),
            device_address: 0,
            allocation: None,
            size: 1024,
            debug_name: None,
        };

        let handle = registry.allocate(slot);
        registry.free(handle);

        // Stale handle should fail validation
        assert!(!registry.validate(handle));
        assert!(registry.get(handle).is_none());
    }
}
