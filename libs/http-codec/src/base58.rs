//! Base58 (Bitcoin alphabet), used by Flickr short links.
//!
//! Original: `ShareX.UploadersLib/Helpers/Base58Converter.cs` and `Helpers.Base58`.

use crate::error::CodecError;

const ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

/// Encodes `data`; each leading zero byte becomes a leading `1`.
pub fn encode(data: &[u8]) -> String {
    // Big-endian base-256 number → base-58 digits (least significant first), schoolbook division
    let mut digits: Vec<u8> = Vec::new();
    // One input byte at a time
    for byte in data {
        let mut carry = u32::from(*byte);
        // Multiply the running number by 256 and add the byte
        for digit in digits.iter_mut() {
            carry += u32::from(*digit) << 8;
            *digit = (carry % 58) as u8;
            carry /= 58;
        }
        // Whatever is left over becomes new digits
        while carry > 0 {
            digits.push((carry % 58) as u8);
            carry /= 58;
        }
    }
    // Each leading zero byte is a literal "1"
    let zeros = data.iter().take_while(|b| **b == 0).count();
    let mut out = String::with_capacity(zeros + digits.len());
    out.extend(std::iter::repeat_n('1', zeros));
    // Most significant digit first
    for digit in digits.iter().rev() {
        out.push(char::from(
            ALPHABET.get(usize::from(*digit)).copied().unwrap_or(b'1'),
        ));
    }
    out
}

/// Decodes `text`; a character outside the alphabet is an error.
pub fn decode(text: &str) -> Result<Vec<u8>, CodecError> {
    // Base-58 digits → base-256 bytes (least significant first)
    let mut bytes: Vec<u8> = Vec::new();
    // One character at a time
    for ch in text.bytes() {
        let value = ALPHABET
            .iter()
            .position(|a| *a == ch)
            .ok_or(CodecError::InvalidBase58)?;
        let mut carry = u32::try_from(value).map_err(|_| CodecError::InvalidBase58)?;
        // Multiply the running number by 58 and add the digit
        for byte in bytes.iter_mut() {
            carry += u32::from(*byte) * 58;
            *byte = (carry & 0xff) as u8;
            carry >>= 8;
        }
        // Whatever is left over becomes new bytes
        while carry > 0 {
            bytes.push((carry & 0xff) as u8);
            carry >>= 8;
        }
    }
    // Each leading "1" is a zero byte
    let zeros = text.bytes().take_while(|b| *b == b'1').count();
    let mut out = vec![0u8; zeros];
    out.extend(bytes.iter().rev());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-UP-01]
    #[test]
    fn known_vectors_and_round_trip() {
        // Known answer: the Bitcoin Base58 vectors
        assert_eq!(encode(b"Hello World!"), "2NEpo7TZRRrLZSi2U");
        assert_eq!(encode(&[0, 0, 0, 0, 0x28, 0x7f, 0xb4, 0xcd]), "1111233QC4");
        assert_eq!(decode("2NEpo7TZRRrLZSi2U"), Ok(b"Hello World!".to_vec()));
        assert_eq!(decode("1111233QC4"), Ok(vec![0, 0, 0, 0, 0x28, 0x7f, 0xb4, 0xcd]));
        // Edge: empty, all zeros, and invalid characters (0, O, I, l are not in the alphabet)
        assert_eq!(encode(b""), "");
        assert_eq!(encode(&[0, 0]), "11");
        assert_eq!(decode("11"), Ok(vec![0, 0]));
        assert_eq!(decode("0"), Err(CodecError::InvalidBase58));
        assert_eq!(decode("l"), Err(CodecError::InvalidBase58));
    }
}
