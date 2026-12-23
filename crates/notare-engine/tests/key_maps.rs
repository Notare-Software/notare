//! What every key of every key map does, saved in `tests/key-maps/`. A change
//! to one key map shows up as a change to its file and no other.
//!
//! When a key changes on purpose, write the files again with
//! `UPDATE_SNAPSHOTS=1 cargo test -p notare-engine --test key_maps` and
//! commit the result.

use std::fmt::Write;

use notare_engine::edit::{Document, Loc, find_event};
use notare_engine::input::{
    Caret, Effect, KeyCode, KeyPress, Mods, NoteInput, PadKey, Popover, Profile,
};
use notare_engine::templates::{Template, new_score};
use notare_model::Fraction;

use KeyCode::*;

/// Every key a key map can see.
fn keys() -> Vec<KeyPress> {
    let pad = [
        PadKey::Dot,
        PadKey::Enter,
        PadKey::Plus,
        PadKey::Minus,
        PadKey::Slash,
        PadKey::Star,
        PadKey::Equal,
    ];
    ('a'..='z')
        .map(Letter)
        .chain((0..=9).map(Digit))
        .chain((0..=9).map(|d| Pad(PadKey::Digit(d))))
        .chain(pad.map(Pad))
        .chain((1..=12).map(F))
        .chain("=+-_/?\\.,;:'`~[]{}\"#@|".chars().map(Symbol))
        .chain([
            Up, Down, Left, Right, PageUp, PageDown, Home, End, Enter, Escape, Delete, Backspace,
            Tab, Space,
        ])
        .flat_map(|code| {
            (0..8).map(move |bits| {
                let mods = Mods {
                    shift: bits & 1 != 0,
                    command: bits & 2 != 0,
                    alt: bits & 4 != 0,
                };
                KeyPress::with(code, mods)
            })
        })
        .collect()
}

fn name(key: KeyPress) -> String {
    let m = key.mods;
    let mut out = String::new();
    for (held, text) in [(m.command, "Ctrl+"), (m.shift, "Shift+"), (m.alt, "Alt+")] {
        if held {
            out += text;
        }
    }
    match key.code {
        Letter(c) => out.push(c.to_ascii_uppercase()),
        Symbol(c) => out.push(c),
        Digit(d) => out += &d.to_string(),
        Pad(PadKey::Digit(d)) => write!(out, "Keypad {d}").unwrap(),
        Pad(p) => write!(out, "Keypad {p:?}").unwrap(),
        F(n) => write!(out, "F{n}").unwrap(),
        code => write!(out, "{code:?}").unwrap(),
    }
    out
}

/// Three eighths typed, the last with a second note, with the caret on or off.
fn typed(profile: Profile, active: bool) -> (Document, NoteInput) {
    let mut doc = Document::new(new_score(Template::LeadSheet, "T"));
    let mut input = NoteInput::default();
    input.prefs.profile = profile;
    input.prefs.mac_keypad = false;
    let section = doc.score().arrangement[0].section_id.clone();
    input.start(Caret {
        loc: Loc {
            section,
            staff: "s-voice".into(),
            voice: 0,
        },
        at: Fraction::ZERO,
        pitch: None,
    });
    input.choose_duration(&mut doc, Fraction::new(1, 8));
    for c in ['c', 'd', 'e'] {
        input.key(&mut doc, KeyPress::plain(Letter(c)));
    }
    // Dorico adds notes with intervals or its chord mode, not with a key.
    if profile == Profile::Dorico {
        input
            .enter(&mut doc, Popover::NoteTools, "3", false)
            .expect("adds a third");
    } else {
        let shift = Mods {
            shift: true,
            ..Default::default()
        };
        input.key(&mut doc, KeyPress::with(Letter('g'), shift));
    }
    if !active {
        input.stop();
    }
    (doc, input)
}

/// The parts of the input state a key can change, by name.
fn state(doc: &Document, input: &NoteInput) -> Vec<(&'static str, String)> {
    let selected = input.cursor.selected.as_ref().and_then(|(section, event)| {
        let s = &doc.score().sections[section];
        let Some((staff, voice, i)) = find_event(s, event) else {
            // A rest that only fills a gap.
            let (_, _, at, dur) = notare_engine::input::extent(doc.score(), section, event)?;
            return Some(format!(
                "gap rest {}/{} at {}/{}",
                dur.num(),
                dur.den(),
                at.num(),
                at.den()
            ));
        };
        let e = &s.staves[&staff].voices[voice][i];
        let notes: Vec<String> = e
            .notes
            .iter()
            .map(|n| {
                let alter = match n.pitch().unwrap().alter {
                    -2 => "bb",
                    -1 => "b",
                    0 => "",
                    1 => "#",
                    _ => "x",
                };
                format!(
                    "{:?}{alter}{}",
                    n.pitch().unwrap().step,
                    n.pitch().unwrap().octave
                )
            })
            .collect();
        let notes = if notes.is_empty() {
            "rest".to_owned()
        } else {
            notes.join(" ")
        };
        Some(format!(
            "{notes} {}/{} at {}/{}",
            e.dur.num(),
            e.dur.den(),
            e.at.num(),
            e.at.den()
        ))
    });
    let caret = input.cursor.caret.as_ref().map(|c| {
        let height = c.pitch.map_or(String::new(), |p| {
            format!(" height {:?}{}", p.step, p.octave)
        });
        format!(
            "{} voice {} at {}/{}{height}",
            c.loc.staff,
            c.loc.voice + 1,
            c.at.num(),
            c.at.den()
        )
    });
    let range = input.cursor.range.as_ref().map(|r| {
        let (from, to) = (r.from, r.to);
        format!(
            "{} from {}/{} to {}/{}",
            r.staves.join(" "),
            from.num(),
            from.den(),
            to.num(),
            to.den()
        )
    });
    let or_none = |x: Option<String>| x.unwrap_or_else(|| "none".into());
    vec![
        ("input", if input.active { "on" } else { "off" }.into()),
        ("caret", or_none(caret)),
        ("selected", or_none(selected)),
        ("range", or_none(range)),
        (
            "duration",
            format!(
                "{}/{} dots {}",
                input.next.duration.num(),
                input.next.duration.den(),
                input.next.dots
            ),
        ),
        (
            "accidental",
            or_none(input.next.accidental.map(|a| a.to_string())),
        ),
        ("grace", or_none(input.next.grace.map(|g| format!("{g:?}")))),
        ("layout", format!("{:?}", input.layout)),
        (
            "chord note",
            or_none(input.cursor.chord_note.as_ref().map(|(_, i)| i.to_string())),
        ),
        ("force duration", doc.force_duration.to_string()),
        ("lock duration", input.reinput.to_string()),
        ("rests", input.dorico.rest_mode.to_string()),
        ("chords", input.dorico.chord_mode.to_string()),
        ("pitch first", input.dorico.pitch_first.to_string()),
        (
            "insert",
            format!("{:?} {:?}", input.mode, input.dorico.insert_scope),
        ),
        (
            "insert stop",
            or_none(
                input
                    .dorico
                    .insert_stop
                    .as_ref()
                    .map(|s| format!("{}/{}", s.1.num(), s.1.den())),
            ),
        ),
        (
            "grid",
            format!("{}/{}", input.dorico.grid.num(), input.dorico.grid.den()),
        ),
        ("grace kind", format!("{:?}", input.dorico.grace_kind)),
        (
            "articulations",
            format!("{:?}", input.next.sticky_articulations),
        ),
        ("open lines", input.open_lines.len().to_string()),
    ]
}

/// What a key does, in words. `None` when the key map leaves it alone.
fn outcome(profile: Profile, active: bool, key: KeyPress) -> Option<String> {
    let (mut doc, mut input) = typed(profile, active);
    let before = state(&doc, &input);
    let effect = input.key(&mut doc, key);
    let mut out = match effect {
        Effect::Unhandled => return None,
        Effect::State => "state".into(),
        Effect::Edited(_) => format!("edit: {}", doc.undo_label().unwrap_or("amended")),
        Effect::Popover(kind) => format!("popover: {kind:?}"),
        Effect::Status(text) => format!("says: {text}"),
        Effect::Gallery(gallery) => format!("list: {gallery:?}"),
    };
    for ((what, old), (_, new)) in before.iter().zip(state(&doc, &input)) {
        if *old != new {
            write!(out, "; {what} {new}").unwrap();
        }
    }
    Some(out)
}

#[test]
fn every_key_does_what_its_file_says() {
    let update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
    let mut wrong = Vec::new();
    for profile in Profile::ALL {
        let mut text = String::from(
            "# Three eighth notes are typed (C, D, then E with a G above).\n\
             # \"on\": note input is on, the caret after them. \"off\": the last is selected.\n",
        );
        for key in keys() {
            for active in [true, false] {
                if let Some(what) = outcome(profile, active, key) {
                    let when = if active { "on" } else { "off" };
                    writeln!(text, "{} ({when}): {what}", name(key)).unwrap();
                }
            }
        }
        let path = format!(
            "{}/tests/key-maps/{}.txt",
            env!("CARGO_MANIFEST_DIR"),
            profile.id()
        );
        if update {
            std::fs::write(&path, &text).unwrap();
        }
        let saved = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        if saved == text {
            continue;
        }
        let (old, new): (Vec<_>, Vec<_>) = (saved.lines().collect(), text.lines().collect());
        wrong.push(format!("{}:", profile.id()));
        wrong.extend(
            old.iter()
                .filter(|l| !new.contains(l))
                .map(|l| format!("- {l}")),
        );
        wrong.extend(
            new.iter()
                .filter(|l| !old.contains(l))
                .map(|l| format!("+ {l}")),
        );
    }
    assert!(
        wrong.is_empty(),
        "keys changed; if that is intended, run \
         `UPDATE_SNAPSHOTS=1 cargo test -p notare-engine --test key_maps`\n{}",
        wrong.join("\n")
    );
}

#[test]
fn profile_ids_round_trip() {
    for profile in Profile::ALL {
        assert_eq!(Profile::from_id(profile.id()), Some(profile));
    }
    assert_eq!(Profile::from_id("unknown"), None);
}
