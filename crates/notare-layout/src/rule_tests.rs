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

/// Technique and plain text set Below keep their own style, and words that
/// look like dynamics stay words.
#[test]
fn text_below_the_staff_keeps_its_style() {
    let text = include_str!("../../../fixtures/c-major-scale.notare.json");
    let mut score = notare_model::load_str(text).unwrap().score;
    let section = score.sections.values_mut().next().unwrap();
    for (id, event, kind, words) in [
        ("t1", "e1", "technique", "straight mute"),
        ("t2", "e5", "plain", "f"),
        ("t3", "e8", "expression", "sweetly"),
        ("t4", "e7", "technique", "pizz."),
        ("t5", "e7", "expression", "mf"),
    ] {
        section.texts.push(
            serde_json::from_value(serde_json::json!({
                "id": id, "type": kind, "event": event, "text": words, "placement": "below",
            }))
            .unwrap(),
        );
    }
    let mut checks = Vec::new();
    let options = Options {
        layout: LayoutMode::Panorama,
        ..Options::default()
    };
    let list = layout_with(&score, &options, Some(&mut checks))
        .0
        .display_list;
    let style_of = |want: &str| {
        list.items.iter().find_map(|i| match i {
            Item::Text { text, style, .. } if text == want => Some(*style),
            _ => None,
        })
    };
    assert_eq!(style_of("straight mute"), Some(TextStyle::Technique));
    assert_eq!(style_of("f"), Some(TextStyle::Plain));
    assert_eq!(style_of("sweetly"), Some(TextStyle::Expression));
    assert_eq!(style_of("pizz."), Some(TextStyle::Technique));
    let found = check::problems(&checks);
    assert!(found.is_empty(), "{found:?}");
}

/// Two voices with notes at the same place: the slurs and the editor's map
/// are the same every time.
#[test]
fn notes_at_the_same_place_always_lay_out_the_same() {
    let text = include_str!("../../../fixtures/c-major-scale.notare.json");
    let mut score = notare_model::load_str(text).unwrap().score;
    let section = score.sections.values_mut().next().unwrap();
    let voices = &mut section.staves.get_mut("s-rh").unwrap().voices;
    // Whole notes a second apart in voice 1, wider than the quarters under
    // them in voice 2, with a slur over the quarters.
    let quarters = std::mem::take(&mut voices[0]);
    let whole = |id: &str, at: i64| {
        serde_json::from_value(serde_json::json!({
            "id": id, "at": [at, 1], "dur": [1, 1],
            "notes": [
                {"pitch": {"step": "F", "alter": 0, "octave": 5}},
                {"pitch": {"step": "G", "alter": 0, "octave": 5}},
            ],
        }))
        .unwrap()
    };
    voices[0] = vec![whole("w0", 0), whole("w1", 1)];
    voices.push(quarters);
    section.lines.push(
        serde_json::from_value(serde_json::json!({
            "id": "sl1", "type": "slur", "from": "e1", "to": "e5", "placement": "above",
        }))
        .unwrap(),
    );
    let once = || {
        let (layout, map) = layout_for_editor(&score, &Options::default());
        let events: Vec<String> = map.events.into_iter().map(|e| e.id).collect();
        (serde_json::to_string(&layout.display_list).unwrap(), events)
    };
    let (list, events) = once();
    for _ in 0..60 {
        let again = once();
        assert!(again.0 == list, "the display list");
        assert_eq!(again.1, events, "the editor's map");
    }
}
