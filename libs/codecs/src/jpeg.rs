//! Baseline JPEG writer: quality 0..=100, chroma subsampling, alpha ignored (callers fill a background first).
//! Follows ITU T.81 Annex K: libjpeg quality scaling, the standard quantisation and Huffman tables, a JFIF header.
//!
//! Original: `SkiaImageHelpers.SaveJPEG` with `SKJpegEncoderOptions`. Ported from: `$TS packages/core/src/formats/image/jpeg.ts`
//! (same tables, same DCT order, same rounding, so the bytes are the same as the `$TS` writer's).
// Sample math runs on 8-bit values and blocks of 64 entries indexed by loops over 0..8 and 0..64, and the plane sizes come
// from a validated `RgbaImage`, so plain arithmetic and indexing cannot overflow or leave a buffer here.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use sx_raster::RgbaImage;

/// Original `SKJpegEncoderDownsample`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JpegSubsampling {
    /// 2x2 luma per chroma sample (the default, like the original).
    #[default]
    S420,
    /// 2x1 luma per chroma sample.
    S422,
    /// No subsampling.
    S444,
}

/// How to write a JPEG.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JpegOptions {
    /// 0..=100 (clamped); the ShareX setting default is 90.
    pub quality: i32,
    /// Chroma subsampling, default 4:2:0.
    pub subsampling: JpegSubsampling,
}

impl Default for JpegOptions {
    fn default() -> Self {
        Self {
            quality: 90,
            subsampling: JpegSubsampling::S420,
        }
    }
}

// Quantisation tables in natural (row-major) order, Annex K.1 at quality 50
const LUMA_QUANT: [i32; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17,
    22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78,
    87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];
const CHROMA_QUANT: [i32; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

// Zigzag scan: position in the coefficient stream to index in the natural-order block
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7,
    14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39,
    46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// A Huffman table: how many codes of each length 1..=16, and the symbols in code order.
struct HuffmanSpec {
    bits: [u8; 16],
    values: &'static [u8],
}

// Standard Huffman tables, Annex K.3
const DC_LUMA: HuffmanSpec = HuffmanSpec {
    bits: [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
    values: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
};
const DC_CHROMA: HuffmanSpec = HuffmanSpec {
    bits: [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0],
    values: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
};
const AC_LUMA: HuffmanSpec = HuffmanSpec {
    bits: [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d],
    values: &[
        0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22,
        0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33,
        0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x34,
        0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55,
        0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76,
        0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96,
        0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5,
        0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4,
        0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1,
        0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ],
};
const AC_CHROMA: HuffmanSpec = HuffmanSpec {
    bits: [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77],
    values: &[
        0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13,
        0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0, 0x15, 0x62,
        0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26, 0x27, 0x28, 0x29,
        0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54,
        0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75,
        0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94,
        0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3,
        0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2,
        0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea,
        0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ],
};

/// Code and length per symbol value.
struct HuffmanCodes {
    code: [u16; 256],
    length: [u8; 256],
}

/// Annex C: canonical codes assigned in order of length, then in table order.
fn build_codes(spec: &HuffmanSpec) -> HuffmanCodes {
    let mut codes = HuffmanCodes {
        code: [0; 256],
        length: [0; 256],
    };
    let (mut next, mut index) = (0u16, 0usize);
    // For each code length, hand out consecutive codes, then shift left for the next length
    for (len, count) in spec.bits.iter().enumerate() {
        // Every symbol of this length gets the next code
        for _ in 0..*count {
            let symbol = usize::from(spec.values.get(index).copied().unwrap_or(0));
            codes.code[symbol] = next;
            codes.length[symbol] = (len + 1) as u8;
            next = next.wrapping_add(1);
            index += 1;
        }
        next = next.wrapping_shl(1);
    }
    codes
}

/// libjpeg quality scaling: quality 50 is the base table, higher is finer. Entries are clamped to 1..=255 (baseline).
fn scale_quant(base: &[i32; 64], quality: i32) -> [i32; 64] {
    // Quality 0 is treated as 1 (libjpeg), then mapped to a percentage scale
    let q = quality.clamp(1, 100);
    // Below 50 the scale is 5000/q (fractional, as in the original), from 50 up it is 200 - 2q
    let scale = if q < 50 {
        5000.0 / f64::from(q)
    } else {
        f64::from(200 - q * 2)
    };
    let mut out = [0i32; 64];
    // Scale, floor and clamp every entry (the scale below quality 50 is fractional)
    for (slot, value) in out.iter_mut().zip(base) {
        *slot = (((f64::from(*value) * scale + 50.0) / 100.0).floor() as i32).clamp(1, 255);
    }
    out
}

/// `cos((2x + 1) * u * PI / 16) * c(u) / 2` for the 8-point DCT, row `u`, column `x`.
fn dct_matrix() -> [f64; 64] {
    let mut matrix = [0f64; 64];
    // Fill the transform matrix once
    for u in 0..8 {
        // The DC row is scaled by 1/sqrt(2)
        let c = if u == 0 {
            std::f64::consts::FRAC_1_SQRT_2
        } else {
            1.0
        };
        // Each of the 8 sample positions of this frequency
        for x in 0..8 {
            matrix[u * 8 + x] = (c * (((2 * x + 1) * u) as f64 * std::f64::consts::PI / 16.0).cos()) / 2.0;
        }
    }
    matrix
}

/// 2-D DCT of one 8x8 block (already level-shifted), result in natural order: rows first, then columns, summed x/y from 0 to 7.
fn forward_dct(d: &[f64; 64], block: &[f64; 64], out: &mut [f64; 64]) {
    let mut temp = [0f64; 64];
    // 1. Rows: temp[y][u] = sum over x of block[y][x] * d[u][x]
    for y in 0..8 {
        for u in 0..8 {
            let mut sum = 0.0;
            // Accumulate in x order, as the plain loops do
            for x in 0..8 {
                sum += block[y * 8 + x] * d[u * 8 + x];
            }
            temp[y * 8 + u] = sum;
        }
    }
    // 2. Columns: out[v][u] = sum over y of temp[y][u] * d[v][y]
    for u in 0..8 {
        for v in 0..8 {
            let mut sum = 0.0;
            // Accumulate in y order
            for y in 0..8 {
                sum += temp[y * 8 + u] * d[v * 8 + y];
            }
            out[v * 8 + u] = sum;
        }
    }
}

/// Collects bits MSB first and inserts the 0x00 stuffing byte after every 0xFF.
struct BitWriter {
    bytes: Vec<u8>,
    accumulator: u64,
    count: u32,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            accumulator: 0,
            count: 0,
        }
    }

    /// Appends the low `length` bits of `code`.
    fn write(&mut self, code: u32, length: u32) {
        // Append the code below the pending bits, then flush whole bytes
        self.accumulator = (self.accumulator << length) | u64::from(code);
        self.count += length;
        // Emit every complete byte
        while self.count >= 8 {
            let byte = ((self.accumulator >> (self.count - 8)) & 0xff) as u8;
            self.bytes.push(byte);
            // A data byte of 0xFF must be followed by 0x00 so it is not read as a marker
            if byte == 0xff {
                self.bytes.push(0);
            }
            self.count -= 8;
        }
        // Keep only the bits not yet written
        self.accumulator &= (1u64 << self.count) - 1;
    }

    /// Pads the last byte with 1 bits (T.81 F.1.2.3).
    fn flush(&mut self) {
        // Nothing pending
        if self.count == 0 {
            return;
        }
        let pad = 8 - self.count;
        self.write((1u32 << pad) - 1, pad);
    }
}

/// Number of bits needed for `|value|` (the JPEG "category").
fn category(value: i32) -> u32 {
    32 - value.unsigned_abs().leading_zeros()
}

/// The bits written for a coefficient of `size` bits: negative values as the one's complement of their magnitude.
fn value_bits(value: i32, size: u32) -> u32 {
    // Negative values are offset by 2^size - 1
    if value < 0 {
        (value - 1 + (1 << size)) as u32
    } else {
        value as u32
    }
}

/// One block's coefficients (zigzag order, quantised) to a Huffman stream. Returns the new DC predictor.
fn write_block(
    out: &mut BitWriter,
    zigzag: &[i32; 64],
    previous_dc: i32,
    dc: &HuffmanCodes,
    ac: &HuffmanCodes,
) -> i32 {
    // 1. DC: category of the difference to the previous block, then the difference bits
    let diff = zigzag[0] - previous_dc;
    let dc_category = category(diff);
    out.write(
        u32::from(dc.code[dc_category as usize]),
        u32::from(dc.length[dc_category as usize]),
    );
    // A zero difference has no extra bits
    if dc_category > 0 {
        out.write(value_bits(diff, dc_category), dc_category);
    }
    // 2. AC: (zero run, category) symbols, 0xF0 for 16 zeros, 0x00 for the end of block
    let mut run = 0usize;
    // Walk the 63 AC coefficients in zigzag order
    for &value in &zigzag[1..] {
        // Zeros only extend the run
        if value == 0 {
            run += 1;
            continue;
        }
        // Runs longer than 15 need ZRL symbols first
        while run > 15 {
            out.write(u32::from(ac.code[0xf0]), u32::from(ac.length[0xf0]));
            run -= 16;
        }
        let size = category(value);
        let symbol = (run << 4) | size as usize;
        out.write(u32::from(ac.code[symbol]), u32::from(ac.length[symbol]));
        out.write(value_bits(value, size), size);
        run = 0;
    }
    // Trailing zeros are covered by the end-of-block symbol
    if run > 0 {
        out.write(u32::from(ac.code[0]), u32::from(ac.length[0]));
    }
    zigzag[0]
}

/// A marker segment: `FF marker`, a two-byte length that counts itself, the payload.
fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let length = payload.len() + 2;
    let mut out = vec![0xff, marker, (length >> 8) as u8, (length & 0xff) as u8];
    out.extend_from_slice(payload);
    out
}

/// A DHT segment for one table.
fn huffman_segment(class_and_id: u8, spec: &HuffmanSpec) -> Vec<u8> {
    let mut payload = vec![class_and_id];
    payload.extend_from_slice(&spec.bits);
    payload.extend_from_slice(spec.values);
    segment(0xc4, &payload)
}

/// JavaScript `Math.round`: halves go up (towards +infinity), which `f64::round` does not do for negative halves.
fn round_half_up(value: f64) -> i32 {
    let floor = value.floor();
    // The fraction decides; exactly .5 rounds up
    if value - floor >= 0.5 {
        (floor + 1.0) as i32
    } else {
        floor as i32
    }
}

/// Encodes straight-alpha RGBA as a baseline JFIF JPEG. Alpha is ignored (callers fill a background first, as the original does).
pub fn encode_jpeg(image: &RgbaImage, options: &JpegOptions) -> Vec<u8> {
    let quality = options.quality.clamp(0, 100);
    // Luma sampling factors: 4:4:4 none, 4:2:2 horizontal only, 4:2:0 both; chroma is always 1x1
    // Horizontal factor
    let hs: usize = if options.subsampling == JpegSubsampling::S444 {
        1
    } else {
        2
    };
    // Vertical factor: only 4:2:0 halves it
    let vs: usize = if options.subsampling == JpegSubsampling::S420 {
        2
    } else {
        1
    };
    let luma_quant = scale_quant(&LUMA_QUANT, quality);
    let chroma_quant = scale_quant(&CHROMA_QUANT, quality);
    let (width, height) = (image.width() as usize, image.height() as usize);
    // 1. Header: SOI, APP0 JFIF, two DQT, SOF0, four DHT, SOS
    let mut jpeg = vec![0xff, 0xd8];
    jpeg.extend(segment(
        0xe0,
        &[0x4a, 0x46, 0x49, 0x46, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0],
    ));
    // Quantisation tables are stored in zigzag order
    for (id, table) in [(0u8, &luma_quant), (1, &chroma_quant)] {
        let mut payload = vec![id];
        payload.extend(ZIGZAG.iter().map(|&n| table[n] as u8));
        jpeg.extend(segment(0xdb, &payload));
    }
    let (h, w) = (image.height(), image.width());
    jpeg.extend(segment(
        0xc0,
        &[
            8,
            (h >> 8) as u8,
            h as u8,
            (w >> 8) as u8,
            w as u8,
            3,
            1,
            ((hs << 4) | vs) as u8,
            0,
            2,
            0x11,
            1,
            3,
            0x11,
            1,
        ],
    ));
    jpeg.extend(huffman_segment(0x00, &DC_LUMA));
    jpeg.extend(huffman_segment(0x10, &AC_LUMA));
    jpeg.extend(huffman_segment(0x01, &DC_CHROMA));
    jpeg.extend(huffman_segment(0x11, &AC_CHROMA));
    jpeg.extend(segment(0xda, &[3, 1, 0x00, 2, 0x11, 3, 0x11, 0, 63, 0]));
    // 2. Entropy-coded scan
    let dc_luma = build_codes(&DC_LUMA);
    let dc_chroma = build_codes(&DC_CHROMA);
    let ac_luma = build_codes(&AC_LUMA);
    let ac_chroma = build_codes(&AC_CHROMA);
    let matrix = dct_matrix();
    let (mcu_width, mcu_height) = (8 * hs, 8 * vs);
    // YCbCr of one MCU row (mcu_height image rows; the last image row repeats below the image), Y level-shifted by -128
    let mut plane_y = vec![0f64; width * mcu_height];
    let mut plane_cb = vec![0f64; width * mcu_height];
    let mut plane_cr = vec![0f64; width * mcu_height];
    let mut out = BitWriter::new();
    let (mut pred_y, mut pred_cb, mut pred_cr) = (0i32, 0i32, 0i32);
    let (mut block, mut coefficients, mut zigzag) = ([0f64; 64], [0f64; 64], [0i32; 64]);
    let data = image.data();
    // Walk the MCU rows
    for top in (0..height).step_by(mcu_height) {
        // Fill the planes for this MCU row (JFIF full-range conversion)
        for j in 0..mcu_height {
            let source = (top + j).min(height - 1) * width * 4;
            // Convert pixel by pixel
            for x in 0..width {
                let at = source + x * 4;
                let (r, g, b) = (
                    f64::from(data[at]),
                    f64::from(data[at + 1]),
                    f64::from(data[at + 2]),
                );
                plane_y[j * width + x] = 0.299 * r + 0.587 * g + 0.114 * b - 128.0;
                plane_cb[j * width + x] = -0.168736 * r - 0.331264 * g + 0.5 * b;
                plane_cr[j * width + x] = 0.5 * r - 0.418688 * g - 0.081312 * b;
            }
        }
        // Walk the MCUs of the row
        for mx in (0..width).step_by(mcu_width) {
            // Luma blocks of this MCU: columns right of the image repeat the last column
            for by in 0..vs {
                for bx in 0..hs {
                    // 8x8 luma samples
                    for j in 0..8 {
                        for i in 0..8 {
                            block[j * 8 + i] =
                                plane_y[(by * 8 + j) * width + (mx + bx * 8 + i).min(width - 1)];
                        }
                    }
                    forward_dct(&matrix, &block, &mut coefficients);
                    quantise(&coefficients, &luma_quant, &mut zigzag);
                    pred_y = write_block(&mut out, &zigzag, pred_y, &dc_luma, &ac_luma);
                }
            }
            // One Cb and one Cr block cover the whole MCU: each sample is the mean of its hs x vs luma pixels
            for (plane, predictor) in [(&plane_cb, &mut pred_cb), (&plane_cr, &mut pred_cr)] {
                // 8x8 chroma samples
                for j in 0..8 {
                    for i in 0..8 {
                        let mut sum = 0.0;
                        // Sum dy then dx; past the right edge the last column repeats
                        for dy in 0..vs {
                            for dx in 0..hs {
                                sum += plane[(j * vs + dy) * width + (mx + i * hs + dx).min(width - 1)];
                            }
                        }
                        block[j * 8 + i] = sum / (hs * vs) as f64;
                    }
                }
                forward_dct(&matrix, &block, &mut coefficients);
                quantise(&coefficients, &chroma_quant, &mut zigzag);
                *predictor = write_block(&mut out, &zigzag, *predictor, &dc_chroma, &ac_chroma);
            }
        }
    }
    out.flush();
    jpeg.extend(out.bytes);
    // 3. EOI
    jpeg.extend([0xff, 0xd9]);
    jpeg
}

/// Divides by the quantisation step, rounds and stores in zigzag order.
fn quantise(coefficients: &[f64; 64], quant: &[i32; 64], zigzag: &mut [i32; 64]) {
    // One output per stream position
    for (slot, &n) in zigzag.iter_mut().zip(ZIGZAG.iter()) {
        *slot = round_half_up(coefficients[n] / f64::from(quant[n]));
    }
}
