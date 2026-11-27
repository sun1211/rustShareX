//! AES block cipher (FIPS 197) for 128/192/256-bit keys, with raw ECB and CBC without padding.
//!
//! Original: `System.Security.Cryptography` `Aes` with `CipherMode.ECB`/`CBC` and `PaddingMode.None` (MEGA).
//! Ported from: `$TS packages/core/src/formats/crypto/aes.ts`.
//!
//! Plain Rust so every platform produces the same bytes; Web-style crypto APIs offer no padding-free ECB for MEGA.

use crate::error::CodecError;

/// The AES reduction polynomial `x^8 + x^4 + x^3 + x + 1` without its top bit.
const POLY: u8 = 0x1b;

/// `a * 2` in GF(2^8).
const fn xtime(a: u8) -> u8 {
    // Shifting out the top bit folds the polynomial back in
    (a << 1) ^ if a & 0x80 != 0 { POLY } else { 0 }
}

/// `a * b` in GF(2^8) by shift-and-add over the bits of `b`.
const fn mul(a: u8, b: u8) -> u8 {
    let mut result = 0;
    let mut x = a;
    let mut y = b;
    // Add x for every set bit of y while x doubles
    while y > 0 {
        // The current bit of y selects x
        if y & 1 != 0 {
            result ^= x;
        }
        x = xtime(x);
        y >>= 1;
    }
    result
}

/// The S-box and its inverse, built from the field inverse and the affine map (FIPS 197 §5.1.1).
const fn build_boxes() -> ([u8; 256], [u8; 256]) {
    let mut sbox = [0u8; 256];
    let mut inv = [0u8; 256];
    let mut p: u8 = 1;
    let mut q: u8 = 1;
    // Walk every non-zero element: p steps through x·3, q through its inverse x/3
    loop {
        // Multiply by 3, reducing on overflow
        p = p ^ (p << 1) ^ if p & 0x80 != 0 { POLY } else { 0 };
        q ^= q << 1;
        q ^= q << 2;
        q ^= q << 4;
        // Dividing by 3 needs this correction when the top bit is set
        if q & 0x80 != 0 {
            q ^= 0x09;
        }
        let value = q ^ q.rotate_left(1) ^ q.rotate_left(2) ^ q.rotate_left(3) ^ q.rotate_left(4) ^ 0x63;
        sbox[p as usize] = value;
        inv[value as usize] = p;
        // p returns to 1 after visiting all 255 non-zero elements
        if p == 1 {
            break;
        }
    }
    // Zero has no inverse; its S-box entry is the affine constant
    sbox[0] = 0x63;
    inv[0x63] = 0;
    (sbox, inv)
}

/// Forward and inverse S-box, computed at compile time.
const BOXES: ([u8; 256], [u8; 256]) = build_boxes();

/// The forward S-box.
const SBOX: [u8; 256] = BOXES.0;

/// The inverse S-box.
const INV_SBOX: [u8; 256] = BOXES.1;

/// An expanded AES key.
#[derive(Clone)]
pub struct AesKey {
    /// Round keys, 16 bytes per round, `rounds + 1` of them.
    round_keys: Vec<[u8; 16]>,
}

impl AesKey {
    /// Expands a 16, 24 or 32 byte key (FIPS 197 §5.2).
    ///
    /// # Errors
    /// [`CodecError::AesKeySize`] for any other length.
    pub fn new(key: &[u8]) -> Result<Self, CodecError> {
        // Only the three AES key sizes exist
        if !matches!(key.len(), 16 | 24 | 32) {
            return Err(CodecError::AesKeySize);
        }
        let words = key.len() / 4;
        let rounds = words + 6;
        let mut schedule: Vec<[u8; 4]> = key.as_chunks::<4>().0.to_vec();
        let mut rcon: u8 = 1;
        // Every further word mixes the previous word with the one `words` back
        for i in words..4 * (rounds + 1) {
            let mut temp = schedule[i - 1];
            // Every `words`-th word gets the rotate, substitute and round-constant step
            if i % words == 0 {
                temp = [
                    SBOX[temp[1] as usize] ^ rcon,
                    SBOX[temp[2] as usize],
                    SBOX[temp[3] as usize],
                    SBOX[temp[0] as usize],
                ];
                rcon = xtime(rcon);
            } else if words > 6 && i % words == 4 {
                // 256-bit keys substitute again halfway
                temp = temp.map(|b| SBOX[b as usize]);
            }
            let back = schedule[i - words];
            schedule.push([
                back[0] ^ temp[0],
                back[1] ^ temp[1],
                back[2] ^ temp[2],
                back[3] ^ temp[3],
            ]);
        }
        // Four words make one round key
        let round_keys = schedule
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| {
                let mut rk = [0u8; 16];
                // Words are laid out column by column
                for (column, word) in w.iter().enumerate() {
                    rk[4 * column..4 * column + 4].copy_from_slice(word);
                }
                rk
            })
            .collect();
        Ok(Self { round_keys })
    }

    /// XORs round key `round` into the state.
    fn add_round_key(&self, state: &mut [u8; 16], round: usize) {
        // Byte-wise XOR with the round key
        for (s, k) in state.iter_mut().zip(self.round_keys[round].iter()) {
            *s ^= k;
        }
    }

    /// Encrypts one 16-byte block.
    #[must_use]
    pub fn encrypt_block(&self, block: &[u8; 16]) -> [u8; 16] {
        let rounds = self.round_keys.len() - 1;
        let mut state = *block;
        self.add_round_key(&mut state, 0);
        // The full rounds: SubBytes, ShiftRows, MixColumns, AddRoundKey
        for round in 1..rounds {
            state = mix_columns(shift_rows(sub_bytes(state)));
            self.add_round_key(&mut state, round);
        }
        // The last round has no MixColumns
        state = shift_rows(sub_bytes(state));
        self.add_round_key(&mut state, rounds);
        state
    }

    /// Decrypts one 16-byte block.
    #[must_use]
    pub fn decrypt_block(&self, block: &[u8; 16]) -> [u8; 16] {
        let rounds = self.round_keys.len() - 1;
        let mut state = *block;
        // The last round key first, then the rounds backwards
        self.add_round_key(&mut state, rounds);
        // The middle rounds, last to first
        for round in (1..rounds).rev() {
            state = inv_sub_bytes(inv_shift_rows(state));
            self.add_round_key(&mut state, round);
            state = inv_mix_columns(state);
        }
        // The first round has no InvMixColumns
        state = inv_sub_bytes(inv_shift_rows(state));
        self.add_round_key(&mut state, 0);
        state
    }
}

/// SubBytes.
fn sub_bytes(state: [u8; 16]) -> [u8; 16] {
    state.map(|b| SBOX[b as usize])
}

/// InvSubBytes.
fn inv_sub_bytes(state: [u8; 16]) -> [u8; 16] {
    state.map(|b| INV_SBOX[b as usize])
}

/// ShiftRows: row `r` of column `c` takes the byte of column `c + r`.
fn shift_rows(state: [u8; 16]) -> [u8; 16] {
    let mut out = [0u8; 16];
    // The state is column-major: index = 4 * column + row
    for column in 0..4 {
        // Row r rotates left by r columns
        for row in 0..4 {
            out[4 * column + row] = state[4 * ((column + row) % 4) + row];
        }
    }
    out
}

/// InvShiftRows: row `r` of column `c` takes the byte of column `c - r`.
fn inv_shift_rows(state: [u8; 16]) -> [u8; 16] {
    let mut out = [0u8; 16];
    // The state is column-major: index = 4 * column + row
    for column in 0..4 {
        // Row r rotates right by r columns
        for row in 0..4 {
            out[4 * column + row] = state[4 * ((column + 4 - row) % 4) + row];
        }
    }
    out
}

/// MixColumns with the matrix `[2 3 1 1]` rotated per row.
fn mix_columns(state: [u8; 16]) -> [u8; 16] {
    let mut out = [0u8; 16];
    // Each column is multiplied independently
    for column in 0..4 {
        let a = &state[4 * column..4 * column + 4];
        out[4 * column] = mul(a[0], 2) ^ mul(a[1], 3) ^ a[2] ^ a[3];
        out[4 * column + 1] = a[0] ^ mul(a[1], 2) ^ mul(a[2], 3) ^ a[3];
        out[4 * column + 2] = a[0] ^ a[1] ^ mul(a[2], 2) ^ mul(a[3], 3);
        out[4 * column + 3] = mul(a[0], 3) ^ a[1] ^ a[2] ^ mul(a[3], 2);
    }
    out
}

/// InvMixColumns with the matrix `[14 11 13 9]` rotated per row.
fn inv_mix_columns(state: [u8; 16]) -> [u8; 16] {
    let mut out = [0u8; 16];
    // Each column is multiplied independently
    for column in 0..4 {
        let a = &state[4 * column..4 * column + 4];
        out[4 * column] = mul(a[0], 14) ^ mul(a[1], 11) ^ mul(a[2], 13) ^ mul(a[3], 9);
        out[4 * column + 1] = mul(a[0], 9) ^ mul(a[1], 14) ^ mul(a[2], 11) ^ mul(a[3], 13);
        out[4 * column + 2] = mul(a[0], 13) ^ mul(a[1], 9) ^ mul(a[2], 14) ^ mul(a[3], 11);
        out[4 * column + 3] = mul(a[0], 11) ^ mul(a[1], 13) ^ mul(a[2], 9) ^ mul(a[3], 14);
    }
    out
}

/// AES-ECB over whole blocks, no padding (Original: `CipherMode.ECB` + `PaddingMode.None`).
///
/// # Errors
/// [`CodecError::AesKeySize`] for a bad key, [`CodecError::AesBlockSize`] when the data is not whole blocks.
pub fn aes_ecb(key: &[u8], data: &[u8], encrypt: bool) -> Result<Vec<u8>, CodecError> {
    let aes = AesKey::new(key)?;
    // Only whole blocks can be transformed without padding
    if !data.len().is_multiple_of(16) {
        return Err(CodecError::AesBlockSize);
    }
    let mut out = Vec::with_capacity(data.len());
    // One independent block at a time
    for chunk in data.as_chunks::<16>().0 {
        let block = *chunk;
        // Direction picks the block function
        out.extend_from_slice(&if encrypt {
            aes.encrypt_block(&block)
        } else {
            aes.decrypt_block(&block)
        });
    }
    Ok(out)
}

/// AES-CBC over whole blocks, no padding (Original: `CipherMode.CBC` + `PaddingMode.None`).
///
/// # Errors
/// [`CodecError::AesKeySize`] for a bad key, [`CodecError::AesBlockSize`] when the data is not whole blocks.
pub fn aes_cbc_no_padding(
    key: &[u8],
    iv: &[u8; 16],
    data: &[u8],
    encrypt: bool,
) -> Result<Vec<u8>, CodecError> {
    let aes = AesKey::new(key)?;
    // Only whole blocks can be transformed without padding
    if !data.len().is_multiple_of(16) {
        return Err(CodecError::AesBlockSize);
    }
    let mut out = Vec::with_capacity(data.len());
    let mut previous = *iv;
    // Each block chains to the previous ciphertext block
    for chunk in data.as_chunks::<16>().0 {
        let input = *chunk;
        // Encrypt: XOR with the previous ciphertext first; decrypt: XOR afterwards
        if encrypt {
            let mut mixed = input;
            // Byte-wise XOR with the chain value
            for (m, p) in mixed.iter_mut().zip(previous.iter()) {
                *m ^= p;
            }
            previous = aes.encrypt_block(&mixed);
            out.extend_from_slice(&previous);
        } else {
            let mut plain = aes.decrypt_block(&input);
            // Byte-wise XOR with the chain value
            for (m, p) in plain.iter_mut().zip(previous.iter()) {
                *m ^= p;
            }
            out.extend_from_slice(&plain);
            previous = input;
        }
    }
    Ok(out)
}
