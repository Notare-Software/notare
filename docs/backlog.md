# Backlog

Ideas held for later. Nothing here is planned for a phase yet; each item is
evaluated before it moves into one. **For** names the program whose users expect
the feature: a Dorico, Finale or Sibelius item belongs to that key map, and All
means everyone.

| For | Item | From | Why it waits | What it needs |
| --- | --- | --- | --- | --- |
| Sibelius | Keypad layout F12: quarter tones and other unusual accidentals | [Phase 2.6](phase-2.6.md) | Quarter tones and other microtonal accidentals aren't in the model yet | Microtonal accidentals in the model, layout, playback and MusicXML |
| Sibelius | Confirm the digit positions on Keypad layouts F9 and F11 | Markings added before Phase 3 | The layouts work, but only 6 on F9 (buzz roll) was found in a reference; the other positions are a best guess | A check against Sibelius itself or its Keypad reference; then the digits in `input/sibelius.rs` and the on-screen Keypad |
| Finale | Programmable transpositions (6 to 9 on a selection) | [Phase 2.7](phase-2.7.md) | Not needed to enter music; the arrows and the Inspector already transpose | Four stored transpositions in Preferences, Finale's defaults for them, and the Finale keys |
| Finale | Paste several times (Ctrl+Alt+V) | [Phase 2.7](phase-2.7.md) | Not needed to enter music; Ctrl+V can be repeated | A prompt for the number of copies; the Finale key |
| Finale | Paste through a filter (Ctrl+Shift+V) | [Phase 2.7](phase-2.7.md) | The clipboard pastes everything it holds | A dialog that picks what to paste (notes, articulations, lyrics, lines, text); the Finale key |
| Dorico | Caret across several staves (Shift+Up and Shift+Down during note input): notes typed once go onto every staff it covers. This is a known gap for Dorico users | [Phase 2.8](phase-2.8.md) plan | Mostly duplicates entry: the line can be typed once and pasted onto the other staves, and a popover can write a marking to every selected staff | Note input that writes to several staves as one undo step, with ties, tuplets and transposing instruments kept in step; the Dorico keys |
| All | Draw and select lines that carry on into the next section, or that start or end between notes | File format changes before Phase 3 | The file format holds them and they are drawn; a slur or hairpin is entered from one note to another in its section | A way to choose such a start or end in the editor |
| All | Guitar techniques: bends, slides, hammer-ons, pull-offs and vibrato on tab and notation. The next guitar item | [Phase 3.1](phase-3.1.md) plan | They need new fields in the file format, and tab can be read without them | Fields for them in the model and schema, their drawing on both kinds of staff, a way to enter them in each key map, playback and MusicXML |
| All | A Chord Symbols checkbox in the Inspector that shows or hides them on any instrument | [PR 38](https://github.com/Notare-Software/notare/pull/38) | The file format has `showChordSymbols` on each instrument, but the editor only sets it when an instrument is added: on for Voice, guitars and ukulele, off for the rest, such as a piano. Turning on Chord Diagrams also turns it on | An editing command with undo, the checkbox, and a rule for Chord Diagrams when the symbols are turned off |
| All | Capo chords beside the Chord Symbols: E (D) with a capo on the second fret | [Phase 3.1](phase-3.1.md) plan | Chord Symbols show the chord that sounds; tab and Chord Diagrams already count from the capo | A setting on the instrument, and room for the second name in the layout |
| All | First time startup wizard: when the app first opens, it asks for the user's preferences, such as the key map, Force Duration and the theme | [Phase 2.8](phase-2.8.md) | Every setting is in Preferences already, with defaults that work | A short set of pages before the Start page, which can be skipped and opened again from Preferences; what it asks and in which order |
| All | A Flutter test app like `apps/test-angular`: a menu of the songs in `samples/`, with Play, Pause and Rewind to try auto-scroll | [Development](development.md#angular-test-app) | The Angular test app came first | `apps/test-flutter` with a path dependency on `packages/viewer-flutter`, and a choice of platforms: Android, iOS and desktop have build files, Flutter web has no step that builds the core. The Flutter viewer first has to catch up with the web one: another score starts at its beginning, paused; [auto-scroll at a steady pace](viewers.md#playback-and-auto-scroll); scrolling by hand; and a `showCursor` that is off by default |
| All (low priority) | CPU rendering: shadows of the Keypad, menus and dialogs build up into dark smudges as the window redraws | Phase 2.7 testing | Cosmetic, and only on machines that draw without a GPU or with Force CPU rendering; the music and every control still work | The bug is in the UI toolkit: iced_tiny_skia 0.14.1 (`Engine::draw_quad`) draws a whole shadow without clipping it to the part being redrawn. Either a fix in iced, or a thin border instead of a shadow when Notare draws with the CPU |

Until its Keypad layout exists, F12 is unbound in the Sibelius profile and
keypad `+` cycles through F7 to F11 without it.
The keys of the Finale items are unbound in both Finale key sets until those
features exist.
In the Dorico profile, Shift+Up and Shift+Down do nothing during note input
until the caret can cover several staves.

## Decided against

These were backlog items and are not planned. Their keys stay unassigned.

| For | Item | Instead |
| --- | --- | --- |
| Sibelius, Finale | Hide or show (Ctrl+Shift+H, H) | An import shows hidden notes as normal ones and leaves out hidden rests. A barline can be hidden |
| Sibelius, Dorico | Bar repeat signs (F11, `%`) | An import writes the bars out |
| Finale | Flatten a beam (Alt+/) | Beams slope on their own |
| Dorico | Mordents, turns and trill intervals (`mor`, `turn`, `tr m3`) | Plain trills. An import lists the others as not supported |
