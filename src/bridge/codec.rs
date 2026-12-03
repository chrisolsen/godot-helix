//! Saturating integer conversions at the Godot API boundary, where lines,
//! columns and pixel sizes are `i32` and Rust's are `usize` or `f32`.

/// Godot `i32` -> Rust `usize`. Negatives clamp to 0 (Godot APIs can return -1 as a sentinel).
pub(crate) fn i32_to_usize(val: i32) -> usize {
    if val < 0 {
        log::warn!("i32_to_usize: negative value {} clamped to 0", val);
        0
    } else {
        val as usize
    }
}

/// Rust `usize` -> Godot `i32`. Overflows clamp to `i32::MAX` (documents > 2 GiB are unsupported).
pub(crate) fn usize_to_i32(val: usize) -> i32 {
    if val > i32::MAX as usize {
        log::warn!("usize_to_i32: overflow {} clamped to i32::MAX", val);
        i32::MAX
    } else {
        val as i32
    }
}

/// `u32` -> `i32` with saturation. Values above `i32::MAX` clamp to `i32::MAX`.
///
/// Used where a count/quantity stored as `u32` must cross into Godot's `i32`
/// API (e.g., buffer-switch counts, scroll amounts).
#[inline]
pub(crate) fn u32_to_i32_sat(val: u32) -> i32 {
    match i32::try_from(val) {
        Ok(v) => v,
        Err(_) => {
            log::warn!("u32_to_i32_sat: overflow {} clamped to i32::MAX", val);
            i32::MAX
        }
    }
}

/// `f32` -> `i32` with saturation. Non-finite values return 0; values outside
/// `[i32::MIN, i32::MAX]` clamp to the nearest bound.
///
/// Used where Godot `f32` coordinates or sizes must cross into `i32` APIs
/// (e.g., mouse warp positions, gutter widths, highlight rectangles).
#[inline]
pub(crate) fn f32_to_i32_sat(val: f32) -> i32 {
    if !val.is_finite() {
        log::warn!("f32_to_i32_sat: non-finite value {val}, returning 0");
        return 0;
    }
    if val > i32::MAX as f32 {
        log::warn!("f32_to_i32_sat: overflow {val} clamped to i32::MAX");
        i32::MAX
    } else if val < i32::MIN as f32 {
        log::warn!("f32_to_i32_sat: underflow {val} clamped to i32::MIN");
        i32::MIN
    } else {
        val as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions_saturate() {
        assert_eq!(i32_to_usize(-1), 0);
        assert_eq!(usize_to_i32(usize::MAX), i32::MAX);
        assert_eq!(u32_to_i32_sat(u32::MAX), i32::MAX);
        assert_eq!(f32_to_i32_sat(f32::NAN), 0);
        assert_eq!(f32_to_i32_sat(1e12), i32::MAX);
        assert_eq!(f32_to_i32_sat(-1e12), i32::MIN);
        assert_eq!(f32_to_i32_sat(3.7), 3);
    }
}
