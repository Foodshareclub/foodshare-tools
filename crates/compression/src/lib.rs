//! Response compression utilities for `FoodShare`.
//!
//! This crate provides:
//! - Brotli compression (not available in Deno!)
//! - Gzip/Deflate compression
//! - `ETag` generation

#![warn(missing_docs)]

mod brotli_impl;
mod error;
mod etag;
mod gzip;

#[cfg(feature = "wasm")]
mod wasm;

pub use brotli_impl::{brotli_compress, brotli_decompress};
pub use error::{CompressionError, Result};
pub use etag::generate_etag;
pub use gzip::{deflate_compress, deflate_decompress, gzip_compress, gzip_decompress};

/// Compression algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    /// Brotli compression (best ratio)
    Brotli,
    /// Gzip compression (widely supported)
    Gzip,
    /// Deflate compression
    Deflate,
}

/// Compress data using the specified algorithm.
///
/// # Errors
///
/// Returns an error when the data cannot be compressed or decompressed.
pub fn compress(data: &[u8], algorithm: Algorithm, level: u32) -> Result<Vec<u8>> {
    match algorithm {
        Algorithm::Brotli => brotli_compress(data, level),
        Algorithm::Gzip => gzip_compress(data, level),
        Algorithm::Deflate => deflate_compress(data, level),
    }
}

/// Decompress data using the specified algorithm.
///
/// # Errors
///
/// Returns an error when the data cannot be compressed or decompressed.
pub fn decompress(data: &[u8], algorithm: Algorithm) -> Result<Vec<u8>> {
    match algorithm {
        Algorithm::Brotli => brotli_decompress(data),
        Algorithm::Gzip => gzip_decompress(data),
        Algorithm::Deflate => deflate_decompress(data),
    }
}
