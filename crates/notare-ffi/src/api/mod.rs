//! Functions exposed to Dart.

/// Called by the Dart side when the library loads.
#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}

/// The Notare core version.
#[flutter_rust_bridge::frb(sync)]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// The newest score schema version this build reads.
#[flutter_rust_bridge::frb(sync)]
pub fn schema_version() -> u32 {
    notare_model::CURRENT_SCHEMA_VERSION
}

/// Lays out a score (`score.json` text) as one Panorama line and returns the
/// display list as JSON. Pass `"{}"` as `options_json` for the defaults.
#[flutter_rust_bridge::frb(sync)]
pub fn layout_panorama(score_json: String, options_json: String) -> Result<String, String> {
    notare_layout::layout_panorama_json(&score_json, &options_json)
}

#[cfg(test)]
mod tests {
    #[test]
    fn lays_out_a_fixture() {
        let score = include_str!("../../../../fixtures/c-major-scale.notare.json");
        let json = super::layout_panorama(score.into(), "{}".into()).unwrap();
        assert!(json.contains("\"kind\":\"glyph\""));
        assert!(super::layout_panorama("{}".into(), "{}".into()).is_err());
    }
}
