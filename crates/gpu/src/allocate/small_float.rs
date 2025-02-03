const MANTISSA_BITS:  u32 = 3;
const MANTISSA_VALUE: u32 = 1 << MANTISSA_BITS;
const MANTISSA_MASK:  u32 = MANTISSA_VALUE - 1;

pub fn uint_to_float_round_up(size: u32) -> u32 {
    let mut exp      = 0;
    let mut mantissa = 0;

    if size < MANTISSA_VALUE {
        // Denorm: 0..(MANTISSA_VALUE-1)
        mantissa = size;
    } else {
        // Normalized: Hidden high bit always 1. Not stored. Just like float.
        let highest_set_bit    = 31 - size.leading_zeros();
        let mantissa_start_bit = highest_set_bit - MANTISSA_BITS;
        let low_bits_mask      = (1 << mantissa_start_bit) - 1;

        exp      = mantissa_start_bit + 1;
        mantissa = (size >> mantissa_start_bit) & MANTISSA_MASK;

        // Round up!
        if (size & low_bits_mask) != 0 {
            mantissa += 1;
        }
    }

    (exp << MANTISSA_BITS) + mantissa // + allows mantissa->exp overflow for round up
}

pub fn uint_to_float_round_down(size: u32) -> u32 {
    let mut exp      = 0;
    let mut mantissa = 0;

    if size < MANTISSA_VALUE {
        // Denorm: 0..(MANTISSA_VALUE-1)
        mantissa = size;
    } else {
        // Normalized: Hidden high bit always 1. Not stored. Just like float.
        let highest_set_bit    = 31 - size.leading_zeros();
        let mantissa_start_bit = highest_set_bit - MANTISSA_BITS;

        exp      = mantissa_start_bit + 1;
        mantissa = (size >> mantissa_start_bit) & MANTISSA_MASK;
    }

    (exp << MANTISSA_BITS) | mantissa
}

pub fn float_to_uint(float_value: u32) -> u32 {
    let exponent = float_value >> MANTISSA_BITS;
    let mantissa = float_value  & MANTISSA_MASK;
    if exponent == 0 {
        // Denorms
        mantissa
    } else {
        (mantissa | MANTISSA_VALUE) << (exponent - 1)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn uint_to_float() {
        // Denorms, exp=1 and exp=2 + mantissa = 0 are all precise.
        // NOTE: Assuming 8 value (3 bit) mantissa.
        // If this test fails, please change this assumption!
        let precise_number_count = 17;
        for i in 0..precise_number_count {
            let round_up   = super::uint_to_float_round_up(i);
            let round_down = super::uint_to_float_round_down(i);
            assert_eq!(i, round_up);
            assert_eq!(i, round_down);
        }

        // Test some random picked numbers
        struct NumberFloatUpDown {
            number: u32,
            up:     u32,
            down:   u32,
        }

        let test_data = [
            NumberFloatUpDown { number: 17,      up: 17,  down: 16 },
            NumberFloatUpDown { number: 118,     up: 39,  down: 38 },
            NumberFloatUpDown { number: 1024,    up: 64,  down: 64 },
            NumberFloatUpDown { number: 65536,   up: 112, down: 112 },
            NumberFloatUpDown { number: 529445,  up: 137, down: 136 },
            NumberFloatUpDown { number: 1048575, up: 144, down: 143 },
        ];

        for NumberFloatUpDown { number, up, down } in test_data.iter() {
            let round_up   = super::uint_to_float_round_up(*number);
            let round_down = super::uint_to_float_round_down(*number);
            assert_eq!(round_up, *up);
            assert_eq!(round_down, *down);
        }
    }

    #[test]
    fn float_to_uint() {
        // Denorms, exp=1 and exp=2 + mantissa = 0 are all precise.
        // NOTE: Assuming 8 value (3 bit) mantissa.
        // If this test fails, please change this assumption!
        let precise_number_count = 17;
        for i in 0..precise_number_count {
            let uint_value  = super::float_to_uint(i);
            assert_eq!(i, uint_value);
        }

        // Test that float->uint->float conversion is precise for all numbers
        // NOTE: Test values < 240. 240->4G = overflows 32 bit integer
        for i in 0..240 {
            let uint_value  = super::float_to_uint(i);
            let round_up = super::uint_to_float_round_up(uint_value);
            let round_down = super::uint_to_float_round_down(uint_value);
            assert_eq!(i, round_up);
            assert_eq!(i, round_down);
        }
    }
}
