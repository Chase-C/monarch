//! Small float allocator - A custom floating-point representation optimized for memory allocation binning.
//!
//! This module implements a compact floating-point format with a 3-bit mantissa, designed for
//! efficient size-to-bin mapping in memory allocators. The format supports both denormalized
//! (0-7) and normalized (8+) representations, similar to IEEE 754 but simplified.
//!
//! # Format
//! - 3-bit mantissa (8 possible values)
//! - Variable exponent (remaining bits)
//! - Denormalized range: 0-7 (direct mapping)
//! - Normalized range: 8+ (hidden bit representation)
//!
//! # Examples
//! ```
//! use monarch_gpu::allocate::small_float::SmallFloat;
//!
//! // Convert size to small float for binning
//! let float_up = SmallFloat::from_uint_round_up(1024);
//! let float_down = SmallFloat::from_uint_round_down(1024);
//!
//! // Convert back to size
//! let size = float_up.to_uint();
//! ```

use std::fmt;

/// Configuration constants for the small float format
mod config {
    /// Number of bits used for the mantissa
    pub const MANTISSA_BITS: u32 = 3;
    /// Maximum value that can be stored in the mantissa (2^MANTISSA_BITS)
    pub const MANTISSA_VALUE: u32 = 1 << MANTISSA_BITS;
    /// Bit mask for extracting mantissa bits
    pub const MANTISSA_MASK: u32 = MANTISSA_VALUE - 1;
}

use config::*;

/// A compact floating-point representation optimized for memory allocation size binning.
///
/// This type provides a space-efficient way to represent sizes with logarithmic precision,
/// making it ideal for categorizing memory allocation sizes into bins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SmallFloat {
    /// Raw bits containing both exponent and mantissa
    bits: u32,
}

impl SmallFloat {
    /// Creates a new SmallFloat from raw bits
    #[inline]
    pub const fn from_bits(bits: u32) -> Self {
        Self { bits }
    }

    /// Returns the raw bits of this SmallFloat
    #[inline]
    pub const fn to_bits(self) -> u32 {
        self.bits
    }

    /// Extracts the exponent from the float representation
    #[inline]
    const fn exponent(self) -> u32 {
        self.bits >> MANTISSA_BITS
    }

    /// Extracts the mantissa from the float representation
    #[inline]
    const fn mantissa(self) -> u32 {
        self.bits & MANTISSA_MASK
    }

    /// Returns true if this is a denormalized number (exponent == 0)
    #[inline]
    const fn is_denormalized(self) -> bool {
        self.exponent() == 0
    }

    /// Converts a u32 size to SmallFloat, rounding up to ensure the float value >= original size.
    ///
    /// This is used when searching for a suitable bin for allocation - we need a bin that can
    /// fit the requested size, so we round up.
    ///
    /// # Examples
    /// ```
    /// # use monarch_gpu::allocate::small_float::SmallFloat;
    /// let float = SmallFloat::from_uint_round_up(1024);
    /// assert!(float.to_uint() >= 1024);
    /// ```
    #[inline]
    pub const fn from_uint_round_up(size: u32) -> Self {
        if size < MANTISSA_VALUE {
            // Denormalized range: direct mapping for values 0-7
            Self::from_bits(size)
        } else {
            // Normalized range: use hidden bit representation
            let highest_set_bit = 31 - size.leading_zeros();
            let mantissa_start_bit = highest_set_bit - MANTISSA_BITS;
            let low_bits_mask = (1 << mantissa_start_bit) - 1;

            let exponent = mantissa_start_bit + 1;
            let mantissa = (size >> mantissa_start_bit) & MANTISSA_MASK;

            // Round up if there are any bits below the mantissa
            let rounded_mantissa = if (size & low_bits_mask) != 0 {
                mantissa + 1
            } else {
                mantissa
            };

            // Use + instead of | to allow mantissa overflow into exponent for rounding
            Self::from_bits((exponent << MANTISSA_BITS) + rounded_mantissa)
        }
    }

    /// Converts a u32 size to SmallFloat, rounding down to ensure the float value <= original size.
    ///
    /// This is used when inserting freed blocks into bins - we want to categorize the block
    /// by its actual size, rounding down to the nearest representable value.
    ///
    /// # Examples
    /// ```
    /// # use monarch_gpu::allocate::small_float::SmallFloat;
    /// let float = SmallFloat::from_uint_round_down(1024);
    /// assert!(float.to_uint() <= 1024);
    /// ```
    #[inline]
    pub const fn from_uint_round_down(size: u32) -> Self {
        if size < MANTISSA_VALUE {
            // Denormalized range: direct mapping for values 0-7
            Self::from_bits(size)
        } else {
            // Normalized range: use hidden bit representation without rounding
            let highest_set_bit = 31 - size.leading_zeros();
            let mantissa_start_bit = highest_set_bit - MANTISSA_BITS;

            let exponent = mantissa_start_bit + 1;
            let mantissa = (size >> mantissa_start_bit) & MANTISSA_MASK;

            Self::from_bits((exponent << MANTISSA_BITS) | mantissa)
        }
    }

    /// Converts this SmallFloat back to a u32 size.
    ///
    /// # Examples
    /// ```
    /// # use monarch_gpu::allocate::small_float::SmallFloat;
    /// let original_size = 1024;
    /// let float = SmallFloat::from_uint_round_down(original_size);
    /// let recovered_size = float.to_uint();
    /// assert!(recovered_size <= original_size);
    /// ```
    #[inline]
    pub const fn to_uint(self) -> u32 {
        if self.is_denormalized() {
            // Denormalized: mantissa is the actual value
            self.mantissa()
        } else {
            // Normalized: restore the hidden bit and shift by exponent
            (self.mantissa() | MANTISSA_VALUE) << (self.exponent() - 1)
        }
    }
}

impl fmt::Display for SmallFloat {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "SmallFloat({})", self.to_uint())
    }
}

impl From<u32> for SmallFloat {
    /// Converts from u32 using round-down semantics (preserves the "at most" property)
    fn from(size: u32) -> Self {
        Self::from_uint_round_down(size)
    }
}

impl From<SmallFloat> for u32 {
    fn from(float: SmallFloat) -> Self {
        float.to_uint()
    }
}

// Legacy API for backward compatibility
// These functions maintain the original API while delegating to the new implementation

/// Converts a u32 to small float format, rounding up.
///
/// **Deprecated:** Use `SmallFloat::from_uint_round_up()` instead.
#[inline]
pub fn uint_to_float_round_up(size: u32) -> u32 {
    SmallFloat::from_uint_round_up(size).to_bits()
}

/// Converts a u32 to small float format, rounding down.
///
/// **Deprecated:** Use `SmallFloat::from_uint_round_down()` instead.
#[inline]
pub fn uint_to_float_round_down(size: u32) -> u32 {
    SmallFloat::from_uint_round_down(size).to_bits()
}

/// Converts from small float format back to u32.
///
/// **Deprecated:** Use `SmallFloat::from_bits().to_uint()` instead.
#[inline]
pub fn float_to_uint(float_value: u32) -> u32 {
    SmallFloat::from_bits(float_value).to_uint()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test data structure for conversion test cases
    #[derive(Debug)]
    struct ConversionTestCase {
        /// Original integer value
        input: u32,
        /// Expected result when rounding up
        expected_up: u32,
        /// Expected result when rounding down
        expected_down: u32,
        /// Description of the test case
        description: &'static str,
    }

    #[test]
    fn precise_range_conversions() {
        // Test the precise range where no rounding occurs
        // For 3-bit mantissa: denorms (0-7) + first normalized values (8-16) are precise
        const PRECISE_COUNT: u32 = 17;

        for i in 0..PRECISE_COUNT {
            let float_up = SmallFloat::from_uint_round_up(i);
            let float_down = SmallFloat::from_uint_round_down(i);

            assert_eq!(
                float_up.to_uint(),
                i,
                "Round up should be exact for precise range: {}",
                i
            );
            assert_eq!(
                float_down.to_uint(),
                i,
                "Round down should be exact for precise range: {}",
                i
            );
            assert_eq!(
                float_up.to_bits(),
                i,
                "Bits should match input for precise range: {}",
                i
            );
            assert_eq!(
                float_down.to_bits(),
                i,
                "Bits should match input for precise range: {}",
                i
            );
        }
    }

    #[test]
    fn conversion_test_cases() {
        let test_cases = [
            ConversionTestCase {
                input: 17,
                expected_up: 17,
                expected_down: 16,
                description: "First value requiring rounding",
            },
            ConversionTestCase {
                input: 118,
                expected_up: 39,
                expected_down: 38,
                description: "Mid-range value",
            },
            ConversionTestCase {
                input: 1024,
                expected_up: 64,
                expected_down: 64,
                description: "Power of 2 (exact representation)",
            },
            ConversionTestCase {
                input: 65536,
                expected_up: 112,
                expected_down: 112,
                description: "Large power of 2",
            },
            ConversionTestCase {
                input: 529445,
                expected_up: 137,
                expected_down: 136,
                description: "Large arbitrary value",
            },
            ConversionTestCase {
                input: 1048575,
                expected_up: 144,
                expected_down: 143,
                description: "Near power of 2 boundary",
            },
        ];

        for case in &test_cases {
            let float_up = SmallFloat::from_uint_round_up(case.input);
            let float_down = SmallFloat::from_uint_round_down(case.input);

            assert_eq!(
                float_up.to_bits(),
                case.expected_up,
                "Round up failed for {}: input={}",
                case.description,
                case.input
            );
            assert_eq!(
                float_down.to_bits(),
                case.expected_down,
                "Round down failed for {}: input={}",
                case.description,
                case.input
            );
        }
    }

    #[test]
    fn rounding_properties() {
        // Test that rounding properties hold
        for i in 0..1000u32 {
            let float_up = SmallFloat::from_uint_round_up(i);
            let float_down = SmallFloat::from_uint_round_down(i);
            let recovered_up = float_up.to_uint();
            let recovered_down = float_down.to_uint();

            assert!(
                recovered_up >= i,
                "Round up should never be less than input: {} -> {}",
                i,
                recovered_up
            );
            assert!(
                recovered_down <= i,
                "Round down should never be greater than input: {} -> {}",
                i,
                recovered_down
            );
        }
    }

    #[test]
    fn round_trip_conversion() {
        // Test that converting float->uint->float preserves the float value
        // Test values < 240 to avoid 32-bit overflow (240 -> 4GB)
        const MAX_FLOAT_BITS: u32 = 240;

        for float_bits in 0..MAX_FLOAT_BITS {
            let float = SmallFloat::from_bits(float_bits);
            let uint_value = float.to_uint();
            let round_up = SmallFloat::from_uint_round_up(uint_value);
            let round_down = SmallFloat::from_uint_round_down(uint_value);

            assert_eq!(
                round_up.to_bits(),
                float_bits,
                "Round trip via round_up failed: bits={} -> uint={} -> bits={}",
                float_bits,
                uint_value,
                round_up.to_bits()
            );
            assert_eq!(
                round_down.to_bits(),
                float_bits,
                "Round trip via round_down failed: bits={} -> uint={} -> bits={}",
                float_bits,
                uint_value,
                round_down.to_bits()
            );
        }
    }

    #[test]
    fn denormalized_vs_normalized() {
        // Test the boundary between denormalized and normalized representations
        for i in 0..16u32 {
            let float = SmallFloat::from_uint_round_down(i);

            if i < MANTISSA_VALUE {
                assert!(float.is_denormalized(), "Value {} should be denormalized", i);
                assert_eq!(float.exponent(), 0, "Denormalized value should have exponent 0");
                assert_eq!(float.mantissa(), i, "Denormalized mantissa should equal input");
            } else {
                assert!(!float.is_denormalized(), "Value {} should be normalized", i);
                assert!(float.exponent() > 0, "Normalized value should have non-zero exponent");
            }
        }
    }

    #[test]
    fn legacy_api_compatibility() {
        // Ensure the legacy functions work identically to the new API
        for i in 0..1000u32 {
            let new_up = SmallFloat::from_uint_round_up(i).to_bits();
            let new_down = SmallFloat::from_uint_round_down(i).to_bits();
            let legacy_up = uint_to_float_round_up(i);
            let legacy_down = uint_to_float_round_down(i);

            assert_eq!(new_up, legacy_up, "Legacy round_up mismatch for {}", i);
            assert_eq!(new_down, legacy_down, "Legacy round_down mismatch for {}", i);
        }

        for float_bits in 0..240u32 {
            let new_uint = SmallFloat::from_bits(float_bits).to_uint();
            let legacy_uint = float_to_uint(float_bits);

            assert_eq!(
                new_uint, legacy_uint,
                "Legacy float_to_uint mismatch for bits {}",
                float_bits
            );
        }
    }

    #[test]
    fn trait_implementations() {
        let float1 = SmallFloat::from_uint_round_up(1024);
        let float2 = SmallFloat::from_uint_round_down(1024);

        // Test Debug
        let debug_str = format!("{:?}", float1);
        assert!(debug_str.contains("SmallFloat"));

        // Test Display
        let display_str = format!("{}", float1);
        assert!(display_str.contains("SmallFloat"));

        // Test PartialEq/Eq
        assert_eq!(float1, float1);
        if float1.to_bits() != float2.to_bits() {
            assert_ne!(float1, float2);
        }

        // Test conversion traits
        let from_u32: SmallFloat = 1024u32.into();
        let to_u32: u32 = float1.into();
        assert_eq!(from_u32, SmallFloat::from_uint_round_down(1024));
        assert_eq!(to_u32, float1.to_uint());
    }

    #[test]
    fn ordering() {
        // Test that SmallFloat values order correctly
        let sizes = [0, 1, 7, 8, 15, 16, 31, 32, 63, 64, 1023, 1024];

        for (i, &size1) in sizes.iter().enumerate() {
            for &size2 in sizes.iter().skip(i + 1) {
                let float1 = SmallFloat::from_uint_round_down(size1);
                let float2 = SmallFloat::from_uint_round_down(size2);

                assert!(
                    float1 <= float2,
                    "SmallFloat ordering should respect input ordering: {} <= {}",
                    size1,
                    size2
                );
            }
        }
    }
}
