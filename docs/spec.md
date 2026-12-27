# Product spec and architecture

*Owner: Anthony · last updated 2026-12-19. This page is the source of truth for what Notare is and how it is built; propose changes in an issue or edit this page.*

## Summary

Notare is an open-source notation editor and viewer built for reading music on screens first, with print as a later export. The requirements are enough to start Phase 0 and Phase 1 now; the 14 open decisions at the end should be settled before the file schema is frozen at version 1.

The core idea: a song is an **arrangement** of reusable **sections**. The editor edits sections on an endless horizontal canvas with no pages, systems or line breaks. The viewer joins the sections into one song and lays it out for the device: one long scrolling line in landscape, wrapped lines in portrait.

**Goals**

- Replace Sibelius and Finale for people who read on tablets, phones and laptops (worship teams, bands, students, pit orchestras, teachers).
- Keep the data honest: one open, versioned, documented file format that any app can read.
- A fast, lightweight native desktop editor with no webview, built on a Rust core that the web and mobile viewers can reuse. Every renderer passes the same golden tests, so the music looks the same everywhere.
- Feel familiar to Sibelius and Finale power users: their vocabulary, their note entry shortcuts.

**Non-goals for v1**

- PDF and print export (planned for Phase 4; the layout engine is designed so it can add pages later).
- Anything shaped by paper: page size, margins, manual system breaks, house styles, headers, footers, title pages, and repeat markings such as repeat barlines, endings, D.S. and Coda. These belong to a later page view layer. Score Info is stored as data and shown by the viewer in its own info panel, never laid out as a page header. Formatting it on a page waits for PDF export.
- Real-time collaboration, cloud sync, plugins and scripting.
- Editing on mobile or web: those packages are view only.

## Glossary

These terms are used in the UI, the docs, the file format and the code. Sibelius wording wins wherever Sibelius has a term; Notare-only concepts are marked **Notare**. Code uses the same words in camelCase (`chordSymbol`, `rehearsalMark`).

**Score structure**

| Term | Meaning | Also called |
| --- | --- | --- |
| Score | The whole document: metadata, instruments, sections, arrangement, views | Song, file |
| Score Info | Title, subtitle, composer, arranger, lyricist, copyright, dedication, opus, organ registration, custom fields | Metadata, File Info |
| Instrument | A player’s part definition: name, staves, transposition, playback sound | Part (Finale), Player (Dorico) |
| Staff (pl. staves) | Five-line (or tab or percussion) line set belonging to an instrument | Stave |
| Staff type | Standard, Tab or Percussion | Staff style (Finale) |
| Bar | One bar of music between barlines; computed, never stored | Measure |
| Pick-up bar | Short opening bar before beat 1 | Anacrusis |
| Voice | One of up to 4 independent rhythmic layers on a staff | Layer (Finale) |
| Section **Notare** | A named excerpt of the song with its own key, time signature and tempo | Flow (Dorico, roughly) |
| Arrangement **Notare** | The ordered list of section entries that makes the full song | Road map, form |
| Linked repeat **Notare** | An arrangement entry that points at an existing section instead of copying it. It can override the lyrics only; a note change or a key change makes it a duplicate | Placeholder, reference |
| Duplicate **Notare** | A new section copied from another, edited independently | Copy |
| View **Notare** | A saved set of instruments to show together (for example Rhythm section, Vocals) | Similar to Sibelius Dynamic Parts, but any group |

**Notation objects**

| Term | Meaning | Also called |
| --- | --- | --- |
| Note, Chord, Rest | A pitched event; several notes on one stem; silence |  |
| Rhythm dot | Dot that extends a duration | Augmentation dot |
| Tuplet | Group played in another group’s time (triplet = 3:2) |  |
| Grace note | Unmeasured ornamental note (acciaccatura, appoggiatura) |  |
| Tie, Slur | Joins two equal pitches; phrases different pitches |  |
| Articulation | Staccato, accent, tenuto, marcato, fermata and similar marks on a note |  |
| Chord Symbol | Text chord such as Gm7/C, transposable | Guitar chord |
| Chord Diagram | Fretboard grid for a chord symbol | Guitar frame, fretboard |
| Lyrics | Syllables under notes. Each verse after the first is a linked repeat with its own lyrics |  |
| Technique text | Playing instructions: pizz., mute, Swell to Great | Expression (Finale, loosely) |
| Expression text | Dynamics and mood words: mf, cresc., dolce | Dynamics |
| Tempo text | Allegro, Swing, with optional metronome mark | Tempo marking |
| Metronome mark | Beat unit = BPM, for example quarter = 92 | MM |
| Hairpin | Crescendo or diminuendo wedge | Wedge |
| Line | Any spanner: hairpin, ottava, pedal, rit., trill | Smart shape (Finale) |
| Symbol | Standalone glyph such as a breath mark or caesura (Coda and Segno wait for the page view layer) |  |
| Rehearsal Mark | Boxed letter or number marking a place to jump to | Rehearsal letter |
| Alternate ending (Notare) | A section that replaces the end of a shared section on a later pass (1st, 2nd and later endings); shown on the same row as its shared section | Volta |
| Instrument Pitch (Notare) | View toggle: on shows each instrument at the pitch its player reads (a B-flat trumpet a whole step up); off shows Concert Pitch, the pitch that sounds. It never changes the notes, unlike Transpose | Transposing Score (Sibelius); off = Concert Pitch |

**Apps and modes**

| Term | Meaning |
| --- | --- |
| Editor | The desktop app for writing scores |
| Canvas **Notare** | The editor’s endless surface where sections are stacked top to bottom |
| Panorama | One endless horizontal line of music (Sibelius uses the same word) |
| Wrapped layout **Notare** | Music broken into lines to fit the screen width, scrolled top to bottom |
| Preview | The editor showing exactly what the viewer will draw |
| Viewer | The read-only Flutter and Angular packages |
| Renderer | The shared engine that turns a score into drawing instructions |
| Note input | Entering notes from the keyboard, mouse or MIDI |
| Performance order **Notare** | The arrangement read top to bottom. Repeats are sections, so it is exactly what the viewer draws, plays and scrolls |

Naming note: “section” also means an instrument family in band language (brass section). Notare calls those **instrument families** to avoid the clash.

## Notation scope

Version 1 covers everything a lead sheet, choir score, worship chart or small-band chart needs. Items marked **added** were missing from the original list; they are the ones users will hit in the first week.

| Area | In scope | Phase |
| --- | --- | --- |
| Staff basics | Staves, barlines (single, double, final, dashed, dotted, short, tick, hidden), clefs and mid-bar clef changes, key and time signatures, brackets and braces **added** | 1 |
| Rhythm | Notes, rests, chords, rhythm dots, ties, tuplets of any ratio **added**, beaming with manual override **added**, whole-bar rests | 1 |
| Pitch | Accidentals with courtesy accidentals **added**, enharmonic spelling preserved on transpose **added**, ottava lines **added** | 1 |
| Voices | Up to 4 voices per staff **added** | 2 |
| Ornaments | Grace notes **added**, trills, tremolos, arpeggio, glissando **added** | 2 |
| Articulations | Staccato, accent, tenuto, marcato, fermata, breath mark, caesura **added** | 1 |
| Dynamics | Expression text, hairpins **added**, subito and niente forms | 1 |
| Text | Technique, Expression, Tempo text with metronome marks, staff text vs system text **added** | 1 |
| Chords | Chord Symbols (transposable, with slash bass), Chord Diagrams **added**, rhythm slashes for comping **added** | 1 (diagrams 2) |
| Lyrics | Verses as linked repeats with lyric overrides **added**, hyphens and extender lines | 1 (overrides 2) |
| Structure | Repeats as linked sections, alternate endings as their own sections **added**, Rehearsal Marks **added** | 2 |
| Staff types | Guitar and bass Tab with tunings, Percussion staff with drum map **added** | 3 |
| Parts reading | Multi-bar rests, cue notes **added** | 3 |
| Instruments | Transposing instruments, Instrument Pitch and Concert Pitch view toggle, instrument changes (doubling) **added** | 1 (changes 3) |
| Score Info | Title, subtitle, composer, arranger, lyricist, copyright, dedication, opus, organ registration, custom fields, CCLI number **added** | 1 |
| Playing | Swing and straight feel **added**, rit. and accel. lines **added**, pedal lines | 2 |
| Interchange | MusicXML import and export, MIDI file export **added** | 3 |
| Playback | MIDI playback with a General MIDI SoundFont, MIDI keyboard input | 3 |

Out of scope for v1: PDF and print, repeat barlines, ending brackets, D.S., D.C., Segno, Coda and Fine (all for the future page view layer), figured bass, early-music notation, cross-staff beaming, feathered beams, graphic and aleatoric notation.

## Editor

The editor edits music data, not pages. Bars are computed from the time signature, so the user never manages bar counts, system breaks or page breaks; bar numbers are still computed for navigation and jump targets.

### Canvas

- Sections are stacked top to bottom on one canvas, in arrangement order. Each section is a horizontal Panorama strip that grows as music is added.
- Navigation works like Illustrator: middle-drag, or Space-drag while a mouse button is held, to pan; Ctrl or Cmd-scroll to zoom; a minimap; and Fit section and Fit width commands, whose keys come from the keyboard profile.
- Once a strip scrolls past its instrument names, each staff shows its name
  small under its bottom left corner, pinned to the window's left edge.
- Each section has a header: name, pick-up length, key, time signature, tempo, transpose up and down buttons, a collapse toggle, and a Hide empty instruments toggle that shrinks unused staves to a slim line.
- An Arrangement panel lists every entry. Drag to reorder (the canvas follows), and right-click for Linked repeat, Duplicate, Make independent, Rename, Delete.
- A linked repeat draws as a slim placeholder row (“Verse 2, linked to Verse”); clicking the name scrolls to the source, and edits to the source show up everywhere it is linked. Expanding the row shows the source’s notes greyed out with its own lyric line ready to type, which is how verses 2, 3 and onward are entered. Changing a note or the key there asks to Make independent, which turns the entry into its own section and keeps its lyrics.
- Alternate endings (1st, 2nd and later) are their own sections. On the canvas they sit to the right of their shared section on the same row, with a small gap, so the shared part and its endings read together. In the arrangement each pass is the shared section (or a linked repeat of it) followed by its ending, for example Verse, Ending 1, Verse (linked), Ending 2. Endings come at least two at a time, since one ending would play like an ordinary section: Add alternate ending on a section without endings creates the 1st and 2nd, later ones add the next, and selecting a section's last bars and choosing Make alternate endings from bars turns them into two or more endings. Deleting one of two endings merges the other back into its section or deletes both.
- An Inspector panel (Sibelius calls it Properties) edits the selected object.
- An Instrument Pitch toggle in the toolbar switches the view between each instrument’s reading pitch and Concert Pitch. It is a view setting only; Transpose is the action that moves notes.

### Section rules

- A section starts on beat 1 or has a pick-up of any length.
- A section sets its own key, time signature and tempo; changes inside a section are allowed too.
- Transpose section moves every note by a half step up or down and respells the key signature and Chord Symbols. It picks the key with fewer accidentals (up a half step from C gives D-flat, not C-sharp) and lets the user flip the spelling.
- A whole song in one section is valid; the arrangement then has one entry.

### Note input

Every input mode calls the same command layer in the core, so modes only differ in key maps. Users pick a keyboard profile (Sibelius, Finale, Dorico or custom) in Preferences.

**The selected profile's keys win.** Only a short list of keys is app-wide, limited to keys that Sibelius, Finale and Dorico all leave alone or use the same way:

| App-wide key (Windows; Cmd on macOS) | Command |
| --- | --- |
| Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S, Ctrl+Q | New, Open, Save, Save as, Quit |
| Ctrl+Z, Ctrl+Y | Undo, Redo |
| Ctrl+X, Ctrl+C, Ctrl+V, Ctrl+A | Cut, Copy, Paste, Select all |
| Ctrl+= and Ctrl+-, Ctrl+scroll | Zoom in and out |
| Esc | Leave note input, then clear the selection |
| Ctrl+F1 | Collapse the ribbon |
| F6 | Move focus between ribbon, panels, canvas and status bar (planned). In the Finale Laptop Set, F6 adds a sixth, so moving focus will have another key there |

Every other key belongs to the profile, including Space, the panel keys, the Command palette key, Find, Fit, Edit or Preview, Ctrl+Shift+Z, and the text, grace note and voice keys. A key press goes to the selected profile first and reaches the app-wide list only if the profile does not bind it. The command table's test fails when a profile binds an app-wide key to a different command, so any override is a deliberate, documented choice. Every command stays reachable from the ribbon, the menus and the Command palette, whatever key the profile gives it.

| Mode | How it works | Phase |
| --- | --- | --- |
| Sibelius style | Press N, choose duration on the numeric Keypad layout, type A to G for pitch, digits for intervals above, Ctrl or Cmd plus arrows for octaves | 2 |
| Finale Simple Entry | Duration keys plus letter names, Finale default key map, with Finale's Full keyboard and Laptop sets | 2, sets in 2.7 |
| Finale Speedy style | Not a separate key map, because its keys clash with Simple Entry. An option in the Finale map lets a duration key enter a note at the caret's height; with MIDI, held keys plus a duration enter a note or chord (see [Phase 2.7](phase-2.7.md)) | 2.7, MIDI in 3 |
| Dorico style | Duration on the number row (6 is a quarter), A to G for pitch, Shift plus a letter opens a popover for dynamics, key, time, tempo and other notations, Q for chords, I for Insert, K for pitch before duration, L to re-pitch over a rhythm (see [Phase 2.8](phase-2.8.md)) | 2.8 |
| MIDI step-time | MIDI keyboard gives pitch, Keypad gives duration; chords by holding keys; a duration with no keys held enters a rest. Works the same in every key map | 3 |
| Mouse | Choose a duration, hover to see a shadow note, click to place | 2 |
| Real-time (Flexi-time) | Play along to a click, quantized | 4 |

Insert and overwrite: overwrite is the default (as in Sibelius and Finale). Because sections have no fixed bar count, an Insert toggle simply pushes later music to the right and the section grows.

Force Duration: an app-wide setting, off by default, that works the same way in every profile. On, a typed note is written exactly as typed and split only at barlines. Off, it is written the standard way for the meter, split and tied across beats as well. The toggle is on the Note Input tab, and each profile has a key for it. The file stores what is shown, with no flag on the note (see [Phase 2.8](phase-2.8.md)).

### Mouse entry and snapping

- The shadow note snaps vertically to the nearest line or space and horizontally to the nearest rhythmic slot for the chosen duration. Shift-click adds a note to the chord under the cursor.
- Rests fill any gap automatically, so bars are always complete.
- Other objects snap by kind: Chord Symbols to beats above the staff, Expression text and hairpins to notes below the staff, lyrics to notes, Rehearsal Marks and Tempo text to barlines above the top staff.
- Dragged objects keep their attachment and store only a small offset, so the viewer can re-lay out freely.

### Views and Preview

- A Views panel creates named views (for example Rhythm section or Vocals and piano) by ticking instruments. Views are saved in the file.
- Preview mode runs the viewer layout inside the editor, checked against the viewers by golden tests, so what you see is what the viewer draws. It has a target picker (Full score by default, any view, any single instrument), a transpose control, and device frames for phone, tablet and desktop in portrait and landscape.

## Viewer

The viewer joins all sections in arrangement order and draws one target (full score, a view, or one instrument) laid out for the screen it is on. It never edits the score.

### Layout by orientation

| Orientation | Layout | Scrolling |
| --- | --- | --- |
| Landscape | Panorama: one endless line of music | Horizontal |
| Portrait | Wrapped: as many bars per line as fit comfortably, justified, automatic line breaks | Vertical |

- Staff size starts from the device class (phone, tablet, desktop) and the number of staves shown; pinch or Ctrl-scroll zoom overrides it and re-wraps.
- On rotation the viewer re-lays out and keeps the current bar in the same place on screen.
- Empty staves are hidden per line in Wrapped layout, the same way sections can hide unused instruments.
- Section names and Rehearsal Marks appear above the top staff so readers can find their place.
- A section joined after one with a different key or time signature shows a double barline and the new signature.

### Repeats, endings and linked sections

- The viewer always draws the song unrolled: the arrangement from top to bottom, with every linked repeat and alternate ending written out in place, each with its own lyrics. This suits endless scrolling, because the music only ever moves forward.
- There are no repeat barlines, endings, or D.S. and Coda marks to follow. A later page view layer can fold repeats back into those markings for print.

### Renderer inputs

| Input | Default | Notes |
| --- | --- | --- |
| `target` | Full score | A view id or an instrument id |
| `transpose` | 0 | Half steps up (+) or down (-) for the whole piece; respells keys and Chord Symbols |
| `instrumentPitch` | true | false shows Concert Pitch |
| `layout` | auto | auto follows orientation; panorama or wrapped can be forced |
| `zoom` | auto | Staff size multiplier |
| `theme` | system | Light, dark, sepia |

### Playback control and auto-scroll

The viewer takes commands and emits events. In v1 these drive scrolling only; sound arrives with MIDI playback in the editor in Phase 3.5 and in the viewers in Phase 4.

```typescript
viewer.play();                       // start auto-scroll at the cursor
viewer.pause();
viewer.jumpTo({ section: 'chorus-2' });     // an arrangement entry
viewer.jumpTo({ bar: 57 });                 // global bar number
viewer.jumpTo({ rehearsalMark: 'C' });
viewer.setTempoScale(0.9);           // 90 % of the written tempo

viewer.on('position', e => {});      // entry, bar, beat, time in ms
viewer.on('sectionChange', e => {});
viewer.on('ended', () => {});
```

Auto-scroll moves at one steady pace, worked out from the length of the piece. The focal point is halfway across the view (halfway down in Wrapped layout): the view waits until the music reaches it, then moves evenly so that the end of the piece would reach it as the piece ends, and stops once the last bar is in view. The reader can scroll by hand at any time, for players who are faster or slower than written. The song stands still meanwhile and goes on from the music left at the focal point, or from the very start when the view is back at the start. A thin line at the playing beat is optional and off by default. The Flutter viewer does not do this yet; see the [backlog](backlog.md).

## Data model and file format

The file stores music, not layout. Bars, beams, stems, spacing and line breaks are all computed when drawing, which is what lets one file look right on a phone and a desktop.

### Model rules

- **Stable ids.** Every object (instrument, section, entry, note, line) has a short unique id, so jump targets, links and future collaboration never break.
- **Exact time.** Positions and durations are fractions of a whole note (`[3, 8]`), never floats or fixed ticks, so tuplets stay exact.
- **Sounding pitch with spelling.** Notes store concert pitch as step, alteration and octave (`{"step":"B","alter":-1,"octave":4}`). Instrument Pitch for transposing instruments and the viewer's `transpose` are both computed by interval, so spelling survives.
- **Structured chords.** Chord Symbols store root, quality, extensions and bass, never just text, so they transpose.
- **Music lives in sections.** Each section holds, per staff, up to 4 voices of events, plus lines, text and lyrics anchored to event ids.
- **Chord track.** Chord Symbols belong to the section, not one staff. Each instrument has a `showChordSymbols` flag, so a bass player's single-instrument view still gets the chords.
- **Arrangement entries point at sections.** A linked repeat is an entry with the same `sectionId`; a duplicate is a new section. An entry may carry its own lyrics, anchored to the source’s event ids, which replace the source’s lyrics for that entry. Lyrics are the only override. A note change or a key change (such as a final chorus up a half step) makes the entry a duplicate that owns its own section. An alternate ending is a normal section that also records endingOf (the shared section’s id) and endingNumber, which the editor uses to place it on the same row.
- **Small layout hints only.** Optional offsets and stem or beam overrides; nothing about pages or systems.

### Example

```json
{
  "format": "notare",
  "schemaVersion": 1,
  "generator": "Notare Editor 0.3.0",
  "info": {
    "title": "Morning Song",
    "composer": "J. Rivera",
    "arranger": "A. Lee",
    "dedication": "For St. Mark's choir",
    "organRegistration": "Gt: Principal 8', Octave 4'",
    "ccli": "1234567"
  },
  "instruments": [
    { "id": "i1", "type": "trumpet.bflat", "name": "Trumpet in Bb",
      "transposition": { "diatonic": -1, "chromatic": -2 },
      "staves": [{ "id": "s1", "staffType": "standard", "clef": "treble" }],
      "showChordSymbols": false, "playback": { "program": 56 } }
  ],
  "sections": {
    "sec-verse": {
      "name": "Verse",
      "pickup": [1, 4],
      "key": { "fifths": -1 },
      "time": { "beats": 4, "beatType": 4 },
      "tempo": { "text": "Moderato", "beatUnit": [1, 4], "bpm": 92 },
      "hiddenInstruments": [],
      "staves": {
        "s1": { "voices": [[
          { "id": "e1", "at": [0, 1], "dur": [1, 4],
            "notes": [{ "pitch": { "step": "F", "alter": 0, "octave": 4 } }] }
        ]] }
      },
      "chordSymbols": [{ "at": [1, 4], "root": "F", "quality": "maj", "bass": "A" }],
      "lines": [{ "id": "l1", "type": "slur", "from": "e1", "to": "e4" }],
      "lyrics": [{ "event": "e1", "text": "Morn", "syllabic": "begin" }]
    }
  },
  "arrangement": [
    { "id": "a1", "sectionId": "sec-verse" },
    { "id": "a2", "sectionId": "sec-chorus" },
    { "id": "a3", "sectionId": "sec-verse",
      "lyrics": [{ "event": "e1", "text": "Eve", "syllabic": "begin" }] },
    { "id": "a4", "sectionId": "sec-final-chorus" }
  ],
  "views": [{ "id": "v1", "name": "Brass", "instruments": ["i1"] }]
}
```

### File format

Recommended extension: **.notare**. It matches the product name, so files are recognisable on sight and easy to associate with the app. Shorter options considered: `.ntr`, `.nta`.

- **Container.** A ZIP archive (as with `.docx` and MuseScore's `.mscz`) holding `score.json`, a small `meta.json` (title, composer, instruments, length) so file browsers can list scores without parsing music, an optional `thumbnail.png`, and an `assets/` folder for images. ZIP readers exist for Rust, Dart and JavaScript, and assets can be added later without a format change. A single gzipped JSON is simpler but has no room for those extras.
- **Plain form.** `.notare.json` is the same `score.json` uncompressed, for Git diffs, tests and debugging.
- **Encoding.** UTF-8 JSON, keys in camelCase, ids as short strings.

### Versioning

- `schemaVersion` is a whole number that goes up on every change to the format after the first public release. Until then version 1 grows in place, since no scores outside this repository exist. The published JSON Schema for each version lives in the repo under `schema/`.
- The core ships a chain of migrations (v1 to v2, v2 to v3 and so on). Opening an old file migrates it in memory; saving writes the current version.
- A file newer than the app opens read-only in the viewer when `minReaderVersion` allows it, and otherwise shows a clear "update Notare" message.
- Unknown fields and unknown names (of a clef, an articulation and so on) are kept on load and written back on save, so older editors never strip newer data. Third-party data goes under an `extensions` key named by reverse domain (`com.example.tool`).
- Every fixture file in the test suite is loaded and round-tripped in CI on each change.

## Architecture

One Rust core does all the music work: model, editing commands, transposition, layout and playback timing. It outputs a **display list** (positioned glyphs, lines and curves in staff units). The desktop editor links the core natively and paints that list on the GPU. The web and mobile viewers reuse the same core through WebAssembly and flutter_rust_bridge, and paint the same display list.

| Phase | Focus | Work | Gate |
| --- | --- | --- | --- |
| 0 | Foundations | Monorepo, CI, schema draft, Bravura font, fixture scores. Spike: one score drawn in Iced, Angular and Flutter from one core | The same display list paints matching images on all three platforms |
| 1 | Core and viewers | Model, transposition, Panorama and Wrapped layout. Angular and Flutter viewers: orientation, transpose, views. Play, pause and jump with tempo-driven auto-scroll | Schema v1 complete; fixture lead sheets pass golden tests on phone, tablet, desktop |
| 2 | Editor MVP | Iced canvas: sections, arrangement, linked repeats, views, Preview. Sibelius and Finale Simple keyboard entry, mouse entry, undo. Voices, grace notes, alternate endings, Rehearsal Marks. CPU rendering fallback (tiny-skia for the UI, `vello_cpu` for the canvas) and a Force CPU rendering setting | A lead sheet and a 4-part choir score can be entered end to end in Notare alone, including on a machine with no GPU |
| 2.5 | Look and feel | The [design system](design.md): shared color, type and spacing tokens for Rust, Dart and CSS; logo and app icons; editor ribbon, menu bar, panels, Keypad, Command palette and dark theme; viewers themed from the same tokens | The Phase 2 lead sheet and choir score are entered using only the new ribbon; the editor and both viewers are shown side by side in light and dark |
| 2.6 | Sibelius experience | Close the gaps a Sibelius user hits first, as planned in [Phase 2.6](phase-2.6.md): R repeat, Ctrl+2 to 9 tuplets, slurs, hairpins and lines started during entry, Return to respell, Keypad layouts F7, F8 and F10, Q, K, T and I mid-entry, bar keys, X flip, Shift+V, re-input pitches, selection extension, an undo history, a laptop key set; fix keys that mean something else in Sibelius (Space, F9, F10, Ctrl+G, palette on comma, Mac keypad row) | A Sibelius user enters the Phase 2 lead sheet and choir score using only Sibelius default keys, with no key doing something other than what Sibelius does |
| 2.7 | Finale experience | Close the gaps a Finale user hits first, as planned in [Phase 2.7](phase-2.7.md): fix numpad durations, Alt+1 to 8 duration changes (voices move to Shift+Alt+1 to 4) and Shift+T; split the Finale map into Finale's Full keyboard and Laptop sets; add enharmonic respell, double accidentals, stem flip, beam break, articulations, clef, key and time mid-entry, custom tuplets, 128th and double whole durations, bar and chord navigation; fold Speedy Entry in as a duration-commits option | A Finale user enters the Phase 2 lead sheet and choir score using only Finale's default Simple Entry keys, with each key set, and no key does something other than what Finale does |
| 2.8 | Dorico experience | Add a Dorico key map, as planned in [Phase 2.8](phase-2.8.md): number-row durations, letters with forced octaves, latched accidentals, dots and articulations, a caret that Space advances and arrows move between staves, Q chords, I Insert, K pitch before duration, L lock duration, O force duration, `;` tuplets, `/` grace notes, V and Shift+V voices, S slurs, Shift-plus-letter popovers with their parsers (popovers are app-wide, on each key map's own keys), Alt-arrow edits, R repeat and F flip | A Dorico user enters the Phase 2 lead sheet and choir score using only Dorico default keys, with no key doing something other than what Dorico does |
| 3.1 | Tab and percussion | Tab staves drawn from the notation staff's notes, with string and fret entry; Chord Diagrams; percussion staves whose noteheads and positions come from the drum map, with entry | A guitar part with tab and Chord Diagrams and a drum part are entered in Notare alone, and look the same in the editor and both viewers |
| [3.2](phase-3.2.md) | Parts | Cue notes; a player changing instruments; multi-bar rests in instrument parts | A part with a cue, an instrument change and long rests reads correctly in the editor's Preview and both viewers |
| 3.3 | MusicXML import | Partwise and timewise files, plain or compressed; sections from Rehearsal Marks and double barlines; repeats, endings and jumps unrolled; a report of anything not mapped. Paste as a linked repeat, since import creates them too | Real Sibelius, Finale and Dorico exports import with no lost notes |
| 3.4 | MusicXML export | One linear score in arrangement order; copying music to other apps | An exported score opens in Sibelius and Dorico and imports into Notare again with no lost notes |
| 3.5 | Playback | Sound in the editor with swing, tempo changes and dynamics; the playback line; the Mixer; each key map's playback keys | A lead sheet and the choir score play from start to end in arrangement order, started and stopped with each key map's own keys |
| 3.6 | MIDI | MIDI file export from the playback events; step-time input from a MIDI keyboard in every key map | An exported MIDI file plays back the same as the editor, and a melody with chords is entered from a MIDI keyboard |
| 4 | Print and beyond | Page view layer and PDF: line breaks, repeat markings, print. Real-time input, sound in the viewers, React and Vue packages | |

The layout crate is the shared renderer: the apps send commands and options down and get a display list back to paint.

### Shared Rust core

| Crate | Job |
| --- | --- |
| `notare-model` | Types, JSON load and save, schema migrations |
| `notare-engine` | Editing commands with undo and redo, transposition and respelling, bar computation, performance order, tempo map |
| `notare-layout` | Spacing, beaming, stems, accidentals, collision avoidance; Panorama and Wrapped modes from the same engine; returns the display list plus a time-to-position map for scrolling |
| `notare-interchange` | MusicXML import and export, MIDI file export |
| `notare-playback` | MIDI event sequencer and SoundFont synth (Phase 3.5) |
| `notare-wasm` | WebAssembly bindings for the web viewer |
| `notare-ffi` | Dart bindings through [flutter_rust_bridge](https://docs.rs/crate/flutter_rust_bridge/latest) (v2.13, supports Android, iOS, desktop and web) |

Music glyphs come from a SMuFL font: [Bravura](https://www.smufl.org/fonts/) by default, with [Leland](https://github.com/MuseScoreFonts/Leland) as an option; both use the SIL Open Font License, so they ship inside the packages.

### Desktop editor: native Rust, no webview

- The editor is a single native Rust binary for Windows, macOS and Linux. It links the core directly, with no webview, no JavaScript and no bridge, so editing is a plain function call and memory stays low.
- **UI framework: Iced** (decided; v0.14, MIT). Its Elm-style model (state, messages, update) maps cleanly onto the core’s command and undo model, it renders through wgpu (Metal, DX12, Vulkan) with a software fallback, and it has a canvas and custom shader widgets for the notation surface. It calls itself experimental, so expect API changes between versions. Pin an Iced version per release and budget time for upgrades.
- **Notation canvas: Vello on wgpu.** The display list from `notare-layout` is drawn by Vello, a GPU vector renderer for paths and glyphs, inside an Iced shader widget. Only the visible part of each section is drawn. Vello is still labelled alpha; if it blocks us, the fallback is drawing the same display list with Iced’s own canvas (wgpu, or tiny-skia in software).
- **CPU rendering fallback** (Phase 2). The editor must start and stay usable on machines with no working GPU driver: virtual machines, remote desktops, old or blocklisted drivers. wgpu may pick a software adapter (WARP on Windows, Mesa lavapipe on Linux), but that is not guaranteed, so neither layer relies on it.
  - *Iced UI.* Build Iced with both the `wgpu` and `tiny-skia` renderer features. Iced then falls back to tiny-skia by itself when wgpu cannot start.
  - *Notation canvas.* At startup the editor asks wgpu for an adapter and checks that Vello can create a device on it. If there is no usable adapter, the canvas draws the same display list with [`vello_cpu`](https://crates.io/crates/vello_cpu), Vello’s CPU renderer, into a pixel buffer that Iced shows as an image. Both paths sit behind one painter interface in `notare-vello`, so the rest of the editor does not know which one is running.
  - *Force CPU rendering.* A Preferences setting, also available as the `--cpu-render` command-line flag and the `NOTARE_RENDERER=cpu` environment variable, skips the GPU check and uses tiny-skia and `vello_cpu` directly, for drivers that report a working adapter but crash or draw wrongly. The editor logs which renderer it chose, and Help › About shows it, so bug reports say which path was in use.
  - *Tests.* The golden-image tests also render every fixture through `vello_cpu`, so both paths are held to the same reference images, and the manual Builds workflow starts the editor once with forced CPU rendering.
- Preview mode runs the same `notare-layout` viewer layout inside the editor, so it matches the viewers by construction when they use the shared core, and by golden tests when they don’t.
- Native services come straight from Rust crates: file dialogs (`rfd`), MIDI keyboard input (`midir`), audio output (`cpal`), autosave and file watching.

Alternatives considered for the UI framework:

| Framework | Strengths | Concerns |
| --- | --- | --- |
| [Slint](https://github.com/slint-ui/slint) | Most mature (1.x), declarative markup, good tooling, accessibility | License is GPL-3.0 or Slint’s own royalty-free license, not MIT or Apache |
| [GPUI](https://zed.dev/blog/gpui-own-repository) | Built for Zed, very fast, Apache-2.0 | Only just split out of Zed (December 2026), thin docs and few widgets |
| [egui](https://docs.rs/crate/eframe/latest) | Simplest to start, immediate mode, huge community | Dense, polished desktop UI and fine-grained accessibility take more work |

### Viewers

Any code that can be shared lives in the Rust core (decision 15). The web and mobile packages add only what must be native to their platform: painting, gestures and the framework wrapper. Golden tests keep every platform’s output identical.

- **Shared core.** The web packages call `notare-layout` compiled to WebAssembly and paint its display list on a Canvas; Flutter calls it through flutter_rust_bridge and paints with `CustomPainter`. One layout engine, so every platform matches exactly.
- **Native renderers.** A TypeScript renderer for web and a Dart renderer for Flutter, each implementing layout from the same spec. Considered and set aside: no WebAssembly or FFI to ship, but three layout engines to keep in step.
- **Framework-free web core** (`@notare/viewer-core`): the renderer, gestures and the auto-scroll loop, also published as a Web Component `<notare-viewer>`. Adding React, Vue or Svelte later costs a thin wrapper.
- **Angular package** (`@notare/viewer-angular`): an Angular component and service around the web core, with inputs, outputs and signals matching the renderer API above.
- **Flutter package** (`notare_viewer` on pub.dev): Android, iOS and Flutter web.
- Every renderer, including the editor’s Preview, passes the same golden tests: fixture scores rendered to images and compared in CI.

### Repository layout

One public monorepo at github.com/Notare-Software/notare, licensed Apache-2.0: `crates/` (Rust), `apps/desktop/` (native Rust editor), `packages/viewer-core/`, `packages/viewer-angular/`, `packages/viewer-flutter/`, `schema/` (JSON Schemas per version), `fixtures/` (test scores), `fonts/` (Bravura). Documentation lives in `docs/`.

## MusicXML and MIDI

MusicXML import is how Sibelius and Finale users bring their libraries over, so it comes in Phase 3, before playback.

**MusicXML import**

- Reads partwise and timewise MusicXML 3.1 and 4.0, plain or compressed (`.musicxml`, `.mxl`).
- Splits the music into sections at Rehearsal Marks and double barlines, and names them from the marks (“A”, “Verse”). The user can choose “one section” instead.
- Detects exact repeats of sections and offers to turn them into linked repeats. Stacked verse lyrics (verses 1, 2 and 3 under the same notes) become one linked repeat per verse, each with its own lyrics. Repeat barlines, endings and D.S. or Coda jumps are unrolled: repeated passages become linked repeats and each ending becomes an alternate ending section.
- Drops page layout data (page sizes, system breaks) on purpose and reports anything else it could not map.

**MusicXML export**

- Writes one linear score in arrangement order. Linked repeats are written out in full with their own lyrics; no repeat markings are written, since folding repeats back into markings belongs to the page view layer.
- Section names become Rehearsal Marks, and each section’s key, time and tempo become changes at its first bar.

**MIDI**

- Playback renders the performance order to MIDI events with swing, tempo changes and dynamics, then plays them through a General MIDI SoundFont in the Rust synth. The same timeline drives the playback line and auto-scroll.
- MIDI file export reuses that event list. MIDI file import is later work, since it needs quantizing.

## Roadmap

The viewers come first because they prove the shared core and the file format on every platform before the editor is built on top of them. No dates are set yet; each phase ends at its gate.

| Phase | Focus | Work | Gate |
| --- | --- | --- | --- |
| 0 | Foundations | Monorepo, CI, schema draft, Bravura font, fixture scores. Spike: one score drawn in Iced, Angular and Flutter from one core | The same display list paints matching images on all three platforms |
| 1 | Core and viewers | Model, transposition, Panorama and Wrapped layout. Angular and Flutter viewers: orientation, transpose, views. Play, pause and jump with tempo-driven auto-scroll | Schema v1 complete; fixture lead sheets pass golden tests on phone, tablet, desktop |
| 2 | Editor MVP | Iced canvas: sections, arrangement, linked repeats, views, Preview. Sibelius and Finale Simple keyboard entry, mouse entry, undo. Voices, grace notes, alternate endings, Rehearsal Marks. CPU rendering fallback (tiny-skia for the UI, `vello_cpu` for the canvas) and a Force CPU rendering setting | A lead sheet and a 4-part choir score can be entered end to end in Notare alone, including on a machine with no GPU |
| 2.5 | Look and feel | The [design system](design.md): shared color, type and spacing tokens for Rust, Dart and CSS; logo and app icons; editor ribbon, menu bar, panels, Keypad, Command palette and dark theme; viewers themed from the same tokens | The Phase 2 lead sheet and choir score are entered using only the new ribbon; the editor and both viewers are shown side by side in light and dark |
| 2.6 | Sibelius experience | Close the gaps a Sibelius user hits first, as planned in [Phase 2.6](phase-2.6.md): R repeat, Ctrl+2 to 9 tuplets, slurs, hairpins and lines started during entry, Return to respell, Keypad layouts F7, F8 and F10, Q, K, T and I mid-entry, bar keys, X flip, Shift+V, re-input pitches, selection extension, an undo history, a laptop key set; fix keys that mean something else in Sibelius (Space, F9, F10, Ctrl+G, palette on comma, Mac keypad row) | A Sibelius user enters the Phase 2 lead sheet and choir score using only Sibelius default keys, with no key doing something other than what Sibelius does |
| 2.7 | Finale experience | Close the gaps a Finale user hits first, as planned in [Phase 2.7](phase-2.7.md): fix numpad durations, Alt+1 to 8 duration changes (voices move to Shift+Alt+1 to 4) and Shift+T; split the Finale map into Finale's Full keyboard and Laptop sets; add enharmonic respell, double accidentals, stem flip, beam break, articulations, clef, key and time mid-entry, custom tuplets, 128th and double whole durations, bar and chord navigation; fold Speedy Entry in as a duration-commits option | A Finale user enters the Phase 2 lead sheet and choir score using only Finale's default Simple Entry keys, with each key set, and no key does something other than what Finale does |
| 2.8 | Dorico experience | Add a Dorico key map, as planned in [Phase 2.8](phase-2.8.md): number-row durations, letters with forced octaves, latched accidentals, dots and articulations, a caret that Space advances and arrows move between staves, Q chords, I Insert, K pitch before duration, L lock duration, O force duration, `;` tuplets, `/` grace notes, V and Shift+V voices, S slurs, Shift-plus-letter popovers with their parsers (popovers are app-wide, on each key map's own keys), Alt-arrow edits, R repeat and F flip | A Dorico user enters the Phase 2 lead sheet and choir score using only Dorico default keys, with no key doing something other than what Dorico does |
| 3.1 | Tab and percussion | Tab staves drawn from the notation staff's notes, with string and fret entry; Chord Diagrams; percussion staves whose noteheads and positions come from the drum map, with entry | A guitar part with tab and Chord Diagrams and a drum part are entered in Notare alone, and look the same in the editor and both viewers |
| [3.2](phase-3.2.md) | Parts | Cue notes; a player changing instruments; multi-bar rests in instrument parts | A part with a cue, an instrument change and long rests reads correctly in the editor's Preview and both viewers |
| 3.3 | MusicXML import | Partwise and timewise files, plain or compressed; sections from Rehearsal Marks and double barlines; repeats, endings and jumps unrolled; a report of anything not mapped. Paste as a linked repeat, since import creates them too | Real Sibelius, Finale and Dorico exports import with no lost notes |
| 3.4 | MusicXML export | One linear score in arrangement order; copying music to other apps | An exported score opens in Sibelius and Dorico and imports into Notare again with no lost notes |
| 3.5 | Playback | Sound in the editor with swing, tempo changes and dynamics; the playback line; the Mixer; each key map's playback keys | A lead sheet and the choir score play from start to end in arrangement order, started and stopped with each key map's own keys |
| 3.6 | MIDI | MIDI file export from the playback events; step-time input from a MIDI keyboard in every key map | An exported MIDI file plays back the same as the editor, and a melody with chords is entered from a MIDI keyboard |
| 4 | Print and beyond | Page view layer and PDF: line breaks, repeat markings, print. Real-time input, sound in the viewers, React and Vue packages | |

Phase 3 is split into steps 3.1 to 3.6, each planned, reviewed and merged before the next one starts; see [Phase 3](phase-3.md).

The file format, schema version 1, is frozen at the first public release: after that, every change to it needs a new version and a migration. Until then version 1 grows in place.

## Open decisions for Anthony

Each row has a recommendation that this spec already assumes. Mark a row Agreed, or Changed with a comment, and the spec will be updated. Rows 1 to 7 shape the file format, so they should be settled before schema version 1 is frozen.

| # | Decision | Recommendation | Status |
| --- | --- | --- | --- |
| 1 | How does a pick-up join the section before it? | If the previous section ends with a short bar and the two add up to a full bar, merge them into one bar; otherwise draw the pick-up as its own short bar | Agreed |
| 2 | Which overrides can a linked repeat carry? | Lyrics only (decided). A key change, such as a final chorus up a half step, or any note change makes the entry a duplicate with its own section | Agreed |
| 3 | Is Transpose section destructive? | Yes, it rewrites the section’s notes; the viewer’s transpose setting is the only non-destructive transpose | Agreed |
| 4 | Can a section exist outside the arrangement? | Yes, on a Shelf below the canvas for sketches and alternate versions; Shelf sections are not drawn by the viewer | Agreed |
| 5 | Chord Symbols per section or per staff? | Per section (a chord track), shown on any instrument with Show chord symbols on | Agreed |
| 6 | Container: ZIP or single gzipped JSON? | ZIP, for the quick-read `meta.json`, thumbnail and image assets | Agreed |
| 7 | File extension | `.notare`, plus `.notare.json` for the uncompressed form | Agreed |
| 8 | “Bar” or “measure” in the UI? | Bar, matching Sibelius | Agreed |
| 9 | Bar numbers in the editor? | Faint local bar numbers per section in the editor; global numbers only in the viewer and Preview | Agreed |
| 10 | Viewer default for repeats | Always unrolled (decided). Repeat markings are left to a later page view layer | Agreed |
| 11 | Does the viewer make sound in v1? | No, auto-scroll only; sound in the editor in Phase 3 and the viewers after that | Agreed |
| 12 | Desktop UI framework (native Rust, no webview) | Iced (decided), with the notation canvas drawn by Vello on wgpu. Alternatives considered: Slint (most mature, but GPL-3.0 or its own royalty-free license), GPUI (very fast, newly split from Zed), egui (simplest, less suited to a dense editor) | Agreed |
| 13 | Open-source license | Apache-2.0 for the whole repository (decided): the core, viewers and editor. It allows embedding in any app and includes a patent grant | Agreed |
| 14 | Default music font | Bravura, with Leland selectable | Agreed |
| 15 | Do the web and mobile viewers reuse the Rust core? | Yes (decided): any code that can be shared lives in the Rust core, reached through WebAssembly on the web and flutter_rust_bridge in Flutter. Only the thin painting and gesture layer is written in TypeScript or Dart | Agreed |
