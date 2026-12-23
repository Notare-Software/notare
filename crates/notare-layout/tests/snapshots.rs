//! The layout of every fixture score for every golden device preset is
//! committed under `fixtures/display-lists/<fixture>-<device>.json`, so the
//! TypeScript and Dart viewers test against exactly what the core produces.
//! After an intended layout change, run
//! `UPDATE_SNAPSHOTS=1 cargo test -p notare-layout` and commit the result.

use std::fs;
use std::path::PathBuf;

use serde::Deserialize;

#[derive(Deserialize)]
struct Presets {
    devices: Vec<Device>,
    parts: Vec<Part>,
}

/// One instrument of a fixture, read on its own.
#[derive(Deserialize)]
struct Part {
    fixture: String,
    target: String,
}

impl Presets {
    /// What to lay out of a fixture: the full score, then its parts, each
    /// with what its files are called.
    fn targets(&self, fixture: &str) -> Vec<(String, Option<String>)> {
        let parts = self.parts.iter().filter(|p| p.fixture == fixture);
        std::iter::once((fixture.to_owned(), None))
            .chain(parts.map(|p| (format!("{fixture}-{}", p.target), Some(p.target.clone()))))
            .collect()
    }
}

#[derive(Deserialize)]
struct Device {
    name: String,
    viewport: notare_layout::Viewport,
}

#[test]
fn layouts_match_snapshots() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let presets: Presets =
        serde_json::from_str(&fs::read_to_string(root.join("goldens/devices.json")).unwrap())
            .unwrap();
    let update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
    let mut checked = 0;
    let mut failed = Vec::new();
    for entry in fs::read_dir(&root).unwrap() {
        let path = entry.unwrap().path();
        let Some(name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".notare.json"))
        else {
            continue;
        };
        let score = notare_model::load_str(&fs::read_to_string(&path).unwrap())
            .unwrap()
            .score;
        for (name, target) in presets.targets(name) {
            for device in &presets.devices {
                let options = notare_layout::Options {
                    viewport: Some(device.viewport),
                    target: target.clone(),
                    ..notare_layout::Options::default()
                };
                let layout = notare_layout::layout(&score, &options);
                let mut actual = serde_json::to_string(&layout).unwrap();
                actual.push('\n');
                let snapshot = root
                    .join("display-lists")
                    .join(format!("{name}-{}.json", device.name));
                if update {
                    fs::write(&snapshot, &actual).unwrap();
                } else if fs::read_to_string(&snapshot).ok().as_deref() != Some(actual.as_str()) {
                    failed.push(snapshot.display().to_string());
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 0);
    assert!(
        failed.is_empty(),
        "layout changed for {failed:#?}; run `UPDATE_SNAPSHOTS=1 cargo test -p notare-layout` if intended"
    );
}
