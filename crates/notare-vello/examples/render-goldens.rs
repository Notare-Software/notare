//! Lays out every fixture score for every device in
//! `fixtures/goldens/devices.json` and renders it with Vello, as
//! `<out dir>/<fixture>-<device>.png`.
//!
//! `cargo run -p notare-vello --example render-goldens -- <out dir> [--cpu]`
//!
//! `--cpu` paints with the CPU backend (vello_cpu) instead of the GPU.
//!
//! Render into `fixtures/goldens` to update the reference images after an
//! intended change to the layout or the painter.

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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cpu = args.iter().any(|a| a == "--cpu");
    let out = PathBuf::from(
        args.iter()
            .find(|a| !a.starts_with("--"))
            .unwrap_or_else(|| {
                eprintln!("usage: render-goldens <out dir> [--cpu]");
                std::process::exit(2);
            }),
    );
    std::fs::create_dir_all(&out).expect("create the output folder");
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let presets: Presets = serde_json::from_str(
        &std::fs::read_to_string(fixtures.join("goldens/devices.json")).expect("read devices.json"),
    )
    .expect("parse devices.json");
    let mut scores: Vec<_> = std::fs::read_dir(&fixtures)
        .expect("read fixtures/")
        .map(|e| e.expect("fixture entry").path())
        .filter(|p| p.to_string_lossy().ends_with(".notare.json"))
        .collect();
    scores.sort();
    for path in scores {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".notare.json"))
            .expect("fixture name");
        let score = notare_model::load_str(&std::fs::read_to_string(&path).expect("read score"))
            .expect("load score")
            .score;
        for (name, target) in presets.targets(name) {
            for device in &presets.devices {
                let options = notare_layout::Options {
                    viewport: Some(device.viewport),
                    target: target.clone(),
                    ..notare_layout::Options::default()
                };
                let layout = notare_layout::layout(&score, &options);
                let staff_space = f64::from(layout.staff_space * device.pixel_ratio);
                let image = if cpu {
                    notare_vello::render_image_cpu(&layout.display_list, staff_space)
                } else {
                    notare_vello::render_image(&layout.display_list, staff_space).unwrap_or_else(
                        |e| {
                            eprintln!("{e}");
                            std::process::exit(1);
                        },
                    )
                };
                let file = format!("{name}-{}.png", device.name);
                std::fs::write(out.join(&file), image.to_png()).expect("write PNG");
                println!("rendered {file} ({}x{})", image.width, image.height);
            }
        }
    }
}
