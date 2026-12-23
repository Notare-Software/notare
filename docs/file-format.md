# File format

The file stores music, not layout. This page describes schema version 1, which
`schema/v1/score.schema.json` defines exactly. Version 1 is **frozen at
Notare's first public release**; until then it grows in place, because no scores
exist outside this repository. The [spec](spec.md#data-model-and-file-format)
explains the reasons behind it.

## Files

| Form | Contents |
| --- | --- |
| `.notare` | A ZIP archive with `score.json`, `meta.json`, an optional `thumbnail.png` and an optional `assets/` folder |
| `.notare.json` | The same `score.json`, uncompressed, for Git diffs, tests and debugging |

`meta.json` (`schema/v1/meta.schema.json`) holds the title, composer, arranger,
CCLI number, instrument names, bar count and length at the written tempo, so a
file browser can list scores without reading the music. It is rewritten from
the score on every save, and the score wins if the two disagree.

`notare_model::load_bytes` opens either form. `notare_model::write_package`
writes an archive; its entry times are fixed, so the same score always gives
the same bytes. Readers refuse a `score.json` over 64 MiB and archives over
256 MiB unpacked, and skip asset names that try to leave `assets/`.

## Rules every reader keeps

- **Unknown fields are kept** on load and written back on save, at every level.
  Third-party data goes under `extensions`, keyed by reverse domain.
- **Unknown names are kept** in the same way: a clef, barline, articulation,
  notehead, line or other name that a reader does not know is drawn the plain
  way or not at all, and saved as it was. So new names never stop an older app
  from opening a file. The schema says for each list what an unknown name is
  drawn as.
- **Versions.** Once version 1 is frozen, `schemaVersion` goes up on every
  change. Older files are
  migrated in memory when opened. A newer file opens read-only when its
  `minReaderVersion` allows it, and otherwise asks for a newer Notare.
- **Time** is exact: fractions of a whole note, `[numerator, denominator]`.
  `at` counts from the start of the section; a pick-up starts at 0.
- **Pitch** is the sounding pitch with its spelling. Instrument Pitch and the
  viewer's transpose are computed by interval, so spelling survives.
- **Bars are computed**, never stored: a pick-up, then full bars of the time
  signature in force, restarting at each time change and at each irregular
  bar. A section ends with its
  last event, so its last bar may be short. A pick-up joins the short bar
  before it when the two add up to a full bar.

## What a section holds

| Field | Meaning |
| --- | --- |
| `name` | Absent for a section without a name |
| `key`, `time`, `tempo`, `pickup` | The section's opening key, time signature, tempo and pick-up length. A section without a tempo carries on at the tempo before it. A key can say `mode` (`major`, `minor`) or be `open`: no key signature in any transposition. A time signature can group its beats (`groups` `[2, 3]` for 2+3/8) and be written as a `symbol` (`common`, `cut`). A tempo with a swing `feel` can say how it swings (`swing`: a `unit` and a `ratio`) |
| `keyChanges`, `timeChanges`, `tempoChanges` | Changes inside the section, by position. A time change starts a new bar |
| `irregularBars` | Bars of another length than the time signature gives, without showing one. Each starts a new bar |
| `instrumentChanges` | A player taking up another instrument, with its name, transposition and sound, until the section ends or the next change. Pitches stay as they sound; a new clef is a `clefChanges` entry |
| `barlines` | Double, final, dashed, dotted, short, tick or hidden barlines at bar ends. The end of the song gets a final barline on its own |
| `staves.<id>.voices` | Up to 4 voices of events in time order |
| `staves.<id>.clefChanges` | Clef changes, anywhere in a bar |
| `staves.<id>.tuplets` | Tuplets over events of one voice: `ratio` `[3, 2]` is a triplet. Event durations are real; the written value is the duration times actual / normal |
| `staves.<id>.cues` | Cue notes: a stretch of another staff's music, shown small on this instrument's own part and not played |
| `chordSymbols` | The chord track: root, quality, extensions and slash bass, or `noChord` (N.C.). Shown once above each instrument with `showChordSymbols`, over its top staff. A `diagram` picks a Chord Diagram other than the first one for the chord |
| `lines` | Slurs, hairpins (with `niente`), ottavas, pedal, trill and glissando lines, and `rit` and `accel`. A `rit` slows evenly to 75 % of the tempo where it starts by the end of its last event (`accel` speeds up to 125 %); that tempo holds until the next tempo mark. `targetTempo` gives another tempo to arrive at. A line joins two events; `fromNote` and `toNote` pick one note of them, `fromAfter` and `toAfter` a time after their start, and `intoNext` and `fromPrevious` carry it on across sections |
| `texts` | Expression text (below the staff; dynamic letters use the music font), Technique text (above) and plain text. Attached to an event, or to a staff and a position. `system: true` shows it once above the top staff |
| `rehearsalMarks` | Boxed marks above the top staff; jump targets |
| `lyrics` | Syllables on event ids, with `syllabic` for hyphens and `extend` for extender lines |

An event is a note, a chord, or a rest (no `notes`). It can carry `stem` and
`beam` overrides (`start`, `middle`, `none`, as on Sibelius Keypad layout 3),
`articulations`, `slash` for rhythm slashes, `grace` for a grace note that takes
no time, `tremolo` (`single`, `withNext` or `buzz`), `arpeggio` (which can run
on `toStaff`), and `cue` for a small note that is not played. `stem` can also be
`none`.

What belongs to one note of a chord is on the note: `accidental` (`show`, `hide`
or `courtesy`), `tie`, `tieSide`, `letRing`, `fingering`, `head` (the shape of
the notehead), `ghost` (a notehead in brackets) and `string`. Everything else is
on the event. A note is a `pitch`, or on a percussion staff a `drum` from its
drum map. A note has an `id` only when a line points at it.

The two events of a `withNext` tremolo have the same duration, half of the whole,
and each is written with the whole value.

`offset` on text, Chord Symbols, Rehearsal Marks, lines and lyrics is a small
nudge in staff spaces. It is a hint the viewer may ignore.

Score level: `info` (Score Info, including `ccli`), `instruments` (with
`transposition` for transposing instruments, `shortName`, and `playback`:
program, `volume`, `pan` and `mute`), `chordDiagrams`, `sections` by id
(sections not in the arrangement sit on the Shelf), `arrangement` (two entries
with the same `sectionId` are linked repeats; an entry may override lyrics
only), `views`, and `brackets` for groups of instruments (an instrument with
several staves always gets a brace).

A staff has a `staffType` and a `clef`, and can have its own number of `lines`, a
`tuning` (open strings from string 1, the highest, and a `capo`), `drums` (the
drum map: name, position, notehead, stem and MIDI note of each) and `follows`:
another staff of the instrument whose music it shows. A tab staff follows the
notation staff above it this way, so the notes are stored once. A fret is not
stored: it is the note's pitch less the open `string` and the capo. A note
without a `string` goes where the chord has the lowest frets.

## Fixtures

`fixtures/harbor-lights.notare.json` uses every Phase 1 feature: a transposing
alto saxophone, rhythm slashes, beams with overrides, a triplet, ties, slurs,
an ottava, hairpins, dynamics including sub. p, technique and system text,
articulations, a grace note, a courtesy accidental, a key change, two time
changes, clef changes, Rehearsal Marks, a double and a dashed barline, a
bracket, an intro whose short last bar joins the verse pick-up, and a second
verse as a linked repeat with its own lyrics.

`fixtures/studio-session.notare.json` uses everything the format has gained since
then: a flute that changes to piccolo and has cue notes, a guitar with a tuning,
a tab staff, Chord Diagrams and fingerings, a drum map, an irregular bar, grouped
beats, an open key, a section without a name, and every new marking.

`fixtures/porch-jam.notare.json` is for tab and percussion: an electric guitar
with only a tab staff, a ukulele whose tab staff follows its notation without a
stored string, a drum kit in two voices and a tambourine on one line.

`fixtures/winter-roads.notare.json` is for parts: a flute with long rests and cue notes, who
takes a piccolo for the last notes, beside a clarinet and a cello. The flute's
part is also laid out and drawn alone, as `parts` in
`fixtures/goldens/devices.json` says.

## Changing the format

Until the first public release, version 1 changes in place:

1. Add the field to `schema/v1/score.schema.json` and to `score.rs` in
   `crates/notare-model`. Make it optional, so that every score saved before
   still opens. A new kind of a thing that has a list of names goes into
   `names.rs`.
2. If it can contradict another field or point at something, check that in
   `validate/details.rs`, and let `edit/tidy.rs` in the engine keep it right
   through edits.
3. Use it in a fixture. CI loads and round-trips every one.

At the first public release, record the schema with
`node scripts/check-frozen-schemas.mjs --freeze v1`; from then on CI refuses a
change to it (`pnpm check:schemas`). Also copy the fixtures to `fixtures/v1/`,
with a test that they still open. After that, a change to the format goes into a
copy of the schema folder with the next version number, with a `Migration` in
`crates/notare-model/src/migrate.rs` and a higher `CURRENT_SCHEMA_VERSION`.
Opening an older file then upgrades it in memory, and saving writes the current
version. Additions that older readers can safely ignore still need a new version,
but can set `minReaderVersion` lower so older viewers open the file read-only.
