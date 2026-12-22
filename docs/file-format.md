# File format

The file stores music, not layout. This page describes schema version 1, which
`schema/v1/score.schema.json` defines exactly. Version 1 is **frozen** (end of
Phase 1): its files never change again, and `schema/frozen.json` holds their
hashes, which CI checks (`pnpm check:schemas`). The [spec](spec.md#data-model-and-file-format)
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
- **Versions.** `schemaVersion` goes up on every change. Older files are
  migrated in memory when opened. A newer file opens read-only when its
  `minReaderVersion` allows it, and otherwise asks for a newer Notare.
- **Time** is exact: fractions of a whole note, `[numerator, denominator]`.
  `at` counts from the start of the section; a pick-up starts at 0.
- **Pitch** is the sounding pitch with its spelling. Instrument Pitch and the
  viewer's transpose are computed by interval, so spelling survives.
- **Bars are computed**, never stored: a pick-up, then full bars of the time
  signature in force, restarting at each time change. A section ends with its
  last event, so its last bar may be short. A pick-up joins the short bar
  before it when the two add up to a full bar.

## What a section holds

| Field | Meaning |
| --- | --- |
| `key`, `time`, `tempo`, `pickup` | The section's opening key, time signature, tempo and pick-up length. A section without a tempo carries on at the tempo before it |
| `keyChanges`, `timeChanges`, `tempoChanges` | Changes inside the section, by position. A time change starts a new bar |
| `barlines` | Double, final or dashed barlines at bar ends. The end of the song gets a final barline on its own |
| `staves.<id>.voices` | Up to 4 voices of events in time order |
| `staves.<id>.clefChanges` | Clef changes, anywhere in a bar |
| `staves.<id>.tuplets` | Tuplets over events of one voice: `ratio` `[3, 2]` is a triplet. Event durations are real; the written value is the duration times actual / normal |
| `chordSymbols` | The chord track: root, quality, extensions and slash bass. Shown on instruments with `showChordSymbols` |
| `lines` | Slurs, hairpins (with `niente`), ottavas, pedal, trill and glissando lines, and `rit` and `accel`. A `rit` slows evenly to 75 % of the tempo where it starts by the end of its last event (`accel` speeds up to 125 %); that tempo holds until the next tempo mark |
| `texts` | Expression text (below the staff; dynamic letters use the music font), Technique text (above) and plain text. Attached to an event, or to a staff and a position. `system: true` shows it once above the top staff |
| `rehearsalMarks` | Boxed marks above the top staff; jump targets |
| `lyrics` | Syllables on event ids, with `syllabic` for hyphens and `extend` for extender lines |

An event is a note, a chord, or a rest (no `notes`). It can carry `stem` and
`beam` overrides (`start`, `middle`, `none`, as on Sibelius Keypad layout 3),
`articulations` (staccato, staccatissimo, accent, tenuto, marcato, fermata,
breath mark, caesura), `slash` for rhythm slashes, and `grace` for a grace note
that takes no time. A note can set `accidental` to `show`, `hide` or `courtesy`.

`offset` on text, Chord Symbols, Rehearsal Marks, lines and lyrics is a small
nudge in staff spaces. It is a hint the viewer may ignore.

Score level: `info` (Score Info, including `ccli`), `instruments` (with
`transposition` for transposing instruments and `shortName`), `sections` by id
(sections not in the arrangement sit on the Shelf), `arrangement` (two entries
with the same `sectionId` are linked repeats; an entry may override lyrics
only), `views`, and `brackets` for groups of instruments (an instrument with
several staves always gets a brace).

## Fixtures

`fixtures/harbor-lights.notare.json` uses every Phase 1 feature: a transposing
alto saxophone, rhythm slashes, beams with overrides, a triplet, ties, slurs,
an ottava, hairpins, dynamics including sub. p, technique and system text,
articulations, a grace note, a courtesy accidental, a key change, two time
changes, clef changes, Rehearsal Marks, a double and a dashed barline, a
bracket, an intro whose short last bar joins the verse pick-up, and a second
verse as a linked repeat with its own lyrics.

## Changing the format

Version 1 cannot change. To change the format:

1. Copy `schema/v1/` to `schema/v2/` and edit the copy; set `schemaVersion` to 2.
2. Add a `Migration` from 1 to 2 in `crates/notare-model/src/migrate.rs` and
   raise `CURRENT_SCHEMA_VERSION`. Opening a v1 file then upgrades it in
   memory, and saving writes v2.
3. Update the fixtures (CI migrates and round-trips every one). Leave
   `fixtures/v1/` alone: those copies test that version 1 files still open.
   When v2 is final, copy the new fixtures to `fixtures/v2/` and record the
   schema with `node scripts/check-frozen-schemas.mjs --freeze v2`.

Additions that older readers can safely ignore still need a new version, but
can set `minReaderVersion` lower so older viewers open the file read-only.
