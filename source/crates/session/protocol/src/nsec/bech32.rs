//! BIP-173's bech32 of a 32-byte value under a prefix, as NIP-19 writes a key: the prefix, the
//! separator `1`, the value in 5-bit groups and a checksum of six, each a character of
//! `CHARSET`, all in one case.

use zeroize::Zeroizing;

use crate::nsec::error::NsecError;

/// The characters of the groups' values, 0 to 31.
const CHARSET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// BIP-173's generator of its BCH code.
const GENERATOR: [u32; 5] = [
    0x3b6a_57b2,
    0x2650_8e6d,
    0x1ea1_19fa,
    0x3d42_33dd,
    0x2a14_62b3,
];

/// The 5-bit groups of 32 bytes: 256 bits and 4 of padding.
pub(crate) const GROUPS: usize = (32_usize * 8).div_ceil(5);

/// The groups of the checksum.
pub(crate) const CHECKSUM: usize = 6;

/// Writes `bytes` under `prefix` into `out`, which takes `prefix`, `1` and 58 characters; the
/// groups of `bytes` it makes on the way are zeroed as they drop.
pub(crate) fn encode(prefix: &str, bytes: &[u8; 32], out: &mut String) {
    let groups = groups(bytes);
    let mut sum = polymod(
        expanded(prefix)
            .chain(groups.iter().copied())
            .chain([0; CHECKSUM]),
    ) ^ 1;
    out.push_str(prefix);
    out.push('1');
    for &group in groups.iter() {
        out.push(char::from(CHARSET[usize::from(group)]));
    }
    let mut checksum = [0; CHECKSUM];
    for group in checksum.iter_mut().rev() {
        *group = u8::try_from(sum & 31).expect("5 bits");
        sum >>= 5;
    }
    for group in checksum {
        out.push(char::from(CHARSET[usize::from(group)]));
    }
}

/// The 32 bytes `text` writes under `prefix`, in a buffer zeroed as it drops, as is each copy of
/// them made on the way. `text` is of one case, either.
pub(crate) fn decode(prefix: &str, text: &str) -> Result<Zeroizing<[u8; 32]>, NsecError> {
    let lower = text.bytes().any(|byte| byte.is_ascii_lowercase());
    let upper = text.bytes().any(|byte| byte.is_ascii_uppercase());
    if lower && upper {
        return Err(NsecError::NotBech32);
    }
    let text = Zeroizing::new(text.to_ascii_lowercase());
    let (read_prefix, data) = text.rsplit_once('1').ok_or(NsecError::NotBech32)?;
    if read_prefix != prefix {
        return Err(NsecError::WrongPrefix);
    }
    if data.len() != GROUPS + CHECKSUM {
        return Err(NsecError::NotBech32);
    }
    let mut values = Zeroizing::new([0; GROUPS + CHECKSUM]);
    for (value, character) in values.iter_mut().zip(data.bytes()) {
        let at = CHARSET.iter().position(|&known| known == character);
        *value = at
            .and_then(|at| u8::try_from(at).ok())
            .ok_or(NsecError::NotBech32)?;
    }
    if polymod(expanded(prefix).chain(values.iter().copied())) != 1 {
        return Err(NsecError::WrongChecksum);
    }
    bytes(&values[..GROUPS]).ok_or(NsecError::NotBech32)
}

/// The 5-bit groups of `bytes`, most significant first, the last padded with zeros.
fn groups(bytes: &[u8; 32]) -> Zeroizing<[u8; GROUPS]> {
    let mut groups = Zeroizing::new([0; GROUPS]);
    for (at, group) in groups.iter_mut().enumerate() {
        let bit = at * 5;
        let next = bytes.get(bit / 8 + 1).copied().unwrap_or(0);
        let pair = u16::from_be_bytes([bytes[bit / 8], next]);
        *group = u8::try_from((pair >> (11 - bit % 8)) & 31).expect("5 bits");
    }
    groups
}

/// The 32 bytes the 5-bit `groups` hold; none when the padding past the 256th bit is not zero.
fn bytes(groups: &[u8]) -> Option<Zeroizing<[u8; 32]>> {
    debug_assert_eq!(groups.len(), GROUPS);
    let mut bytes = Zeroizing::new([0; 32]);
    for (at, &group) in groups.iter().enumerate() {
        let bit = at * 5;
        for offset in 0..5 {
            if (group >> (4 - offset)) & 1 == 0 {
                continue;
            }
            let bit = bit + offset;
            if bit >= 256 {
                return None;
            }
            bytes[bit / 8] |= 0x80 >> (bit % 8);
        }
    }
    Some(bytes)
}

/// BIP-173's expansion of `prefix` that the checksum covers: each character's high bits, a zero,
/// then each character's low five.
fn expanded(prefix: &str) -> impl Iterator<Item = u8> + '_ {
    let high = prefix.bytes().map(|byte| byte >> 5);
    let low = prefix.bytes().map(|byte| byte & 31);
    high.chain([0]).chain(low)
}

/// BIP-173's checksum of `values`, each of 5 bits.
fn polymod(values: impl Iterator<Item = u8>) -> u32 {
    let mut check = 1_u32;
    for value in values {
        let top = check >> 25;
        check = ((check & 0x01ff_ffff) << 5) ^ u32::from(value);
        for (at, generator) in GENERATOR.iter().enumerate() {
            if (top >> at) & 1 == 1 {
                check ^= generator;
            }
        }
    }
    check
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checksum_holds_bip_173s_vectors_and_groups_round_trip() {
        // BIP-173's valid strings of no data and of data: each checks to 1.
        for valid in ["a12uel5l", "abcdef1qpzry9x8gf2tvdw0s3jn54khce6mua7lmqqqxw"] {
            let (prefix, data) = valid.rsplit_once('1').unwrap();
            let values = data.bytes().map(|character| {
                let at = CHARSET
                    .iter()
                    .position(|&known| known == character)
                    .unwrap();
                u8::try_from(at).unwrap()
            });
            assert_eq!(polymod(expanded(prefix).chain(values)), 1, "{valid}");
        }
        // 0x80 then 31 zeros is the group 16 then 51 zeros; 0x01 last is ..., 0b00001_0000.
        let mut high = [0; 32];
        high[0] = 0x80;
        assert_eq!(groups(&high)[..2], [16, 0]);
        let mut low = [0; 32];
        low[31] = 0x01;
        assert_eq!(groups(&low)[GROUPS - 2..], [0, 16]);
        for bytes in [high, low, [0xff; 32]] {
            assert_eq!(*super::bytes(&groups(&bytes)[..]).unwrap(), bytes);
        }
        // A padding bit set is no 32 bytes.
        let mut padded = *groups(&low);
        padded[GROUPS - 1] |= 1;
        assert_eq!(bytes(&padded), None);
    }
}
