//! Deterministic pictures for the imaging benchmarks (card R3-18).
//!
//! Original: none. Ported from: `$TS packages/canvaskit/bench/support.ts` (`seeded`, `testPicture`).

/// Full HD, the size of the effect benchmarks.
pub const FULL_HD: (u32, u32) = (1920, 1080);
/// 4K, the size of the editor render and encoder benchmarks.
pub const UHD_4K: (u32, u32) = (3840, 2160);

/// A deterministic sequence in `[0, 1)`, so noisy encoders do the same work on every run.
pub struct Seeded(u64);

impl Seeded {
    /// Starts the sequence at `seed`.
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next value of a 31-bit linear congruential generator (same constants as `$TS`).
    pub fn next_unit(&mut self) -> f64 {
        // Wrapping 64-bit arithmetic keeps the low 31 bits exact, which is all that is used.
        self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12345) & 0x7fff_ffff;
        self.0 as f64 / 2_147_483_648.0
    }
}

/// A photo-like RGBA picture (width, height, bytes): ramps in red and green, a diagonal in blue and noise of ±8, so
/// blur, edge and quantise work sees realistic data.
pub fn test_picture(width: u32, height: u32) -> Vec<u8> {
    let mut random = Seeded::new(42);
    let mut data = Vec::with_capacity(width as usize * height as usize * 4);
    // One pixel at a time, row by row.
    for y in 0..height {
        // Columns of the row.
        for x in 0..width {
            let noise = (random.next_unit() * 16.0).floor() - 8.0;
            let channel = |ramp: f64| (ramp + noise).clamp(0.0, 255.0) as u8;
            data.push(channel(f64::from(x) * 255.0 / f64::from(width)));
            data.push(channel(f64::from(y) * 255.0 / f64::from(height)));
            data.push(channel(f64::from(x + y) * 255.0 / f64::from(width + height)));
            data.push(255);
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_is_deterministic_opaque_and_the_right_size() {
        // Criterion: same bytes on every call, 4 bytes per pixel, alpha 255 everywhere.
        let a = test_picture(16, 8);
        assert_eq!(a, test_picture(16, 8));
        assert_eq!(a.len(), 16 * 8 * 4);
        assert!(a.chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn the_sequence_stays_in_the_unit_interval_and_moves() {
        // Edge: values are in [0, 1) and not constant.
        let mut r = Seeded::new(42);
        let v: Vec<f64> = (0..1000).map(|_| r.next_unit()).collect();
        assert!(v.iter().all(|x| (0.0..1.0).contains(x)));
        assert!(v.windows(2).any(|w| (w[0] - w[1]).abs() > 1e-6));
    }
}
