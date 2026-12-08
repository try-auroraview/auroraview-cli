//! Adapt URL request paths to the filenames stored in the packed overlay.

use std::borrow::Cow;

use auroraview_core::protocol::{FileResponse, MemoryAssets};

/// Decode the URL path exactly once before looking up an embedded asset.
pub fn serve_packed_asset(assets: &MemoryAssets, encoded_path: &str) -> FileResponse {
    match urlencoding::decode(encoded_path) {
        Ok(path) => assets.handle_request(&path),
        Err(_) => FileResponse {
            data: Cow::Borrowed(b"Invalid UTF-8 asset path"),
            mime_type: "text/plain; charset=utf-8".to_string(),
            status: 400,
        },
    }
}
