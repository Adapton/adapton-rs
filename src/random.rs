//! Fumola's `fastRandIterNew` and `randomInput.generateRandomInput`, so a bench here sorts exactly the input a Fumola
//! bench sorts.

/// Fumola's `FastRandIter`: a Lehmer generator, `state = state * 48271 mod 2^31 - 1`, in wrapping `u32` arithmetic.
pub struct FastRandIter {
    state: u32,
    size: Option<u32>,
    ind: u32,
}
impl FastRandIter {
    /// `size` values (or without end), from `seed`.
    pub fn new(size: Option<u32>, seed: u32) -> FastRandIter {
        FastRandIter { state: seed, size, ind: 0 }
    }
}
impl Iterator for FastRandIter {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if let Some(size) = self.size {
            self.ind += 1;
            if self.ind > size {
                return None;
            }
        }
        self.state = self.state.wrapping_mul(48271) % 0x7fffffff;
        Some(self.state)
    }
}

/// `randomInput.generateRandomInput(seed, size)`: pairs `(i, x % (size * 137))` for i from 1, values drawn by
/// [`FastRandIter`] from `seed`, so that large inputs repeat some values.
pub fn generate_random_input(seed: u32, size: u32) -> Vec<(u64, u64)> {
    let max = size as u64 * 137;
    FastRandIter::new(Some(size), seed).enumerate().map(|(i, x)| (i as u64 + 1, x as u64 % max)).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn as_fumola_generates() {
        // randomInput.fumola's testGenInput
        let want: Vec<(u64, u64)> = vec![(1, 470), (2, 0), (3, 1192), (4, 55), (5, 195), (6, 1191), (7, 777), (8, 581), (9, 1306), (10, 545)];
        assert_eq!(super::generate_random_input(10, 10), want);
    }
}
