# Phase 2.6: Sibelius experience (planned)

From the roadmap: close the gaps a Sibelius user hits first. Notare's
Sibelius key map already covers the core typing loop (N, the Keypad, A to G,
intervals, octaves, Ctrl+3 triplets, voices, text shortcuts). This phase adds
the keys and behaviors Sibelius users reach for next, and changes the few keys
that mean something different in Notare.

**Gate:** a Sibelius user enters the Phase 2 lead sheet and choir score using
only Sibelius default keys, and no key does something other than what
Sibelius does.

The study behind this list compares Notare with the default key map in Avid's
Sibelius Reference Guide 2026.5 (chapter 14, Keyboard Shortcuts, and the Note
Input chapter). Windows keys are shown; on macOS, Ctrl is Cmd and Alt is
Option.

## 1. Keys that clash with Sibelius

| Key | Notare today | Sibelius | Change |
| --- | --- | --- | --- |
| Space | Hold to pan with the mouse | Play or stop | Space plays and stops; panning moves to middle-drag, or Space+drag only while a mouse button is held |
| F9, F10 | Arrangement and Inspector panels | Keypad layouts 3 and 4 | Panels move to Ctrl+Alt+letter, as Sibelius does; F7 to F12 are Keypad layouts |
| Ctrl+G, Ctrl+Alt+G | Acciaccatura, appoggiatura | Find next, go to bar | Grace notes come from the F8 Keypad layout and `;` (semicolon) |
| Ctrl+Shift+K | Command palette | Equivalent chord text | The palette opens on `,` (comma), like Sibelius's Command Search; Ctrl+Shift+K stays as an alias |
| Shift+Up, Shift+Down | Pitch move with Shift | Extend the selection by a staff | Use the Sibelius meaning |
| Mac keypad top row | Accent on keypad `/` | Accent on `=`, staccato on `/`, tenuto on `*` | Read `NumpadEqual` and use the Mac row on macOS |

## 2. Missing keys, in priority order

1. **R** repeats the last note, chord, bar or passage after itself.
2. **Ctrl+2 to Ctrl+9** make tuplets after the first note (only Ctrl+3 exists
   today). **Shift+Alt+K** turns on sticky tuplets.
3. **Lines during entry.** S and Shift+S start and stop a slur; H and Shift+H
   start a crescendo or diminuendo hairpin; L opens the line gallery and
   Shift+L stops the line. Each line extends to every new note until a rest
   or the stop key.
4. **Return** respells the selected note enharmonically.
5. **Keypad layouts on F7 to F12**, with keypad `+` to cycle and F7 to go
   back. F8 first (grace notes, double dots, 64th, breve, bar rest on 0), then
   F10 (fermata, marcato and other articulations). Each layout's tab lights
   when the selection uses it.
6. **Q, K, T, I** add a clef, key signature, time signature or instrument,
   and work during note input, returning to the caret.
7. **Playback keys:** Space plays and stops, P plays from the selection, Y
   moves the playback line to the selection.
8. **Bars:** Ctrl+B adds a bar at the end, Ctrl+Shift+B inserts one,
   Ctrl+Backspace deletes the selected bars.
9. **X** flips stems, slurs, ties and tuplets; **Shift+V** swaps voices 1
   and 2.
10. **Re-input pitches:** a mode that retypes pitches over an existing
    rhythm, with a dotted caret, skipping rests.
11. **Selection:** Shift+Left and Right extend by a note, Ctrl+Shift+Left and
    Right by a bar, Shift+Up and Down by a staff; Tab cycles objects;
    Alt+Up and Down select notes within a chord; Alt+click copies to where
    you click.
12. **Ctrl+Shift+Up and Down** move notes to the staff above or below;
    **Ctrl+Shift+H** hides or shows; **W** switches between score and part.
13. **A laptop key set** in Preferences that maps the main number row to
    the Keypad and moves intervals to Shift+1 to 9.

## 3. Behaviors to keep

- The on-screen Keypad stays a literal picture of the numeric keypad and
  shows the selection's properties.
- Durations, dots and articulations stay latched across notes; accidentals
  apply to one note.
- Every add-object key works during note input and returns to the caret.
- Esc is the way out of anything; twice gives a clean state.
- Every command can be found by name in the Command palette, and every key
  can be remapped.
