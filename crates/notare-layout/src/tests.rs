//! Tests of a whole layout.

#[test]
fn info_names_the_transposed_key() {
    let json = include_str!("../../../fixtures/harbor-lights.notare.json");
    let score = notare_model::load_str(json).unwrap().score;
    let info = super::score_info(&score, 0);
    assert_eq!(info.key, "G");
    assert_eq!(super::score_info(&score, -2).key, "F");
    assert_eq!(super::score_info(&score, 1).key, "Ab");
    assert_eq!(info.views.len(), 2);
    assert_eq!(info.instruments[0].name, "Voice");
    assert!(
        super::score_info_json(json.as_bytes(), 0)
            .unwrap()
            .contains("\"key\":\"G\"")
    );
    // A .notare package lays out like its score.json.
    let bytes = notare_model::write_package(
        &score,
        &notare_engine::meta(&score),
        None,
        &Default::default(),
    );
    assert_eq!(
        super::layout_bytes_json(&bytes, "{}").unwrap(),
        super::layout_json(json, "{}").unwrap()
    );
}

use super::*;

fn load(text: &str) -> Score {
    notare_model::load_str(text).unwrap().score
}

fn morning_song() -> Score {
    load(include_str!("../../../fixtures/morning-song.notare.json"))
}

fn harbor_lights() -> Score {
    load(include_str!("../../../fixtures/harbor-lights.notare.json"))
}

#[test]
fn lays_out_every_fixture_both_ways() {
    for text in [
        include_str!("../../../fixtures/morning-song.notare.json"),
        include_str!("../../../fixtures/c-major-scale.notare.json"),
        include_str!("../../../fixtures/two-endings.notare.json"),
        include_str!("../../../fixtures/harbor-lights.notare.json"),
    ] {
        let score = load(text);
        for layout_mode in [LayoutMode::Panorama, LayoutMode::Wrapped] {
            let l = layout(
                &score,
                &Options {
                    layout: layout_mode,
                    viewport: Some(Viewport {
                        width: 400.0,
                        height: 800.0,
                    }),
                    ..Options::default()
                },
            );
            assert!(l.display_list.width > 10.0);
            assert!(l.timeline.points.windows(2).all(|w| w[0].ms <= w[1].ms));
            if layout_mode == LayoutMode::Panorama {
                assert_eq!(l.timeline.lines.len(), 1);
            }
        }
    }
}

#[test]
fn auto_mode_follows_orientation() {
    let score = morning_song();
    let portrait = layout(
        &score,
        &Options {
            viewport: Some(Viewport {
                width: 390.0,
                height: 844.0,
            }),
            ..Options::default()
        },
    );
    assert_eq!(portrait.mode, LayoutMode::Wrapped);
    assert!(portrait.timeline.lines.len() > 1);
    assert!(portrait.display_list.width * portrait.staff_space <= 391.0);
    let landscape = layout(
        &score,
        &Options {
            viewport: Some(Viewport {
                width: 844.0,
                height: 390.0,
            }),
            ..Options::default()
        },
    );
    assert_eq!(landscape.mode, LayoutMode::Panorama);
    assert_eq!(
        device_for(Viewport {
            width: 844.0,
            height: 390.0
        }),
        DeviceClass::Phone
    );
    assert_eq!(landscape.staff_space, 6.0);
}

#[test]
fn views_filter_staves() {
    let score = morning_song();
    let full = layout_panorama(&score, &Options::default());
    let brass = layout_panorama(
        &score,
        &Options {
            target: Some("v-brass".into()),
            ..Options::default()
        },
    );
    assert!(brass.height < full.height);
    let chords = |l: &DisplayList| {
        l.items
            .iter()
            .filter(|i| {
                matches!(
                    i,
                    Item::Text {
                        style: TextStyle::ChordSymbol,
                        ..
                    }
                )
            })
            .count()
    };
    assert_eq!(chords(&brass), 0);
    assert!(chords(&full) > 0);
}

#[test]
fn linked_repeat_uses_its_own_lyrics() {
    let list = layout_panorama(&morning_song(), &Options::default());
    let t = texts(&list);
    assert!(t.contains(&"Morn"));
    assert!(t.contains(&"Eve"));
}

#[test]
fn transpose_respells_chord_symbols() {
    let score = morning_song();
    let up = layout_panorama(
        &score,
        &Options {
            transpose: 1,
            instrument_pitch: false,
            ..Options::default()
        },
    );
    let t = texts(&up);
    // F major up a half step is G-flat, not F-sharp.
    assert!(t.contains(&"Gb/Bb"), "{t:?}");
    assert!(!t.iter().any(|s| s.starts_with("F#")));
}

#[test]
fn timeline_has_jump_targets() {
    let l = layout(&harbor_lights(), &Options::default());
    let tl = &l.timeline;
    assert_eq!(tl.entries.len(), 4);
    assert_eq!(tl.entries[1].id, "a-verse1");
    assert!(tl.rehearsal_marks.iter().any(|m| m.text == "B"));
    assert!(tl.total_ms > 10_000.0);
    // The intro's short bar and the verse pick-up are one bar.
    assert_eq!(tl.entries[1].bar, 2);
    assert!(tl.bars.windows(2).all(|w| w[1].number == w[0].number + 1));
}

#[test]
fn editor_map_finds_staves_bars_and_events() {
    let score = harbor_lights();
    let (l, map) = layout_for_editor(&score, &Options::default());
    assert_eq!(l.mode, LayoutMode::Panorama);
    let staff_count: usize = score.instruments.iter().map(|i| i.staves.len()).sum();
    assert_eq!(map.staves.len(), staff_count);
    assert!(map.staves.windows(2).all(|w| w[0].top < w[1].top));
    assert!(map.bars.windows(2).all(|w| w[0].right <= w[1].left + 0.01));
    // Every event box sits on a bar of its entry, at that bar's x for its time.
    let sec = &score.sections[&score.arrangement[0].section_id];
    let (staff, ev) = sec
        .staves
        .iter()
        .find_map(|(staff, c)| Some((staff, c.voices[0].iter().find(|e| !e.is_rest())?)))
        .unwrap();
    let b = map
        .events
        .iter()
        .find(|b| b.entry == 0 && b.id == ev.id && &b.staff == staff)
        .unwrap();
    let bar = map
        .bars
        .iter()
        .find(|bar| bar.entry == 0 && bar.start <= ev.at && ev.at < bar.end)
        .unwrap();
    assert!(
        (bar.x(ev.at) - b.x).abs() < 1.0,
        "{} vs {}",
        bar.x(ev.at),
        b.x
    );
}

#[test]
fn editor_map_finds_marks() {
    let score = morning_song();
    let options = Options {
        layout: LayoutMode::Panorama,
        ..Default::default()
    };
    let (layout, map) = layout_for_editor(&score, &options);
    let sections: Vec<_> = score
        .arrangement
        .iter()
        .map(|e| &score.sections[&e.section_id])
        .collect();
    // Every text and Chord Symbol of a section is there, on the page.
    for m in &map.marks {
        assert!(m.left < m.right && m.top < m.bottom, "{m:?}");
        assert!(m.top >= 0.0 && m.bottom <= layout.display_list.height);
        let s = sections[m.entry];
        match &m.what {
            MarkRef::Text(id) => assert!(s.texts.iter().any(|t| t.id == *id)),
            MarkRef::Line(id) => assert!(s.lines.iter().any(|l| l.id == *id)),
            _ => {}
        }
    }
    let chords: usize = sections.iter().map(|s| s.chord_symbols.len()).sum();
    let found = |f: fn(&MarkRef) -> bool| map.marks.iter().filter(|m| f(&m.what)).count();
    assert_eq!(found(|m| matches!(m, MarkRef::Chord(_))), chords);
    assert!(found(|m| matches!(m, MarkRef::Clef(_))) > 0);
    assert!(found(|m| matches!(m, MarkRef::Time(_))) > 0);
}

#[test]
fn display_list_is_stable_json() {
    let list = layout_panorama(&harbor_lights(), &Options::default());
    let json = serde_json::to_string(&list).unwrap();
    let back: DisplayList = serde_json::from_str(&json).unwrap();
    assert_eq!(list, back);
}

/// Every display list item's y bound helper for tests.
fn texts(list: &DisplayList) -> Vec<&str> {
    list.items
        .iter()
        .filter_map(|i| match i {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// How many Chord Symbols and Chord Diagrams one instrument's view shows.
fn diagrams(score: &Score, instrument: &str, transpose: i32) -> usize {
    let options = Options {
        target: Some(instrument.into()),
        transpose,
        ..Options::default()
    };
    let (_, map) = layout_for_editor(score, &options);
    let marks = map.marks.iter();
    marks
        .filter(|m| matches!(m.what, MarkRef::Chord(_)))
        .count()
}

/// Diagrams are above the Chord Symbols of the instruments that show them,
/// and follow the viewer's transposition. A chord with no shape is alone.
#[test]
fn chord_diagrams_where_they_are_turned_on() {
    let mut score = load(include_str!("../../../fixtures/porch-jam.notare.json"));
    let i = score.instruments.iter().position(|i| i.show_chord_diagrams);
    let i = i.expect("the ukulele");
    let id = score.instruments[i].id.clone();
    let on = diagrams(&score, &id, 0);
    score.instruments[i].show_chord_diagrams = false;
    let off = diagrams(&score, &id, 0);
    assert_eq!(on, 2 * off, "one for each Chord Symbol");

    score.instruments[i].show_chord_diagrams = true;
    // Up a half step they are barre shapes, still one for each symbol.
    assert_eq!(diagrams(&score, &id, 1), on);
    for section in score.sections.values_mut() {
        for chord in &mut section.chord_symbols {
            chord.no_chord = true;
        }
    }
    assert_eq!(diagrams(&score, &id, 0), off, "N.C. has none");
}
