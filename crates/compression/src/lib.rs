//! Response compression utilities for `FoodShare`.
//!
//! This crate provides:
//! - Brotli compression (not available in Deno!)
//! - Gzip/Deflate compression
//! - `ETag` generation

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

#[cfg(test)]
mod canary_scope {
    use super::{Algorithm, compress, decompress};

    #[test]
    fn canary_scope_probe() {
        // t_4de2c8f0 acceptance canary: a crate-only diff must scope the Test
        // leg to this crate (`cargo test -p foodshare-compression`), and this
        // probe proves the scoped command compiles and runs this crate's tests.
        let original = b"foodshare canary probe payload".to_vec();
        let compressed = compress(&original, Algorithm::Gzip, 6).expect("compress");
        let restored = decompress(&compressed, Algorithm::Gzip).expect("decompress");
        // CANARY (t_4de2c8f0 acceptance 3a): failing assertion in an AFFECTED
        // crate must FAIL the scoped Test leg.
        assert_eq!(
            restored,
            b"deliberately-wrong".to_vec(),
            "canary-affected-must-fail"
        );
    }
}
