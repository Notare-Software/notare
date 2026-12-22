# Phase 2.6: Sibelius experience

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

## 1. App-wide keys and the Sibelius profile

The Sibelius profile's keys win. Only the short app-wide list in the
[spec](spec.md#note-input) works the same in every profile: Ctrl+N, O, S,
Shift+S and Q; Ctrl+Z and Ctrl+Y; Ctrl+X, C, V and A; Ctrl+= and Ctrl+- (and
Ctrl+scroll) to zoom; Esc; Ctrl+F1 for the ribbon; and F6 to move focus.
Sibelius uses every one of those keys the same way, so none of them is
overridden here. Every other key, including Space, the panel keys, the
Command palette key, Find, Fit, Edit or Preview and Ctrl+Shift+Z, is bound
by this profile, and a key press reaches the app-wide list only when the
profile leaves the key unbound. Space is the one exception in this phase: it
stays unbound until Phase 3 binds it to play and stop.

Sibelius's Ctrl+F (Find) and Ctrl+G (Find next) are the profile's Find keys,
so the Edit menu's Find bar uses them here. The panel keys follow Sibelius's
window keys: Ctrl+Alt+N for the Arrangement panel (Sibelius's Navigator),
Ctrl+Alt+K for the Keypad, Ctrl+Shift+I for the Inspector, and Ctrl+Alt+X
hides them all.

## 2. Keys that clash with Sibelius

| Key | Notare today | Sibelius | Change |
| --- | --- | --- | --- |
| Space | Hold to pan with the mouse | Play or stop | Space no longer pans and has no binding in this phase; Phase 3 makes it play and stop. Panning is with the mouse only (middle-drag) |
| F9, F10 | Arrangement and Inspector panels | Keypad layouts 3 and 4 | Panels move to Ctrl+Alt+letter, as Sibelius does; F10 opens the articulations layout, and F9 is left free until its layout is built (see the [backlog](backlog.md)) |
| Ctrl+G, Ctrl+Alt+G | Acciaccatura, appoggiatura | Find next, go to bar | Grace notes come from the F8 Keypad layout and `;` (semicolon) |
| Ctrl+Shift+K | Command palette | Equivalent chord text | The palette opens on `,` (comma), like Sibelius's Command Search, and Ctrl+Shift+K gives equivalent chord text once chord symbols support it |
| Shift+Up, Shift+Down | Pitch move with Shift | Extend the selection by a staff | Use the Sibelius meaning |
| Mac keypad top row | Accent on keypad `/` | Accent on `=`, staccato on `/`, tenuto on `*` | Read `NumpadEqual` and use the Mac row on macOS |
| Ctrl+Shift+P | Edit or Preview | Reset position | Edit or Preview moves to the View tab and the palette with no key in this profile; Ctrl+Shift+P resets position once objects can be dragged |
| Ctrl+Shift+Z | Redo | Undo history | Redo stays on Ctrl+Y; Ctrl+Shift+Z opens a new undo history list (item 13 below) |
| Fit keys | Not chosen yet | Ctrl+0 fits the page, Ctrl+1 is 100% | Ctrl+0 fits the section, Ctrl+1 sets 100% |

## 3. Missing keys, in priority order

1. **R** repeats the last note, chord, bar or passage after itself.
2. **Ctrl+2 to Ctrl+9** make tuplets after the first note (only Ctrl+3 exists
   today). **Shift+Alt+K** turns on sticky tuplets.
3. **Lines during entry.** S and Shift+S start and stop a slur; H and Shift+H
   start a crescendo or diminuendo hairpin; L opens the line gallery and
   Shift+L stops the line. Each line extends to every new note until a rest
   or the stop key. The gallery offers only the lines the model already
   holds (slurs, hairpins and ottavas) and grows as the model does.
4. **Return** respells the selected note enharmonically.
5. **Keypad layouts F7, F8 and F10**, with keypad `+` to cycle through them
   and F7 to go back. F8 holds grace notes, double dots, 64th, breve and bar
   rest on 0; F10 holds fermata, marcato and the other articulations. Each
   layout's tab lights when the selection uses it. The F9 (beams and
   tremolos), F11 (jazz articulations) and F12 (unusual accidentals) layouts
   are not part of this phase; they are in the [backlog](backlog.md).
6. **Q, K, T, I** add a clef, key signature, time signature or instrument,
   and work during note input, returning to the caret.
7. **Bars:** Ctrl+B adds a bar at the end, Ctrl+Shift+B inserts one,
   Ctrl+Backspace deletes the selected bars.
8. **X** flips stems, slurs, ties and tuplets; **Shift+V** swaps voices 1
   and 2.
9. **Re-input pitches:** a mode that retypes pitches over an existing
   rhythm, with a dotted caret, skipping rests. It has no key, as in
   Sibelius: it is on the Note Input tab and in the Command palette.
10. **Selection:** Shift+Left and Right extend by a note, Ctrl+Shift+Left and
    Right by a bar, Shift+Up and Down by a staff; Tab cycles objects;
    Alt+Up and Down select notes within a chord; Alt+click copies to where
    you click.
11. **Ctrl+Shift+Up and Down** move notes to the staff above or below.
    Sibelius's **Ctrl+Shift+H** (hide or show) needs a hidden flag that
    file format v1 doesn't have, so it moved to the [backlog](backlog.md)
    and stays unbound. Sibelius's W (score or part) has no Notare
    counterpart, so W stays unbound too.
12. **A laptop key set** in Preferences that maps the main number row to
    the Keypad and moves intervals to Shift+1 to 9. It is off by default.
13. **Undo history.** Ctrl+Shift+Z opens a list of the edits that can be
    undone, newest first; choosing one undoes back to it. Ctrl+Shift+Y
    opens the same list for redo.

Playback keys (Space to play or stop, P to play from the selection, Y to
move the playback line) arrive with playback in Phase 3.

## 4. Behaviors to keep

- The on-screen Keypad stays a literal picture of the numeric keypad and
  shows the selection's properties.
- Durations, dots and articulations stay latched across notes; accidentals
  apply to one note.
- Every add-object key works during note input and returns to the caret.
- Esc is the way out of anything; twice gives a clean state.
- When a Sibelius key and a Notare key disagree, the Sibelius key wins in
  this profile.
- Every command can be found by name in the Command palette, and every key
  can be remapped.

## Fixes from trying it

Entering music with the Sibelius keys turned up these, which apply in every
key map:

- **Pick-up as a note value.** The Inspector offers the pick-up as a row of
  notes (16th, 8th, dotted 8th, quarter, dotted quarter, half), each shorter
  than a bar, instead of a list of beats.
- **The caret follows the section.** N starts note input in the selected
  section; a caret left in another section is dropped when you select a
  section. A new section, and a new pick-up, put the caret at the section's
  start.
- **New sections have four bars**, with a bar rest in the fourth.
- **The last bar stays full.** When an edit leaves a section's last bar short,
  the rest of the bar fills with rests. Preferences › Allow a short last bar
  turns this off (it is off by default). The file format is unchanged: the
  rests are ordinary rests.
- **Bars can be selected.** A click in a bar's empty space selects the bar,
  and Shift-click extends the selection to another bar or staff. Delete clears
  the selection to rests and keeps the bars; Ctrl+C, Ctrl+X and Ctrl+V copy,
  cut and paste notes and bars.
- **Endings come in twos.** A single alternate ending plays like an ordinary
  section, so there are always at least two: Alternate ending on a section
  without endings adds endings 1 and 2, Make alternate endings asks for 2 or
  more, and deleting one of two endings asks whether to merge the other onto
  the end of its section or delete both. Deleting an ending renumbers the
  rest and removes the repeat of the section that led into it.
- **Duplicating endings.** Duplicate on an alternate ending adds the next
  ending of the same section, a copy of the one duplicated. Duplicate on a
  section with endings copies it together with its endings, after its last
  ending.
- **Context menus** offer Delete section in a section's empty space too, and
  open upward or leftward when they would run off the window, so the last
  items (Delete section on the header menu) stay in reach.
- **A blank score** gets its four bars when its first instrument is added.
- **Alternate endings from bars.** With a section's last bars selected,
  Make alternate endings from bars (Alt+E, on the right-click menu, the
  Sections menu and the ribbon) asks how many endings to make, then moves
  those bars into that many endings, each with its own copy to change.
  Sibelius leaves Alt+E free. Endings sit closer to their section.
- **Keypad tabs** are icons; the tooltip gives the layout's name and key.
- **Centred music glyphs.** Set as text, a Bravura glyph sits on the font's
  baseline in a line box sized by Bravura's tall ascent and descent, so notes
  with stems drew high and rests and ties drew low on every glyph button.
  Buttons now draw the glyph's outline centred by its own ink bounds
  (`notare_vello::glyph`), and fixed-size buttons centre their content. The
  ribbon's durations fit in two rows.
- **Irregular bars** (Sibelius's Alt+B) wait for file format v2 and are in
  the [backlog](backlog.md): v1 can hold a short bar only as the pick-up, as
  a short last bar, or next to a visible time signature change.

## How the gate was met

`apps/desktop/src/gate.rs` enters both Phase 2 scores with the Sibelius
profile and only Sibelius default keys, pressed through the editor's own key
handler.

- **Lead sheet.** The Phase 2 lead sheet test now enters its grace note with
  `;` instead of Ctrl+G, which is Find next in Sibelius.
- **Choir.** `a_four_part_choir_score_with_sibelius_keys` types four parts
  with N, the Keypad and A to G; starts a slur with S and stops it with
  Shift+S; repeats a bar with R and takes it away with Ctrl+Backspace; adds a
  second alto voice with Alt+2; adds lyrics; picks a key change from the K
  gallery; and adds a fermata from the F10 layout before going back with F7.
  The score is saved, opened again, validated and painted.
- **Window keys.** `sibelius_window_keys` checks that comma opens the Command
  palette, F9 is free, Ctrl+Alt+N toggles the Arrangement panel, Ctrl+Shift+P
  does nothing, and Ctrl+Shift+Z opens the undo history and undoes back to the
  chosen edit.

The Finale choir test still passes unchanged. In `commands.rs`, a test fails
if any profile binds an app-wide key to a different command, or if note input
handles an app-wide key itself. The engine tests in `input.rs` cover each item
in section 3: repeat, tuplets and sticky tuplets, lines during entry,
respelling and chord notes, the three Keypad layouts and the Mac keypad row,
the laptop keys, the galleries, the bar keys, passages, flip, swap voices,
move to staff, re-input pitches and the undo history.

## Known limits

- Ctrl+Shift+H (hide or show) and Alt+B (irregular bars) are in the
  [backlog](backlog.md) until file format v2.
- The clipboard is Notare's own; copying to other apps arrives with MusicXML
  in Phase 3. Paste as a linked repeat also waits for Phase 3.
- The F9, F11 and F12 Keypad layouts are in the backlog; keypad `+` cycles
  through F7, F8 and F10.
- The line gallery offers only slurs, hairpins and ottavas, the lines the
  model holds.
- Ctrl+Shift+Up and Down don't move notes that are part of a tuplet.
