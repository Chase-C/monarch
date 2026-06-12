//! Packed generational index: 8-bit generation + 24-bit index in a single u32.

use core::fmt;
use core::hash::{Hash, Hasher};

const INDEX_BITS: u32 = 24;
const INDEX_MASK: u32 = (1 << INDEX_BITS) - 1; // 0x00FF_FFFF
const GEN_SHIFT: u32 = INDEX_BITS;

/// Maximum valid index value (2^24 - 1 = 16,777,215).
pub const MAX_INDEX: u32 = INDEX_MASK;

/// A packed generational index.
///
/// Layout: `[generation:8][index:24]`
///
/// - Generation 0 marks an invalid/empty slot
/// - Generation wraps from 255 → 1 (skipping 0)
/// - Index supports up to ~16 million entries
#[repr(transparent)]
#[derive(Copy, Clone, Eq, PartialEq, Default)]
pub struct GenIndex(u32);

impl GenIndex {
    /// An invalid index (generation 0, index 0).
    pub const INVALID: Self = Self(0);

    /// Creates a new generational index from raw components.
    ///
    /// # Panics
    /// Panics in debug mode if `index > MAX_INDEX`.
    #[inline]
    pub const fn new(
        index: u32,
        generation: u8,
    ) -> Self {
        debug_assert!(index <= INDEX_MASK, "index exceeds 24-bit limit");
        Self((index & INDEX_MASK) | ((generation as u32) << GEN_SHIFT))
    }

    /// Returns the index component (lower 24 bits).
    #[inline]
    pub const fn index(self) -> u32 {
        self.0 & INDEX_MASK
    }

    /// Returns the generation component (upper 8 bits).
    #[inline]
    pub const fn generation(self) -> u8 {
        (self.0 >> GEN_SHIFT) as u8
    }

    /// Returns `true` if this index is valid (generation != 0).
    #[inline]
    pub const fn is_valid(self) -> bool {
        self.generation() != 0
    }

    /// Returns the raw packed u32 representation.
    #[inline]
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// Constructs a `GenIndex` from a raw u32.
    #[inline]
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }
}

impl Hash for GenIndex {
    #[inline]
    fn hash<H: Hasher>(
        &self,
        state: &mut H,
    ) {
        self.0.hash(state);
    }
}

impl fmt::Debug for GenIndex {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        if self.is_valid() {
            write!(f, "GenIndex({}v{})", self.index(), self.generation())
        } else {
            write!(f, "GenIndex(INVALID)")
        }
    }
}

impl fmt::Display for GenIndex {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        if self.is_valid() {
            write!(f, "{}v{}", self.index(), self.generation())
        } else {
            write!(f, "invalid")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_is_zero() {
        assert_eq!(GenIndex::INVALID.raw(), 0);
        assert_eq!(GenIndex::INVALID.index(), 0);
        assert_eq!(GenIndex::INVALID.generation(), 0);
        assert!(!GenIndex::INVALID.is_valid());
    }

    #[test]
    fn roundtrip() {
        let idx = GenIndex::new(12345, 42);
        assert_eq!(idx.index(), 12345);
        assert_eq!(idx.generation(), 42);
        assert!(idx.is_valid());
    }

    #[test]
    fn max_values() {
        let idx = GenIndex::new(MAX_INDEX, 255);
        assert_eq!(idx.index(), MAX_INDEX);
        assert_eq!(idx.generation(), 255);
    }

    #[test]
    fn raw_roundtrip() {
        let idx = GenIndex::new(999, 7);
        let raw = idx.raw();
        let restored = GenIndex::from_raw(raw);
        assert_eq!(idx, restored);
    }

    #[test]
    fn debug_format() {
        let idx = GenIndex::new(100, 5);
        assert_eq!(format!("{:?}", idx), "GenIndex(100v5)");
        assert_eq!(format!("{:?}", GenIndex::INVALID), "GenIndex(INVALID)");
    }

    #[test]
    fn display_format() {
        let idx = GenIndex::new(100, 5);
        assert_eq!(format!("{}", idx), "100v5");
        assert_eq!(format!("{}", GenIndex::INVALID), "invalid");
    }

    #[test]
    fn generation_zero_is_invalid() {
        let idx = GenIndex::new(500, 0);
        assert!(!idx.is_valid());
    }
}
