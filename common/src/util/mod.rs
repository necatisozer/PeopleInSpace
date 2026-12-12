//! Port of `dev.johnoreilly.common.util` (`Formatting.kt`).

/// Rounds to `decimals` places, as `Double.round(decimals)` did for the coordinates on screen.
#[cfg_attr(feature = "ffi", uniffi::export)]
pub fn round(value: f64, decimals: u32) -> f64 {
    let multiplier = 10f64.powi(decimals as i32);
    // kotlin.math.round rounds halves to even; so does this.
    (value * multiplier).round_ties_even() / multiplier
}

#[cfg(test)]
mod tests {
    #[test]
    fn rounds_like_the_kotlin_helper() {
        assert_eq!(super::round(53.274_339_4, 4), 53.2743);
        assert_eq!(super::round(-9.051_416_3, 4), -9.0514);
    }
}
