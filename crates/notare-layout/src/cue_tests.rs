//! Tests of cue notes, on the winter-roads fixture: the flute hears the
//! clarinet and the cello before each of its entries.

use notare_model::{Clef, Fraction, Notehead, Score};

use super::*;
use crate::editor_map::MarkRef;
use crate::prepare::BarPlan;

fn f(n: i64, d: i64) -> Fraction {
    Fraction::new(n, d)
}

fn winter_roads() -> Score {
    let text = include_str!("../../../fixtures/winter-roads.notare.json");
    notare_model::load_str(text).unwrap().score
}

fn part(id: &str) -> Options {
    Options {
        target: Some(id.into()),
        ..Options::default()
    }
}

/// Calls `test` with the bars of a part or of the full score.
fn plan<T>(score: &Score, options: &Options, test: impl FnOnce(&[BarPlan<'_>]) -> T) -> T {
    let order = notare_engine::performance_order(score);
    let staves = prepare::target_staves(score, options);
    let bars = prepare::plan(score, &order, &staves, options);
    test(&bars)
}

/// The bars with cue notes, by number.
fn cue_bars(score: &Score, options: &Options) -> Vec<u32> {
    plan(score, options, |bars| {
        let has = |b: &&BarPlan<'_>| b.cues.iter().any(|c| !c.events.is_empty());
        let bars = bars.iter().filter(has);
        bars.map(|b| b.perf.number).collect()
    })
}

/// The cue of the flute's verse.
fn cello_cue(score: &mut Score) -> &mut notare_model::Cue {
    let verse = score.sections.get_mut("sec-verse").unwrap();
    &mut verse.staves["s-fl"].cues[0]
}

#[test]
fn cue_notes_are_only_in_the_part_of_who_reads_them() {
    let score = winter_roads();
    let flute = [7, 8, 12, 13, 25, 26, 27, 28];
    assert_eq!(cue_bars(&score, &part("i-fl")), flute);
    assert_eq!(cue_bars(&score, &part("i-cl")), [3, 4]);
    assert!(cue_bars(&score, &part("i-vc")).is_empty());
    assert!(cue_bars(&score, &Options::default()).is_empty());
}

#[test]
fn a_long_rest_ends_where_a_cue_starts() {
    let rests = plan(&winter_roads(), &part("i-fl"), |bars| {
        let firsts = bars.iter().filter_map(|b| {
            let rest = b.rest.filter(|r| r.index == 0)?;
            Some((b.perf.number, rest.count as u32))
        });
        firsts.collect::<Vec<_>>()
    });
    assert_eq!(rests, [(1, 6), (9, 3), (17, 4), (21, 4), (29, 2)]);
}

#[test]
fn cue_notes_are_transposed_for_their_reader() {
    // The clarinet reads the cello's notes in its own key, a tone up.
    let score = winter_roads();
    let source = &score.sections["sec-intro"].staves["s-vc"].voices[0];
    plan(&score, &part("i-cl"), |bars| {
        for bar in &bars[2..4] {
            for ev in &bar.cues[0].events {
                let own = source.iter().find(|e| e.at == ev.at).unwrap();
                let sounds = own.notes[0].pitch().unwrap().midi();
                assert_eq!(ev.notes[0].pitch.midi(), sounds + 2);
            }
        }
        let names: Vec<_> = bars.iter().flat_map(|b| &b.cues[0].names).collect();
        assert_eq!(names, [&(f(2, 1), "Vc.".to_owned())]);
    });
}

#[test]
fn low_notes_get_a_clef_of_their_own_and_the_readers_returns() {
    let mut score = winter_roads();
    let clefs = |score: &Score| {
        plan(score, &part("i-fl"), |bars| {
            let clefs = bars.iter().flat_map(|b| {
                let number = b.perf.number;
                b.cues[0].clefs.iter().map(move |c| (number, c.at, c.clef))
            });
            clefs.collect::<Vec<_>>()
        })
    };
    let there_and_back = [(12, f(3, 1), Clef::Bass), (13, f(5, 1), Clef::Treble)];
    assert_eq!(clefs(&score), there_and_back);
    // The cello up high needs none.
    let verse = score.sections.get_mut("sec-verse").unwrap();
    for event in &mut verse.staves["s-vc"].voices[0] {
        for note in &mut event.notes {
            let mut pitch = note.pitch().unwrap();
            pitch.octave += 2;
            *note = notare_model::Note::new(pitch);
        }
    }
    assert_eq!(clefs(&score), []);
}

#[test]
fn cue_notes_show_only_while_the_player_rests() {
    let mut score = winter_roads();
    // The flute comes in half a bar into bar 14, its sixth of the verse.
    cello_cue(&mut score).dur = f(5, 1);
    assert_eq!(
        cue_bars(&score, &part("i-fl"))[2..5],
        [12, 13, 14],
        "no notes over the flute's own"
    );
    plan(&score, &part("i-fl"), |bars| {
        let events = &bars[13].cues[0].events;
        assert_eq!(events.len(), 1);
        // The cello's whole note is cut off there.
        assert_eq!((events[0].at, events[0].dur), (f(5, 1), f(1, 2)));
        assert_eq!(events[0].written, f(1, 2));
        // The rest of the player stands clear of it.
        let rest = bars[13].cells[0].iter().find(|e| e.is_rest()).unwrap();
        assert_eq!(
            rest.under_cue,
            events[0].cue.map(|c| c.stems_up),
            "the rest makes way"
        );
    });
}

#[test]
fn drums_on_a_staff_with_pitches_are_crosses() {
    let text = include_str!("../../../fixtures/studio-session.notare.json");
    let mut score = notare_model::load_str(text).unwrap().score;
    let groove = score.sections.get_mut("sec-groove").unwrap();
    groove.lines.clear();
    groove.texts.clear();
    let flute = groove.staves.get_mut("s-fl").unwrap();
    flute.voices.iter_mut().for_each(Vec::clear);
    flute.cues =
        vec![serde_json::from_str(r#"{"id":"c","at":[0,1],"dur":[1,1],"from":"s-dr"}"#).unwrap()];
    let player = score.staff("s-fl").unwrap().0.id.clone();
    plan(&score, &part(&player), |bars| {
        let events = &bars[0].cues[0].events;
        let notes: Vec<_> = events.iter().flat_map(|e| &e.notes).collect();
        assert!(!notes.is_empty());
        assert!(notes.iter().all(|n| n.head == Notehead::Cross));
    });
}

#[test]
fn dynamics_stay_with_the_source() {
    let mut score = winter_roads();
    let options = part("i-fl");
    let before = layout(&score, &options);
    let verse = score.sections.get_mut("sec-verse").unwrap();
    let dynamic = r#"{"id":"d","type":"dynamic","text":"ff","staff":"s-vc","at":[3,1]}"#;
    verse.texts.push(serde_json::from_str(dynamic).unwrap());
    assert!(layout(&score, &options) == before);
}

#[test]
fn the_canvas_has_a_label_that_can_be_selected() {
    let score = winter_roads();
    let options = Options {
        cue_labels: true,
        multi_bar_rests: false,
        ..Options::default()
    };
    let (_, map) = layout_for_editor(&score, &options);
    let cues: Vec<_> = map
        .marks
        .iter()
        .filter(|m| matches!(m.what, MarkRef::Cue(_)))
        .collect();
    let places: Vec<_> = cues.iter().map(|m| (m.entry, m.staff.as_str())).collect();
    assert_eq!(places, [(0, "s-fl"), (1, "s-fl"), (2, "s-fl"), (0, "s-cl")]);
    // It is as long as the bars it stands for.
    let bar = |start| map.bars.iter().find(|b| b.entry == 1 && b.start == start);
    let (first, last) = (bar(f(3, 1)).unwrap(), bar(f(4, 1)).unwrap());
    assert!((cues[1].left - first.left).abs() < 4.0);
    assert!((cues[1].right - last.right).abs() < 1.5);

    // Without the labels a full score says nothing of cues.
    let (_, map) = layout_for_editor(&score, &Options::default());
    assert!(!map.marks.iter().any(|m| matches!(m.what, MarkRef::Cue(_))));
}
