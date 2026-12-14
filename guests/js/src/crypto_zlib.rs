//! Zlib (gzip/gunzip/deflate/inflate) and crypto hashing/HMAC helpers for `guests/js`.

use flate2::Compression;
use flate2::read::{DeflateDecoder, GzDecoder};
use flate2::write::{DeflateEncoder, GzEncoder};
use hmac::{Hmac, Mac};
use md5::Md5;
use sha2::{Digest, Sha256, Sha512};
use std::io::{Read, Write};

pub fn run_zlib(mode: i32, data: &[u8]) -> Result<Vec<u8>, String> {
    match mode {
        0 => {
            let mut enc = GzEncoder::new(Vec::new(), Compression::default());
            enc.write_all(data).map_err(|e| e.to_string())?;
            enc.finish().map_err(|e| e.to_string())
        }
        1 => {
            let mut dec = GzDecoder::new(data);
            let mut out = Vec::new();
            dec.read_to_end(&mut out).map_err(|e| e.to_string())?;
            Ok(out)
        }
        2 => {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
            enc.write_all(data).map_err(|e| e.to_string())?;
            enc.finish().map_err(|e| e.to_string())
        }
        3 => {
            let mut dec = DeflateDecoder::new(data);
            let mut out = Vec::new();
            dec.read_to_end(&mut out).map_err(|e| e.to_string())?;
            Ok(out)
        }
        _ => Err(format!("unsupported zlib mode {mode}")),
    }
}

pub fn run_hash(alg: i32, key: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    match alg {
        0 => {
            let mut h = Md5::new();
            h.update(data);
            Ok(h.finalize().to_vec())
        }
        1 => {
            let mut h = Sha256::new();
            h.update(data);
            Ok(h.finalize().to_vec())
        }
        2 => {
            let mut h = Sha512::new();
            h.update(data);
            Ok(h.finalize().to_vec())
        }
        3 => {
            let mut m = Hmac::<Sha256>::new_from_slice(key).map_err(|e| e.to_string())?;
            m.update(data);
            Ok(m.finalize().into_bytes().to_vec())
        }
        4 => {
            let mut m = Hmac::<Sha512>::new_from_slice(key).map_err(|e| e.to_string())?;
            m.update(data);
            Ok(m.finalize().into_bytes().to_vec())
        }
        5 => {
            // Fast 64-bit FNV-1a hash returned as 8 LE bytes for Bun.hash().
            let mut h: u64 = 0xcbf29ce484222325;
            for &b in data {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x100000001b3);
            }
            Ok(h.to_le_bytes().to_vec())
        }
        _ => Err(format!("unsupported hash algorithm {alg}")),
    }
}
