//! GIF LZW: little-endian bit packing, dictionary codes of at most 12 bits.
//!
//! Original: `IndexedImage.Compress`. Ported from: `$TS packages/core/src/formats/image/gif/lzw.ts`.
// Code widths are at most 12 bits and dictionary indices below 4096 (checked before every store), the bit buffer holds at most
// 8 + 12 bits, so plain arithmetic cannot overflow; `.get()` guards the decoder's reads of the stream itself.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use std::collections::HashMap;

/// Little-endian bit packer.
struct BitPacker {
    output: Vec<u8>,
    buffer: u32,
    buffered_bits: u32,
}

impl BitPacker {
    /// Appends `code` using `size` bits.
    fn write(&mut self, code: u32, size: u32) {
        // Append the code above the pending bits, then emit whole bytes (buffered_bits stays below 8 + 12)
        self.buffer |= code << self.buffered_bits;
        self.buffered_bits += size;
        // Flush every complete byte
        while self.buffered_bits >= 8 {
            self.output.push((self.buffer & 0xff) as u8);
            self.buffer >>= 8;
            self.buffered_bits -= 8;
        }
    }
}

/// Compresses palette indices; the result is the raw code stream (not yet split into 255-byte sub-blocks).
pub fn lzw_compress(pixels: &[u8], minimum_code_size: u32) -> Vec<u8> {
    let mut packer = BitPacker {
        output: Vec::new(),
        buffer: 0,
        buffered_bits: 0,
    };
    // Dictionary keyed by (prefix code << 8) | next pixel
    let mut dictionary: HashMap<u32, u32> = HashMap::new();
    let clear = 1u32 << minimum_code_size;
    let end = clear + 1;
    let mut next = end + 1;
    let mut size = minimum_code_size + 1;
    // 1. The stream starts with a clear code
    packer.write(clear, size);
    let mut prefix = u32::from(pixels.first().copied().unwrap_or(0));
    // 2. Extend the current string by one pixel at a time
    for &pixel in pixels.iter().skip(1) {
        let pixel = u32::from(pixel);
        let key = (prefix << 8) | pixel;
        // The longer string is already known: keep growing it
        if let Some(&known) = dictionary.get(&key) {
            prefix = known;
            continue;
        }
        // Unknown: emit the code of the current string, then add the new string if the dictionary has room
        packer.write(prefix, size);
        // Dictionary full: the stream carries on with the existing codes
        if next < 4096 {
            // Room left: remember the new string under the next code
            dictionary.insert(key, next);
            next += 1;
            // The decoder creates an entry one emitted code later than the encoder, so the width grows one entry late
            if next > (1 << size) && size < 12 {
                size += 1;
            }
        } else {
            // Dictionary full: reset it and start over with the minimum code size
            packer.write(clear, size);
            dictionary.clear();
            next = end + 1;
            size = minimum_code_size + 1;
        }
        prefix = pixel;
    }
    // 3. Flush the last string, widen if the next code needs it, and end the stream
    packer.write(prefix, size);
    // The decoder adds one more entry when it reads the last code, so the width may have to grow once more
    if next == (1 << size) && size < 12 {
        size += 1;
    }
    packer.write(end, size);
    // Pad the last partial byte with zero bits
    if packer.buffered_bits > 0 {
        packer.output.push((packer.buffer & 0xff) as u8);
    }
    packer.output
}

/// Decompresses a GIF code stream into `expected` palette indices (stops early on a corrupt stream; the rest stays 0).
pub fn lzw_decompress(data: &[u8], minimum_code_size: u32, expected: usize) -> Vec<u8> {
    let mut out = vec![0u8; expected];
    let mut written = 0usize;
    let clear = 1usize << minimum_code_size;
    let end = clear + 1;
    // Dictionary entries as (prefix, suffix) chains
    let mut prefixes = [0usize; 4096];
    let mut suffixes = [0u8; 4096];
    let mut lengths = [0usize; 4096];
    let mut next = end + 1;
    let mut size = minimum_code_size + 1;
    let mut previous: Option<usize> = None;
    let mut buffer = 0u64;
    let mut buffered_bits = 0u32;
    let mut position = 0usize;
    // First pixel of the string of `code`, following the chain
    let first_of = |prefixes: &[usize; 4096], mut c: usize| {
        // Follow the chain to its first pixel
        while c >= clear {
            c = prefixes[c & 4095];
        }
        c
    };
    // Writes the string of `code` into the output and returns its first pixel
    let emit = |out: &mut [u8],
                written: &mut usize,
                prefixes: &[usize; 4096],
                suffixes: &[u8; 4096],
                lengths: &[usize; 4096],
                code: usize| {
        // Literal codes are one pixel long, dictionary codes carry their stored length
        let length = if code < clear { 1 } else { lengths[code & 4095] };
        let mut cursor = code;
        // Walk the string backwards through its prefix chain, last pixel first
        for i in (0..length).rev() {
            // Only write pixels that fit; the rest of a corrupt stream is dropped
            if let Some(slot) = out.get_mut(*written + i) {
                *slot = if cursor < clear {
                    cursor as u8
                } else {
                    suffixes[cursor & 4095]
                };
            }
            // Literal codes end the chain, dictionary codes continue with their prefix
            cursor = if cursor < clear {
                0
            } else {
                prefixes[cursor & 4095]
            };
        }
        *written += length;
    };
    // Read codes until the end code, the data, or the output is exhausted
    while written < expected {
        // Gather enough bits for the next code
        while buffered_bits < size {
            // Ran out of data: stop gathering
            let Some(&byte) = data.get(position) else { break };
            position += 1;
            buffer |= u64::from(byte) << buffered_bits;
            buffered_bits += 8;
        }
        // Ran out of data before the end code
        if buffered_bits < size {
            break;
        }
        let code = (buffer & ((1u64 << size) - 1)) as usize;
        buffer >>= size;
        buffered_bits -= size;
        // Clear code: reset the dictionary
        if code == clear {
            next = end + 1;
            size = minimum_code_size + 1;
            previous = None;
            continue;
        }
        // End code
        if code == end {
            break;
        }
        // First code after a clear: a plain pixel
        let Some(prev) = previous else {
            emit(&mut out, &mut written, &prefixes, &suffixes, &lengths, code);
            previous = Some(code);
            continue;
        };
        // Same rule for the previous code's length
        let prev_length = if prev < clear { 1 } else { lengths[prev & 4095] };
        // A code already in the dictionary: emit it, then add previous + its first pixel
        if code < next {
            let first = first_of(&prefixes, code);
            emit(&mut out, &mut written, &prefixes, &suffixes, &lengths, code);
            // A full dictionary adds nothing new
            if next < 4096 {
                prefixes[next] = prev;
                suffixes[next] = first as u8;
                lengths[next] = prev_length + 1;
                next += 1;
            }
        } else {
            // A code not in the dictionary yet is previous + first pixel of previous (the KwKwK case); build the entry first
            let first = first_of(&prefixes, prev);
            // A full dictionary adds nothing new
            if next < 4096 {
                prefixes[next] = prev;
                suffixes[next] = first as u8;
                lengths[next] = prev_length + 1;
                next += 1;
            }
            emit(&mut out, &mut written, &prefixes, &suffixes, &lengths, code);
        }
        // The code width grows when the dictionary fills the current width
        if next >= (1 << size) && size < 12 {
            size += 1;
        }
        previous = Some(code);
    }
    out
}
