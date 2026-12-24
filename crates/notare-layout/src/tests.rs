//! Tests of a whole layout.

#[test]
fn info_says_how_the_song_starts() {
    let start = |json| {
        let score = notare_model::load_str(json).unwrap().score;
        super::score_info(&score, 0).start.unwrap()
    };
    // 4/4 at quarter = 92, with a quarter-note pick-up.
    let song = start(include_str!("../../../fixtures/morning-song.notare.json"));
    assert_eq!((song.beats, song.beat_type), (4, 4));
    assert!((song.beat_ms - 60_000.0 / 92.0).abs() < 1e-9);
    assert!((song.pickup_beats - 1.0).abs() < 1e-9);
    // 6/8 at dotted quarter = 60: each eighth is a beat of the bar.
    let song = start(include_str!("../../../fixtures/two-endings.notare.json"));
    assert_eq!((song.beats, song.beat_type), (6, 8));
    assert!((song.beat_ms - 1000.0 / 3.0).abs() < 1e-9);
    assert!((song.pickup_beats - 1.0).abs() < 1e-9);
    let song = start(include_str!("../../../fixtures/harbor-lights.notare.json"));
    assert!(song.pickup_beats.abs() < 1e-9);

    // No tempo, or an empty one: nothing to count.
    let json = include_str!("../../../fixtures/morning-song.notare.json");
    let mut score = notare_model::load_str(json).unwrap().score;
    let tempo = &mut score.sections.get_mut("sec-verse").unwrap().tempo;
    tempo.as_mut().unwrap().bpm = 0.0;
    assert_eq!(super::score_info(&score, 0).start, None);
    score.sections.get_mut("sec-verse").unwrap().tempo = None;
    assert_eq!(super::score_info(&score, 0).start, None);
}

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

/// Chord Symbols and Chord Diagrams go once above an instrument, however many
/// staves it has.
#[test]
fn chords_are_shown_once_on_an_instrument_of_two_staves() {
    let mut score = load(include_str!("../../../fixtures/harbor-lights.notare.json"));
    let i = score.instruments.iter().position(|i| i.show_chord_symbols);
    let inst = &mut score.instruments[i.expect("an instrument with chords")];
    let id = inst.id.clone();
    inst.show_chord_diagrams = true;
    let top = inst.staves[0].id.clone();
    let one_staff = diagrams(&score, &id, 0);
    assert!(one_staff > 0);

    let inst = score.instruments.iter_mut().find(|i| i.id == id).unwrap();
    let mut lower = inst.staves[0].clone();
    lower.id = "s-lower".into();
    inst.staves.push(lower);
    assert_eq!(diagrams(&score, &id, 0), one_staff);

    let options = Options {
        target: Some(id),
        ..Options::default()
    };
    let (_, map) = layout_for_editor(&score, &options);
    let mut chords = map
        .marks
        .iter()
        .filter(|m| matches!(m.what, MarkRef::Chord(_)));
    assert!(chords.all(|m| m.staff == top), "all over the top staff");
}

fn winter_roads_with_cues() -> Score {
    load(include_str!("../../../fixtures/winter-roads.notare.json"))
}

/// The score without its cue notes, which split long rests.
fn winter_roads() -> Score {
    let mut score = winter_roads_with_cues();
    for section in score.sections.values_mut() {
        for staff in section.staves.values_mut() {
            staff.cues.clear();
        }
    }
    score
}

/// The multi-bar rests of a part, as (first bar number, how many bars).
fn bar_rests_of(score: &Score, options: &Options) -> Vec<(u32, usize)> {
    let order = notare_engine::performance_order(score);
    let staves = prepare::target_staves(score, options);
    prepare::plan(score, &order, &staves, options)
        .iter()
        .filter_map(|b| b.rest.filter(|r| r.index == 0).map(|r| (b, r)))
        .map(|(b, r)| (b.perf.number, r.count))
        .collect()
}

fn part(id: &str) -> Options {
    Options {
        target: Some(id.into()),
        ..Options::default()
    }
}

#[test]
fn a_part_joins_its_empty_bars() {
    let mut score = winter_roads();
    let flute = part("i-fl");
    // Split at every section name, Rehearsal Mark and new key.
    let rests = [(1, 8), (9, 5), (17, 4), (21, 8), (29, 2)];
    assert_eq!(bar_rests_of(&score, &flute), rests);
    // The cello plays all the time.
    assert_eq!(bar_rests_of(&score, &part("i-vc")), []);

    // Not in the full score, nor in a view, nor when they are turned off.
    score.views.push(notare_model::View {
        id: "v".into(),
        name: "Flute".into(),
        instruments: vec!["i-fl".into()],
        extra: Default::default(),
    });
    let off = Options {
        multi_bar_rests: false,
        ..part("i-fl")
    };
    for options in [Options::default(), part("v"), off] {
        assert_eq!(bar_rests_of(&score, &options), []);
    }
}

#[test]
fn what_splits_a_long_rest() {
    let f = notare_model::Fraction::new;
    let rests = |change: &dyn Fn(&mut notare_model::Section)| {
        let mut score = winter_roads();
        change(score.sections.get_mut("sec-intro").unwrap());
        let mut rests = bar_rests_of(&score, &part("i-fl"));
        rests.retain(|r| r.0 < 9);
        rests
    };
    let text = |json: &str| serde_json::from_str::<notare_model::Text>(json).unwrap();
    // These start a new rest, or the bar with them stands alone.
    let split = rests(&|s| {
        s.barlines.push(notare_model::Barline {
            at: f(3, 1),
            barline_type: notare_model::BarlineType::Double,
            extra: Default::default(),
        })
    });
    assert_eq!(split, [(1, 3), (4, 5)]);
    let system = r#"{"id":"t","type":"plain","text":"Solo","system":true,"at":[2,1]}"#;
    let split = rests(&|s| s.texts.push(text(system)));
    assert_eq!(split, [(1, 2), (3, 6)]);
    let own = r#"{"id":"t","type":"technique","text":"mute","staff":"s-fl","at":[2,1]}"#;
    let split = rests(&|s| s.texts.push(text(own)));
    assert_eq!(split, [(1, 2), (4, 5)]);
    // A text on another staff is not in this part.
    let other = own.replace("s-fl", "s-vc");
    let split = rests(&|s| s.texts.push(text(&other)));
    assert_eq!(split, [(1, 8)]);
}

#[test]
fn playback_counts_through_a_long_rest() {
    let score = winter_roads();
    for layout_mode in [LayoutMode::Panorama, LayoutMode::Wrapped] {
        let options = Options {
            layout: layout_mode,
            viewport: Some(Viewport {
                width: 390.0,
                height: 844.0,
            }),
            ..part("i-fl")
        };
        let t = layout(&score, &options).timeline;
        let numbers: Vec<_> = t.bars.iter().map(|b| b.number).collect();
        assert_eq!(numbers, (1..=32).collect::<Vec<_>>());
        // The first rest: every bar takes the same time and the same way.
        let first: Vec<_> = t
            .points
            .iter()
            .filter(|p| (2..=8).contains(&p.bar))
            .collect();
        assert_eq!(first.len(), 7);
        for w in first.windows(3) {
            assert_eq!(w[0].line, w[2].line);
            assert!(w[1].x > w[0].x);
            assert!(((w[2].x - w[1].x) - (w[1].x - w[0].x)).abs() < 0.01);
            assert!(((w[2].ms - w[1].ms) - (w[1].ms - w[0].ms)).abs() < 0.01);
        }
    }
}

/// The names written where the flute changes instrument, as (bar number,
/// position in the section, text), and the staff's name on each line.
fn names_of(score: &Score, options: &Options) -> Vec<(u32, notare_model::Fraction, String)> {
    let order = notare_engine::performance_order(score);
    let staves = prepare::target_staves(score, options);
    let bars = prepare::plan(score, &order, &staves, options);
    let names = bars.iter().flat_map(|b| {
        let number = b.perf.number;
        b.names.iter().map(move |n| (number, n.at, n.text.clone()))
    });
    names.collect()
}

fn change(at: notare_model::Fraction, name: &str) -> notare_model::InstrumentChange {
    let to = notare_engine::templates::instrument(name).unwrap();
    notare_model::InstrumentChange::to_instrument(at, "i-fl", &to)
}

#[test]
fn a_change_of_instrument_is_announced_in_the_part() {
    let f = notare_model::Fraction::new;
    let mut score = winter_roads();
    let names = |score: &Score, options: &Options| -> Vec<_> {
        let names = names_of(score, options).into_iter();
        names
            .map(|(bar, at, text)| format!("{bar} {at:?} {text}"))
            .collect::<Vec<_>>()
    };
    let at = |bar: u32, n, d, text: &str| format!("{bar} {:?} {text}", f(n, d));
    // The flute's last note ends with bar 16, so the warning is over the
    // long rest after it.
    let part_names = [at(17, 0, 1, "To Piccolo"), at(31, 2, 1, "Piccolo")];
    assert_eq!(names(&score, &part("i-fl")), part_names);
    assert_eq!(names(&score, &Options::default()), part_names[1..]);
    assert!(names(&score, &part("i-cl")).is_empty());

    // The next section starts on the flute again, whatever comes before it.
    let last = score.arrangement.pop().unwrap();
    score.arrangement.insert(1, last);
    let part_names = [
        // Nothing is played before it: the warning is at the very start.
        at(1, 0, 1, "To Piccolo"),
        at(11, 2, 1, "Piccolo"),
        at(13, 0, 1, "Flute"),
    ];
    assert_eq!(names(&score, &part("i-fl")), part_names);

    // The flute is silent in the Bridge, so it need not be taken up there.
    let mut score = winter_roads();
    let verse = score.sections.get_mut("sec-verse").unwrap();
    verse.instrument_changes.push(change(f(5, 1), "Piccolo"));
    let part_names = [at(1, 0, 1, "To Piccolo"), at(14, 5, 1, "Piccolo")];
    assert_eq!(names(&score, &part("i-fl")), part_names);
    let verse = score.sections.get_mut("sec-verse").unwrap();
    verse.instrument_changes[0].name = "Bass Flute".into();
    assert_eq!(
        names(&score, &part("i-fl"))[1..],
        [
            at(14, 5, 1, "Bass Flute"),
            at(17, 0, 1, "To Piccolo"),
            at(31, 2, 1, "Piccolo"),
        ]
    );

    // With no rest before it there is nothing to announce.
    let mut score = winter_roads();
    let verse = score.sections.get_mut("sec-verse").unwrap();
    verse.instrument_changes.push(change(f(6, 1), "Alto Flute"));
    let here = names(&score, &part("i-fl"));
    assert_eq!(here[0], at(15, 6, 1, "Alto Flute"));
    assert_eq!(here[1], at(17, 0, 1, "To Piccolo"));
}

#[test]
fn the_new_instrument_reads_its_own_key_and_pitch() {
    let f = notare_model::Fraction::new;
    let mut score = winter_roads();
    let verse = score.sections.get_mut("sec-verse").unwrap();
    verse.key.fifths = 0;
    // In the middle of a bar: an alto flute reads C major as F.
    verse
        .instrument_changes
        .push(change(f(13, 2), "Alto Flute"));
    let order = notare_engine::performance_order(&score);
    let options = part("i-fl");
    let staves = prepare::target_staves(&score, &options);
    let bars = prepare::plan(&score, &order, &staves, &options);
    let verse: Vec<_> = bars.iter().filter(|b| b.entry_index == 1).collect();
    assert_eq!(verse[6].staff_keys, [0]);
    assert_eq!(staves[0].keys_inside(verse[6], &options), [(f(13, 2), -1)]);
    let written: Vec<_> = verse[6].cells[0]
        .iter()
        .map(|e| (e.at, e.notes[0].pitch.midi()))
        .collect();
    let sounding = &score.sections["sec-verse"].staves["s-fl"].voices[0];
    for (at, midi) in written {
        let note = sounding.iter().find(|e| e.at == at).unwrap();
        let sounds = note.notes[0].pitch().unwrap().midi();
        assert_eq!(midi - sounds, if at < f(13, 2) { 0 } else { 5 });
    }
    // The bar after it has the key at its start only if a line starts there.
    assert_eq!(verse[7].staff_keys, [-1]);
    assert_eq!(verse[7].new_keys, [false]);
    assert_eq!(verse[7].in_use[0].name, "Alto Flute");
}

#[test]
fn a_new_clef_stands_before_the_new_key() {
    let f = notare_model::Fraction::new;
    let mut score = winter_roads();
    let intro = score.sections.get_mut("sec-intro").unwrap();
    let cello = |at, name: &str| notare_model::InstrumentChange {
        instrument: "i-vc".into(),
        ..change(at, name)
    };
    intro.instrument_changes = vec![cello(f(1, 1), "Bass Clarinet"), cello(f(5, 2), "Cello")];
    let clefs = [
        (f(1, 1), notare_model::Clef::Treble),
        (f(5, 2), notare_model::Clef::Bass),
    ];
    intro.staves["s-vc"].clef_changes = clefs
        .map(|(at, clef)| notare_model::ClefChange {
            at,
            clef,
            extra: Default::default(),
        })
        .to_vec();
    let (_, map) = crate::layout_for_editor(&score, &part("i-vc"));
    for (at, _) in clefs {
        let find = |what: MarkRef| {
            let found = map.marks.iter().find(|m| m.entry == 0 && m.what == what);
            found.unwrap_or_else(|| panic!("{what:?}"))
        };
        let (clef, key) = (find(MarkRef::Clef(at)), find(MarkRef::Key(at)));
        assert!(clef.right <= key.left, "{at:?}");
        let bar = map
            .bars
            .iter()
            .rfind(|b| b.entry == 0 && b.start <= at)
            .unwrap();
        assert!(key.right <= bar.x(at), "{at:?}");
        assert!(clef.left >= bar.left, "{at:?}");
    }
}
