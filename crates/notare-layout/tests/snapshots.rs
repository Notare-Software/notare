//! The display list for every fixture score is committed under
//! `fixtures/display-lists/`, so the TypeScript and Dart renderers test against
//! exactly what the core produces. After an intended layout change, run
//! `UPDATE_SNAPSHOTS=1 cargo test -p notare-layout` and commit the result.

use std::fs;
use std::path::PathBuf;

#[test]
fn display_lists_match_snapshots() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
    let mut checked = 0;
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
        let list = notare_layout::layout_panorama(&score, &notare_layout::Options::default());
        let mut actual = serde_json::to_string_pretty(&list).unwrap();
        actual.push('\n');

        let snapshot = root.join("display-lists").join(format!("{name}.json"));
        if update {
            fs::write(&snapshot, &actual).unwrap();
        } else {
            let expected = fs::read_to_string(&snapshot).unwrap_or_else(|_| {
                panic!(
                    "missing {}; run with UPDATE_SNAPSHOTS=1",
                    snapshot.display()
                )
            });
            assert!(
                expected == actual,
                "{name}: layout changed; run `UPDATE_SNAPSHOTS=1 cargo test -p notare-layout` if intended"
            );
        }
        checked += 1;
    }
    assert!(checked > 0);
}
