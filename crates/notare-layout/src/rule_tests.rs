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
        // The full score, then the part of every instrument.
        let parts = score.instruments.iter().map(|i| Some(i.id.clone()));
        let targets: Vec<_> = std::iter::once(None).chain(parts).collect();
        for target in &targets {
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
                        target: target.clone(),
                        ..Options::default()
                    };
                    let mut checks = Vec::new();
                    layout_with(&score, &options, Some(&mut checks));
                    for p in check::problems(&checks) {
                        found.push(format!("{name} {target:?} {mode:?} {w}x{h}: {p}"));
                    }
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

/// Every number on the tab staves of a layout with its height, in drawing
/// order.
fn frets(list: &DisplayList) -> Vec<(String, f32)> {
    let texts = list.items.iter().filter_map(|i| match i {
        Item::Text { text, y, style, .. } if *style == TextStyle::Plain => Some((text.clone(), *y)),
        _ => None,
    });
    texts.collect()
}

fn porch_jam() -> notare_model::Score {
    let text = include_str!("../../../fixtures/porch-jam.notare.json");
    notare_model::load_str(text).unwrap().score
}

#[test]
fn a_tab_staff_shows_only_frets_under_its_notation() {
    let options = Options {
        target: Some("i-uke".into()),
        ..Options::default()
    };
    let score = porch_jam();
    let (layout, map) = layout_for_editor(&score, &options);
    let shown = frets(&layout.display_list);
    let labels: Vec<_> = shown.iter().map(|f| f.0.as_str()).collect();
    // C, C, C and Am as the shapes everyone knows, one string each.
    let mut first: Vec<_> = labels[..4].to_vec();
    first.sort_unstable();
    assert_eq!(first, ["0", "0", "0", "3"]);
    // B3 is below every string.
    assert!(labels.contains(&"?"));
    // The meter is on the notation staff alone.
    let fours = layout.display_list.items.iter().filter(
        |i| matches!(i, Item::Glyph { codepoint, .. } if *codepoint == metrics::TIME_SIG_4.codepoint),
    );
    assert_eq!(fours.count(), 2);
    // The editor finds the same note on both staves.
    let of = |staff: &str| map.events.iter().filter(|e| e.staff == staff).count();
    assert_eq!(of("s-uke"), of("s-uke-tab"));
    assert_eq!(map.staves[1].height, 4.5);
}

#[test]
fn frets_move_with_the_viewers_transpose() {
    let score = porch_jam();
    let shown = |transpose| {
        let options = Options {
            target: Some("i-gtr".into()),
            transpose,
            ..Options::default()
        };
        frets(&layout_panorama(&score, &options))
    };
    let sum = |f: &[(String, f32)]| {
        f[..3]
            .iter()
            .map(|f| f.0.parse::<i32>().unwrap())
            .sum::<i32>()
    };
    // The open E5 chord a whole step up: every note two frets higher.
    assert_eq!(sum(&shown(0)), 4);
    assert_eq!(sum(&shown(2)), 10);
}

#[test]
fn a_drum_staff_has_no_key_and_keeps_its_place_when_transposed() {
    let mut score = porch_jam();
    for section in score.sections.values_mut() {
        section.key.fifths = 3;
    }
    let shown = |transpose| {
        let options = Options {
            target: Some("i-drums".into()),
            transpose,
            ..Options::default()
        };
        layout_panorama(&score, &options)
    };
    assert_eq!(shown(0), shown(5));
    let sharp = metrics::SHARP.codepoint;
    let glyph = |wanted: u32| {
        shown(0)
            .items
            .iter()
            .any(|i| matches!(i, Item::Glyph { codepoint, .. } if *codepoint == wanted))
    };
    assert!(!glyph(sharp));
    // The drum map's own noteheads.
    assert!(glyph(metrics::CROSS_BLACK.codepoint));
    assert!(glyph(metrics::DIAMOND_BLACK.codepoint));
}

#[test]
fn a_single_line_is_in_the_middle_of_its_staff() {
    let options = Options {
        target: Some("i-tamb".into()),
        ..Options::default()
    };
    let list = layout_panorama(&porch_jam(), &options);
    let heights: Vec<f32> = list
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Line { x1, y1, x2, y2, .. } if y1 == y2 && x2 - x1 > 20.0 => Some(*y1),
            _ => None,
        })
        .collect();
    assert_eq!(heights.len(), 1, "{heights:?}");
    let heads = list.items.iter().filter_map(|i| match i {
        Item::Glyph { codepoint, y, .. } if *codepoint == metrics::NOTEHEAD_BLACK.codepoint => {
            Some(*y)
        }
        _ => None,
    });
    assert!(heads.into_iter().all(|y| y == heights[0]));
}

#[test]
fn time_signatures_line_up_whatever_the_key() {
    let mut score = porch_jam();
    for section in score.sections.values_mut() {
        section.key.fifths = 4;
    }
    let list = layout_panorama(&score, &Options::default());
    let xs: Vec<f32> = list
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph { codepoint, x, .. } if *codepoint == metrics::TIME_SIG_4.codepoint => {
                Some(*x)
            }
            _ => None,
        })
        .collect();
    // Two numbers on each staff but the tab staff that follows the ukulele.
    assert_eq!(xs.len(), 8);
    assert!(xs.iter().all(|x| (x - xs[0]).abs() < 0.01), "{xs:?}");
}

/// A clef change on notation is not drawn on the tab staff that follows it.
#[test]
fn tab_shows_no_clef_changes() {
    let mut score = porch_jam();
    let section = score.sections.values_mut().next().unwrap();
    let staff = section.staves.get_mut("s-uke").unwrap();
    staff.clef_changes.push(notare_model::ClefChange {
        at: notare_model::Fraction::new(1, 1),
        clef: notare_model::Clef::Bass,
        extra: Default::default(),
    });
    let list = layout_panorama(&score, &Options::default());
    // The small bass clef.
    let clefs = list.items.iter().filter(
        |i| matches!(i, Item::Glyph { codepoint, .. } if [0xE062, 0xE07C].contains(codepoint)),
    );
    assert_eq!(clefs.count(), 1);
}

/// Noteheads that touch in height are side by side, whichever voice they are
/// in, unless two voices share one.
#[test]
fn noteheads_never_overlap() {
    let text = include_str!("../../../fixtures/close-notes.notare.json");
    let score = notare_model::load_str(text).unwrap().score;
    let list = layout_panorama(&score, &Options::default());
    let widths = [
        metrics::NOTEHEAD_BLACK,
        metrics::NOTEHEAD_HALF,
        metrics::NOTEHEAD_WHOLE,
    ]
    .map(|g| (g.codepoint, g.advance));
    let mut heads: Vec<(f32, f32, f32)> = Vec::new();
    for item in &list.items {
        if let Item::Glyph {
            codepoint,
            x,
            y,
            scale,
            ..
        } = item
            && let Some((_, w)) = widths.iter().find(|w| w.0 == *codepoint)
            && *scale == 1.0
            && *y > 0.0
        {
            heads.push((*x, x + w, *y));
        }
    }
    assert!(heads.len() > 60, "{}", heads.len());
    let mut shared = 0;
    for (i, a) in heads.iter().enumerate() {
        for b in &heads[i + 1..] {
            if a == b {
                shared += 1;
            } else if (a.2 - b.2).abs() < 0.9 {
                // The two sides of a stem overlap by its width.
                assert!(a.1 <= b.0 + 0.13 || b.1 <= a.0 + 0.13, "{a:?} {b:?}");
            }
        }
    }
    assert_eq!(shared, 1);
}

/// Which way each tie of a layout curves, up or down, from left to right.
fn ties_up(score: &notare_model::Score) -> Vec<bool> {
    let list = layout_panorama(score, &Options::default());
    let mut ties: Vec<(f32, bool)> = Vec::new();
    for item in &list.items {
        if let Item::Path { ops, .. } = item
            && let [PathOp::MoveTo { x, y }, PathOp::CubicTo { y1, .. }, ..] = ops[..]
        {
            ties.push((x, y1 < y));
        }
    }
    ties.sort_by(|a, b| a.0.total_cmp(&b.0));
    ties.into_iter().map(|t| t.1).collect()
}

#[test]
fn ties_of_two_voices_curve_away_from_each_other() {
    let text = include_str!("../../../fixtures/close-notes.notare.json");
    let mut score = notare_model::load_str(text).unwrap().score;
    // Four in each voice: the upper one's up, the lower one's down.
    let ties = ties_up(&score);
    assert_eq!(ties.len(), 8);
    assert_eq!(ties.iter().filter(|up| **up).count(), 4);
    // Alone on the staff, they go away from the stems: below A and C with
    // their stems up, above C and B with none or down.
    let voices = |score: &mut notare_model::Score, keep: usize| {
        let section = score.sections.values_mut().next().unwrap();
        let staff = section.staves.values_mut().next().unwrap();
        let voice = staff.voices.swap_remove(keep);
        staff.voices = vec![voice];
    };
    let mut both = score.clone();
    voices(&mut score, 0);
    assert_eq!(ties_up(&score)[..2], [false, false]);
    // A side that is set wins.
    let section = both.sections.values_mut().next().unwrap();
    let staff = section.staves.values_mut().next().unwrap();
    for note in staff.voices[0].iter_mut().flat_map(|e| &mut e.notes) {
        note.tie_side = Some(notare_model::Placement::Below);
    }
    assert!(ties_up(&both).iter().all(|up| !up));
}
