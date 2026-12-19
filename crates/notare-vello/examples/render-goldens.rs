//! Lays out every fixture score and renders it with Vello at 10 pixels per staff
//! space, as `<out dir>/<name>.png`.
//!
//! `cargo run -p notare-vello --example render-goldens -- <out dir>`
//!
//! Render into `fixtures/goldens` to update the reference images after an
//! intended change to the layout or the painter.

use std::path::PathBuf;

/// Pixels per staff space for every golden image.
const STAFF_SPACE: f64 = 10.0;

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| {
        eprintln!("usage: render-goldens <out dir>");
        std::process::exit(2);
    }));
    std::fs::create_dir_all(&out).expect("create the output folder");
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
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
        let list = notare_layout::layout_panorama(&score, &notare_layout::Options::default());
        let image = notare_vello::render_image(&list, STAFF_SPACE).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1);
        });
        std::fs::write(out.join(format!("{name}.png")), image.to_png()).expect("write PNG");
        println!("rendered {name}.png ({}x{})", image.width, image.height);
    }
}
