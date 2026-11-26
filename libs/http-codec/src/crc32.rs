//! CRC-32 (IEEE polynomial 0xEDB88320, seed 0xFFFFFFFF, complemented result).
//!
//! Original: `ShareX.HelpersLib/Cryptographic/Crc32.cs`. Ported from: `$TS packages/core/src/formats/encoding/crc32.ts`.

/// The reflected IEEE polynomial.
pub const POLYNOMIAL: u32 = 0xedb8_8320;
/// The initial register value.
pub const SEED: u32 = 0xffff_ffff;

/// The 256-entry table for `polynomial`: the CRC of each byte value alone.
fn build_table(polynomial: u32) -> [u32; 256] {
    let mut table = [0u32; 256];
    // One table entry per byte value
    for (i, slot) in table.iter_mut().enumerate() {
        let mut entry = i as u32;
        // Reflected algorithm: shift right and fold the polynomial in whenever a 1 falls out
        for _ in 0..8 {
            // Low bit set: shift and fold in the polynomial; clear: just shift
            entry = if entry & 1 == 1 {
                (entry >> 1) ^ polynomial
            } else {
                entry >> 1
            };
        }
        *slot = entry;
    }
    table
}

/// An incremental CRC-32, fed block by block like the original `HashAlgorithm`.
#[derive(Clone, Debug)]
pub struct Crc32 {
    table: [u32; 256],
    state: u32,
}

impl Crc32 {
    /// The standard IEEE CRC-32.
    pub fn new() -> Self {
        Self::with(SEED, POLYNOMIAL)
    }

    /// A CRC with its own seed and polynomial.
    pub fn with(seed: u32, polynomial: u32) -> Self {
        Self {
            table: build_table(polynomial),
            state: seed,
        }
    }

    /// Folds `chunk` into the checksum.
    pub fn update(&mut self, chunk: &[u8]) {
        // Table-driven step: fold the next byte into the low 8 bits, then shift
        for byte in chunk {
            let index = usize::from(*byte ^ (self.state as u8));
            self.state = (self.state >> 8) ^ self.table.get(index).copied().unwrap_or(0);
        }
    }

    /// The checksum so far.
    pub fn value(&self) -> u32 {
        !self.state
    }

    /// Lower-case hex of the big-endian checksum, like `HashChecker` prints it.
    pub fn hex(&self) -> String {
        format!("{:08x}", self.value())
    }
}

impl Default for Crc32 {
    fn default() -> Self {
        Self::new()
    }
}

/// The CRC-32 of `buffer` in one call.
pub fn crc32(buffer: &[u8]) -> u32 {
    let mut crc = Crc32::new();
    crc.update(buffer);
    crc.value()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-UP-01]
    #[test]
    fn matches_the_check_value_and_streams() {
        // Known answer: CRC-32("123456789") = CBF43926 (the catalogue check value)
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
        // Chunk boundaries must not change the result
        let mut crc = Crc32::new();
        crc.update(b"1234");
        crc.update(b"");
        crc.update(b"56789");
        assert_eq!(crc.hex(), "cbf43926");
    }
}
