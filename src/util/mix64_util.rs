/// Shared SplitMix64 mixing helpers for deterministic, seed-controlled algorithms.
pub struct Mix64Util;

impl Mix64Util {
    pub const GAMMA: i64 = 0x9E37_79B9_7F4A_7C15u64 as i64;

    pub const fn mix(value: i64) -> i64 {
        let mut value = value;
        value = value.wrapping_add(Self::GAMMA);
        value = (value ^ ((value as u64 >> 30) as i64)).wrapping_mul(0xBF58_476D_1CE4_E5B9u64 as i64);
        value = (value ^ ((value as u64 >> 27) as i64)).wrapping_mul(0x94D0_49BB_1331_11EBu64 as i64);
        value ^ ((value as u64 >> 31) as i64)
    }

    pub const fn unit_double(state: i64) -> f64 {
        ((state as u64 >> 11) as f64) * (1.0 / 9007199254740992.0)
    }

    pub fn bounded_int(state: i64, bound: i32) -> crate::Result<i32> {
        if bound <= 0 {
            return Err(crate::DcpError::invalid_argument(
                "Bound must be positive.",
            ));
        }
        Ok(((state as u64) % (bound as u64)) as i32)
    }
}
