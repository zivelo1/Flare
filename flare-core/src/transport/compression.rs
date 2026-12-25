//! Payload compression for BLE mesh transport.
//!
//! Compresses message payloads BEFORE encryption to reduce BLE transmission size.
//! Encrypted data has maximum entropy and does not compress, so compression
//! must happen on plaintext before AES-256-GCM encryption.
//!
//! ## Algorithm choice: DEFLATE (via flate2/miniz_oxide)
//!
//! - Pure Rust (miniz_oxide backend) — no C dependencies, critical for mobile cross-compilation
//! - DEFLATE is universally supported and well-understood
//! - Compression ratios for text: 50-70% reduction (typical for UTF-8 chat messages)
//! - Compression ratios for JSON/structured data: 60-80% reduction
//! - Minimal CPU overhead: ~5ms for 1KB payload on mobile ARM64
//! - Decompression is ~2-3× faster than compression
//!
//! ## Wire format
//!
//! Compressed payloads are prefixed with a 1-byte header:
//! - Byte 0: Compression flags
//!   - 0x00 = uncompressed (passthrough)
//!   - 0x01 = DEFLATE compressed
//!
//! The header is included in the plaintext before encryption, so the recipient
//! knows how to decompress after decryption.

use flate2::read::{DeflateDecoder, DeflateEncoder};
use flate2::Compression;
use std::io::Read;

use crate::config::{COMPRESSION_LEVEL, MAX_DECOMPRESSED_BYTES, MIN_COMPRESS_BYTES};

/// Compression method identifier byte prepended to payloads.
/// Adding new methods here maintains backward compatibility.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionMethod {
    /// No compression — payload is raw bytes.
    None = 0x00,
    /// DEFLATE compression (RFC 1951).
    Deflate = 0x01,
}

impl CompressionMethod {
    fn from_byte(b: u8) -> Option<Self> {
        match b {
            0x00 => Some(CompressionMethod::None),
            0x01 => Some(CompressionMethod::Deflate),
            _ => None,
        }
    }
}

/// Compresses a plaintext payload for efficient BLE transmission.
///
/// Returns a new buffer with a 1-byte compression header followed by the
/// (possibly compressed) data. If the payload is too small or compression
/// doesn't reduce size, the payload is stored uncompressed.
///
/// Call this BEFORE encryption: `compress → encrypt → chunk → transmit`
pub fn compress_payload(plaintext: &[u8]) -> Vec<u8> {
    // Skip compression for small payloads (overhead exceeds savings)
    if plaintext.len() < MIN_COMPRESS_BYTES {
        let mut result = Vec::with_capacity(1 + plaintext.len());
        result.push(CompressionMethod::None as u8);
        result.extend_from_slice(plaintext);
        return result;
    }

    let mut encoder = DeflateEncoder::new(plaintext, Compression::new(COMPRESSION_LEVEL));
    let mut compressed = Vec::new();
    if encoder.read_to_end(&mut compressed).is_ok() && compressed.len() < plaintext.len() {
        // Compression saved space — use it
        let mut result = Vec::with_capacity(1 + compressed.len());
        result.push(CompressionMethod::Deflate as u8);
        result.extend_from_slice(&compressed);
        result
    } else {
        // Compression didn't help (e.g., already-compressed or random data)
        let mut result = Vec::with_capacity(1 + plaintext.len());
        result.push(CompressionMethod::None as u8);
        result.extend_from_slice(plaintext);
        result
    }
}

/// Decompresses a payload that was compressed with `compress_payload`.
///
/// Reads the 1-byte compression header and applies the appropriate
/// decompression. Returns the original plaintext.
///
/// Call this AFTER decryption: `receive → reassemble → decrypt → decompress`
pub fn decompress_payload(data: &[u8]) -> Result<Vec<u8>, CompressionError> {
    if data.is_empty() {
        return Err(CompressionError::EmptyPayload);
    }

    let method = CompressionMethod::from_byte(data[0])
        .ok_or(CompressionError::UnknownMethod { byte: data[0] })?;

    let body = &data[1..];

    match method {
        CompressionMethod::None => Ok(body.to_vec()),
        CompressionMethod::Deflate => {
            let decoder = DeflateDecoder::new(body);
            let mut decompressed = Vec::new();

            // Read with size limit to prevent decompression bombs
            let result = decoder
                .take(MAX_DECOMPRESSED_BYTES as u64)
                .read_to_end(&mut decompressed);

            match result {
                Ok(_) => {
                    if decompressed.len() >= MAX_DECOMPRESSED_BYTES {
                        Err(CompressionError::DecompressionBomb {
                            max_bytes: MAX_DECOMPRESSED_BYTES,
                        })
                    } else {
                        Ok(decompressed)
                    }
                }
                Err(e) => Err(CompressionError::DecompressFailed { msg: e.to_string() }),
            }
        }
    }
}

/// Errors from compression/decompression operations.
#[derive(Debug, thiserror::Error)]
pub enum CompressionError {
    #[error("Empty payload — nothing to decompress")]
    EmptyPayload,

    #[error("Unknown compression method: 0x{byte:02x}")]
    UnknownMethod { byte: u8 },

    #[error("Decompression failed: {msg}")]
    DecompressFailed { msg: String },

    #[error("Decompression bomb detected: exceeded {max_bytes} byte limit")]
    DecompressionBomb { max_bytes: usize },
}
