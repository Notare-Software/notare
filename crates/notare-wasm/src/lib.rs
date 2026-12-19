//! WebAssembly bindings for `@notare/viewer-core`.
//!
//! The API passes JSON strings across the boundary so the TypeScript side only
//! needs the display list types. Build with `pnpm build:wasm`.

use wasm_bindgen::prelude::*;

/// The Notare core version.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// The newest score schema version this build reads.
#[wasm_bindgen(js_name = schemaVersion)]
pub fn schema_version() -> u32 {
    notare_model::CURRENT_SCHEMA_VERSION
}

/// Lays out a score (`score.json` text) and returns the layout (staff size,
/// mode, display list and timeline) as JSON. `options_json` matches
/// `notare_layout::Options`; pass `"{}"` for the defaults.
#[wasm_bindgen]
pub fn layout(score_json: &str, options_json: &str) -> Result<String, JsError> {
    notare_layout::layout_json(score_json, options_json).map_err(|e| JsError::new(&e))
}

/// Lays out a score as one Panorama line and returns only the display list as JSON.
#[wasm_bindgen(js_name = layoutPanorama)]
pub fn layout_panorama(score_json: &str, options_json: &str) -> Result<String, JsError> {
    notare_layout::layout_panorama_json(score_json, options_json).map_err(|e| JsError::new(&e))
}
