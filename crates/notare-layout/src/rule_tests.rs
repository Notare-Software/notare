//! The layout rules, checked on every fixture.

use super::*;

/// Every fixture in Panorama and Wrapped, at the golden device sizes.
fn all_problems() -> Vec<String> {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut found = Vec::new();
    let mut names: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .filter_map(|e| {
            let p = e.unwrap().path();
            let n = p
                .file_name()?
                .to_str()?
                .strip_suffix(".notare.json")?
                .to_owned();
            Some((n, p))
        })
        .collect();
    names.sort();
    for (name, path) in names {
        let score = notare_model::load_str(&std::fs::read_to_string(&path).unwrap())
            .unwrap()
            .score;
        for (w, h) in [
            (1280.0, 800.0),
            (800.0, 1280.0),
            (390.0, 844.0),
            (844.0, 390.0),
        ] {
            for mode in [LayoutMode::Panorama, LayoutMode::Wrapped] {
                let options = Options {
                    viewport: Some(Viewport {
                        width: w,
                        height: h,
                    }),
                    layout: mode,
                    ..Options::default()
                };
                let mut checks = Vec::new();
                layout_with(&score, &options, Some(&mut checks));
                for p in check::problems(&checks) {
                    found.push(format!("{name} {mode:?} {w}x{h}: {p}"));
                }
            }
        }
    }
    found
}

#[test]
fn section_names_sit_over_the_first_full_bar() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let text = std::fs::read_to_string(root.join("harbor-lights.notare.json")).unwrap();
    let score = notare_model::load_str(&text).unwrap().score;
    let list = layout_panorama(&score, &Options::default());
    let x_of = |want: &str, style: TextStyle| {
        list.items.iter().find_map(|i| match i {
            Item::Text {
                text, x, style: s, ..
            } if text == want && *s == style => Some(*x),
            _ => None,
        })
    };
    // The Verse's pick-up ("The") comes before its name.
    let pickup = x_of("The", TextStyle::Lyric).unwrap();
    let name = x_of("Verse", TextStyle::SectionName).unwrap();
    assert!(name > pickup + 1.0, "Verse at {name}, pick-up at {pickup}");
}

#[test]
fn marks_never_collide() {
    let found = all_problems();
    assert!(
        found.is_empty(),
        "{} problems:\n{}",
        found.len(),
        found.join("\n")
    );
}
