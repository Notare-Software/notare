//! Renders every fixture on every device preset with the CPU backend and
//! compares it with the reference image in `fixtures/goldens/`, by the same
//! rule as `scripts/compare-goldens.mjs`. This holds the CPU fallback to the
//! same images as the GPU painter, the web viewer and Flutter.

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
#[serde(rename_all = "camelCase")]
struct Device {
    name: String,
    viewport: notare_layout::Viewport,
    pixel_ratio: f32,
}

#[test]
fn cpu_backend_matches_the_golden_images() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let presets: Presets = serde_json::from_str(
        &std::fs::read_to_string(fixtures.join("goldens/devices.json")).unwrap(),
    )
    .unwrap();
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/goldens/cpu");
    std::fs::create_dir_all(&out).unwrap();
    let mut failures = Vec::new();
    let mut checked = 0;
    let mut names: Vec<_> = std::fs::read_dir(&fixtures)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".notare.json"))
        .collect();
    names.sort();
    for path in names {
        let name = path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .strip_suffix(".notare.json")
            .unwrap()
            .to_owned();
        let score = notare_model::load_str(&std::fs::read_to_string(&path).unwrap())
            .unwrap()
            .score;
        for (name, target) in presets.targets(&name) {
            for device in &presets.devices {
                let file = format!("{name}-{}.png", device.name);
                let Ok(reference) = std::fs::read(fixtures.join("goldens").join(&file)) else {
                    continue;
                };
                let options = notare_layout::Options {
                    viewport: Some(device.viewport),
                    target: target.clone(),
                    ..Default::default()
                };
                let layout = notare_layout::layout(&score, &options);
                let staff_space = f64::from(layout.staff_space * device.pixel_ratio);
                let image = notare_vello::render_image_cpu(&layout.display_list, staff_space);
                std::fs::write(out.join(&file), image.to_png()).unwrap();
                let expected = notare_vello::compare::read_png(&reference).unwrap();
                match notare_vello::compare::compare(&expected, &image) {
                    None => failures.push(format!(
                        "{file}: size {}x{}, expected {}x{}",
                        image.width, image.height, expected.width, expected.height
                    )),
                    Some(c) if !c.ok() => failures.push(format!("{file}: {c:?}")),
                    Some(c) => {
                        println!("ok {file}: {} of {} ink pixels differ", c.mismatched, c.ink)
                    }
                }
                checked += 1;
            }
        }
    }
    assert!(checked >= 12, "only {checked} images checked");
    assert!(failures.is_empty(), "{failures:#?}");
}
