//! Random sources of the name parser: injected so tests and previews are deterministic.
//!
//! Ported from: `$TS formats/name-pattern/evaluate.ts` (`createSeededRandom`, `patternRandomFrom`).

/// The random draws the parser needs.
pub trait PatternRandom {
    /// Uniform integer in `[0, max)`; 0 when `max` is 0.
    fn next_int(&mut self, max: usize) -> usize;
    /// Lower-case `8-4-4-4-12` guid.
    fn guid(&mut self) -> String;
}

/// Formats 16 bytes as a lower-case `8-4-4-4-12` guid.
fn format_guid(hex: &str) -> String {
    // Cut the 32 hex digits into the 8-4-4-4-12 groups
    let part = |from: usize, to: usize| hex.get(from..to).unwrap_or_default();
    format!(
        "{}-{}-{}-{}-{}",
        part(0, 8),
        part(8, 12),
        part(12, 16),
        part(16, 20),
        part(20, 32)
    )
}

/// Deterministic random source for tests and previews (xorshift32, same sequence as `$TS createSeededRandom`).
#[derive(Clone, Debug)]
pub struct SeededRandom {
    state: u32,
}

impl SeededRandom {
    /// Creates a source; a zero seed is replaced by 1 because xorshift32 never leaves 0.
    pub fn new(seed: u32) -> Self {
        Self {
            // A zero state would stay zero forever
            state: if seed == 0 { 1 } else { seed },
        }
    }

    /// One xorshift32 step.
    fn next(&mut self) -> u32 {
        // Three shift-xor rounds keep the state in 32 bits
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        self.state
    }
}

impl PatternRandom for SeededRandom {
    fn next_int(&mut self, max: usize) -> usize {
        // Modulo of a zero range has no value; draw nothing
        if max == 0 {
            return 0;
        }
        usize::try_from(self.next()).unwrap_or(0) % max
    }

    fn guid(&mut self) -> String {
        // 32 hex digits, one draw each
        let hex: String = (0..32)
            .map(|_| char::from_digit(self.next() % 16, 16).unwrap_or('0'))
            .collect();
        format_guid(&hex)
    }
}

/// Adapts a byte source (the platform random source) to the parser's integer and guid needs.
pub struct BytesRandom<F: FnMut(&mut [u8])> {
    fill: F,
}

impl<F: FnMut(&mut [u8])> BytesRandom<F> {
    /// Wraps `fill`, which must fill the whole slice with random bytes.
    pub fn new(fill: F) -> Self {
        Self { fill }
    }
}

impl<F: FnMut(&mut [u8])> PatternRandom for BytesRandom<F> {
    fn next_int(&mut self, max: usize) -> usize {
        // Nothing to draw from an empty range
        if max == 0 {
            return 0;
        }
        // 4 random bytes as an unsigned 32-bit integer; bias is below 1e-6 for the list sizes used here
        let mut bytes = [0u8; 4];
        (self.fill)(&mut bytes);
        usize::try_from(u32::from_be_bytes(bytes)).unwrap_or(0) % max
    }

    fn guid(&mut self) -> String {
        let mut bytes = [0u8; 16];
        (self.fill)(&mut bytes);
        // RFC 4122 version 4 / variant bits
        if let Some(b) = bytes.get_mut(6) {
            *b = (*b & 0x0f) | 0x40;
        }
        // Variant bits 10xx
        if let Some(b) = bytes.get_mut(8) {
            *b = (*b & 0x3f) | 0x80;
        }
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        format_guid(&hex)
    }
}
