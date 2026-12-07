//! 各平台共用的编解码与随机数原语。
//!
//! 这里只放跨平台重复出现的纯工具：URL 百分号编码、UUID、随机十六进制串、MD5 摘要。
//! 带平台语义的加密留在各自模块里（例如网易的 `eapi` AES-128-ECB 密钥、酷狗的
//! RSA 模数），避免把协议常量搬进一个通用模块导致职责混乱。

use md5::{Digest, Md5};
use rand::Rng;


///

pub fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        let plain = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if plain {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}


pub fn random_uuid() -> String {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let mut hex = String::with_capacity(32);
    for byte in bytes {
        hex.push_str(&format!("{byte:02x}"));
    }
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}


pub fn random_hex(bytes: usize) -> String {
    let mut values = vec![0u8; bytes];
    rand::thread_rng().fill(&mut values[..]);
    let mut out = String::with_capacity(bytes * 2);
    for value in values {
        out.push_str(&format!("{value:02x}"));
    }
    out
}


pub fn md5_hex(text: &str) -> String {
    format!("{:x}", Md5::digest(text.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_encoding_matches_rfc3986() {
        assert_eq!(percent_encode("aZ0-_.~"), "aZ0-_.~");
        assert_eq!(percent_encode("a b"), "a%20b");
        assert_eq!(percent_encode("中"), "%E4%B8%AD");
        assert_eq!(percent_encode("x/y?z=1&w"), "x%2Fy%3Fz%3D1%26w");
    }

    #[test]
    fn md5_matches_known_vector() {
        assert_eq!(md5_hex("abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(md5_hex(""), "d41d8cd98f00b204e9800998ecf8427e");
    }

    #[test]
    fn random_helpers_have_expected_shape() {
        assert_eq!(random_hex(0), "");
        assert_eq!(random_hex(8).len(), 16);
        assert!(random_hex(16).chars().all(|c| c.is_ascii_hexdigit()));

        let uuid = random_uuid();
        assert_eq!(uuid.len(), 36);
        let groups: Vec<&str> = uuid.split('-').collect();
        assert_eq!(groups.iter().map(|g| g.len()).collect::<Vec<_>>(), vec![8, 4, 4, 4, 12]);
        assert!(uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));
        assert_eq!(&uuid[14..15], "4", "UUID version nibble");
        assert!(matches!(&uuid[19..20], "8" | "9" | "a" | "b"), "UUID variant nibble");
    }
}
