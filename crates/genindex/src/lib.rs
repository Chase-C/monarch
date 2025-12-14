//! Lightweight generational index allocator for SoA data structures.
//!
//! This crate provides a space-efficient generational index scheme packed into 32 bits:
//! - 8-bit generation (255 valid generations, 0 = invalid)
//! - 24-bit index (supports ~16 million entities)
//!
//! The design separates allocation from storage, allowing the same [`GenIndex`] to be used
//! across multiple parallel arrays (struct-of-arrays pattern).
//!
//! # Example
//!
//! ```
//! use monarch_genindex::{GenAllocator, GenIndex};
//!
//! // Allocator manages indices only
//! let mut alloc = GenAllocator::new();
//!
//! // Parallel arrays for SoA storage
//! let mut positions: Vec<Option<[f32; 3]>> = Vec::new();
//! let mut velocities: Vec<Option<[f32; 3]>> = Vec::new();
//!
//! // Allocate an entity
//! let entity = alloc.allocate();
//! let i = entity.index() as usize;
//!
//! // Grow storage as needed
//! if i >= positions.len() {
//!     positions.resize(i + 1, None);
//!     velocities.resize(i + 1, None);
//! }
//!
//! // Set components
//! positions[i] = Some([0.0, 0.0, 0.0]);
//! velocities[i] = Some([1.0, 0.0, 0.0]);
//!
//! // Validate before access
//! if alloc.is_live(entity) {
//!     let pos = positions[entity.index() as usize].as_ref().unwrap();
//!     println!("Position: {:?}", pos);
//! }
//!
//! // Deallocate invalidates the index
//! alloc.deallocate(entity);
//! assert!(!alloc.is_live(entity));
//! ```

mod allocator;
mod index;

pub use allocator::GenAllocator;
pub use index::{GenIndex, MAX_INDEX};
