//! Notare layout: turns a score into a [`DisplayList`] that every renderer paints.
//!
//! **Phase 0 status:** this is the spike layout. It draws staves, clefs, key and
//! time signatures, barlines, noteheads, stems, flags, rests, accidentals, ledger
//! lines, section names, Chord Symbols and lyrics in one Panorama line, with
//! spacing proportional to time. Beaming, collision avoidance, ties and slurs,
//! tuplet brackets and Wrapped layout come in Phase 1.

pub mod display;
pub mod smufl;

use notare_engine::transpose::{transpose_fifths, transpose_pitch, written_interval};
use notare_model::{Clef, Event, Fraction, Instrument, Pitch, Score, Staff, Step, Transposition};
use serde::{Deserialize, Serialize};

pub use display::{Align, DISPLAY_LIST_VERSION, DisplayList, Item, TextStyle};

/// What to draw, matching the renderer inputs in the product spec.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    /// `None` for the full score, or a view id or an instrument id.
    pub target: Option<String>,
    /// `true` shows each instrument at the pitch its player reads; `false` shows Concert Pitch.
    pub instrument_pitch: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            target: None,
            instrument_pitch: true,
        }
    }
}

const STAFF_DISTANCE: f32 = 12.0;
const TOP_MARGIN: f32 = 6.0;
const SPACE_PER_WHOLE: f32 = 16.0;
const LINE: f32 = 0.13;

/// Lays the whole arrangement out as one Panorama line.
pub fn layout_panorama(score: &Score, options: &Options) -> DisplayList {
    let staves = target_staves(score, options);
    let mut out = Out::default();
    let order = notare_engine::performance_order(score);
    let bottom = TOP_MARGIN + STAFF_DISTANCE * staves.len().saturating_sub(1) as f32 + 4.0;

    let mut x = 1.0;
    let mut previous: Option<(i8, notare_model::TimeSignature)> = None;
    for performed in &order {
        let section = performed.section;
        let section_start = x;
        out.text(
            &section.name,
            x,
            TOP_MARGIN - 4.0,
            1.6,
            Align::Start,
            TextStyle::SectionName,
        );

        // Clef, key and time signature: always at the start, and when they change.
        let changes = previous != Some((section.key.fifths, section.time));
        let mut header = 0.5f32;
        if previous.is_some() && changes {
            for y in staff_tops(&staves) {
                out.line(x + 0.6, y, x + 0.6, y + 4.0, LINE * 2.0);
            }
            header += 1.0;
        }
        let first = previous.is_none();
        let mut widest = header;
        for (s, (inst, staff)) in staves.iter().enumerate() {
            let top = TOP_MARGIN + STAFF_DISTANCE * s as f32;
            let mut sx = x + header;
            if first {
                sx = draw_clef(&mut out, staff.clef, sx, top) + 1.0;
            }
            if first || changes {
                let fifths = displayed_fifths(section.key.fifths, inst, options);
                sx = draw_key(&mut out, fifths, staff.clef, sx, top);
                sx = draw_time(&mut out, section.time, sx + 0.5, top) + 1.0;
            }
            widest = widest.max(sx - x);
        }
        let music_x = x + widest + 1.0;
        previous = Some((section.key.fifths, section.time));

        // Events, spaced by time.
        let at_x = |at: Fraction| music_x + at.to_f64() as f32 * SPACE_PER_WHOLE;
        let mut end = Fraction::ZERO;
        for (s, (inst, staff)) in staves.iter().enumerate() {
            let top = TOP_MARGIN + STAFF_DISTANCE * s as f32;
            let fifths = displayed_fifths(section.key.fifths, inst, options);
            let Some(content) = section.staves.get(&staff.id) else {
                continue;
            };
            for voice in &content.voices {
                for event in voice {
                    draw_event(
                        &mut out,
                        event,
                        inst,
                        staff.clef,
                        fifths,
                        at_x(event.at),
                        top,
                        options,
                    );
                    end = end.max(event.at + event.dur);
                }
            }
            if inst.show_chord_symbols {
                for chord in &section.chord_symbols {
                    let mut label =
                        format!("{}{}", chord.root, smufl::chord_quality(&chord.quality));
                    label.push_str(&chord.extensions.concat());
                    if let Some(bass) = &chord.bass {
                        label.push('/');
                        label.push_str(bass);
                    }
                    out.text(
                        &label,
                        at_x(chord.at),
                        top - 2.5,
                        1.4,
                        Align::Start,
                        TextStyle::ChordSymbol,
                    );
                }
            }
            let lyrics = performed.entry.lyrics.as_ref().unwrap_or(&section.lyrics);
            for lyric in lyrics {
                if let Some(event) = find_event(content, &lyric.event) {
                    let text = match lyric.syllabic {
                        Some(notare_model::Syllabic::Begin | notare_model::Syllabic::Middle) => {
                            format!("{} -", lyric.text)
                        }
                        _ => lyric.text.clone(),
                    };
                    out.text(
                        &text,
                        at_x(event.at) + 0.6,
                        top + 7.5,
                        1.4,
                        Align::Center,
                        TextStyle::Lyric,
                    );
                }
            }
        }

        // Bars: computed from the time signature, never stored.
        let pickup = section.pickup.unwrap_or(Fraction::ZERO);
        let bar = section.time.bar_length();
        let length = if end > pickup {
            let bars = ((end - pickup).to_f64() / bar.to_f64()).ceil() as i64;
            pickup + bar * bars.max(1)
        } else {
            pickup.max(bar)
        };
        let mut barline = if pickup.is_zero() { bar } else { pickup };
        while barline < length {
            let bx = at_x(barline) - 1.0;
            for y in staff_tops(&staves) {
                out.line(bx, y, bx, y + 4.0, LINE * 1.2);
            }
            barline = barline + bar;
        }
        x = at_x(length) - 1.0;
        for y in staff_tops(&staves) {
            out.line(x, y, x, y + 4.0, LINE * 1.2);
        }
        for top in staff_tops(&staves) {
            for line in 0..5 {
                let y = top + line as f32;
                out.line(section_start, y, x, y, LINE);
            }
        }
    }

    // Final barline.
    for y in staff_tops(&staves) {
        out.line(x - 0.6, y, x - 0.6, y + 4.0, LINE);
        out.line(x - 0.25, y, x - 0.25, y + 4.0, 0.5);
    }

    DisplayList {
        version: DISPLAY_LIST_VERSION,
        width: x + 1.0,
        height: bottom + TOP_MARGIN + 4.0,
        items: out.items,
    }
}

/// [`layout_panorama`] over JSON: takes `score.json` text and [`Options`] JSON
/// (`"{}"` for the defaults) and returns the display list as JSON. This is the
/// API the WebAssembly and Dart bindings expose.
pub fn layout_panorama_json(score_json: &str, options_json: &str) -> Result<String, String> {
    let score = notare_model::load_str(score_json)
        .map_err(|e| e.to_string())?
        .score;
    let options: Options =
        serde_json::from_str(options_json).map_err(|e| format!("invalid options: {e}"))?;
    let list = layout_panorama(&score, &options);
    Ok(serde_json::to_string(&list).expect("a display list always serializes"))
}

fn target_staves<'a>(score: &'a Score, options: &Options) -> Vec<(&'a Instrument, &'a Staff)> {
    let wanted: Option<Vec<&str>> = options.target.as_deref().map(|target| {
        score
            .views
            .iter()
            .find(|v| v.id == target)
            .map(|v| v.instruments.iter().map(String::as_str).collect())
            .unwrap_or_else(|| vec![target])
    });
    score
        .instruments
        .iter()
        .filter(|i| wanted.as_ref().is_none_or(|w| w.contains(&i.id.as_str())))
        .flat_map(|i| i.staves.iter().map(move |s| (i, s)))
        .collect()
}

fn staff_tops(staves: &[(&Instrument, &Staff)]) -> impl Iterator<Item = f32> + use<> {
    (0..staves.len()).map(|s| TOP_MARGIN + STAFF_DISTANCE * s as f32)
}

fn find_event<'a>(content: &'a notare_model::StaffContent, id: &str) -> Option<&'a Event> {
    content.voices.iter().flatten().find(|e| e.id == id)
}

fn written(inst: &Instrument, options: &Options) -> Option<Transposition> {
    if options.instrument_pitch {
        inst.transposition.map(written_interval)
    } else {
        None
    }
}

fn displayed_fifths(fifths: i8, inst: &Instrument, options: &Options) -> i8 {
    match written(inst, options) {
        Some(interval) => {
            let f = transpose_fifths(fifths, interval);
            // Pick the enharmonic key with fewer accidentals.
            (if f > 6 {
                f - 12
            } else if f < -6 {
                f + 12
            } else {
                f
            }) as i8
        }
        None => fifths,
    }
}

/// Diatonic index of the bottom staff line for a clef.
fn bottom_line(clef: Clef) -> i32 {
    match clef {
        Clef::Treble | Clef::Percussion | Clef::Tab => 4 * 7 + 2, // E4
        Clef::Treble8vb => 3 * 7 + 2,                             // E3
        Clef::Bass => 2 * 7 + 4,                                  // G2
        Clef::Alto => 3 * 7 + 3,                                  // F3
        Clef::Tenor => 3 * 7 + 1,                                 // D3
    }
}

/// Staff position in half spaces above the bottom line.
fn position(pitch: Pitch, clef: Clef) -> i32 {
    pitch.diatonic_index() - bottom_line(clef)
}

fn y_of(position: i32, top: f32) -> f32 {
    top + 4.0 - position as f32 * 0.5
}

fn draw_clef(out: &mut Out, clef: Clef, x: f32, top: f32) -> f32 {
    let (glyph, line) = match clef {
        Clef::Treble => (smufl::G_CLEF, 1),
        Clef::Treble8vb => (smufl::G_CLEF_8VB, 1),
        Clef::Bass => (smufl::F_CLEF, 3),
        Clef::Alto => (smufl::C_CLEF, 2),
        Clef::Tenor => (smufl::C_CLEF, 3),
        Clef::Percussion | Clef::Tab => (smufl::PERCUSSION_CLEF, 2),
    };
    // `line` counts staff lines from the bottom, from 0.
    out.glyph(glyph, x, top + 4.0 - line as f32);
    x + 2.7
}

fn draw_key(out: &mut Out, fifths: i8, clef: Clef, mut x: f32, top: f32) -> f32 {
    // Treble clef positions (half spaces above the bottom line) for each sharp and flat.
    const SHARPS: [i32; 7] = [8, 5, 9, 6, 3, 7, 4];
    const FLATS: [i32; 7] = [4, 7, 3, 6, 2, 5, 1];
    let shift = match clef {
        Clef::Bass => -2,
        Clef::Alto => -1,
        Clef::Tenor => 1,
        _ => 0,
    };
    let (glyph, places) = if fifths >= 0 {
        (smufl::SHARP, &SHARPS)
    } else {
        (smufl::FLAT, &FLATS)
    };
    for &pos in places.iter().take(fifths.unsigned_abs() as usize) {
        let mut pos = pos + shift;
        if clef == Clef::Tenor && fifths > 0 && pos > 8 {
            pos -= 7;
        }
        out.glyph(glyph, x, y_of(pos, top));
        x += 1.0;
    }
    x
}

fn draw_time(out: &mut Out, time: notare_model::TimeSignature, x: f32, top: f32) -> f32 {
    let draw_number = |out: &mut Out, n: u32, y: f32| {
        let digits = n.to_string();
        let width = digits.len() as f32 * 1.8;
        for (i, d) in digits.bytes().enumerate() {
            out.glyph(
                smufl::TIME_SIG_0 + u32::from(d - b'0'),
                x + i as f32 * 1.8,
                y,
            );
        }
        width
    };
    let w1 = draw_number(out, time.beats, top + 1.0);
    let w2 = draw_number(out, time.beat_type, top + 3.0);
    x + w1.max(w2)
}

#[allow(clippy::too_many_arguments)]
fn draw_event(
    out: &mut Out,
    event: &Event,
    inst: &Instrument,
    clef: Clef,
    fifths: i8,
    x: f32,
    top: f32,
    options: &Options,
) {
    let dur = event.dur.to_f64();
    if event.is_rest() {
        let (glyph, y) = match dur {
            d if d >= 1.0 => (smufl::REST_WHOLE, top + 1.0),
            d if d >= 0.5 => (smufl::REST_HALF, top + 2.0),
            d if d >= 0.25 => (smufl::REST_QUARTER, top + 2.0),
            d if d >= 0.125 => (smufl::REST_8TH, top + 2.0),
            _ => (smufl::REST_16TH, top + 2.0),
        };
        out.glyph(glyph, x, y);
        return;
    }

    let interval = written(inst, options);
    let positions: Vec<(i32, Pitch)> = event
        .notes
        .iter()
        .map(|n| {
            let p = interval.map_or(n.pitch, |i| transpose_pitch(n.pitch, i));
            (position(p, clef), p)
        })
        .collect();

    // The written value: tuplet notes look like the next longer plain value.
    let dotted = is_dotted(event.dur);
    let dur = if dotted {
        dur * 2.0 / 3.0
    } else {
        written_value(dur)
    };
    let head = match dur {
        d if d >= 1.0 => smufl::NOTEHEAD_WHOLE,
        d if d >= 0.5 => smufl::NOTEHEAD_HALF,
        _ => smufl::NOTEHEAD_BLACK,
    };
    let head_width = if head == smufl::NOTEHEAD_WHOLE {
        1.7
    } else {
        1.18
    };
    for &(pos, pitch) in &positions {
        let y = y_of(pos, top);
        out.glyph(head, x, y);
        if pitch.alter != key_alter(fifths, pitch.step) {
            let glyph = match pitch.alter {
                -2 => smufl::DOUBLE_FLAT,
                -1 => smufl::FLAT,
                0 => smufl::NATURAL,
                1 => smufl::SHARP,
                _ => smufl::DOUBLE_SHARP,
            };
            out.glyph(glyph, x - 1.3, y);
        }
        // Ledger lines.
        let mut ledger = |p: i32| {
            let ly = y_of(p, top);
            out.line(x - 0.4, ly, x + head_width + 0.4, ly, 0.16);
        };
        // Lines sit on even positions: 0 is the bottom line, 8 the top line.
        for p in (pos..=-2).filter(|p| p % 2 == 0) {
            ledger(p);
        }
        for p in (10..=pos).step_by(2) {
            ledger(p);
        }
    }

    if dur < 1.0 {
        let lowest = positions.iter().map(|p| p.0).min().unwrap_or(4);
        let highest = positions.iter().map(|p| p.0).max().unwrap_or(4);
        let up = lowest + highest < 8;
        let (stem_x, from, to) = if up {
            (
                x + head_width - 0.06,
                y_of(lowest, top),
                y_of(highest, top) - 3.5,
            )
        } else {
            (x + 0.06, y_of(highest, top), y_of(lowest, top) + 3.5)
        };
        out.line(stem_x, from, stem_x, to, 0.12);
        let flag = match dur {
            d if d >= 0.25 => None,
            d if d >= 0.125 => Some(if up {
                smufl::FLAG_8TH_UP
            } else {
                smufl::FLAG_8TH_DOWN
            }),
            _ => Some(if up {
                smufl::FLAG_16TH_UP
            } else {
                smufl::FLAG_16TH_DOWN
            }),
        };
        if let Some(flag) = flag {
            out.glyph(flag, stem_x - 0.06, to);
        }
    }

    if dotted {
        let top_pos = positions.iter().map(|p| p.0).max().unwrap_or(4);
        let dot_pos = if top_pos % 2 == 0 {
            top_pos + 1
        } else {
            top_pos
        };
        out.glyph(
            smufl::AUGMENTATION_DOT,
            x + head_width + 0.4,
            y_of(dot_pos, top),
        );
    }
}

/// The shortest plain (power of two) note value at least as long as `dur`.
fn written_value(dur: f64) -> f64 {
    let mut value = 4.0;
    while value / 2.0 >= dur {
        value /= 2.0;
    }
    value
}

/// True for durations of 3/2^n, which take one rhythm dot.
fn is_dotted(dur: Fraction) -> bool {
    let d = dur.reduced();
    d.num() == 3 && (d.den() as u64).is_power_of_two() && d.den() >= 2
}

/// The alteration the key signature gives a letter name.
fn key_alter(fifths: i8, step: Step) -> i8 {
    const SHARP_ORDER: [Step; 7] = [
        Step::F,
        Step::C,
        Step::G,
        Step::D,
        Step::A,
        Step::E,
        Step::B,
    ];
    let n = fifths.unsigned_abs() as usize;
    if fifths > 0 && SHARP_ORDER[..n].contains(&step) {
        1
    } else if fifths < 0 && SHARP_ORDER.iter().rev().take(n).any(|s| *s == step) {
        -1
    } else {
        0
    }
}

#[derive(Default)]
struct Out {
    items: Vec<Item>,
}

impl Out {
    fn glyph(&mut self, codepoint: u32, x: f32, y: f32) {
        self.items.push(Item::Glyph { codepoint, x, y });
    }

    fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32) {
        self.items.push(Item::Line {
            x1,
            y1,
            x2,
            y2,
            thickness,
        });
    }

    fn text(&mut self, text: &str, x: f32, y: f32, size: f32, align: Align, style: TextStyle) {
        self.items.push(Item::Text {
            text: text.to_owned(),
            x,
            y,
            size,
            align,
            style,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn morning_song() -> Score {
        notare_model::load_str(include_str!("../../../fixtures/morning-song.notare.json"))
            .unwrap()
            .score
    }

    #[test]
    fn lays_out_every_fixture() {
        for text in [
            include_str!("../../../fixtures/morning-song.notare.json"),
            include_str!("../../../fixtures/c-major-scale.notare.json"),
            include_str!("../../../fixtures/two-endings.notare.json"),
        ] {
            let score = notare_model::load_str(text).unwrap().score;
            let list = layout_panorama(&score, &Options::default());
            assert!(list.width > 10.0);
            assert!(list.items.iter().any(|i| matches!(i, Item::Glyph { .. })));
        }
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
        // The trumpet does not show chord symbols, the voice does.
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
        let has = |word: &str| {
            list.items
                .iter()
                .any(|i| matches!(i, Item::Text { text, .. } if text.starts_with(word)))
        };
        assert!(has("Morn"));
        assert!(has("Eve"));
    }

    #[test]
    fn tuplet_notes_use_the_next_longer_value() {
        assert_eq!(written_value(1.0 / 6.0), 0.25);
        assert_eq!(written_value(0.25), 0.25);
        assert_eq!(written_value(1.0 / 12.0), 0.125);
        assert!(is_dotted(Fraction::new(3, 8)));
        assert!(!is_dotted(Fraction::new(3, 4) - Fraction::new(1, 2)));
    }

    #[test]
    fn key_signature_alterations() {
        assert_eq!(key_alter(-1, Step::B), -1);
        assert_eq!(key_alter(-1, Step::E), 0);
        assert_eq!(key_alter(2, Step::C), 1);
        assert_eq!(key_alter(2, Step::G), 0);
    }

    #[test]
    fn display_list_is_stable_json() {
        let list = layout_panorama(&morning_song(), &Options::default());
        let json = serde_json::to_string(&list).unwrap();
        let back: DisplayList = serde_json::from_str(&json).unwrap();
        assert_eq!(list, back);
    }
}
